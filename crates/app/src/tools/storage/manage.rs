//! Changing a bucket: its settings, versioning, and the lifecycle rules.

use super::catalog::api;
use super::edit::{Edit, Subject};
use super::reads;
use super::view::StorageView;
use crate::state::AppState;
use crate::ui::form::Form;
use crate::ui::notice;
use crate::ui::prompt::Confirm;
use cloud_core::ErrorKind;
use cloud_core::format::parse_time;
use cloud_core::storage::{Bucket, Object, words};
use cloud_gcp::storage::{At, Listing, Show};
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Window};
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};

const DELETE: &str = "Delete files";
const DELETE_OLD: &str = "Delete older versions";
const GIVE_UP: &str = "Give up unfinished uploads";
const MOVES: [(&str, &str); 3] = [
    ("Move files to Nearline", "NEARLINE"),
    ("Move files to Coldline", "COLDLINE"),
    ("Move files to Archive", "ARCHIVE"),
];

/// A rule from what was filled in: what to do, after how many days, and for which names.
fn rule(values: &[String]) -> Result<Value, String> {
    let [what, days, prefix] = values else {
        return Err("Fill in what the rule does.".into());
    };
    let days = days.parse::<u32>().ok().filter(|d| (1..=36_500).contains(d));
    let days = days.ok_or("Type after how many days, as a whole number from 1 on.")?;
    let (action, key) = match what.as_str() {
        DELETE => (json!({"type": "Delete"}), "age"),
        DELETE_OLD => (json!({"type": "Delete"}), "daysSinceNoncurrentTime"),
        GIVE_UP => (json!({"type": "AbortIncompleteMultipartUpload"}), "age"),
        other => {
            let class = MOVES.iter().find(|m| m.0 == other).map_or("", |m| m.1);
            (json!({"type": "SetStorageClass", "storageClass": class}), "age")
        }
    };
    let mut condition = json!({});
    condition[key] = json!(days);
    if !prefix.is_empty() {
        condition["matchesPrefix"] = json!([prefix]);
    }
    Ok(json!({"action": action, "condition": condition}))
}

/// Whether a rule made here takes this file, or version, now. The name was looked at by the listing.
fn takes(rule: &Value, o: &Object, now: OffsetDateTime) -> bool {
    let (action, c) = (&rule["action"], &rule["condition"]);
    let before = |time: &str, days: &Value| {
        let days = Duration::days(days.as_i64().unwrap_or(i64::MAX / 100_000));
        parse_time(time).is_some_and(|t| t <= now - days)
    };
    if !c["daysSinceNoncurrentTime"].is_null() {
        return !o.is_live() && before(&o.time_deleted, &c["daysSinceNoncurrentTime"]);
    }
    before(&o.time_created, &c["age"]) && action["storageClass"] != json!(o.storage_class)
}

fn deletes(rule: &Value) -> bool {
    rule["action"]["type"] == "Delete"
}

impl StorageView {
    /// The bucket that is shown, as far as it is known.
    pub(super) fn shown_bucket(&self, cx: &App) -> Option<Bucket> {
        self.catalog.read(cx).bucket(&self.spot(cx).place.bucket).cloned()
    }

    fn bucket_to_change(
        &mut self,
        again: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bucket> {
        let Some(b) = self.shown_bucket(cx) else {
            notice::warn("The settings of this bucket are not known yet", window, cx);
            return None;
        };
        self.may_change(again, window, cx).then_some(b)
    }

    pub(super) fn edit_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.bucket_to_change(Self::edit_settings, window, cx) else {
            return;
        };
        let view = cx.weak_entity();
        let done = move |now: Subject, window: &mut Window, cx: &mut App| {
            if let Subject::Bucket(b) = now {
                notice::done(format!("Saved the settings of {}", b.name), window, cx);
                view.update(cx, |this, cx| this.catalog.update(cx, |c, cx| c.put(*b, cx)))
                    .ok();
            }
        };
        Edit::open(self.at(cx), Subject::Bucket(b.into()), done, window, cx);
    }

    pub(super) fn switch_versioning(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.bucket_to_change(Self::switch_versioning, window, cx) else {
            return;
        };
        let on = !b.versioning.enabled;
        let cleaned = b.lifecycle.rule.iter().any(|r| words::rule(r).contains("old versions"));
        let question = match on {
            true => Confirm::new(format!("Turn versioning on for {}?", b.name), "Turn on")
                .text("From now on, a file that is replaced or deleted stays as an older version.")
                .text(match cleaned {
                    true => "Older versions cost as much as files, until a lifecycle rule of this bucket deletes them.",
                    false => {
                        "Older versions cost as much as files, and no lifecycle rule of this bucket ever deletes them."
                    }
                }),
            false => {
                let question = Confirm::new(format!("Turn versioning off for {}?", b.name), "Turn off")
                    .text("From now on, a file that is replaced or deleted leaves no older version.")
                    .text("The older versions that exist now stay, and still cost money.");
                match b.soft_delete_policy.retention_duration_seconds {
                    0 => {
                        let last = question
                            .danger()
                            .warning("Soft delete is off too, so such a file is gone at once, for good.");
                        match AppState::settings(cx).is_production(&self.project) {
                            true => last.typed(b.name.clone()),
                            false => last,
                        }
                    }
                    n => question.text(format!("Such a file can still be restored for {}.", words::seconds(n))),
                }
            }
        };
        let said = match on {
            true => format!("Versioning is on for {}", b.name),
            false => format!("Versioning is off for {}", b.name),
        };
        self.ask_change(question, b, json!({"versioning": {"enabled": on}}), said, window, cx);
    }

    pub(super) fn add_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.bucket_to_change(Self::add_rule, window, cx) else {
            return;
        };
        let what = [DELETE, DELETE_OLD]
            .into_iter()
            .chain(MOVES.map(|m| m.0))
            .chain([GIVE_UP])
            .map(String::from);
        let view = cx.weak_entity();
        let done = move |values: Vec<String>, window: &mut Window, cx: &mut App| {
            if let Ok(rule) = rule(&values) {
                view.update(cx, |this, cx| this.count_for(rule, b.clone(), window, cx))
                    .ok();
            }
        };
        Form::new("Add a lifecycle rule", "Next", |values, _| {
            Ok(format!("{}.", words::rule(&rule(values)?)))
        })
        .choice("What it does", what.collect(), 0)
        .text("After how many days", "30")
        .text("Only names that start with (can stay empty)", "")
        .ask(done, window, cx);
    }

    /// Looks what the rule would take now, and asks.
    fn count_for(&mut self, rule: Value, b: Bucket, window: &mut Window, cx: &mut Context<Self>) {
        /// Pages of a thousand. More would take too long to wait for.
        const LOOKED_AT: usize = 20;
        let condition = &rule["condition"];
        let what = Listing {
            prefix: condition["matchesPrefix"][0].as_str().unwrap_or_default().into(),
            deep: true,
            show: Show::Versions,
            ..Listing::default()
        };
        if rule["action"]["type"] == "AbortIncompleteMultipartUpload" {
            let text = "Unfinished uploads are not files yet. What is given up can't be continued.";
            self.ask_rule(rule, b, text.into(), window, cx);
            return;
        }
        let (api, at) = (api(cx), self.at(cx));
        let call = AppState::cloud(cx)
            .runtime
            .run(async move { reads::pages(api, at, what, None, LOOKED_AT).await });
        self.planning = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.planning = None;
                let text = match result {
                    Ok(read) => {
                        let now = OffsetDateTime::now_utc();
                        let hit: Vec<_> = read.page.files.iter().filter(|o| takes(&rule, o, now)).collect();
                        let amount = words::amount(hit.len(), hit.iter().map(|o| o.size).sum());
                        let looked = cloud_core::format::count(read.page.files.len() as i128);
                        let does = if deletes(&rule) { "deletes" } else { "moves" };
                        match (hit.is_empty(), read.page.next.is_some()) {
                            (true, false) => format!("It {does} no file now. More follow as files get older."),
                            (false, false) => {
                                format!("It {does} {amount} within about a day. More follow as files get older.")
                            }
                            (_, true) => format!(
                                "In the first {looked} files it {does} {amount}, and probably more in the rest. This starts \
                                 within about a day."
                            ),
                        }
                    }
                    Err(e) => format!("How many files this is about is not known. {}. {}", e.title(), e.explanation()),
                };
                this.ask_rule(rule, b, text, window, cx);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn ask_rule(&mut self, rule: Value, b: Bucket, now: String, window: &mut Window, cx: &mut Context<Self>) {
        let mut question = Confirm::new(format!("Add this rule to {}?", b.name), "Add the rule")
            .text(now)
            .code(words::rule(&rule));
        if deletes(&rule) {
            question = question
                .danger()
                .warning("Google deletes by this rule without asking again.");
            question = question.text(match b.soft_delete_policy.retention_duration_seconds {
                0 => "What it deletes can't be restored.".to_string(),
                n => format!(
                    "What it deletes can be restored for {}. After that it is gone for good.",
                    words::seconds(n)
                ),
            });
            if AppState::settings(cx).is_production(&self.project) {
                question = question.typed(b.name.clone());
            }
        }
        let mut rules = b.lifecycle.rule.clone();
        rules.push(rule);
        let said = format!("Added a rule to {}", b.name);
        self.ask_change(question, b, json!({"lifecycle": {"rule": rules}}), said, window, cx);
    }

    pub(super) fn remove_rule(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.bucket_to_change(move |v, w, cx| v.remove_rule(index, w, cx), window, cx) else {
            return;
        };
        let mut rules = b.lifecycle.rule.clone();
        if index >= rules.len() {
            return;
        }
        let rule = rules.remove(index);
        let question = Confirm::new(format!("Remove this rule from {}?", b.name), "Remove the rule")
            .text(match deletes(&rule) {
                true => "Files are no longer deleted by it. They stay, and cost money, until somebody deletes them.",
                false => "It does nothing more from now on. What it did already stays as it is.",
            })
            .code(words::rule(&rule));
        let said = format!("Removed a rule from {}", b.name);
        self.ask_change(question, b, json!({"lifecycle": {"rule": rules}}), said, window, cx);
    }

    /// Saves after the answer, unless the bucket is no longer the one that was asked about.
    fn ask_change(
        &mut self,
        question: Confirm,
        b: Bucket,
        body: Value,
        said: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (view, at) = (cx.weak_entity(), self.at(cx));
        let done = move |window: &mut Window, cx: &mut App| {
            let (at, body, said) = (at.clone(), body.clone(), said.clone());
            view.update(cx, |this, cx| {
                this.save_bucket(at, b.metageneration, body, said, window, cx)
            })
            .ok();
        };
        question.ask(done, window, cx);
    }

    fn save_bucket(
        &mut self,
        at: At,
        metageneration: u64,
        body: Value,
        said: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bucket = at.bucket.clone();
        let api = api(cx);
        let call = AppState::cloud(cx)
            .runtime
            .run(async move { api.patch_bucket(&at, metageneration, body).await });
        self.planning = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.planning = None;
                match result {
                    Ok(b) => {
                        this.catalog.update(cx, |c, cx| c.put(b, cx));
                        notice::done(said, window, cx);
                    }
                    Err(e) if e.kind == ErrorKind::Conflict => {
                        this.catalog.update(cx, |c, cx| c.load_about(&bucket, cx));
                        let text = "Nothing was saved, because somebody changed this bucket meanwhile. \
                                    Its settings as they are now are shown.";
                        notice::failed(text, window, cx);
                    }
                    Err(e) => {
                        let text = format!("Nothing was saved. {}. {}", e.title(), e.explanation());
                        notice::failed(text, window, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Everything that can be changed here, behind one button.
    pub(super) fn render_change(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let bucket = self.shown_bucket(cx);
        let view = cx.entity();
        Button::new("change-bucket")
            .small()
            .outline()
            .label("Change")
            .accessibility_label("Change this bucket")
            .dropdown_caret(true)
            .disabled(bucket.is_none())
            .dropdown_menu(move |menu, _, _| {
                let Some(b) = &bucket else {
                    return menu;
                };
                let item = |label: String, run: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                    let view = view.clone();
                    PopupMenuItem::new(label).on_click(move |_, window, cx| view.update(cx, |v, cx| run(v, window, cx)))
                };
                let versioning = match b.versioning.enabled {
                    true => "Turn versioning off…",
                    false => "Turn versioning on…",
                };
                let menu = menu
                    .item(item(
                        "Class, soft delete, public access and labels…".into(),
                        Self::edit_settings,
                    ))
                    .item(item(versioning.into(), Self::switch_versioning))
                    .item(item("Add a lifecycle rule…".into(), Self::add_rule));
                let rules = 0..b.lifecycle.rule.len();
                rules.fold(menu, |menu, i| {
                    let view = view.clone();
                    let item = PopupMenuItem::new(format!("Remove rule {}…", i + 1));
                    menu.item(item.on_click(move |_, window, cx| view.update(cx, |v, cx| v.remove_rule(i, window, cx))))
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(what: &str, days: &str, prefix: &str) -> Result<Value, String> {
        rule(&[what.to_string(), days.to_string(), prefix.to_string()])
    }

    #[test]
    fn a_rule_is_made_from_what_was_filled_in() {
        let old = made(DELETE_OLD, "14", "logs/").unwrap();
        assert_eq!(
            old,
            json!({"action": {"type": "Delete"},
                   "condition": {"daysSinceNoncurrentTime": 14, "matchesPrefix": ["logs/"]}})
        );
        assert_eq!(
            words::rule(&made(MOVES[1].0, "90", "").unwrap()),
            "Move files to Coldline older than 90 days"
        );
        for days in ["", "0", "-1", "1.5", "a month"] {
            assert!(made(DELETE, days, "").unwrap_err().contains("whole number"), "{days}");
        }
    }

    #[test]
    fn it_takes_what_is_old_enough_and_not_moved_yet() {
        let now = parse_time("2026-12-25T00:00:00Z").unwrap();
        let file = |created: &str, replaced: &str| Object {
            time_created: created.into(),
            time_deleted: replaced.into(),
            storage_class: "STANDARD".into(),
            ..Object::default()
        };
        let delete = made(DELETE, "30", "").unwrap();
        assert!(takes(&delete, &file("2026-11-25T00:00:00Z", ""), now));
        assert!(!takes(&delete, &file("2026-11-25T00:00:01Z", ""), now));
        let old = made(DELETE_OLD, "30", "").unwrap();
        assert!(
            !takes(&old, &file("2020-01-01T00:00:00Z", ""), now),
            "a live file stays"
        );
        assert!(!takes(&old, &file("2020-01-01T00:00:00Z", "2026-12-20T00:00:00Z"), now));
        assert!(takes(&old, &file("2020-01-01T00:00:00Z", "2026-11-01T00:00:00Z"), now));
        let mut moved = file("2020-01-01T00:00:00Z", "");
        moved.storage_class = "COLDLINE".into();
        assert!(!takes(&made(MOVES[1].0, "30", "").unwrap(), &moved, now));
    }
}

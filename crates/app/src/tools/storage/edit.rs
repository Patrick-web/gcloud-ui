//! Changing what is known about a file or a bucket: a few fixed fields, and own fields or labels.
//! Old and new are shown before saving, and nothing is saved over somebody else's change.

use super::catalog::api;
use crate::state::AppState;
use crate::ui;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::dialog::{self, Frame as _};
use crate::ui::note::Note;
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::storage::{Bucket, CLASSES, Object, words};
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::StorageApi;
use cloud_gcp::storage::At;
use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, Role, SharedString, Subscription, Task, TestSupportExt as _, Window, div, relative, rems,
};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Label, name in the API, and an example.
const FIELDS: [(&str, &str, &str); 5] = [
    ("Content type", "contentType", "image/png"),
    ("Caching", "cacheControl", "public, max-age=3600"),
    (
        "Disposition",
        "contentDisposition",
        "attachment; filename=\"report.pdf\"",
    ),
    ("Encoding", "contentEncoding", "gzip"),
    ("Language", "contentLanguage", "en"),
];

const DAY: u64 = 86_400;
const PREVENTED: &str = "Prevented";
const ALLOWED: &str = "Not prevented here";

fn soft(seconds: u64) -> String {
    match seconds {
        0 => "Off".into(),
        n => words::seconds(n),
    }
}

/// How long deleted files can be kept: not at all, or 7 to 90 days.
fn times(now: u64) -> Vec<u64> {
    let mut all = vec![0, 7 * DAY, 14 * DAY, 30 * DAY, 60 * DAY, 90 * DAY, now];
    all.sort_unstable();
    all.dedup();
    all
}

pub struct Field {
    label: &'static str,
    hint: String,
    value: String,
    /// Chosen from these. Without any it is typed.
    all: Vec<String>,
}

/// What is edited, as it was read last. Saving works only while the server still has this one.
#[derive(Clone, Debug, PartialEq)]
pub enum Subject {
    File(Box<Object>),
    Bucket(Box<Bucket>),
}

impl Subject {
    fn title(&self) -> String {
        match self {
            Subject::File(o) => format!("Edit {}", cloud_core::storage::place::leaf(&o.name)),
            Subject::Bucket(b) => format!("Edit the settings of {}", b.name),
        }
    }

    fn word(&self) -> &'static str {
        match self {
            Subject::File(_) => "file",
            Subject::Bucket(_) => "bucket",
        }
    }

    /// The titles above the fixed fields and the own ones.
    fn parts(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            Subject::File(_) => ("How browsers get it", "Own fields", "Add a field"),
            Subject::Bucket(_) => ("Bucket", "Labels", "Add a label"),
        }
    }

    pub fn fields(&self) -> Vec<Field> {
        match self {
            Subject::File(o) => {
                let now = [
                    &o.content_type,
                    &o.cache_control,
                    &o.content_disposition,
                    &o.content_encoding,
                    &o.content_language,
                ];
                let all = FIELDS.iter().zip(now);
                all.map(|((label, _, example), value)| Field {
                    label,
                    hint: format!("For example {example}"),
                    value: value.clone(),
                    all: vec![],
                })
                .collect()
            }
            Subject::Bucket(b) => {
                let choice = |label, value: String, all: Vec<String>| Field {
                    label,
                    hint: String::new(),
                    value,
                    all,
                };
                let now = b.soft_delete_policy.retention_duration_seconds;
                let prevented = b.iam_configuration.public_access_prevention == "enforced";
                vec![
                    choice(
                        "Default class",
                        words::class(&b.storage_class),
                        CLASSES.map(words::class).to_vec(),
                    ),
                    choice("Soft delete", soft(now), times(now).into_iter().map(soft).collect()),
                    choice(
                        "Public access",
                        if prevented { PREVENTED } else { ALLOWED }.into(),
                        vec![PREVENTED.into(), ALLOWED.into()],
                    ),
                ]
            }
        }
    }

    fn own(&self) -> &BTreeMap<String, String> {
        match self {
            Subject::File(o) => &o.metadata,
            Subject::Bucket(b) => &b.labels,
        }
    }

    /// What to send so that field `i` becomes `new`.
    fn sent(&self, i: usize, new: &str) -> (&'static str, Value) {
        match (self, i) {
            // An empty value takes the field away.
            (Subject::File(_), i) if new.is_empty() => (FIELDS[i].1, Value::Null),
            (Subject::File(_), i) => (FIELDS[i].1, json!(new)),
            (Subject::Bucket(_), 0) => {
                let class = CLASSES.iter().find(|c| words::class(c) == new);
                ("storageClass", json!(class))
            }
            (Subject::Bucket(b), 1) => {
                let all = times(b.soft_delete_policy.retention_duration_seconds);
                let time = all.into_iter().find(|t| soft(*t) == new).unwrap_or_default();
                (
                    "softDeletePolicy",
                    json!({"retentionDurationSeconds": time.to_string()}),
                )
            }
            (Subject::Bucket(_), _) => {
                let to = if new == PREVENTED { "enforced" } else { "inherited" };
                ("iamConfiguration", json!({"publicAccessPrevention": to}))
            }
        }
    }

    fn own_key(&self) -> &'static str {
        match self {
            Subject::File(_) => "metadata",
            Subject::Bucket(_) => "labels",
        }
    }

    /// Why this name or value is refused, before Google does.
    fn wrong(&self, name: &str, value: &str) -> Option<String> {
        let fits = |t: &str| {
            t.chars().count() <= 63
                && t.chars()
                    .all(|c| c == '-' || c == '_' || c.is_numeric() || (c.is_alphabetic() && !c.is_uppercase()))
        };
        match self {
            Subject::File(_) => None,
            Subject::Bucket(_) if !fits(name) || !name.starts_with(char::is_alphabetic) => Some(format!(
                "The label \"{name}\" needs to start with a lowercase letter, and can hold lowercase letters, \
                 digits, - and _, at most 63."
            )),
            Subject::Bucket(_) if !fits(value) => Some(format!(
                "The value \"{value}\" can only hold lowercase letters, digits, - and _, at most 63."
            )),
            _ => None,
        }
    }

    /// Whether nothing brings a deleted file back any more after these changes.
    fn takes_the_way_back(&self, list: &[Change]) -> bool {
        let Subject::Bucket(b) = self else { return false };
        !b.versioning.enabled && list.iter().any(|c| c.name == "Soft delete" && c.new == "Off")
    }

    /// What follows from a change, when that is not plain from the values.
    fn follows(&self, c: &Change) -> Option<&'static str> {
        match (self, c.name.as_str(), c.new.as_str()) {
            (Subject::File(_), ..) => None,
            (_, "Default class", _) => Some("The new class is for new files. Files that are there keep theirs."),
            (_, "Soft delete", "Off") => {
                Some("What is deleted for good from now on is gone at once, and can't be restored.")
            }
            (_, "Soft delete", _) => Some("This counts for what is deleted from now on."),
            (_, "Public access", PREVENTED) => {
                Some("If this bucket is open to everybody on the internet, that stops working at once.")
            }
            (_, "Public access", _) => Some("This opens nothing by itself, but lets somebody do it."),
            _ => None,
        }
    }

    async fn save(&self, api: &dyn StorageApi, at: &At, body: Value) -> Result<Self, CloudError> {
        Ok(match self {
            Subject::File(o) => Subject::File(api.patch(at, o, body).await?.into()),
            Subject::Bucket(b) => Subject::Bucket(api.patch_bucket(at, b.metageneration, body).await?.into()),
        })
    }

    async fn again(&self, api: &dyn StorageApi, at: &At) -> Result<Self, CloudError> {
        Ok(match self {
            Subject::File(o) => Subject::File(api.object(at, &o.name, None).await?.into()),
            Subject::Bucket(_) => Subject::Bucket(api.bucket(at).await?.into()),
        })
    }
}

/// What the fields say now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    pub fixed: Vec<String>,
    pub own: Vec<(String, String)>,
}

impl Draft {
    #[cfg(test)]
    fn of(s: &Subject) -> Self {
        Self {
            fixed: s.fields().into_iter().map(|f| f.value).collect(),
            own: s.own().clone().into_iter().collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub name: String,
    pub old: String,
    pub new: String,
}

/// The differences, and what to send for them. Only what differs is sent.
pub fn changes(subject: &Subject, draft: &Draft) -> Result<(Vec<Change>, Value), String> {
    let mut list = vec![];
    let mut body = Map::new();
    for (i, (field, new)) in subject.fields().into_iter().zip(&draft.fixed).enumerate() {
        let new = new.trim();
        if field.value != new {
            let (key, value) = subject.sent(i, new);
            body.insert(key.into(), value);
            list.push(Change {
                name: field.label.into(),
                old: field.value,
                new: new.into(),
            });
        }
    }
    let before = subject.own();
    let mut own = Map::new();
    let mut seen: Vec<&str> = vec![];
    for (name, new) in &draft.own {
        let name = name.trim();
        if name.is_empty() && new.trim().is_empty() {
            continue;
        }
        if name.is_empty() {
            return Err(format!("Give the field with the value \"{}\" a name.", new.trim()));
        }
        if seen.contains(&name) {
            return Err(format!("The field \"{name}\" is there twice."));
        }
        seen.push(name);
        let old = before.get(name);
        if old.map(String::as_str) != Some(new.as_str()) {
            if let Some(why) = subject.wrong(name, new) {
                return Err(why);
            }
            list.push(Change {
                name: name.into(),
                old: old.cloned().unwrap_or_default(),
                // Not the same as taking it away.
                new: if new.is_empty() { "no value".into() } else { new.clone() },
            });
            own.insert(name.into(), json!(new));
        }
    }
    for (name, old) in before {
        if !seen.contains(&name.as_str()) {
            list.push(Change {
                name: name.clone(),
                old: old.clone(),
                new: String::new(),
            });
            own.insert(name.clone(), Value::Null);
        }
    }
    if !own.is_empty() {
        body.insert(subject.own_key().into(), own.into());
    }
    Ok((list, body.into()))
}

/// How a fixed field is filled in.
enum Control {
    Text(Entity<InputState>),
    Choice(String),
}

impl Control {
    fn value(&self, cx: &App) -> String {
        match self {
            Control::Text(input) => input.read(cx).value().to_string(),
            Control::Choice(value) => value.clone(),
        }
    }
}

struct Own {
    id: usize,
    name: Entity<InputState>,
    value: Entity<InputState>,
    _events: [Subscription; 2],
}

type Done = Rc<dyn Fn(Subject, &mut Window, &mut App)>;

pub struct Edit {
    at: At,
    subject: Subject,
    fixed: Vec<Control>,
    own: Vec<Own>,
    next: usize,
    /// Somebody else changed it while it was edited.
    overtaken: bool,
    failed: Option<CloudError>,
    /// The name of the bucket, before all protection goes.
    typed: Entity<InputState>,
    saving: Option<Task<()>>,
    done: Done,
    _events: Vec<Subscription>,
}

impl Edit {
    pub fn open(
        at: At,
        subject: Subject,
        done: impl Fn(Subject, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let title = subject.title();
        let view = cx.new(|cx| Self::new(at, subject, Rc::new(done), window, cx));
        let first = match view.read(cx).fixed.first() {
            Some(Control::Text(input)) => Some(input.clone()),
            _ => None,
        };
        window.open_dialog(cx, move |dialog, window, cx| {
            dialog
                .titled(title.clone(), width::LAYER, window, cx)
                .child(view.clone())
                .answers(view.update(cx, |this, cx| this.answers(cx)), cx)
        });
        if let Some(first) = first {
            first.update(cx, |s, cx| s.focus(window, cx));
        }
    }

    fn new(at: At, subject: Subject, done: Done, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut events = vec![];
        let fixed = subject.fields().into_iter().map(|f| match f.all.is_empty() {
            true => {
                let input = cx.new(|cx| InputState::new(window, cx).default_value(f.value).placeholder(f.hint));
                events.push(Self::listen(&input, window, cx));
                Control::Text(input)
            }
            false => Control::Choice(f.value),
        });
        let fixed = fixed.collect();
        let typed = cx.new(|cx| InputState::new(window, cx));
        events.push(Self::listen(&typed, window, cx));
        let mut this = Self {
            at,
            typed,
            fixed,
            own: vec![],
            next: 0,
            overtaken: false,
            failed: None,
            saving: None,
            done,
            _events: events,
            subject,
        };
        for (k, v) in this.subject.own().clone() {
            this.add(k, v, window, cx);
        }
        this
    }

    fn listen(input: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.save(window, cx),
            InputEvent::Change => {
                this.failed = None;
                cx.notify();
            }
            _ => {}
        })
    }

    fn add(&mut self, name: String, value: String, window: &mut Window, cx: &mut Context<Self>) {
        let mut field = |value: String, hint: &'static str| {
            cx.new(|cx| InputState::new(window, cx).default_value(value).placeholder(hint))
        };
        let (name, value) = (field(name, "Name"), field(value, "Value"));
        let events = [Self::listen(&name, window, cx), Self::listen(&value, window, cx)];
        self.own.push(Own {
            id: self.next,
            name,
            value,
            _events: events,
        });
        self.next += 1;
        cx.notify();
    }

    fn draft(&self, cx: &App) -> Draft {
        let text = |i: &Entity<InputState>| i.read(cx).value().to_string();
        Draft {
            fixed: self.fixed.iter().map(|c| c.value(cx)).collect(),
            own: self.own.iter().map(|o| (text(&o.name), text(&o.value))).collect(),
        }
    }

    /// The name to type first, in a production project.
    fn to_type(&self, list: &[Change], cx: &App) -> Option<String> {
        let ask = self.subject.takes_the_way_back(list) && AppState::settings(cx).is_production(&self.at.project);
        ask.then(|| self.at.bucket.clone())
    }

    fn agreed(&self, list: &[Change], cx: &App) -> bool {
        self.to_type(list, cx)
            .is_none_or(|name| self.typed.read(cx).value().trim() == name)
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok((list, body)) = changes(&self.subject, &self.draft(cx)) else {
            return;
        };
        if list.is_empty() || self.saving.is_some() || !self.agreed(&list, cx) {
            return;
        }
        self.failed = None;
        let (api, at, subject) = (api(cx), self.at.clone(), self.subject.clone());
        let call = AppState::cloud(cx).runtime.run(async move {
            match subject.save(api.as_ref(), &at, body).await {
                Ok(now) => Ok((now, true)),
                // Read what is there now, so that it can be compared.
                Err(e) if e.kind == ErrorKind::Conflict => Ok((subject.again(api.as_ref(), &at).await?, false)),
                Err(e) => Err(e),
            }
        });
        self.saving = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.saving = None;
                match result {
                    Ok((now, true)) => {
                        let done = this.done.clone();
                        window.close_dialog(cx);
                        window.defer(cx, move |window, cx| done(now, window, cx));
                    }
                    Ok((now, false)) => this.meet(now, window, cx),
                    Err(e) => this.failed = Some(e),
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Takes over what somebody else changed, and keeps what was changed here.
    fn meet(&mut self, now: Subject, window: &mut Window, cx: &mut Context<Self>) {
        let set = |input: &Entity<InputState>, value: &str, window: &mut Window, cx: &mut Context<Self>| {
            let value = value.to_string();
            input.update(cx, |s, cx| s.set_value(value, window, cx));
        };
        let before = std::mem::replace(&mut self.subject, now.clone());
        let fields = before.fields().into_iter().zip(now.fields());
        for (control, (old, new)) in self.fixed.iter_mut().zip(fields) {
            if control.value(cx).trim() == old.value {
                match control {
                    Control::Text(input) => set(input, &new.value, window, cx),
                    Control::Choice(value) => *value = new.value,
                }
            }
        }
        let mine = self.draft(cx).own;
        for (name, old) in before.own() {
            let at = mine.iter().position(|(n, v)| n.trim() == name && v == old);
            match (at, now.own().get(name)) {
                (Some(i), Some(new)) => set(&self.own[i].value.clone(), new, window, cx),
                // Emptied first, and removed below: the places of the others stay right.
                (Some(i), None) => {
                    set(&self.own[i].name.clone(), "", window, cx);
                    set(&self.own[i].value.clone(), "", window, cx);
                }
                _ => {}
            }
        }
        for (name, new) in now.own() {
            if !before.own().contains_key(name) && !mine.iter().any(|(n, _)| n.trim() == name) {
                self.add(name.clone(), new.clone(), window, cx);
            }
        }
        let empty = |o: &Own, cx: &App| o.name.read(cx).value().is_empty() && o.value.read(cx).value().is_empty();
        self.own.retain(|o| !empty(o, cx));
        self.overtaken = true;
    }

    fn render_choice(&self, i: usize, f: Field, value: String, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        Button::new(ui::id(format!("edit-choice-{i}")))
            .outline()
            .label(value.clone())
            .accessibility_label(format!("{}: {value}", f.label))
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                f.all.iter().fold(menu, |menu, name| {
                    let (view, new) = (view.clone(), name.clone());
                    let item = PopupMenuItem::new(name.clone()).checked(*name == value);
                    menu.item(item.on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| {
                            this.fixed[i] = Control::Choice(new.clone());
                            this.failed = None;
                            cx.notify();
                        })
                    }))
                })
            })
    }

    fn render_own(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = self.own.iter().enumerate().map(|(i, o)| {
            let id = o.id;
            h_flex()
                .gap(space::SM)
                .child(
                    div().w(relative(0.34)).flex_none().child(
                        Input::new(&o.name)
                            .in_form()
                            .aria_label(format!("Name of field {}", i + 1)),
                    ),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(&o.value)
                            .in_form()
                            .aria_label(format!("Value of field {}", i + 1)),
                    ),
                )
                .child(
                    Button::new(ui::id(format!("remove-field-{i}")))
                        .ghost()
                        .icon(IconName::X)
                        .accessibility_label(format!("Remove field {}", i + 1))
                        .tooltip("Remove this field")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.own.retain(|o| o.id != id);
                            cx.notify();
                        })),
                )
        });
        v_flex().gap(space::SM).children(rows.collect::<Vec<_>>()).child(
            h_flex().child(
                Button::new("add-field")
                    .ghost()
                    .fitted()
                    .icon(IconName::Plus)
                    .label(self.subject.parts().2)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add(String::new(), String::new(), window, cx);
                        if let Some(o) = this.own.last() {
                            o.name.clone().update(cx, |s, cx| s.focus(window, cx));
                        }
                    })),
            ),
        )
    }

    fn answers(&self, cx: &mut Context<Self>) -> Div {
        let result = changes(&self.subject, &self.draft(cx));
        let list: &[Change] = result.as_ref().map_or(&[], |(list, _)| list);
        let saving = self.saving.is_some();
        let ready = !list.is_empty() && !saving && self.agreed(list, cx);
        let final_from_now = self.subject.takes_the_way_back(list);
        dialog::buttons(
            dialog::cancel("edit-cancel"),
            [Button::new("edit-save")
                .map(|b| if final_from_now { b.danger() } else { b.primary() })
                .label("Save")
                .loading(saving)
                .disabled(!ready)
                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))],
        )
    }

    fn render_changes(&self, list: &[Change], cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let word = |v: &str| match v.is_empty() {
            true => "nothing".to_string(),
            false => v.to_string(),
        };
        let muted = theme.muted_foreground;
        let follows = list.iter().filter_map(|c| self.subject.follows(c));
        let follows: Vec<_> = follows.map(|t| div().pt(space::XS).child(t)).collect();
        let rows = list.iter().map(|c| {
            let (old, new) = (word(&c.old), word(&c.new));
            h_flex()
                .id(ui::id(format!("change-{}", c.name)))
                .test_support()
                .role(Role::ListItem)
                .aria_label(format!("{}: from {old} to {new}", c.name))
                .items_start()
                .gap(space::SM)
                .child(
                    div()
                        .w(relative(0.24))
                        .flex_none()
                        .text_color(muted)
                        .child(c.name.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(muted)
                        .when(!c.old.is_empty(), |d| d.line_through())
                        .child(old),
                )
                .child(div().flex_none().text_color(muted).child("→"))
                .child(div().flex_1().min_w_0().child(new))
        });
        v_flex()
            .id("edit-changes")
            .test_support()
            .role(Role::List)
            .aria_label("What will change")
            .gap(space::SM)
            .child(div().text_heading().child("What will change"))
            .children(rows.collect::<Vec<_>>())
            .children(follows)
    }
}

impl Render for Edit {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result = changes(&self.subject, &self.draft(cx));
        let list: &[Change] = result.as_ref().map_or(&[], |(list, _)| list);
        let ready = !list.is_empty();
        let final_from_now = self.subject.takes_the_way_back(list);
        let to_type = self.to_type(list, cx);
        let title = |text: &'static str| div().text_heading().child(text);
        let mut fixed = vec![];
        for (i, (f, control)) in self.subject.fields().into_iter().zip(&self.fixed).enumerate() {
            let filled = match control {
                Control::Text(input) => Input::new(input).in_form().aria_label(f.label).into_any_element(),
                Control::Choice(value) => self.render_choice(i, f, value.clone(), cx).into_any_element(),
            };
            fixed.push((self.subject.fields()[i].label, filled));
        }
        let theme = cx.theme();
        let fixed = fixed.into_iter().map(|(label, filled)| {
            h_flex()
                .gap(space::SM)
                .child(
                    div()
                        .w(relative(0.24))
                        .flex_none()
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(filled))
        });
        let fixed: Vec<_> = fixed.collect();
        let (first, second, _) = self.subject.parts();
        let say = |text: String, tone| dialog::says("edit-says", tone, text, cx);
        let status = if let Some(e) = &self.failed {
            let text = format!("Nothing was saved. {}. {}", e.title(), e.explanation());
            Some(say(text, Tone::Danger))
        } else if let Err(why) = &result {
            Some(say(why.to_string(), Tone::Danger))
        } else if self.overtaken {
            let text = format!(
                "Somebody changed this {} meanwhile, so nothing was saved. The new values are here now. \
                 Look at the changes again before you save.",
                self.subject.word()
            );
            Some(say(text, Tone::Warning))
        } else if !ready {
            Some(say("Nothing is changed yet.".into(), Tone::Quiet))
        } else {
            None
        };
        // What stands around the fields: always, with the warning, and with the name to type.
        let around = 22. + if final_from_now { 4.5 } else { 0. } + if to_type.is_some() { 4.5 } else { 0. };
        let room = window.viewport_size().height / window.rem_size();
        dialog::body()
            .child(
                v_flex()
                    .id("edit-fields")
                    .test_support()
                    // What will change, and the name to type, stay in sight in a small window.
                    .max_h(rems((room - around).clamp(8., 26.)))
                    .overflow_y_scroll()
                    .gap(space::SM)
                    .child(title(first))
                    .children(fixed)
                    .child(title(second).pt(space::SM))
                    .child(self.render_own(cx)),
            )
            .children(status)
            .children(
                result
                    .ok()
                    .filter(|r| !r.0.is_empty())
                    .map(|(list, _)| self.render_changes(&list, cx)),
            )
            .when(final_from_now, |col| {
                let text = "This bucket keeps no old versions, so nothing that is deleted from now on can come back.";
                col.child(Note::new("edit-warning", Tone::Danger, text))
            })
            .children(to_type.map(|name| {
                let label = SharedString::from(format!("Type {name} to go on"));
                dialog::field(label.clone(), Input::new(&self.typed).in_form().aria_label(label))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object() -> Subject {
        let o = Object {
            content_type: "image/jpeg".into(),
            cache_control: "public".into(),
            metadata: [("by", "Okafor"), ("album", "piers")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into(),
            ..Object::default()
        };
        Subject::File(o.into())
    }

    #[test]
    fn only_what_differs_is_sent_and_an_empty_value_removes_it() {
        let o = object();
        let mut d = Draft::of(&o);
        assert_eq!(changes(&o, &d).unwrap(), (vec![], json!({})));
        d.fixed[0] = " image/png ".into();
        d.fixed[1].clear();
        d.own = vec![
            ("by".into(), "Lind".into()),
            ("year".into(), "2026".into()),
            (String::new(), String::new()),
        ];
        let (list, body) = changes(&o, &d).unwrap();
        assert_eq!(
            body,
            json!({"contentType": "image/png", "cacheControl": null,
                   "metadata": {"by": "Lind", "year": "2026", "album": null}})
        );
        let names: Vec<_> = list.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Content type", "Caching", "by", "year", "album"]);
        assert_eq!((list[2].old.as_str(), list[2].new.as_str()), ("Okafor", "Lind"));
    }

    #[test]
    fn a_field_needs_a_name_and_stands_there_once() {
        let o = object();
        let mut d = Draft::of(&o);
        d.own.push((" by ".into(), "x".into()));
        assert!(changes(&o, &d).unwrap_err().contains("twice"));
        d.own.pop();
        d.own.push((String::new(), "lost".into()));
        assert!(changes(&o, &d).unwrap_err().contains("\"lost\""));
    }

    #[test]
    fn a_bucket_sends_what_the_api_calls_it() {
        let b: Bucket = serde_json::from_value(json!({
            "name": "b", "storageClass": "STANDARD", "labels": {"team": "ops"},
            "softDeletePolicy": {"retentionDurationSeconds": "864000"},
            "iamConfiguration": {"publicAccessPrevention": "inherited"},
        }))
        .unwrap();
        let s = Subject::Bucket(b.into());
        let mut d = Draft::of(&s);
        assert_eq!(d.fixed, ["Standard", "10 days", "Not prevented here"]);
        assert!(
            s.fields()[1].all.contains(&"10 days".to_string()),
            "the time it has now can be kept"
        );
        assert_eq!(changes(&s, &d).unwrap().1, json!({}));
        d.fixed = vec!["Coldline".into(), "Off".into(), "Prevented".into()];
        d.own.push(("env".into(), String::new()));
        let (list, body) = changes(&s, &d).unwrap();
        assert_eq!(
            body,
            json!({"storageClass": "COLDLINE", "softDeletePolicy": {"retentionDurationSeconds": "0"},
                   "iamConfiguration": {"publicAccessPrevention": "enforced"}, "labels": {"env": ""}})
        );
        assert!(s.follows(&list[1]).unwrap().contains("gone at once"));
        d.own = vec![("Team".into(), "x".into())];
        assert!(changes(&s, &d).unwrap_err().contains("lowercase"));
        d.own = vec![("team".into(), "Big Ops".into())];
        assert!(changes(&s, &d).unwrap_err().contains("\"Big Ops\""));
    }
}

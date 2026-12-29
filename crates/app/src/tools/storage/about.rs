//! The settings of a bucket and who has access, in words. What can be changed starts here too.

use super::catalog::Catalog;
use super::state::Sheet;
use crate::load::Load;
use crate::ui::controls::Tone;
use crate::ui::fact_list::{FactGroup, FactLine, FactList};
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, handler, states};
use cloud_core::format::date_time;
use cloud_core::iam::{Member, Policy, everybody};
use cloud_core::storage::{Bucket, words};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use time::UtcOffset;

fn fact(name: &str, value: impl Into<String>, note: impl Into<String>) -> FactLine {
    FactLine {
        name: name.into(),
        value: value.into(),
        note: Some(note.into()).filter(|n| !n.is_empty()),
        ..FactLine::default()
    }
}

fn on(yes: bool) -> &'static str {
    if yes { "On" } else { "Off" }
}

pub fn settings(b: &Bucket, zone: UtcOffset) -> Vec<FactGroup> {
    let kind = match b.location_type.as_str() {
        "region" => ", one region",
        "dual-region" => ", two regions",
        "multi-region" => ", several regions",
        _ => "",
    };
    let mut bucket = vec![
        fact("Address", format!("gs://{}", b.name), ""),
        fact("Location", format!("{}{kind}", words::location(&b.location)), ""),
        fact(
            "Default class",
            words::class(&b.storage_class),
            words::class_costs(&b.storage_class),
        ),
        fact("Created", date_time(&b.time_created, zone), ""),
    ];
    if b.autoclass.enabled {
        bucket.push(fact(
            "Autoclass",
            "On",
            "Google moves each file to the class that fits how often it is read.",
        ));
    }
    if b.hierarchical_namespace.enabled {
        bucket.push(fact(
            "Folders",
            "Real folders",
            "Folders exist by themselves, also without files.",
        ));
    }
    let soft = b.soft_delete_policy.retention_duration_seconds;
    let mut kept = vec![
        fact(
            "Versioning",
            on(b.versioning.enabled),
            match b.versioning.enabled {
                true => "A file that is replaced or deleted stays as an older version.",
                false => "A file that is replaced or deleted leaves no older version.",
            },
        ),
        match soft {
            0 => fact("Soft delete", "Off", "What is deleted for good is gone at once."),
            n => fact(
                "Soft delete",
                words::seconds(n),
                "What is deleted for good can still be restored for this long.",
            ),
        },
    ];
    if let Some(r) = &b.retention_policy {
        kept.push(fact(
            "Retention",
            words::seconds(r.retention_period),
            match r.is_locked {
                true => "Nobody can delete or replace a file before it is this old. This is locked, for good.",
                false => "Nobody can delete or replace a file before it is this old.",
            },
        ));
    }
    let rules = match b.lifecycle.rule.is_empty() {
        true => vec![fact("Rules", "None", "Files stay until somebody deletes them.")],
        false => {
            let said = b.lifecycle.rule.iter().map(words::rule).enumerate();
            said.map(|(i, text)| fact(&format!("Rule {}", i + 1), text, ""))
                .collect()
        }
    };
    let prevented = b.iam_configuration.public_access_prevention == "enforced";
    let mut reach = vec![
        match prevented {
            true => fact(
                "Public access",
                "Prevented",
                "Nobody can open this bucket to everybody on the internet.",
            ),
            false => fact(
                "Public access",
                "Not prevented here",
                "It can be opened to everybody, unless the organization forbids it.",
            ),
        },
        match b.iam_configuration.uniform_bucket_level_access.enabled {
            true => fact("Access is given", "For the whole bucket", ""),
            false => fact(
                "Access is given",
                "For the bucket and for single files",
                "A file can be open to people who have no access to the bucket.",
            ),
        },
    ];
    if b.billing.requester_pays {
        reach.push(fact("Requester pays", "On", "Whoever reads the files pays for it."));
    }
    let key = &b.encryption.default_kms_key_name;
    reach.push(match key.is_empty() {
        true => fact("Encryption", "With Google's keys", ""),
        false => fact("Encryption", key, "With a key of your own."),
    });
    let mut web: Vec<_> = b
        .cors
        .iter()
        .map(|c| {
            let mut note = format!("The answer is remembered for {}.", words::seconds(c.max_age_seconds));
            if !c.response_header.is_empty() {
                note = format!("Shows the headers {}. {note}", c.response_header.join(", "));
            }
            fact(
                "Other websites",
                format!("{} from {}", c.method.join(", "), c.origin.join(", ")),
                note,
            )
        })
        .collect();
    for (name, value) in [
        ("Main page", &b.website.main_page_suffix),
        ("Page when not found", &b.website.not_found_page),
    ] {
        if !value.is_empty() {
            web.push(fact(name, value, ""));
        }
    }
    let labels = match b.labels.is_empty() {
        true => vec![fact("Labels", "None", "")],
        false => (b.labels.iter())
            .map(|(k, v)| FactLine {
                help: Some("A label of your own on this bucket."),
                ..fact(k, v, "")
            })
            .collect(),
    };
    let all: Vec<FactGroup> = vec![
        ("Bucket".into(), bucket),
        ("Files that are deleted".into(), kept),
        ("Lifecycle rules".into(), rules),
        ("Who can reach it".into(), reach),
        ("For websites".into(), web),
        ("Labels".into(), labels),
    ];
    all.into_iter().filter(|g| !g.1.is_empty()).collect()
}

/// Roles with their members. What is open to everybody comes first.
pub fn access(policy: &Policy) -> Vec<FactGroup> {
    let mut all: Vec<(String, Vec<FactLine>)> = vec![];
    for b in &policy.bindings {
        let title = words::role(&b.role);
        let note = b.condition.as_ref().map(|c| match c.title.is_empty() {
            true => format!("Only when {}", c.expression),
            false => format!("Only when {}: {}", c.title, c.expression),
        });
        let people = b.members.iter().map(|m| {
            let member = Member::read(m);
            FactLine {
                tone: everybody(m).then_some(Tone::Warning),
                raw: Some(m.clone()),
                ..fact(member.word(), member.name, note.clone().unwrap_or_default())
            }
        });
        match all.iter_mut().find(|g| g.0 == title) {
            Some(g) => g.1.extend(people),
            None => all.push((title, people.collect())),
        }
    }
    for g in &mut all {
        g.1.sort_by_key(|f| f.tone.is_none());
    }
    all.sort_by_key(|g| !g.1.iter().any(|f| f.tone.is_some()));
    all
}

pub struct About {
    catalog: Entity<Catalog>,
    facts: Entity<FactList>,
    /// The keyboard waits here until there is something to go to.
    waiting: FocusHandle,
    known: bool,
    bucket: String,
    sheet: Sheet,
    _observed: Subscription,
}

impl About {
    pub fn new(catalog: Entity<Catalog>, cx: &mut Context<Self>) -> Self {
        let observed = cx.observe(&catalog, |this, _, cx| this.fill(cx));
        Self {
            catalog,
            facts: cx.new(FactList::new),
            waiting: cx.focus_handle(),
            known: false,
            bucket: String::new(),
            sheet: Sheet::Files,
            _observed: observed,
        }
    }

    /// Reads it again each time one comes here.
    pub fn show(&mut self, bucket: &str, sheet: Sheet, cx: &mut Context<Self>) {
        if self.bucket != bucket || self.sheet != sheet {
            self.facts = cx.new(FactList::new);
        }
        (self.bucket, self.sheet) = (bucket.into(), sheet);
        self.reload(cx);
        self.fill(cx);
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let bucket = self.bucket.clone();
        self.catalog.update(cx, |c, cx| match self.sheet {
            Sheet::Files => {}
            Sheet::Settings => c.load_about(&bucket, cx),
            Sheet::Access => c.load_access(&bucket, cx),
        });
    }

    fn fill(&mut self, cx: &mut Context<Self>) {
        let catalog = self.catalog.read(cx);
        let (groups, label) = match self.sheet {
            Sheet::Files => return,
            Sheet::Settings => {
                let bucket = catalog.bucket(&self.bucket);
                let groups = bucket.map(|b| settings(b, ui::local_offset()));
                (groups, "Settings of this bucket")
            }
            Sheet::Access => {
                let policy = catalog.access(&self.bucket).and_then(Load::get);
                (policy.map(access), "Who has access to this bucket")
            }
        };
        self.known = groups.is_some();
        let groups = groups.unwrap_or_default();
        self.facts.update(cx, |f, cx| f.show(groups, label, cx));
        cx.notify();
    }
}

impl Focusable for About {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.known {
            true => self.facts.focus_handle(cx),
            false => self.waiting.clone(),
        }
    }
}

impl Render for About {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.known && self.waiting.is_focused(window) {
            let to = self.facts.focus_handle(cx);
            window.defer(cx, move |window, cx| to.focus(window, cx));
        }
        let again = handler(cx, |this: &mut Self, _, cx| this.reload(cx));
        let catalog = self.catalog.read(cx);
        let settings = self.sheet == Sheet::Settings;
        let (known, failed) = match settings {
            true => {
                let about = catalog.about(&self.bucket);
                // The list of buckets told it already, before this was asked.
                let at = about.filter(|a| a.get().is_some()).map_or(catalog.buckets.at, |a| a.at);
                let failed = about.and_then(|a| a.value.error()).cloned();
                (self.known, failed.map(|e| (e, at)))
            }
            false => {
                let access = catalog.access(&self.bucket);
                let failed = access.and_then(|a| Some((a.value.error()?.clone(), a.at)));
                (self.known, failed)
            }
        };
        let page = v_flex()
            .id("about")
            .track_focus(&self.waiting)
            .size_full()
            .min_h_0()
            .text_body();
        let page = match (known, failed) {
            (false, Some((e, _))) => {
                let id = if settings { "settings-error" } else { "access-error" };
                return page.child(states::error(id, &e, again, cx));
            }
            (false, None) => return page.child(states::loading_rows("Loading the bucket", 6)),
            (true, Some((e, at))) => page.children(states::stale_bar("about-stale", &e, at, again, cx)),
            (true, None) => page,
        };
        let muted = cx.theme().muted_foreground;
        page.when(!settings, |page| {
            page.child(div().flex_none().px(space::MD).pt(space::MD).text_color(muted).child(
                "Given on this bucket. People with a role on the whole project have access too, \
                 and are not listed here.",
            ))
        })
        .child(div().flex_1().min_h_0().child(self.facts.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn find(all: &[FactGroup], name: &str) -> (String, String) {
        let f = all.iter().flat_map(|g| &g.1).find(|f| f.name == name).unwrap();
        (f.value.clone(), f.note.clone().unwrap_or_default())
    }

    #[test]
    fn settings_are_said_with_units_and_what_they_mean() {
        let b: Bucket = serde_json::from_value(json!({
            "name": "backups", "location": "EUROPE-WEST1", "locationType": "region", "storageClass": "ARCHIVE",
            "softDeletePolicy": {"retentionDurationSeconds": "0"},
            "retentionPolicy": {"retentionPeriod": "31536000", "isLocked": true},
            "billing": {"requesterPays": true},
            "iamConfiguration": {"publicAccessPrevention": "enforced", "uniformBucketLevelAccess": {"enabled": false}},
        }))
        .unwrap();
        let all = settings(&b, UtcOffset::UTC);
        assert_eq!(find(&all, "Location").0, "europe-west1, one region");
        assert_eq!(find(&all, "Soft delete").0, "Off");
        let (long, why) = find(&all, "Retention");
        assert!(long == "365 days" && why.contains("locked"), "{long} {why}");
        assert_eq!(find(&all, "Rules").0, "None");
        assert_eq!(find(&all, "Public access").0, "Prevented");
        assert_eq!(find(&all, "Access is given").0, "For the bucket and for single files");
        assert_eq!(find(&all, "Requester pays").0, "On");
        assert!(all.iter().all(|g| g.0 != "For websites"), "empty groups are left out");
    }

    #[test]
    fn access_is_grouped_by_role_with_the_public_first() {
        let p: Policy = serde_json::from_value(json!({"bindings": [
            {"role": "roles/storage.admin", "members": ["group:ops@example.com"]},
            {"role": "roles/storage.objectViewer", "members": ["user:ada@example.com"]},
            {"role": "roles/storage.objectViewer", "members": ["allUsers"],
             "condition": {"title": "", "expression": "request.time < timestamp(\"2027-01-01T00:00:00Z\")"}},
        ]}))
        .unwrap();
        let all = access(&p);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].0, "Object viewer: read files");
        assert!(all[0].1[0].tone.is_some() && all[0].1[0].value == "Everybody on the internet");
        assert!(all[0].1[0].note.as_ref().unwrap().starts_with("Only when request.time"));
        assert_eq!(
            (all[0].1[1].name.as_str(), all[0].1[1].value.as_str()),
            ("Person", "ada@example.com")
        );
    }

    #[test]
    fn members_have_the_words_that_iam_uses() {
        let members = [
            ("allUsers", "Public"),
            ("user:ada@example.com", "Person"),
            ("group:ops@example.com", "Group"),
            ("serviceAccount:ci@shop-4481.iam.gserviceaccount.com", "Service account"),
            ("domain:example.com", "Everybody in the domain"),
            ("deleted:user:ada@example.com?uid=1", "Deleted account"),
            ("projectOwner:shop-4481", "Owners of the project"),
        ];
        for (raw, word) in members {
            let policy = json!({"bindings": [{"role": "roles/storage.admin", "members": [raw]}]});
            let all = access(&serde_json::from_value(policy).unwrap());
            assert_eq!(all[0].1[0].name, word);
            assert_eq!(Member::read(raw).word(), word);
        }
    }
}

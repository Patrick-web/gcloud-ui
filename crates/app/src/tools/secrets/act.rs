//! Disable, enable and destroy a version: the question before each, and what came of it. Every change
//! this tool makes is sent from here.

use super::secret::SecretPage;
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::notice;
use crate::ui::prompt::Confirm;
use cloud_core::format::plural;
use cloud_core::secrets::{Verb, Version, newest_enabled};
use cloud_core::{CloudError, ErrorKind, denied};
use gpui_kit::{App, Entity, SharedString, Window};

/// One change of one version.
#[derive(Clone)]
pub struct Change {
    pub project: String,
    pub secret: String,
    pub version: Version,
    pub verb: Verb,
}

impl Change {
    fn about(&self) -> SharedString {
        let Self {
            project,
            secret,
            version,
            ..
        } = self;
        format!("secrets/{project}/{secret}/{}", version.number).into()
    }

    fn what(&self) -> String {
        format!("version {} of {}", self.version.number, self.secret)
    }

    fn button(&self) -> &'static str {
        match self.verb {
            Verb::Enable => "Enable",
            Verb::Disable => "Disable",
            Verb::Destroy => "Destroy",
        }
    }

    fn done(&self) -> &'static str {
        match self.verb {
            Verb::Enable => "enabled",
            Verb::Disable => "disabled",
            Verb::Destroy => "destroyed",
        }
    }

    fn effect(&self, delay: Option<u64>) -> String {
        match self.verb {
            Verb::Enable if self.version.destroy_at.is_some() => {
                "This value can be read again. The waiting destroy is cancelled.".into()
            }
            Verb::Enable => "This value can be read again.".into(),
            Verb::Disable => "Programs that read this version fail until it is enabled.".into(),
            Verb::Destroy => {
                let gone = "The value is removed for good and cannot be brought back.";
                match delay {
                    Some(days) => format!(
                        "{gone} This secret waits {} first. The version is off during that time.",
                        plural(days, "day", "days")
                    ),
                    None => gone.into(),
                }
            }
        }
    }

    /// What to say of a failure.
    fn failed(&self, e: &CloudError) -> String {
        let (what, verb) = (self.what(), self.verb.word());
        if e.may_have_happened() {
            let done = self.done();
            return format!(
                "The answer was lost. {} may or may not have been {done}. Look at it before you try again.",
                capital(&what)
            );
        }
        match &e.kind {
            ErrorKind::PermissionDenied { .. } => {
                let needed = self.verb.permission();
                let role = denied::role(&[needed]);
                let role = role.map_or_else(String::new, |(id, title)| format!(" {title} ({id}) gives it."));
                format!("Could not {verb} {what}. You need the permission {needed}.{role}")
            }
            _ => format!("Could not {verb} {what}. {}", e.explanation()),
        }
    }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(chars).collect()
}

/// Asks, and sends it on a yes. A read-only project is asked about first.
pub fn ask(change: Change, page: Entity<SecretPage>, before: Option<&'static str>, window: &mut Window, cx: &mut App) {
    let again = {
        let (change, page) = (change.clone(), page.clone());
        move |window: &mut Window, cx: &mut App| ask(change.clone(), page.clone(), before, window, cx)
    };
    if !questions::may_change(&change.project, again, window, cx) {
        return;
    }
    let (delay, newest) = {
        let page = page.read(cx);
        (page.delay(), newest_enabled(page.versions()))
    };
    let title = format!("{} {}?", change.button(), change.what());
    let mut question = Confirm::new(title, change.button()).text(change.effect(delay));
    let production = AppState::settings(cx).is_production(&change.project);
    let newest = change.verb != Verb::Enable && newest == Some(change.version.number);
    let warnings: Vec<&str> = [
        before,
        newest.then_some("This is the newest version that is on."),
        production.then_some("This is a production project."),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !warnings.is_empty() {
        question = question.warning(warnings.join(" "));
    }
    if change.verb != Verb::Enable {
        question = question.danger();
    }
    if production && change.verb == Verb::Destroy {
        question = question.typed(change.project.clone());
    }
    let send = move |window: &mut Window, cx: &mut App| {
        let change = change.clone();
        page.update(cx, |p, cx| p.send(change, window, cx));
    };
    question.ask(send, window, cx);
}

pub fn said_done(change: &Change, now: &Version) -> String {
    let what = change.what();
    match now.destroy_at {
        Some(at) if change.verb == Verb::Destroy => {
            let when = cloud_core::format::ago(at, time::OffsetDateTime::now_utc());
            format!("{} will be destroyed {when}.", capital(&what))
        }
        _ => format!("{} {what}.", capital(change.done())),
    }
}

pub fn said_failed(change: &Change, e: &CloudError, window: &mut Window, cx: &mut App) {
    let text = change.failed(e);
    match e.may_have_happened() {
        true => notice::important_about(change.about(), text, window, cx),
        false => notice::failed_about(change.about(), text, window, cx),
    }
}

impl Change {
    pub fn working(&self, window: &mut Window, cx: &mut App) {
        let text = format!("Asking Google to {} {}…", self.verb.word(), self.what());
        notice::working(self.about(), text, window, cx);
    }

    pub fn succeeded(&self, now: &Version, window: &mut Window, cx: &mut App) {
        notice::done_about(self.about(), said_done(self, now), window, cx);
    }

    /// The etag did not match: what was asked about is not what is there.
    pub fn outdated(&self, window: &mut Window, cx: &mut App) {
        let text = format!("{} changed in the meantime. Nothing was sent.", capital(&self.what()));
        notice::failed_about(self.about(), text, window, cx);
    }
}

//! Disable, enable and destroy a version: the question before each, and what came of it. Every change
//! this tool makes is sent from here.

use super::secret::SecretPage;
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::notice;
use crate::ui::prompt::Confirm;
use cloud_core::format::plural;
use cloud_core::secrets::{Secret, Verb, Version, newest_enabled};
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
        refused(&format!("{verb} {what}"), self.verb.permission(), e)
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
    let (delay, newest, aliases) = {
        let page = page.read(cx);
        let aliases = page.aliases(change.version.number);
        (page.delay(), newest_enabled(page.versions()), aliases)
    };
    let title = format!("{} {}?", change.button(), change.what());
    let mut question = Confirm::new(title, change.button());
    let mut effect = change.effect(delay);
    if change.verb != Verb::Enable && !aliases.is_empty() {
        effect = format!("{effect} Programs that read it as “{aliases}” fail too.");
    }
    question = question.text(effect);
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
        question = question.typed(change.secret.clone());
    }
    let send = move |window: &mut Window, cx: &mut App| {
        let change = change.clone();
        page.update(cx, |p, cx| p.send(change, window, cx));
    };
    question.ask(send, window, cx);
}

/// Says that a new version is on its way, and gives what the next words are about.
pub fn new_version(project: &str, secret: &str, window: &mut Window, cx: &mut App) -> SharedString {
    let about: SharedString = format!("secrets/{project}/{secret}/new").into();
    notice::working(about.clone(), format!("Adding a version to {secret}…"), window, cx);
    about
}

pub fn said_added(
    about: SharedString,
    secret: &str,
    on: Option<u64>,
    result: &Result<Version, CloudError>,
    window: &mut Window,
    cx: &mut App,
) {
    match result {
        Ok(added) => {
            let still = on.map_or_else(String::new, |n| format!(" Version {n} is still on."));
            let text = format!("Added version {} to {secret}.{still}", added.number);
            notice::done_about(about, text, window, cx);
        }
        Err(e) if e.may_have_happened() => {
            let text = format!(
                "The answer was lost. A version may or may not have been added to {secret}. Look at its versions before you try again."
            );
            notice::important_about(about, text, window, cx);
        }
        Err(e) => {
            let what = format!("add a version to {secret}");
            notice::failed_about(about, refused(&what, "secretmanager.versions.add", e), window, cx);
        }
    }
}

pub fn said_created(
    about: SharedString,
    secret: &str,
    result: &Result<Secret, CloudError>,
    window: &mut Window,
    cx: &mut App,
) {
    match result {
        Ok(_) => notice::done_about(about, format!("Created {secret}."), window, cx),
        Err(e) if e.may_have_happened() => {
            let text = format!(
                "The answer was lost. {secret} may or may not have been created. Look at the list before you try again."
            );
            notice::important_about(about, text, window, cx);
        }
        Err(e) if e.kind == ErrorKind::Exists => {
            let text = format!("There is already a secret called {secret}. Nothing was created.");
            notice::failed_about(about, text, window, cx);
        }
        Err(e) => {
            let what = format!("create {secret}");
            notice::failed_about(about, refused(&what, "secretmanager.secrets.create", e), window, cx);
        }
    }
}

/// Why something was refused, with the role that would allow it.
fn refused(what: &str, needed: &str, e: &CloudError) -> String {
    match &e.kind {
        ErrorKind::PermissionDenied { .. } => {
            let role = denied::role(&[needed]);
            let role = role.map_or_else(String::new, |(id, title)| format!(" {title} ({id}) gives it."));
            format!("Could not {what}. You need the permission {needed}.{role}")
        }
        _ => format!("Could not {what}. {}", e.explanation()),
    }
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

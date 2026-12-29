//! What stands in the panel beside the list: one account with every role it has here, or one role
//! with everybody who has it.

use super::state::{Eye, icon, need, unsure};
use crate::ui::controls::Tone;
use crate::ui::fact_list::{FactGroup, FactLine};
use cloud_core::ErrorKind;
use cloud_core::format::{date_time, day};
use cloud_core::iam::access::{Grant, Look, alarming, title};
use cloud_core::iam::reach::Who;
use cloud_core::iam::role::{Maker, Standing};
use cloud_core::iam::service::Alarm;
use cloud_core::iam::{Condition, Kind, Term, command};
use gpui_kit::assets::IconName;

pub const OPEN_ACCOUNT: &str = "Open the account";
pub const SHOW_ROLE: &str = "Show this role";
/// Said of a role that Google does not know.
pub const GONE: &str =
    "There is no role with this name now. It can have been deleted for good. What it allowed is not known.";

/// What the panel is about.
#[derive(Debug, Clone, PartialEq)]
pub enum About {
    /// As Google writes the account.
    Account(String),
    Role(String),
}

#[derive(Clone)]
pub struct Told {
    pub title: String,
    pub icon: IconName,
    /// The name of the role that this is about, which has permissions to look through.
    pub role: Option<String>,
    /// The account whose page can be opened from here, as Google writes it.
    pub page: Option<String>,
    pub groups: Vec<FactGroup>,
}

/// `gap` says what could not be read. `None` when nobody has a role here any more.
pub fn tell(about: &About, grants: &[Grant], gap: Option<&str>, eye: Eye) -> Option<Told> {
    match about {
        About::Account(raw) => {
            let gs: Vec<Grant> = grants.iter().filter(|g| &g.member.raw == raw).cloned().collect();
            account(&gs, gap, eye)
        }
        About::Role(name) => {
            let gs: Vec<Grant> = grants.iter().filter(|g| &g.role == name).cloned().collect();
            (!gs.is_empty()).then(|| role(name, &gs, (gap, "Who has it here".into()), eye))
        }
    }
}

pub fn line(name: &str, value: impl Into<String>) -> FactLine {
    FactLine {
        name: name.into(),
        value: value.into(),
        ..FactLine::default()
    }
}

fn account(gs: &[Grant], gap: Option<&str>, eye: Eye) -> Option<Told> {
    let member = &gs.first()?.member;
    let mut who = vec![line("Address", member.address()), line("Kind", member.word())];
    if member.raw != member.address() {
        who.push(line("As Google writes it", member.raw.clone()));
    }
    if let Some(note) = many(member.kind) {
        who.push(FactLine {
            note: Some(note.into()),
            ..line("Members", "Not listed here")
        });
    }
    let mut groups = vec![("Account".to_string(), who)];
    let checks = checks(gs, gap, eye);
    if !checks.is_empty() {
        groups.push(("To check".into(), checks));
    }
    for g in gs {
        groups.push(given(g, &eye));
    }
    Some(Told {
        title: member.name.clone(),
        icon: icon(member.kind),
        role: None,
        page: Who::new(member).map(|w| w.member.raw),
        groups,
    })
}

/// One role of an account: what it is for, where it was given, and how to take it away.
pub fn given(g: &Grant, eye: &Eye) -> FactGroup {
    let mut lines = vec![FactLine {
        way: Some((SHOW_ROLE, g.role.clone())),
        ..line("Role", g.role.clone())
    }];
    lines.extend(purpose(&g.role, eye));
    lines.push(line("Given on", g.level.label()));
    lines.extend(g.condition.iter().flat_map(|c| condition(c, eye)));
    let stops = "Whoever has the role only from here loses what it allows.";
    lines.push(command("Command to take the role away", command::role_away(g), stops));
    (title(&g.role, eye.roles), lines)
}

/// A command to copy. This app never runs one.
pub fn command(name: &str, text: Option<String>, stops: &str) -> FactLine {
    match text {
        Some(text) => FactLine {
            note: Some(format!("{stops} This app does not run it.")),
            code: true,
            ..line(name, text)
        },
        None => FactLine {
            note: Some("One of the names has characters that can't go safely into a command.".into()),
            tone: Some(Tone::Warning),
            ..line(name, "Not offered")
        },
    }
}

/// A key that Google warns about.
pub fn warning(key: &str, alarm: &Alarm) -> FactLine {
    FactLine {
        note: (!alarm.reason.is_empty()).then(|| alarm.reason.clone()),
        tone: Some(Tone::Danger),
        help: Some("A key of this account that Google says is in the wrong hands."),
        ..line(key, alarm.what)
    }
}

/// Who is behind an account that stands for many.
fn many(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Group => Some("Everybody in this group has these roles. Who is in it is not read by this app."),
        Kind::Domain => Some("Everybody with an account in this domain has these roles."),
        Kind::Holders => Some("Everybody with that role on the project has these roles."),
        _ => None,
    }
}

/// Facts to look at twice, and what could not be found out. Never that something is fine.
fn checks(gs: &[Grant], gap: Option<&str>, eye: Eye) -> Vec<FactLine> {
    // The account itself, not one with the same address that was deleted.
    let email = gs.first().and_then(|g| g.member.raw.strip_prefix("serviceAccount:"));
    let alarms = email.and_then(|e| eye.alarms.get(e)).into_iter().flatten();
    let mut all: Vec<FactLine> = alarms.map(|(key, a)| warning(key, a)).collect();
    for look in Look::ALL {
        let found: Vec<&Grant> = gs.iter().filter(|g| eye.known.finds(look, g) == Some(true)).collect();
        if let Some(first) = found.first() {
            let mut roles: Vec<String> = found.iter().map(|g| title(&g.role, eye.roles)).collect();
            roles.dedup();
            let (value, note) = match look {
                Look::Public if first.member.raw == "allUsers" => (
                    "Everybody on the internet has these roles".to_string(),
                    Some("Also without signing in.".to_string()),
                ),
                Look::Public => ("Everybody with a Google account has these roles".into(), None),
                Look::Basic => (
                    format!("A service account with {}", roles.join(" and ")),
                    Some("Such a role reaches nearly everything in the project. Whoever has a key of this account has it too: look at its keys under Service accounts.".into()),
                ),
                Look::Outside => {
                    let address = first.member.address();
                    let home = address.rsplit_once('@').map_or(address.as_ref(), |(_, home)| home);
                    (home.to_string(), Some("The domains of your company are set in Settings.".into()))
                }
                Look::Acting => (
                    format!("Through {}", roles.join(", ")),
                    Some("That gives what those accounts are allowed as well.".into()),
                ),
                Look::Deleted => (
                    "The account was deleted".into(),
                    Some("The role is still written down. It works again if the account is restored.".into()),
                ),
            };
            all.push(FactLine {
                note,
                tone: Some(Tone::Warning),
                ..line(look.label(), value)
            });
        }
        if let Some(why) = unsure(look, gs, eye) {
            all.push(FactLine {
                note: Some(why),
                tone: Some(Tone::Warning),
                ..line(look.label(), "Not known")
            });
        }
    }
    all.extend(gap.map(|gap| FactLine {
        note: Some(gap.into()),
        tone: Some(Tone::Warning),
        ..line("Other roles", "Not known")
    }));
    all
}

/// What the role is for, or why that is not known.
fn purpose(name: &str, eye: &Eye) -> Option<FactLine> {
    let Some(role) = eye.roles.get(name) else {
        return Some(line("What it is for", "Not read"));
    };
    match role {
        Ok(role) if role.description.is_empty() => None,
        Ok(role) => Some(line("What it is for", role.description.clone())),
        Err(e) if e.kind == ErrorKind::NotFound => Some(FactLine {
            note: Some(GONE.into()),
            tone: Some(Tone::Warning),
            ..line("What it is for", "Not found")
        }),
        Err(e) => Some(FactLine {
            note: Some(need(e)),
            tone: Some(Tone::Warning),
            ..line("What it is for", "Could not be read")
        }),
    }
}

/// The whole of a condition.
fn condition(c: &Condition, eye: &Eye) -> Vec<FactLine> {
    let zone = eye.clock.zone;
    let exact = |t: time::OffsetDateTime| {
        let text = t
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default();
        date_time(&text, zone)
    };
    let value = match c.term(eye.clock.now) {
        Term::Until(t) => format!("Until {}", exact(t)),
        Term::Ended(t) => format!("Ended {}", exact(t)),
        Term::Other => "Only under a condition".into(),
    };
    let mut all = vec![line("Condition", value)];
    let known = [("Its title", &c.title), ("Its description", &c.description)];
    all.extend(
        known
            .into_iter()
            .filter(|(_, t)| !t.is_empty())
            .map(|(n, t)| line(n, t.clone())),
    );
    all.push(FactLine {
        code: true,
        ..line("As it is written", c.expression.clone())
    });
    all
}

/// Who made the role, as far as its name and the levels that were read tell.
fn maker(name: &str, gs: &[Grant]) -> Option<FactLine> {
    let made = match Maker::read(name)? {
        Maker::Google => "Google".into(),
        Maker::Project(id) => format!("Somebody in the project {id}"),
        Maker::Organization(id) => {
            let level = gs.iter().map(|g| &g.level).find(|l| l.id == id);
            level.map_or_else(
                || format!("Somebody in the organisation {id}"),
                |l| format!("Somebody in {}", l.phrase()),
            )
        }
    };
    Some(line("Made by", made))
}

/// What to know about a role that is not simply in use, and what that means.
pub fn stands(standing: Standing) -> Option<(&'static str, Tone, &'static str)> {
    match standing {
        Standing::Works => None,
        Standing::Early => Some(("Not final", Tone::Busy, "What it allows can still change.")),
        Standing::Deprecated => Some((
            "Deprecated",
            Tone::Warning,
            "It still works, but another role should be used in its place.",
        )),
        Standing::Off => Some((
            "Switched off",
            Tone::Warning,
            "It gives nothing while it is off, and gives everything again when somebody switches it on.",
        )),
        Standing::Deleted => Some((
            "Deleted",
            Tone::Warning,
            "It gives nothing now, although it still stands in the access list. For 7 days it can be restored, and then gives everything again.",
        )),
    }
}

/// Everything about one role. `gap` says what could not be read, `title` is above whoever has it.
pub fn role(name: &str, gs: &[Grant], (gap, who_title): (Option<&str>, String), eye: Eye) -> Told {
    let mut about = vec![line("Role", name)];
    about.extend(purpose(name, &eye));
    about.extend(maker(name, gs));
    let standing = eye.roles.get(name).and_then(|r| r.as_ref().ok()).map(|r| r.standing());
    about.extend(standing.and_then(stands).map(|(state, tone, note)| FactLine {
        note: Some(note.into()),
        tone: Some(tone),
        ..line("State", state)
    }));
    about.extend(gap.map(|gap| FactLine {
        note: Some(gap.into()),
        tone: Some(Tone::Warning),
        ..line("Others with it", "Not known")
    }));
    let who = gs.iter().map(|g| {
        let end = g.condition.as_ref().map(|c| match c.term(eye.clock.now) {
            Term::Until(t) => format!("Until {}", day(t, eye.clock.zone)),
            Term::Ended(t) => format!("Ended {}", day(t, eye.clock.zone)),
            Term::Other => format!("With a condition: {}", c.name()),
        });
        FactLine {
            exact: Some(g.member.raw.clone()),
            raw: Some(g.member.address().to_string()),
            note: Some(
                [Some(g.level.label()), end]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(". "),
            ),
            tone: alarming(g, eye.known, eye.clock.now).then_some(Tone::Danger),
            way: Who::new(&g.member).map(|w| (OPEN_ACCOUNT, w.member.raw)),
            ..line(g.member.word(), g.member.name.clone())
        }
    });
    let mut who: Vec<FactLine> = who.collect();
    if who.is_empty() && gap.is_none() {
        who.push(FactLine {
            note: Some("Somebody can still have it on another project, or on a single thing such as a bucket.".into()),
            ..line("Accounts", "Nobody on this project or above it")
        });
    }
    let mut groups = vec![("About the role".into(), about)];
    if !who.is_empty() {
        groups.push((who_title, who));
    }
    Told {
        title: title(name, eye.roles),
        icon: IconName::ShieldCheck,
        role: Some(name.into()),
        page: None,
        groups,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::iam::state::{Alarms, Clock};
    use cloud_core::iam::Level;
    use cloud_core::iam::access::{Known, Roles};
    use cloud_core::iam::member::Member;

    #[test]
    fn a_deleted_account_never_gets_the_keys_of_its_namesake() {
        let email = "ci@shop.iam.gserviceaccount.com";
        let alarm = Alarm {
            what: "Found in public",
            short: "found in public",
            reason: String::new(),
        };
        let alarms = Alarms::from([(email.to_string(), vec![("Key 1a2b…".to_string(), alarm)])]);
        let (known, roles) = (Known::default(), Roles::new());
        let warned = |raw: String| {
            let clock = Clock {
                now: time::OffsetDateTime::UNIX_EPOCH,
                zone: time::UtcOffset::UTC,
            };
            let eye = Eye {
                roles: &roles,
                known: &known,
                alarms: &alarms,
                clock,
            };
            let grant = Grant {
                member: Member::read(&raw),
                role: "roles/viewer".into(),
                level: Level::project("shop"),
                condition: None,
            };
            checks(&[grant], None, eye).iter().any(|l| l.value == "Found in public")
        };
        assert!(warned(format!("serviceAccount:{email}")));
        assert!(!warned(format!(
            "deleted:serviceAccount:{email}?uid=118822334455667788990"
        )));
    }
}

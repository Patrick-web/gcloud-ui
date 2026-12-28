//! What stands in the panel about one service account: its keys, its roles, and who can act as it.

use super::about::{SHOW_ROLE, Told, command, given, line, warning};
use super::catalog::Catalog;
use super::keys::{NO_RECORD, NOT_KNOWN};
use super::older;
use super::roster::{Held, Roster, held};
use super::state::{Alarms, Clock, Eye, unsure};
use crate::ui::controls::Tone;
use crate::ui::fact_list::{FactGroup, FactLine};
use cloud_core::format::{ago, at_time, count, day, parse_time, plural};
use cloud_core::iam::access::{Grant, Look, Reading, grants, title};
use cloud_core::iam::command::{account_off, acting_away, key_off};
use cloud_core::iam::service::{Alarm, End, Key, LastUse, Period, ServiceAccount};
use cloud_core::iam::{Level, Policy};
use gpui_kit::assets::IconName;

const READING: &str = "Still being read";
/// What Google does not see when it says that a key has no recorded use.
const UNSEEN: &str = "That is no proof that nobody used it: HMAC keys of Cloud Storage and access to Workspace data are not recorded, and the newest use can be missing.";

/// Everything about it. `None` when the account is not in the list any more.
pub fn dossier(project: &str, email: &str, roster: &Roster, catalog: &Catalog) -> Option<Told> {
    let mut told = credentials(project, email, roster, catalog)?;
    told.groups.extend(roles(email, catalog));
    Some(told)
}

/// Without its roles in the project.
pub fn credentials(project: &str, email: &str, roster: &Roster, catalog: &Catalog) -> Option<Told> {
    let a = roster.find(email)?;
    let eye = catalog.eye();
    let exposed = exposed(email, roster);
    let first = (!exposed.is_empty()).then(|| ("To check".to_string(), exposed));
    let mut groups: Vec<FactGroup> = first.into_iter().collect();
    groups.extend([
        ("The account".to_string(), about(project, a, roster, eye.clock)),
        ("Keys".to_string(), summary(email, roster)),
    ]);
    if let Held::Here(keys) = roster.keys_of(email) {
        groups.extend(keys.iter().map(|k| one(project, email, k, roster, eye.clock)));
    }
    groups.push(("Who can act as it".into(), acting(project, email, roster, catalog)));
    Some(Told {
        title: email.into(),
        icon: IconName::Bot,
        role: None,
        page: Some(format!("serviceAccount:{email}")),
        groups,
    })
}

fn noted(line: FactLine, note: impl Into<String>) -> FactLine {
    FactLine {
        note: Some(note.into()),
        ..line
    }
}

fn unknown(name: &str, why: impl Into<String>) -> FactLine {
    FactLine {
        tone: Some(Tone::Warning),
        ..noted(line(name, NOT_KNOWN), why)
    }
}

fn about(project: &str, a: &ServiceAccount, roster: &Roster, clock: Clock) -> Vec<FactLine> {
    let mut all = vec![line("Address", a.email.clone())];
    let words = [("Name", &a.display_name), ("Description", &a.description)];
    all.extend(
        words
            .into_iter()
            .filter(|(_, t)| !t.is_empty())
            .map(|(n, t)| line(n, t.clone())),
    );
    all.push(line("Unique number", a.unique_id.clone()));
    all.push(line("State", if a.disabled { "Off" } else { "On" }));
    all.push(match held(&roster.account_uses) {
        Held::Here(uses) => last_used(uses.account(a), clock),
        Held::Reading => line("Last used", READING),
        Held::Gone(why) => unknown("Last used", why),
    });
    if !a.disabled {
        all.push(command(
            "Command to switch the account off",
            account_off(project, &a.email),
            "Everything that works as this account stops working, with any of its keys and without one.",
        ));
    }
    all
}

fn summary(email: &str, roster: &Roster) -> Vec<FactLine> {
    let made = "Keys that people made";
    let made = match roster.keys_of(email) {
        Held::Here([]) => line(made, "None"),
        Held::Here(keys) => line(made, count(keys.len() as i128)),
        Held::Reading => line(made, READING),
        Held::Gone(why) => unknown(made, why),
    };
    let made = match roster.older_keys(email) {
        Some(older) => FactLine {
            tone: Some(Tone::Warning),
            ..noted(made, older::say(&[("they".into(), older)]).unwrap_or_default())
        },
        None => made,
    };
    let googles = noted(
        line("Google's own keys", "Not shown"),
        "Every service account has some. Google keeps and replaces them itself, and nobody can download them.",
    );
    vec![made, googles]
}

fn one(project: &str, email: &str, key: &Key, roster: &Roster, clock: Clock) -> FactGroup {
    let mut all = vec![line("Number", key.id())];
    if let Some(alarm) = key.alarm() {
        all.push(FactLine {
            note: (!alarm.reason.is_empty()).then_some(alarm.reason),
            tone: Some(Tone::Danger),
            ..line("Google's warning", alarm.what)
        });
    }
    let end = key.end(clock.now);
    all.push(match (key.off(), end) {
        (Some(why), _) => noted(line("State", "Off"), format!("{why}.")),
        (None, End::Ended(_)) => line("State", "Ended"),
        (None, _) => line("State", "On"),
    });
    all.push(match key.made() {
        Some(t) => moment("Made", ago(t, clock.now), t, clock),
        None => unknown("Made", "Google's answer does not say it."),
    });
    all.push(match end {
        End::Never => line("Ends", "Never"),
        End::At(t) => {
            let days = (t - clock.now).whole_days();
            moment("Ends", format!("In {}", plural(days as i128, "day", "days")), t, clock)
        }
        End::Ended(t) => moment("Ends", format!("Ended {}", ago(t, clock.now)), t, clock),
        End::Unknown => unknown("Ends", "Google's answer does not say it."),
    });
    all.push(match key.key_origin.as_str() {
        "USER_PROVIDED" => line("Where it is from", "Somebody made it elsewhere and uploaded it"),
        "GOOGLE_PROVIDED" => line("Where it is from", "Made by Google and downloaded once"),
        _ => unknown("Where it is from", "Google's answer does not say it."),
    });
    all.push(match held(&roster.key_uses) {
        Held::Here(uses) => last_used(uses.key(key), clock),
        Held::Reading => line("Last used", READING),
        Held::Gone(why) => unknown("Last used", why),
    });
    if !key.disabled {
        all.push(command(
            "Command to switch the key off",
            key_off(project, email, key),
            "Everything that signs in with this key stops working. A short login that was already made with it can work on until it ends. Switching the account off stops that as well.",
        ));
    }
    (short(key), all)
}

fn short(key: &Key) -> String {
    format!("Key {}…", key.id().chars().take(8).collect::<String>())
}

/// The keys that Google warns about, which come before everything else.
fn exposed(email: &str, roster: &Roster) -> Vec<FactLine> {
    alarms_of(email, roster)
        .iter()
        .map(|(key, a)| warning(key, a))
        .collect()
}

fn alarms_of(email: &str, roster: &Roster) -> Vec<(String, Alarm)> {
    let Held::Here(keys) = roster.keys_of(email) else {
        return vec![];
    };
    keys.iter().filter_map(|k| Some((short(k), k.alarm()?))).collect()
}

/// The same for every account whose keys are known.
pub fn alarms(roster: &Roster) -> Alarms {
    let all = roster.accounts.get().into_iter().flatten();
    let all = all.map(|a| (a.email.clone(), alarms_of(&a.email, roster)));
    all.filter(|(_, alarms)| !alarms.is_empty()).collect()
}

fn moment(name: &str, words: String, at: time::OffsetDateTime, clock: Clock) -> FactLine {
    FactLine {
        exact: Some(at_time(at, clock.zone)),
        ..line(name, words)
    }
}

fn last_used(last: LastUse, clock: Clock) -> FactLine {
    let name = "Last used";
    match last {
        LastUse::At(t) => moment(name, ago(t, clock.now), t, clock),
        LastUse::NoRecord(period) => noted(line(name, NO_RECORD), format!("{} {UNSEEN}", looked(&period, clock))),
        LastUse::NotTold => noted(
            line(name, "Not told"),
            "Google does not tell the last use of a key that is switched off.",
        ),
        LastUse::Missing => unknown(name, "Google's answer does not name it."),
    }
}

/// The time that Google looked at.
fn looked(period: &Period, clock: Clock) -> String {
    match (parse_time(&period.start_time), parse_time(&period.end_time)) {
        (Some(from), Some(to)) => format!(
            "Google looked between {} and {}.",
            day(from, clock.zone),
            day(to, clock.zone)
        ),
        _ => "Google does not say which time it looked at.".into(),
    }
}

/// The roles given on the account itself, as grants. They count nowhere else.
fn own_grants(project: &str, policy: &Policy) -> Vec<Grant> {
    let reading = Reading {
        level: Level::project(project),
        policy: Ok(policy.clone()),
    };
    grants(&[reading])
}

/// Who holds a role, and which.
fn holder(g: &Grant, place: &str, eye: &Eye) -> FactLine {
    let condition = g.condition.as_ref();
    let condition = condition.map_or(String::new(), |c| format!(", with a condition: {}", c.name()));
    FactLine {
        exact: Some(g.member.raw.clone()),
        raw: Some(g.member.address().to_string()),
        tone: (eye.known.finds(Look::Outside, g) == Some(true)).then_some(Tone::Danger),
        way: Some((SHOW_ROLE, g.role.clone())),
        ..noted(
            line(g.member.word(), g.member.name.clone()),
            format!("{}. {place}{condition}", title(&g.role, eye.roles)),
        )
    }
}

fn acting(project: &str, email: &str, roster: &Roster, catalog: &Catalog) -> Vec<FactLine> {
    const HERE: &str = "On this account";
    let eye = catalog.eye();
    let mut all = vec![];
    match held(&roster.policy) {
        Held::Here(policy) => {
            let own = own_grants(project, policy);
            if own.is_empty() {
                all.push(line(HERE, "No roles are given on the account itself"));
            }
            for g in &own {
                all.push(holder(g, HERE, &eye));
                all.push(command(
                    "Command to end this",
                    acting_away(project, email, g),
                    "Whoever could act as this account only through this role no longer can.",
                ));
            }
        }
        Held::Reading => all.push(line(HERE, READING)),
        Held::Gone(why) => all.push(unknown(HERE, why)),
    }
    let old = older::older(&roster.policy).and_then(|o| older::say(&[("the roles on the account".into(), o)]));
    all.extend(old.map(|why| unknown("Newer roles on the account", why)));
    // Whoever may act as every account of a level may act as this one.
    let through = |g: &&Grant| eye.known.finds(Look::Acting, g) == Some(true);
    let found: Vec<&Grant> = catalog.grants.iter().filter(through).collect();
    all.extend(found.iter().map(|g| holder(g, &g.level.label(), &eye)));
    let gap = catalog.open();
    // A role that let nobody act when it was read can do so now.
    let open = [unsure(Look::Acting, &catalog.grants, eye), catalog.roles_older()];
    let open = open.into_iter().flatten().reduce(|a, b| format!("{a} {b}"));
    let whole = catalog.own.get().is_some() && gap.is_none() && open.is_none();
    if found.is_empty() && whole {
        all.push(line("On the project and above it", "Nobody"));
    }
    all.extend(project_gap(catalog).map(|why| unknown("On the project", why)));
    all.extend(gap.map(|why| unknown("From above", why)));
    all.extend(open.map(|why| unknown("Others", why)));
    all
}

/// Why the roles given on the project itself are not there.
pub fn project_gap(catalog: &Catalog) -> Option<String> {
    match held(&catalog.own) {
        Held::Here(_) => None,
        Held::Reading => Some("They are still being read.".into()),
        Held::Gone(why) => Some(why),
    }
}

fn roles(email: &str, catalog: &Catalog) -> Vec<FactGroup> {
    let eye = catalog.eye();
    let its = |g: &&Grant| g.member.raw == format!("serviceAccount:{email}");
    let mut groups: Vec<FactGroup> = catalog.grants.iter().filter(its).map(|g| given(g, &eye)).collect();
    let gap: Vec<String> = [project_gap(catalog), catalog.open()].into_iter().flatten().collect();
    let through = "Roles that it has through a group, on another project or on a single thing such as a bucket are not read here.";
    let end = match gap.is_empty() {
        true if groups.is_empty() => noted(line("Roles", "None on this project or above it"), through),
        true => noted(line("Other roles", "None on this project or above it"), through),
        false => unknown("Other roles", gap.join(" ")),
    };
    groups.push(("More roles".into(), vec![end]));
    groups
}

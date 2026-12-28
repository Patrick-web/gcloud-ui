//! What one change says: in the list, and in the panel beside it. Nothing here draws.

use super::about::{SHOW_ROLE, Told, line};
use super::state::{Eye, open_account};
use crate::ui::controls::Tone;
use crate::ui::fact_list::FactLine;
use crate::ui::listing::{Act, Item, Row};
use cloud_core::format::{ago, at_time, exact_time, plural};
use cloud_core::iam::access::title;
use cloud_core::iam::log::{Change, Delta};
use cloud_core::iam::reach::Who;
use cloud_core::iam::{Kind, Level, Member};
use gpui_kit::assets::IconName;

pub const COPY: &str = "copy-address";
pub const ACCOUNT: &str = "only-account";
pub const ADDRESS: &str = "only-address";

const NOT_TOLD: &str = "Not told";
pub const SILENT: &str = "The entry does not say what changed";

/// One line for each role that somebody got or lost, and one for anything else.
pub fn rows(change: &Change, levels: &[Level], eye: &Eye) -> Vec<Row> {
    // As many as `Change::lines` says.
    let said: Vec<Item> = match (&change.failed, change.deltas.as_slice()) {
        (Some(why), _) => vec![
            Item::text(format!("Failed: {}. {why}", change.deed()))
                .icon(IconName::CircleX)
                .tone(Tone::Danger),
        ],
        (None, []) if change.silent() => vec![
            Item::text(format!("{}. {SILENT}", change.deed()))
                .icon(IconName::TriangleAlert)
                .tone(Tone::Warning),
        ],
        (None, []) => vec![Item::text(deed(change))],
        (None, deltas) => deltas.iter().map(|d| Item::text(given(d, eye))).collect(),
    };
    let row = |(i, what): (usize, Item)| Row {
        id: format!("{}#{i}", change.id),
        items: vec![
            when(change, eye),
            told(&change.who),
            what,
            Item::text(on(change, levels)),
            told(&change.address),
        ],
        acts: acts(change),
    };
    said.into_iter().enumerate().map(row).collect()
}

/// The change that a line is about.
pub fn id_of(row: &str) -> &str {
    row.rsplit_once('#').map_or(row, |(id, _)| id)
}

fn when(change: &Change, eye: &Eye) -> Item {
    match change.at {
        Some(t) => {
            Item::number(t.unix_timestamp() as f64, at_time(t, eye.clock.zone)).exact(exact_time(t, eye.clock.zone))
        }
        None => Item::text(NOT_TOLD),
    }
}

fn told(text: &str) -> Item {
    match text {
        "" => Item::text(NOT_TOLD).tone(Tone::Warning),
        _ => Item::text(text.to_string()),
    }
}

fn acts(change: &Change) -> Vec<Act> {
    let act = |id, label, icon| Act { id, label, icon };
    let who = [
        act(COPY, "Copy the address of the account", IconName::Copy),
        act(ACCOUNT, "Only this account", IconName::User),
    ];
    let visit = Who::typed(&change.who).map(|_| open_account());
    let from = act(ADDRESS, "Only from this address", IconName::Globe);
    let who = who.into_iter().filter(|_| !change.who.is_empty());
    visit
        .into_iter()
        .chain(who)
        .chain((!change.address.is_empty()).then_some(from))
        .collect()
}

pub fn deed(change: &Change) -> String {
    let (more, fewer) = (change.permissions.0.len(), change.permissions.1.len());
    let count =
        |n: usize, word: &str| (n > 0).then(|| format!("{} {word}", plural(n as i128, "permission", "permissions")));
    let said: Vec<String> = [count(more, "more"), count(fewer, "fewer")]
        .into_iter()
        .flatten()
        .collect();
    match said.is_empty() {
        true => change.deed(),
        false => format!("{}: {}", change.deed(), said.join(", ")),
    }
}

/// "Gave Owner to …", with the condition when there is one.
fn given(d: &Delta, eye: &Eye) -> String {
    let member = Member::read(&d.member);
    let who = match member.kind {
        Kind::Public | Kind::Holders => member.name.as_str(),
        _ => member.address(),
    };
    let role = title(&d.role, eye.roles);
    let said = match d.given {
        Some(true) => format!("Gave {role} to {who}"),
        Some(false) => format!("Took {role} from {who}"),
        None => format!("Changed {role} for {who}"),
    };
    match &d.condition {
        Some(c) => format!("{said}, on the condition {}", c.name()),
        None => said,
    }
}

/// What it was done to. A project, a folder or the organisation by its name.
pub fn on(change: &Change, levels: &[Level]) -> String {
    let same = |l: &&Level| change.on == format!("{}/{}", l.kind.path(), l.id);
    match levels.iter().find(same) {
        Some(level) => level.label(),
        None if change.on.is_empty() => NOT_TOLD.into(),
        None => change.thing(),
    }
}

/// Everything about one change, for the panel.
pub fn tell(change: &Change, project: &str, levels: &[Level], eye: &Eye) -> Told {
    let mut what = vec![];
    if let Some(why) = &change.failed {
        what.push(FactLine {
            note: Some(why.clone()),
            tone: Some(Tone::Danger),
            ..line("Result", "Failed")
        });
        what.push(line("What was tried", change.deed()));
    } else if change.silent() {
        what.push(FactLine {
            note: Some("Google does not describe this change. The whole entry below is all there is.".into()),
            tone: Some(Tone::Warning),
            ..line("What changed", SILENT)
        });
    } else if change.deltas.is_empty() {
        what.push(line("What changed", deed(change)));
    }
    let name = match change.failed {
        Some(_) => "Would have changed",
        None => "What changed",
    };
    what.extend(change.deltas.iter().map(|d| FactLine {
        note: Some(d.role.clone()),
        way: Some((SHOW_ROLE, d.role.clone())),
        ..line(name, given(d, eye))
    }));
    for (name, all) in [
        ("Allows since then", &change.permissions.0),
        ("No longer allows", &change.permissions.1),
    ] {
        what.extend((!all.is_empty()).then(|| line(name, all.join(", "))));
    }
    what.push(FactLine {
        raw: Some(change.on.clone()),
        ..line("On what", on(change, levels))
    });
    what.push(match change.at {
        Some(t) => FactLine {
            note: Some(ago(t, eye.clock.now)),
            ..line("When", exact_time(t, eye.clock.zone))
        },
        None => line("When", NOT_TOLD),
    });
    let or_not = |text: &str| {
        if text.is_empty() {
            NOT_TOLD.to_string()
        } else {
            text.to_string()
        }
    };
    let mut who = vec![
        line("Who", or_not(&change.who)),
        line("From address", or_not(&change.address)),
        FactLine {
            note: Some("This is what the program said of itself. Anybody can write anything here.".into()),
            ..line("Program", or_not(&change.program))
        },
    ];
    who.extend(used(change, project));
    let whole = serde_json::to_string_pretty(&change.whole).unwrap_or_default();
    let entry = vec![
        line("Service", or_not(&change.service)),
        line("Method", or_not(&change.method)),
        FactLine {
            code: true,
            ..line("The whole entry", whole)
        },
    ];
    Told {
        role: None,
        page: Who::typed(&change.who).map(|w| w.member.raw),
        title: change.deed(),
        icon: if change.failed.is_some() {
            IconName::CircleX
        } else {
            IconName::ListClock
        },
        groups: vec![
            ("The change".into(), what),
            ("Who did it".into(), who),
            ("In the log".into(), entry),
        ],
    }
}

/// The key that was used, and the way to it when it is one of this project.
fn used(change: &Change, project: &str) -> Option<FactLine> {
    let raw = change.key.as_ref()?;
    let Some((account, key)) = change.used_key() else {
        return Some(line("Key that was used", raw.clone()));
    };
    let here = account.ends_with(&format!("@{project}.iam.gserviceaccount.com"));
    let of = match here {
        true => format!("A key of {account}."),
        false => format!("A key of {account}, which is not in this project."),
    };
    Some(FactLine {
        note: Some(of),
        way: here.then(|| ("Show this key", key.to_string())),
        ..line("Key that was used", key)
    })
}

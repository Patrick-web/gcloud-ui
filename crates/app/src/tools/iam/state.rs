//! How the list of who has access is looked at, and what its rows say. Nothing here draws.

use crate::state::AppState;
use crate::ui::controls::Tone;
use crate::ui::listing::{Act, Item, Row};
use cloud_core::format::{count, day, plural};
use cloud_core::iam::access::{Grant, Roles, gather, title};
use cloud_core::iam::{Condition, Kind, Member, Term};
use gpui_kit::App;
use gpui_kit::assets::IconName;
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, UtcOffset};

pub const COPY: &str = "copy-address";
pub const COPY_ROLE: &str = "copy-role";
/// More names than this in one cell are counted, not written.
const NAMES: usize = 20;

/// One line for each role, or gathered by who has it or by what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    #[default]
    All,
    Account,
    Role,
}

impl Group {
    pub const WAYS: [(Group, &'static str); 3] = [
        (Group::All, "All"),
        (Group::Account, "By account"),
        (Group::Role, "By role"),
    ];

    pub fn heads(self) -> &'static [&'static str] {
        match self {
            Group::All => &["Account", "Kind", "Role", "Given on", "Condition"],
            Group::Account => &["Account", "Kind", "Roles", "Given on"],
            Group::Role => &["Role", "Accounts", "Given on"],
        }
    }
}

/// What the app remembers of this tool, for each project.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub group: Group,
}

impl Memory {
    pub fn read(project: &str, cx: &App) -> Self {
        let kept = AppState::settings(cx).tool_state(project, super::ID).cloned();
        kept.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub fn edit(project: &str, cx: &mut App, change: impl FnOnce(&mut Self)) {
        let mut memory = Self::read(project, cx);
        change(&mut memory);
        let value = serde_json::to_value(&memory).unwrap_or_default();
        AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
    }
}

/// When and where the list is looked at.
#[derive(Clone, Copy)]
pub struct Clock {
    pub now: OffsetDateTime,
    pub zone: UtcOffset,
}

pub fn icon(kind: Kind) -> IconName {
    match kind {
        Kind::Public => IconName::Globe,
        Kind::Person => IconName::User,
        Kind::Group => IconName::Users,
        Kind::ServiceAccount => IconName::Bot,
        Kind::Google => IconName::Cog,
        Kind::Domain => IconName::Building2,
        Kind::Workload => IconName::Network,
        Kind::Deleted => IconName::UserX,
        Kind::Holders => IconName::CircleUser,
        Kind::Other => IconName::CircleQuestionMark,
    }
}

/// Every word of the search is somewhere in the grant, as shown or as Google writes it.
pub fn matches(g: &Grant, roles: &Roles, query: &str) -> bool {
    let condition = g.condition.as_ref();
    let text = [
        g.member.name.as_str(),
        &g.member.raw,
        g.member.word(),
        &title(&g.role, roles),
        &g.role,
        &g.level.label(),
        &g.level.id,
        condition.map_or("", |c| c.name()),
    ]
    .join("\n")
    .to_lowercase();
    query.to_lowercase().split_whitespace().all(|word| text.contains(word))
}

/// The rows for these grants. A gathered row shows everything that belongs to it, also when only one
/// of its roles was searched for.
pub fn rows(grants: &[Grant], roles: &Roles, group: Group, query: &str, clock: Clock) -> Vec<Row> {
    let found = |g: &Grant| matches(g, roles, query);
    let gathered = |all: Vec<Vec<&Grant>>, row: fn(&[&Grant], &Roles, Clock) -> Row| {
        let some = all.into_iter().filter(|gs| gs.iter().any(|g| found(g)));
        some.map(|gs| row(&gs, roles, clock)).collect()
    };
    match group {
        Group::All => grants
            .iter()
            .filter(|g| found(g))
            .map(|g| one(g, roles, clock))
            .collect(),
        Group::Account => gathered(gather(grants, |g| g.member.raw.clone()), account),
        Group::Role => gathered(gather(grants, |g| g.role.clone()), role),
    }
}

/// The same after a refresh, so that the selected row stays selected.
pub fn row_id(g: &Grant) -> String {
    let condition = g.condition.as_ref();
    let condition = condition.map_or(String::new(), |c| format!("{} {}", c.title, c.expression));
    let level = format!("{}/{}", g.level.kind.path(), g.level.id);
    format!("{} {} {level} {condition}", g.member.raw, g.role)
}

fn one(g: &Grant, roles: &Roles, clock: Clock) -> Row {
    let condition = g.condition.as_ref();
    Row {
        id: row_id(g),
        items: vec![
            who(&g.member),
            Item::text(g.member.word()),
            Item::text(title(&g.role, roles)).exact(g.role.clone()),
            Item::text(g.level.label()),
            condition.map_or_else(|| Item::text(""), |c| when(c, clock)),
        ],
        acts: vec![copy_address(), copy_role()],
    }
}

fn account(gs: &[&Grant], roles: &Roles, clock: Clock) -> Row {
    let member = &gs[0].member;
    Row {
        id: member.raw.clone(),
        items: vec![
            who(member),
            Item::text(member.word()),
            list(
                gs.iter()
                    .map(|g| (with_end(title(&g.role, roles), g, clock), g.role.clone())),
            ),
            places(gs),
        ],
        acts: vec![copy_address()],
    }
}

fn role(gs: &[&Grant], roles: &Roles, clock: Clock) -> Row {
    let name = &gs[0].role;
    Row {
        id: name.clone(),
        items: vec![
            Item::text(title(name, roles)).exact(name.clone()),
            list(
                gs.iter()
                    .map(|g| (with_end(g.member.name.clone(), g, clock), g.member.raw.clone())),
            ),
            places(gs),
        ],
        acts: vec![copy_role()],
    }
}

fn who(member: &Member) -> Item {
    Item::text(member.name.clone())
        .icon(icon(member.kind))
        .exact(member.raw.clone())
}

fn places(gs: &[&Grant]) -> Item {
    list(gs.iter().map(|g| (g.level.label(), g.level.label())))
}

/// Each name once, with the exact ones behind it.
fn list(names: impl Iterator<Item = (String, String)>) -> Item {
    let (mut shown, mut exact): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let mut seen = std::collections::HashSet::new();
    for (name, raw) in names {
        if seen.insert((name.clone(), raw.clone())) {
            shown.push(name);
            exact.push(raw);
        }
    }
    let more = shown.len().saturating_sub(NAMES);
    let cut = |names: &[String]| {
        let text = names[..names.len() - more].join(", ");
        match more {
            0 => text,
            _ => format!("{text} and {} more", count(more as i128)),
        }
    };
    Item::text(cut(&shown)).exact(cut(&exact))
}

fn with_end(name: String, g: &Grant, clock: Clock) -> String {
    match g.condition.as_ref().map(|c| c.term(clock.now)) {
        Some(Term::Ended(_)) => format!("{name} (ended)"),
        Some(_) => format!("{name} (with a condition)"),
        None => name,
    }
}

/// A condition in words. The whole of it is behind them.
fn when(c: &Condition, clock: Clock) -> Item {
    let exact = match c.title.is_empty() {
        true => c.expression.clone(),
        false => format!("{}: {}", c.title, c.expression),
    };
    let item = match c.term(clock.now) {
        Term::Until(t) => Item::text(format!("Until {}", day(t, clock.zone)))
            .icon(IconName::Clock)
            .ordered(t.unix_timestamp() as f64),
        Term::Ended(t) => Item::text(format!("Ended {}", day(t, clock.zone)))
            .icon(IconName::CircleSlash)
            .tone(Tone::Quiet)
            .ordered(t.unix_timestamp() as f64),
        Term::Other => Item::text(c.name().to_string()),
    };
    item.exact(exact)
}

fn copy_address() -> Act {
    Act {
        id: COPY,
        label: "Copy the address of the account",
        icon: IconName::Copy,
    }
}

fn copy_role() -> Act {
    Act {
        id: COPY_ROLE,
        label: "Copy the name of the role",
        icon: IconName::Copy,
    }
}

/// How much the list has. A list that is not whole never gives a number as if it were.
pub fn total(grants: &[Grant], shown: usize, group: Group, searching: bool, whole: bool) -> String {
    let accounts = gather(grants, |g| g.member.raw.clone()).len();
    let given = plural(grants.len() as i128, "role", "roles");
    let accounts = plural(accounts as i128, "account", "accounts");
    if !searching {
        let least = if whole { "" } else { "At least " };
        return format!("{least}{given}, {accounts}");
    }
    let all = match group {
        Group::All => given,
        Group::Account => accounts,
        Group::Role => {
            let different = gather(grants, |g| g.role.clone()).len();
            plural(different as i128, "different role", "different roles")
        }
    };
    let least = if whole { "" } else { "at least " };
    format!("{} of {least}{all}", count(shown as i128))
}

//! How the list of who has access is looked at, and what its rows say. Nothing here draws.

use super::frame::Place;
use super::keys::listed;
use super::one::Part;
use crate::state::AppState;
use crate::ui::controls::Tone;
use crate::ui::listing::{Act, Item, Row};
use cloud_core::format::{count, day, plural};
use cloud_core::iam::access::{Count, Grant, Known, Look, Roles, alarming, gather, title};
use cloud_core::iam::log::{About, Back};
use cloud_core::iam::reach::Who;
use cloud_core::iam::service::{Alarm, KeyLook};
use cloud_core::iam::{Condition, Kind, Member, Term};
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::App;
use gpui_kit::assets::IconName;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use time::{OffsetDateTime, UtcOffset};

pub const COPY: &str = "copy-address";
/// The command that leads to the page of an account.
pub const OPEN: &str = "open-page";
pub const COPY_ROLE: &str = "copy-role";
/// The command that shows the role of a row.
pub const ROLE: &str = "show-role";
/// More names than this in one cell are counted, not written.
const NAMES: usize = 20;
/// More reasons than this are counted.
const REASONS: usize = 3;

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

/// What a page was narrowed down to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Narrow<L> {
    #[serde(default)]
    pub find: String,
    pub look: Option<L>,
}

impl<L> Default for Narrow<L> {
    fn default() -> Self {
        Self {
            find: String::new(),
            look: None,
        }
    }
}

/// What the app remembers of this tool, for each project. A list that comes back narrowed down shows
/// its search and its filter, and says how much of everything it has.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub place: Place,
    /// The account whose page is open, as Google writes it, and the part of that page.
    pub account: Option<String>,
    pub part: Part,
    pub group: Group,
    pub access: Narrow<Look>,
    pub accounts: Narrow<KeyLook>,
    pub changes: Narrow<About>,
    /// How far back the changes go.
    pub back: Back,
    /// Where the line beside the panel was dragged to.
    pub panel: Option<f32>,
}

impl Memory {
    pub fn read(project: &str, cx: &App) -> Self {
        let kept = AppState::settings(cx).tool_state(project, super::ID).cloned();
        kept.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub fn edit(project: &str, cx: &mut App, change: impl FnOnce(&mut Self)) {
        let mut memory = Self::read(project, cx);
        let before = memory.clone();
        change(&mut memory);
        // Lists are arranged again for many reasons.
        if memory == before {
            return;
        }
        let value = serde_json::to_value(&memory).unwrap_or_default();
        AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
    }
}

/// Which of the roles are wanted.
#[derive(Clone, Copy, Default)]
pub struct Wanted<'a> {
    pub query: &'a str,
    pub look: Option<Look>,
}

impl Wanted<'_> {
    /// The places of the grants that are searched for. The same places make the same rows, as long as
    /// nothing was read anew.
    pub fn places(&self, grants: &[Grant], eye: &Eye) -> Vec<usize> {
        (0..grants.len()).filter(|i| self.has(&grants[*i], eye)).collect()
    }

    fn has(&self, g: &Grant, eye: &Eye) -> bool {
        let look = self.look.is_none_or(|look| eye.known.finds(look, g) == Some(true));
        look && matches(g, eye.roles, self.query)
    }
}

/// What has to be known to say what a row says.
#[derive(Clone, Copy)]
pub struct Eye<'a> {
    pub roles: &'a Roles,
    pub known: &'a Known,
    pub alarms: &'a Alarms,
    pub clock: Clock,
}

/// The keys that Google warns about, for each address of a service account. An address that is not
/// here has none that is known, which is no proof that there is none.
pub type Alarms = BTreeMap<String, Vec<(String, Alarm)>>;

/// When and where the list is looked at.
#[derive(Clone, Copy)]
pub struct Clock {
    pub now: OffsetDateTime,
    pub zone: UtcOffset,
}

impl Clock {
    pub fn here() -> Self {
        Self {
            now: crate::clock::now(),
            zone: crate::ui::local_offset(),
        }
    }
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
pub fn rows(grants: &[Grant], group: Group, wanted: Wanted, eye: Eye) -> Vec<Row> {
    let found = |g: &Grant| wanted.has(g, &eye);
    let gathered = |all: Vec<Vec<&Grant>>, row: fn(&[&Grant], &Eye) -> Row| {
        let some = all.into_iter().filter(|gs| gs.iter().any(|g| found(g)));
        some.map(|gs| row(&gs, &eye)).collect()
    };
    match group {
        Group::All => grants.iter().filter(|g| found(g)).map(|g| one(g, &eye)).collect(),
        Group::Account => gathered(gather(grants, |g| key(g, group)), account),
        Group::Role => gathered(gather(grants, |g| key(g, group)), role),
    }
}

/// What a row of this view stands for.
pub fn key(g: &Grant, group: Group) -> String {
    match group {
        Group::All => row_id(g),
        Group::Account => g.member.raw.clone(),
        Group::Role => g.role.clone(),
    }
}

/// The roles behind these rows, in the order of the rows.
pub fn behind<'a>(grants: &'a [Grant], group: Group, ids: impl Iterator<Item = &'a str>) -> Vec<&'a Grant> {
    let mut by: HashMap<String, Vec<&Grant>> = HashMap::new();
    for g in grants {
        by.entry(key(g, group)).or_default().push(g);
    }
    // Taken out, so nothing is there twice.
    ids.filter_map(|id| by.remove(id)).flatten().collect()
}

/// The same after a refresh, so that the selected row stays selected.
pub fn row_id(g: &Grant) -> String {
    let condition = g.condition.as_ref();
    let condition = condition.map_or(String::new(), |c| format!("{} {}", c.title, c.expression));
    let level = format!("{}/{}", g.level.kind.path(), g.level.id);
    format!("{} {} {level} {condition}", g.member.raw, g.role)
}

fn one(g: &Grant, eye: &Eye) -> Row {
    let condition = g.condition.as_ref();
    let alarm = eye.alarm(&[g]);
    Row {
        id: row_id(g),
        items: vec![
            who(&g.member, alarm).opens(),
            eye.kind(g),
            marked(Item::text(title(&g.role, eye.roles)).exact(g.role.clone()), alarm),
            Item::text(g.level.label()),
            condition.map_or_else(|| Item::text(""), |c| when(c, eye.clock)),
        ],
        acts: visits(&g.member)
            .chain([show_role(), copy_address(), copy_role()])
            .collect(),
    }
}

fn account(gs: &[&Grant], eye: &Eye) -> Row {
    let member = &gs[0].member;
    let alarm = eye.alarm(gs);
    Row {
        id: member.raw.clone(),
        items: vec![
            who(member, alarm).opens(),
            eye.kind(gs[0]),
            marked(
                list(
                    gs.iter()
                        .map(|g| (with_end(title(&g.role, eye.roles), g, eye.clock), g.role.clone())),
                ),
                alarm,
            ),
            places(gs),
        ],
        acts: visits(member).chain([copy_address()]).collect(),
    }
}

fn role(gs: &[&Grant], eye: &Eye) -> Row {
    let name = &gs[0].role;
    let alarm = eye.alarm(gs);
    Row {
        id: name.clone(),
        items: vec![
            Item::text(title(name, eye.roles)).exact(name.clone()).opens(),
            marked(
                list(
                    gs.iter()
                        .map(|g| (with_end(g.member.name.clone(), g, eye.clock), g.member.raw.clone())),
                ),
                alarm,
            ),
            places(gs),
        ],
        acts: vec![copy_role()],
    }
}

impl Eye<'_> {
    fn alarm(&self, gs: &[&Grant]) -> bool {
        gs.iter().any(|g| alarming(g, self.known, self.clock.now))
    }

    fn kind(&self, g: &Grant) -> Item {
        Item::text(self.kind_of(g))
    }

    pub fn kind_of(&self, g: &Grant) -> String {
        let word = g.member.word();
        match self.known.finds(Look::Outside, g) {
            Some(true) => format!("{word}, outside your domains"),
            _ => word.to_string(),
        }
    }
}

fn who(member: &Member, alarm: bool) -> Item {
    let item = Item::text(member.name.clone())
        .icon(icon(member.kind))
        .exact(member.raw.clone());
    if alarm { item.tone(Tone::Danger) } else { item }
}

/// To be seen without reading: public access, and Owner for somebody outside.
fn marked(item: Item, alarm: bool) -> Item {
    match alarm {
        true => item.icon(IconName::TriangleAlert).tone(Tone::Danger),
        false => item,
    }
}

/// Why a filter can't tell for some of the roles. They are not harmless, they are not known.
pub fn unsure(look: Look, grants: &[Grant], eye: Eye) -> Option<String> {
    let open: Vec<&Grant> = grants.iter().filter(|g| eye.known.finds(look, g).is_none()).collect();
    if open.is_empty() {
        return None;
    }
    let mut why: Vec<String> = vec![];
    let mut say = |text: String| {
        if !why.contains(&text) {
            why.push(text);
        }
    };
    if look == Look::Acting {
        let unread = |g: &&Grant| eye.roles.get(&g.role).and_then(|r| r.as_ref().err()).map(need);
        let reasons: BTreeSet<Option<String>> = open.iter().map(&unread).collect();
        for reason in reasons {
            let roles: BTreeSet<&str> = open
                .iter()
                .filter(|g| unread(g) == reason)
                .map(|g| g.role.as_str())
                .collect();
            let allow = if roles.len() == 1 { "allows" } else { "allow" };
            let roles = listed(roles.into_iter());
            say(match reason {
                Some(why) => format!("What {roles} {allow} could not be read. {why}"),
                None => format!("What {roles} {allow} is not known yet."),
            });
        }
    }
    for g in open.iter().filter(|_| look != Look::Acting) {
        match look {
            _ if matches!(g.member.kind, Kind::Person | Kind::Group | Kind::Domain) => {
                say("Your own domains are not known, set them in Settings.".into());
            }
            _ if eye.known.projects.is_none() && g.member.home().is_some() => {
                say("These accounts belong to projects, and the list of your projects could not be read.".into());
            }
            _ if let Some(home) = g.member.home() => say(format!(
                "You can open the project {home}, but it is not known to belong to your company. Anybody can give you a role in a project of theirs."
            )),
            _ => say(format!("Whose {} is can't be told.", g.member.raw)),
        }
    }
    // "More" only beside others that were found.
    let more = match grants.iter().any(|g| eye.known.finds(look, g) == Some(true)) {
        true => plural(open.len() as i128, "more role", "more roles"),
        false => plural(open.len() as i128, "role", "roles"),
    };
    let cut = why.len().saturating_sub(REASONS);
    let rest = (cut > 0).then(|| format!("And {} other reasons.", count(cut as i128)));
    why.truncate(REASONS);
    why.extend(rest);
    Some(format!("{more} could not be judged. {}", why.join(" ")))
}

/// Why, in one short sentence.
pub fn need(e: &CloudError) -> String {
    match &e.kind {
        ErrorKind::PermissionDenied {
            permission: Some(p), ..
        } => format!("You need {p}."),
        ErrorKind::ApiDisabled { service, .. } => {
            format!("{}. {service} has to be enabled for the project.", e.title())
        }
        _ => format!("{}.", e.title()),
    }
}

/// The filters with what they find in everything that was read.
pub fn counted(grants: &[Grant], known: &Known) -> Vec<(Look, Count)> {
    Look::ALL.map(|look| (look, known.count(look, grants))).to_vec()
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
pub fn when(c: &Condition, clock: Clock) -> Item {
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

pub fn copy_address() -> Act {
    Act {
        id: COPY,
        label: "Copy the address of the account",
        icon: IconName::Copy,
    }
}

/// For an account that has a page of its own.
fn visits(member: &Member) -> impl Iterator<Item = Act> + use<> {
    Who::new(member).map(|_| open_account()).into_iter()
}

pub fn open_account() -> Act {
    Act {
        id: OPEN,
        label: "Open the account",
        icon: IconName::ArrowRight,
    }
}

pub fn show_role() -> Act {
    Act {
        id: ROLE,
        label: "Show the role",
        icon: IconName::ShieldCheck,
    }
}

pub fn copy_role() -> Act {
    Act {
        id: COPY_ROLE,
        label: "Copy the name of the role",
        icon: IconName::Copy,
    }
}

/// How much the list has. A list that is not whole never gives a number as if it were.
pub fn total(grants: &[Grant], shown: usize, group: Group, narrowed: bool, whole: bool) -> String {
    let accounts = gather(grants, |g| g.member.raw.clone()).len();
    let given = plural(grants.len() as i128, "role", "roles");
    let accounts = plural(accounts as i128, "account", "accounts");
    if !narrowed {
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

#[cfg(test)]
mod tests {
    use super::*;
    use cloud_core::iam::Level;
    use cloud_core::iam::member::Homes;

    fn grant(member: &str, role: &str) -> Grant {
        Grant {
            member: Member::read(member),
            role: role.into(),
            level: Level::project("shop"),
            condition: None,
        }
    }

    fn eye<'a>(known: &'a Known, roles: &'a Roles) -> Eye<'a> {
        let clock = Clock {
            now: time::OffsetDateTime::UNIX_EPOCH,
            zone: time::UtcOffset::UTC,
        };
        static NONE: Alarms = Alarms::new();
        Eye {
            roles,
            known,
            alarms: &NONE,
            clock,
        }
    }

    fn marks(grants: &[Grant], group: Group) -> Vec<Vec<usize>> {
        let known = Known::new(
            Some(vec!["example.com".into()]),
            Some(Homes::new("shop", &[], &[])),
            &Roles::new(),
        );
        let rows = rows(grants, group, Wanted::default(), eye(&known, &Roles::new()));
        let marks = |r: &Row| (0..r.items.len()).filter(|i| r.items[*i].stands_out()).collect();
        rows.iter().map(marks).collect()
    }

    #[test]
    fn public_access_and_strange_owners_stand_out_in_every_view() {
        let grants = [
            grant("allUsers", "roles/viewer"),
            grant("user:eve@elsewhere.example", "roles/owner"),
            grant("user:eve@elsewhere.example", "roles/browser"),
            grant("user:ada@example.com", "roles/owner"),
        ];
        let no: Vec<usize> = vec![];
        assert_eq!(
            marks(&grants, Group::All),
            [vec![0, 2], vec![0, 2], no.clone(), no.clone()]
        );
        assert_eq!(marks(&grants, Group::Account), [vec![0, 2], vec![0, 2], no.clone()]);
        assert_eq!(marks(&grants, Group::Role), [vec![1], vec![1], no]);
    }

    #[test]
    fn what_can_not_be_judged_is_said_with_its_reason() {
        let roles = Roles::new();
        let known = Known::new(None, None, &roles);
        let grants = [
            grant("user:ada@example.com", "roles/owner"),
            grant("serviceAccount:ci@other.iam.gserviceaccount.com", "roles/viewer"),
            grant("future:robots/7", "roles/viewer"),
        ];
        let text = unsure(Look::Outside, &grants, eye(&known, &roles)).unwrap();
        for part in [
            "3 roles could not be judged.",
            "Your own domains are not known",
            "the list of your projects",
            "future:robots/7",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert_eq!(unsure(Look::Public, &grants, eye(&known, &roles)), None);
        // Beside one that was found, the rest are more.
        let known = Known::new(Some(vec!["example.com".into()]), None, &roles);
        let mixed = [
            grant("user:eve@elsewhere.example", "roles/owner"),
            grant("future:robots/7", "roles/viewer"),
        ];
        let text = unsure(Look::Outside, &mixed, eye(&known, &roles)).unwrap();
        assert!(text.starts_with("1 more role could not be judged."), "{text}");
        // Not every one of hundreds.
        let many: Vec<Grant> = (0..9)
            .map(|i| grant("user:ada@example.com", &format!("roles/r{i}")))
            .collect();
        let text = unsure(Look::Acting, &many, eye(&known, &roles)).unwrap();
        assert!(
            text.ends_with(" What roles/r0, roles/r1, roles/r2 and 6 more allow is not known yet."),
            "{text}"
        );
    }
}

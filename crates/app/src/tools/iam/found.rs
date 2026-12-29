//! What one account has on every project: its rows, how many there are, and what stands in the panel.
//! Nothing here draws.

use super::about::{Told, given, line};
use super::older;
use super::state::{COPY_ROLE, Eye, copy_role, matches, row_id, show_role, when};
use super::survey::Survey;
use crate::ui::controls::Tone;
use crate::ui::fact_list::FactLine;
use crate::ui::listing::{Act, Item, Row};
use cloud_core::denied::{self, Sort, Unread};
use cloud_core::format::{count, plural};
use cloud_core::iam::LevelKind;
use cloud_core::iam::access::{Grant, title};
use cloud_core::iam::file;
use cloud_core::iam::reach::{Way, Who};
use gpui_kit::assets::IconName;

pub const HEADS: [&str; 5] = ["Project", "Role", "Given on", "Through", "Note"];
pub const COPY_PROJECT: &str = "copy-project";
/// More names than this in one sentence are counted.
const NAMES: usize = 5;
const NOT_KNOWN: &str = "Not known";

/// A role that reaches the account on one project.
pub struct Found {
    pub project: String,
    pub grant: Grant,
    pub way: Way,
}

/// A line of the list: a role, or a project of which the roles are not known.
pub enum Spot {
    Role(Box<Found>),
    Gap { project: String, why: String },
}

impl Spot {
    pub fn project(&self) -> &str {
        match self {
            Spot::Role(f) => &f.project,
            Spot::Gap { project, .. } => project,
        }
    }

    pub fn id(&self) -> String {
        match self {
            Spot::Role(f) => format!("{} {}", f.project, row_id(&f.grant)),
            Spot::Gap { project, .. } => format!("? {project}"),
        }
    }
}

/// First the projects where the account itself was given something, then those where it only has
/// what many others have, then what is not known. The roles in one project stand together: its own
/// first.
pub fn spots(who: &Who, survey: &Survey) -> Vec<Spot> {
    let (mut named, mut only_shared) = (vec![], vec![]);
    for stand in survey.projects() {
        let (mut own, mut shared) = (vec![], vec![]);
        for (grant, way) in who.reached(&survey.readings(stand)) {
            let project = stand.id.clone();
            let itself = matches!(way, Way::Itself | Way::Deleted);
            let found = Spot::Role(Box::new(Found { project, grant, way }));
            if itself { own.push(found) } else { shared.push(found) }
        }
        let all = if own.is_empty() { &mut only_shared } else { &mut named };
        all.extend(own.into_iter().chain(shared));
    }
    let gaps = survey.refused().into_iter().map(|(project, why)| Spot::Gap {
        project: project.into(),
        why,
    });
    named.into_iter().chain(only_shared).chain(gaps).collect()
}

/// Why the account has a role that names somebody else.
pub fn through(who: &Who, way: Way) -> String {
    match way {
        Way::Itself => "Given to the account".into(),
        Way::Deleted => "A deleted account with this address".into(),
        Way::Domain => {
            let home = who.address().rsplit_once('@').map_or("", |(_, home)| home);
            format!("Everybody in {home}")
        }
        Way::Signed => "Everybody with a Google account".into(),
        Way::Everybody => "Everybody on the internet".into(),
    }
}

fn place(g: &Grant) -> String {
    match g.level.kind {
        LevelKind::Project => "The project itself".into(),
        _ => g.level.label(),
    }
}

fn wanted(spot: &Spot, who: &Who, eye: &Eye, query: &str) -> bool {
    let has = |text: &str, word: &str| text.to_lowercase().contains(&word.to_lowercase());
    query.split_whitespace().all(|word| {
        has(spot.project(), word)
            || match spot {
                Spot::Role(f) => {
                    has(&through(who, f.way), word) || has(&place(&f.grant), word) || matches(&f.grant, eye.roles, word)
                }
                Spot::Gap { why, .. } => has(NOT_KNOWN, word) || has(why, word),
            }
    })
}

/// These lines for a file.
pub fn table(shown: &[&Spot], who: &Who, eye: &Eye, missing: Option<&str>) -> String {
    let heads: Vec<&str> = ["Project", "Through"].into_iter().chain(file::HEADS).collect();
    let rows = shown.iter().map(|spot| match spot {
        Spot::Role(f) => {
            let mut row = vec![f.project.clone(), through(who, f.way)];
            row.extend(file::cells(&f.grant, eye.roles, eye.known, eye.clock.now));
            row
        }
        Spot::Gap { project, why } => vec![project.clone(), format!("{NOT_KNOWN}. {why}")],
    });
    file::table(&heads, rows, missing)
}

/// The rows that the search asks for.
pub fn rows(spots: &[Spot], who: &Who, eye: &Eye, query: &str) -> Vec<Row> {
    let some = spots.iter().filter(|s| wanted(s, who, eye, query));
    some.map(|s| row(s, who, eye)).collect()
}

fn row(spot: &Spot, who: &Who, eye: &Eye) -> Row {
    let project = Item::text(spot.project().to_string())
        .icon(IconName::FolderKanban)
        .opens();
    let copy = Act {
        id: COPY_PROJECT,
        label: "Copy the id of the project",
        icon: IconName::Copy,
    };
    let (items, acts) = match spot {
        Spot::Gap { why, .. } => {
            let unknown = Item::text(NOT_KNOWN).icon(IconName::TriangleAlert).tone(Tone::Warning);
            let why = Item::text(why.clone());
            (vec![project, unknown, Item::text(""), Item::text(""), why], vec![copy])
        }
        Spot::Role(f) => {
            let g = &f.grant;
            let through = Item::text(through(who, f.way));
            let through = match f.way {
                Way::Everybody | Way::Signed => through.icon(IconName::Globe).tone(Tone::Danger),
                Way::Deleted => through.icon(IconName::UserX).tone(Tone::Warning),
                Way::Domain => through.icon(IconName::Building2),
                Way::Itself => through,
            };
            let items = vec![
                project,
                Item::text(title(&g.role, eye.roles)).exact(g.role.clone()),
                Item::text(place(g)),
                through,
                g.condition
                    .as_ref()
                    .map_or_else(|| Item::text(""), |c| when(c, eye.clock)),
            ];
            (items, vec![show_role(), copy, copy_role()])
        }
    };
    Row {
        id: spot.id(),
        items,
        acts,
    }
}

/// How many roles in how many projects. Never as a whole number while something is missing.
pub fn total(spots: &[Spot], shown: Option<usize>, survey: &Survey) -> String {
    let roles = spots.iter().filter(|s| matches!(s, Spot::Role(_)));
    let mut projects: Vec<&str> = roles.clone().map(Spot::project).collect();
    let all = projects.len();
    projects.sort_unstable();
    projects.dedup();
    if let Some(shown) = shown {
        return format!("{} of {} lines", count(shown as i128), count(spots.len() as i128));
    }
    let of = plural(survey.projects().len() as i128, "project", "projects");
    let least = if survey.known() { "" } else { "At least " };
    match all {
        0 if survey.busy() => format!("No roles so far in {of}"),
        0 if survey.read() == 0 => "Roles not known".into(),
        0 if survey.whole() => format!("No roles in {of}"),
        0 => format!("No roles in what was read of {of}"),
        _ => format!(
            "{least}{} in {} of {of}",
            plural(all as i128, "role", "roles"),
            count(projects.len() as i128)
        ),
    }
}

fn listed(names: &[&str]) -> String {
    let more = names.len().saturating_sub(NAMES);
    let named = names[..names.len() - more].join(", ");
    match more {
        0 => named,
        _ => format!("{named} and {} more, which are in the list", count(more as i128)),
    }
}

/// What could not be read, with the names. A reason that stands in the text `before` is not repeated.
/// `None` when nothing was refused.
pub fn gap(survey: &Survey, before: &str) -> Option<String> {
    let refused = survey.refused();
    let mut said = vec![];
    if !refused.is_empty() {
        let names: Vec<&str> = refused.iter().map(|(name, _)| *name).collect();
        let all = plural(survey.projects().len() as i128, "project", "projects");
        said.push(format!(
            "{} of {all} could not be read: {}.",
            count(refused.len() as i128),
            listed(&names)
        ));
    }
    let above = survey.refused_above();
    for (i, (level, below, why)) in above.iter().enumerate() {
        let below = plural(*below as i128, "project", "projects");
        said.push(format!(
            "Roles from {} could not be read. {below} below it can have more roles.",
            level.phrase()
        ));
        // One reason is said once: after what it is the reason of.
        let again = above.get(i + 1).is_some_and(|(_, _, next)| next == why);
        if !again && !before.contains(why.as_str()) {
            said.push(why.clone());
        }
    }
    (!said.is_empty()).then(|| said.join(" "))
}

/// The same in one line, for the bar. Which places and permissions is in the details.
pub fn brief(survey: &Survey, places: &[Unread], before: &str) -> Option<String> {
    let (projects, above): (Vec<_>, Vec<_>) = places.iter().cloned().partition(|p| p.sort == Sort::Project);
    let all = plural(survey.projects().len() as i128, "project", "projects");
    let of = format!("{} of {all}", count(projects.len() as i128));
    let inherited = match above.as_slice() {
        [one] => format!("roles inherited from the {} {}", one.sort.word(), one.name),
        several => format!("roles inherited from {}", denied::counted(several)),
    };
    let mut line = match (projects.is_empty(), above.is_empty()) {
        (true, true) => return None,
        (false, true) => format!("{of} could not be read."),
        (true, false) => format!("Roles{} are not shown.", &inherited["roles".len()..]),
        (false, false) => format!("{of} could not be read, and {inherited} are not shown."),
    };
    // One reason for all of it is short enough to say. Several are in the details, place by place.
    let why = places
        .first()
        .filter(|p| p.permission.is_none())
        .map(|p| p.why.as_str());
    if let Some(why) = why
        && places.iter().all(|p| p.why == why)
        && !before.contains(why)
    {
        line = format!("{line} {why}");
    }
    Some(line)
}

/// What is from an earlier time. `None` when nothing is.
pub fn older(survey: &Survey) -> Option<String> {
    let (projects, all) = (survey.older(), survey.projects().len());
    let of = plural(all as i128, "project", "projects");
    let of = match projects.len() {
        1 => format!("the roles of {}", projects[0].0),
        n if n == all => format!("the roles in all {of}"),
        n => format!("the roles in {} of {of}", count(n as i128)),
    };
    let oldest = projects.into_iter().map(|(_, o)| o).min_by_key(|o| o.at);
    let mut said: Vec<_> = oldest.map(|o| (of, o)).into_iter().collect();
    let levels = survey.older_above().into_iter();
    said.extend(levels.map(|(level, o)| (format!("the roles from {}", level.phrase()), o)));
    older::say(&said)
}

/// The same for what one line comes from.
pub fn older_of(spot: &Spot, survey: &Survey) -> Option<String> {
    let Spot::Role(f) = spot else { return None };
    let level = &f.grant.level;
    let (name, older) = match level.kind {
        LevelKind::Project => {
            let mut all = survey.older().into_iter();
            let (name, older) = all.find(|(name, _)| *name == spot.project())?;
            (format!("the roles of {name}"), older)
        }
        _ => {
            let mut all = survey.older_above().into_iter();
            let (level, older) = all.find(|(l, _)| (l.kind, &l.id) == (level.kind, &level.id))?;
            (format!("the roles from {}", level.phrase()), older)
        }
    };
    older::say(&[(name, older)])
}

/// Everything about one line, for the panel. `older` says what is from an earlier time.
pub fn tell(spot: &Spot, who: &Who, older: Option<String>, eye: &Eye) -> Told {
    let project = line("Project", spot.project().to_string());
    let groups = match spot {
        Spot::Gap { why, .. } => vec![(
            "Where".into(),
            vec![
                project,
                FactLine {
                    note: Some(why.clone()),
                    tone: Some(Tone::Warning),
                    ..line("Roles", NOT_KNOWN)
                },
            ],
        )],
        Spot::Role(f) => {
            let (name, mut lines) = given(&f.grant, eye);
            for l in lines.iter_mut().filter(|l| l.name == "Given on") {
                l.value = match f.grant.level.kind {
                    LevelKind::Project => place(&f.grant),
                    _ => f.grant.level.phrase(),
                };
            }
            let through = line("Through", through(who, f.way));
            let older = older.map(|why| FactLine {
                note: Some(why),
                tone: Some(Tone::Warning),
                ..line("Now", NOT_KNOWN)
            });
            let place = [project, through].into_iter().chain(older).collect();
            vec![("Where".into(), place), (name, lines)]
        }
    };
    Told {
        title: spot.project().into(),
        icon: IconName::FolderKanban,
        role: None,
        page: None,
        groups,
    }
}

/// What one copies from the menu of a line.
pub fn copied(spot: &Spot, act: &str) -> String {
    match spot {
        Spot::Role(f) if act == COPY_ROLE => f.grant.role.clone(),
        _ => spot.project().into(),
    }
}

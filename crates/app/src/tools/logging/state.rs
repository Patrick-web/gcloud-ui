//! What the Logs tool remembers, and how a line is told in the list, the panel and a file. No drawing.

use crate::state::AppState;
use crate::ui::controls::Tone;
use crate::ui::listing::{Act, Head, Item, Row, heads};
use crate::ui::tokens::height;
use cloud_core::format::{Upto, clock};
use cloud_core::format::{ago, count, exact_time, plural};
use cloud_core::iam::file::table;
use cloud_core::logging::entry::log_id;
use cloud_core::logging::entry::{self, Line, Severity};
use cloud_core::logging::query::{self, Keep, Left, Op, Tree, Want};
use cloud_core::logging::read::{Clock, Phase, Reading, Time};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Rems};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use time::{OffsetDateTime, UtcOffset};

pub const HEADS: [&str; 4] = ["Severity", "Time", "Source", "Message"];

/// Said in the panel about a line that the list has no more.
pub const GONE: &str = "Not in the list any more. The search or the time leaves it out.";

/// The search on one line, as the search field holds it. A space means "and".
pub fn one_line(tree: &Tree) -> String {
    query::text(tree).replace('\n', " ")
}

/// "1 line read", "1,000 lines read".
fn lines_read(n: usize) -> String {
    let lines = if n == 1 { "line" } else { "lines" };
    format!("{} {lines} read", count(n as i128))
}

/// The least severity that a button of the toolbar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Floor {
    All,
    Info,
    Warnings,
    Errors,
}

impl Floor {
    pub const ALL: [Self; 4] = [Self::All, Self::Info, Self::Warnings, Self::Errors];

    fn word(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Info => "Info",
            Self::Warnings => "Warnings",
            Self::Errors => "Errors",
        }
    }

    fn least(self) -> Severity {
        match self {
            Self::All => Severity::Default,
            Self::Info => Severity::Info,
            Self::Warnings => Severity::Warning,
            Self::Errors => Severity::Error,
        }
    }

    /// As Google's query language names it.
    pub fn level(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Info => Some("INFO"),
            Self::Warnings => Some("WARNING"),
            Self::Errors => Some("ERROR"),
        }
    }

    /// The button that a search presses in: the nearest one that leaves out no line of the search.
    pub fn of(search: &str) -> Self {
        let asked = query::parse(search).ok().and_then(|tree| query::floor(&tree));
        let least = Severity::read(&Value::String(asked.unwrap_or_default()));
        let fits = Self::ALL.into_iter().rev().find(|f| f.least() <= least);
        fits.unwrap_or(Self::All)
    }

    /// Its name in full, and how many of these lines it means.
    pub fn found(self, lines: &[Line]) -> (String, usize) {
        let worse = if self == Self::All { "" } else { " and worse" };
        let found = lines.iter().filter(|l| l.severity >= self.least()).count();
        let word = match self {
            Self::All => "All",
            Self::Info => "Info",
            Self::Warnings => "Warnings",
            Self::Errors => "Errors",
        };
        (format!("{word}{worse}"), found)
    }

    /// The search with this level in place of the one it had, and of any ticked box.
    pub fn write(self, search: &str) -> Option<String> {
        let tree = write_bands(query::parse(search).ok()?, &[false; 4]);
        Some(one_line(&query::with_floor(tree, self.level())))
    }
}

/// Which boxes of severity the search ticks, from the worst down.
pub fn severity_boxes(search: &str) -> Vec<bool> {
    let tree = query::parse(search).ok();
    let found = severities(&[], tree.as_ref(), false);
    found.rows.iter().map(|row| row.on).collect()
}

/// The search with these boxes of severity ticked, and no others.
pub fn with_severity_boxes(search: &str, on: &[bool]) -> Option<String> {
    Some(one_line(&write_bands(query::parse(search).ok()?, on)))
}

/// What wrote lines: a service, a function, a job or a resource. One row of the source menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// The field that names it in Google's query language, and its value there.
    pub field: String,
    pub value: String,
    /// So many of the lines read are its.
    pub found: usize,
    /// False when the search leaves sources out and none of its lines were read: then nobody knows
    /// how many it has, and "0" would read as if it had none.
    pub counted: bool,
    pub kept: Option<Keep>,
    /// Another source has the same name.
    twin: bool,
}

impl Source {
    /// The name, and what kind of thing it is where the name alone does not tell.
    pub fn label(&self) -> String {
        let name = self.name();
        if !self.twin {
            return name.to_string();
        }
        let field = self.field.rsplit('.').next().unwrap_or_default();
        let kind = match field {
            "logName" => "log",
            "type" => "resource type",
            other => other
                .strip_suffix("_name")
                .or(other.strip_suffix("_id"))
                .unwrap_or(other),
        };
        format!("{name} ({})", kind.replace('_', " "))
    }

    /// As the list shows it. A log is named with its project before it.
    pub fn name(&self) -> Cow<'_, str> {
        match self.field == "logName" {
            true => log_id(&self.value).into(),
            false => self.value.as_str().into(),
        }
    }

    /// The condition that its box writes.
    fn option(&self) -> Tree {
        Tree::is(&self.field, "=", &self.value)
    }

    pub fn said(&self) -> String {
        match self.counted {
            true => format!("{}: {}", self.label(), lines_read(self.found)),
            false => self.label(),
        }
    }
}

/// Adds the sources of these lines to those that were seen before. A source stays in the menu when
/// a search leaves its lines out, or there would be no way to it.
pub fn see(seen: &mut Vec<(String, String)>, lines: &[Line]) {
    let mut last: Option<(String, &str)> = None;
    for line in lines {
        let Some(origin) = line.origin() else { continue };
        // Lines of one source come in runs.
        if last.as_ref() == Some(&origin) {
            continue;
        }
        if !seen.iter().any(|(f, v)| *f == origin.0 && v == origin.1) {
            seen.push((origin.0.clone(), origin.1.to_string()));
        }
        last = Some(origin);
    }
}

/// The source menu: the most lines first.
pub fn sources(seen: &[(String, String)], lines: &[Line], search: &str) -> Vec<Source> {
    let tree = query::parse(search).unwrap_or(Tree::All);
    let mut found = vec![0usize; seen.len()];
    for line in lines {
        let origin = line.origin();
        let at = origin.and_then(|(f, v)| seen.iter().position(|(field, value)| *field == f && value == v));
        if let Some(at) = at {
            found[at] += 1;
        }
    }
    let source = |((field, value), found): (&(String, String), usize)| Source {
        kept: query::kept(&tree, field, value),
        field: field.clone(),
        value: value.clone(),
        found,
        counted: true,
        twin: false,
    };
    let mut all: Vec<_> = seen.iter().zip(found).map(source).collect();
    // A search reads only the lines it matches: the others have no count, which is not zero.
    let narrowed = !search.trim().is_empty();
    for source in &mut all {
        source.counted = !narrowed || source.found > 0;
    }
    for i in 0..all.len() {
        let twin = all
            .iter()
            .enumerate()
            .any(|(j, other)| i != j && other.name() == all[i].name());
        all[i].twin = twin;
    }
    all.sort_by(|a, b| b.found.cmp(&a.found).then_with(|| a.name().cmp(&b.name())));
    all
}

/// Those with this in their name, in any letter case.
pub fn named<'a>(all: &'a [Source], find: &str) -> Vec<&'a Source> {
    let find = find.trim().to_lowercase();
    all.iter()
        .filter(|s| s.label().to_lowercase().contains(&find))
        .collect()
}

/// The search with only this source, or without it. Pressing what holds already takes it back.
/// Only one source can be the only one.
pub fn keep_source(search: &str, all: &[Source], at: &Source, way: Keep) -> Option<String> {
    let mut tree = query::parse(search).ok()?;
    // Ticked sources stand together in one condition, which is taken apart first.
    let options: Vec<_> = all.iter().map(Source::option).collect();
    let mut on = query::picked(&tree, &options);
    tree = query::pick(tree, &options, &vec![false; options.len()]);
    if way != Keep::Only {
        for (source, on) in all.iter().zip(&mut on) {
            *on &= (source.field.as_str(), &source.value) != (at.field.as_str(), &at.value);
        }
        tree = query::pick(tree, &options, &on);
    }
    let way = (at.kept != Some(way)).then_some(way);
    Some(one_line(&query::keep(tree, &at.field, &at.value, way)))
}

/// What is wrong with a search and where: at the word that can't stand there, or after the last one
/// when something is missing.
pub fn mistake_said(search: &str, message: &str, at: usize, lines: bool) -> String {
    let search = search.trim();
    let (before, rest) = search.split_at_checked(at.min(search.len())).unwrap_or((search, ""));
    let here = rest.split_whitespace().next();
    let place = match (here, before.split_whitespace().last()) {
        (Some(word), _) => format!(" at \"{word}\""),
        (None, Some(word)) => format!(" after \"{word}\""),
        (None, None) => String::new(),
    };
    let message = message.trim_end_matches('.');
    let lines = if lines {
        " The lines are from the search before it."
    } else {
        ""
    };
    format!("The search can't be read{place}: {message}.{lines}")
}

/// One tick box of the filters.
#[derive(Debug, Clone, PartialEq)]
pub struct Counted {
    pub label: String,
    /// So many of the lines read are its.
    pub found: usize,
    /// False when the search leaves lines out and none of these were read: "0" would then read as if
    /// there were none.
    pub counted: bool,
    /// The box is ticked.
    pub on: bool,
    /// The search after a click on the box. `None` while the search can't be read.
    pub write: Option<String>,
    pub said: String,
    /// Only a source can be left out: whether it is, and the search after a press.
    pub hide: Option<(bool, Option<String>)>,
}

/// One group of tick boxes.
#[derive(Debug, Clone, PartialEq)]
pub struct Counts {
    pub name: &'static str,
    pub rows: Vec<Counted>,
}

/// A field whose values have tick boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    Kind,
    Log,
    Status,
    Method,
    Path,
}

const STATUS: &str = "httpRequest.status";
const METHOD: &str = "httpRequest.requestMethod";
const URL: &str = "httpRequest.requestUrl";

/// So many paths at most have a box: a busy service has thousands.
const PATHS: usize = 10;

impl Facet {
    const ALL: [Self; 5] = [Self::Kind, Self::Log, Self::Status, Self::Method, Self::Path];

    fn name(self) -> &'static str {
        match self {
            Self::Kind => "Resource type",
            Self::Log => "Log name",
            Self::Status => "Status",
            Self::Method => "Method",
            Self::Path => "Path",
        }
    }

    /// What this line has for it.
    fn of(self, line: &Line) -> Option<String> {
        let request = &line.raw["httpRequest"];
        match self {
            Self::Kind => line.raw["resource"]["type"].as_str().map(str::to_string),
            Self::Log => line.raw["logName"].as_str().map(str::to_string),
            Self::Status => {
                let status = request["status"].as_u64().filter(|s| (100..600).contains(s))?;
                Some((status / 100).to_string())
            }
            Self::Method => request["requestMethod"].as_str().map(str::to_string),
            Self::Path => {
                let url = request["requestUrl"].as_str()?;
                let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
                let path = &rest[rest.find('/')?..];
                Some(path.split(['?', '#']).next().unwrap_or(path).to_string()).filter(|p| p != "/")
            }
        }
    }

    fn label(self, value: &str) -> String {
        match self {
            Self::Log => log_id(value),
            Self::Status => format!("{value}xx"),
            _ => value.to_string(),
        }
    }

    /// The condition that its box writes.
    fn option(self, value: &str) -> Tree {
        match self {
            Self::Kind => Tree::is("resource.type", "=", value),
            Self::Log => Tree::is("logName", "=", value),
            Self::Method => Tree::is(METHOD, "=", value),
            Self::Path => Tree::is(URL, ":", value),
            Self::Status => {
                let first = value.parse::<u32>().unwrap_or_default() * 100;
                let both = vec![
                    Tree::number(STATUS, ">=", first),
                    Tree::number(STATUS, "<", first + 100),
                ];
                Tree::Group(Box::new(Tree::And(both)))
            }
        }
    }
}

/// Adds the values of these lines to those that were seen before, so that a box stays when its
/// lines are left out, and a second one can be ticked.
pub fn see_values(seen: &mut Vec<(Facet, String)>, lines: &[Line]) {
    for facet in Facet::ALL {
        let known = seen.iter().filter(|(f, _)| *f == facet);
        let mut known: HashSet<String> = known.map(|(_, v)| v.clone()).collect();
        for value in lines.iter().filter_map(|l| facet.of(l)) {
            if known.insert(value.clone()) {
                seen.push((facet, value));
            }
        }
    }
}

/// The boxes of severity, from the worst: their names, and what each asks for.
fn bands() -> [(&'static str, Tree); 4] {
    let at = |sign, level| Tree::is("severity", sign, level);
    let info = Tree::Group(Box::new(Tree::And(vec![at(">=", "INFO"), at("<", "WARNING")])));
    [
        ("Error", at(">=", "ERROR")),
        ("Warning", at("=", "WARNING")),
        ("Info", info),
        ("Debug", at("<", "INFO")),
    ]
}

fn band(severity: Severity) -> usize {
    match severity {
        s if s >= Severity::Error => 0,
        Severity::Warning => 1,
        s if s >= Severity::Info => 2,
        _ => 3,
    }
}

/// The search after the boxes of severity are so. Boxes from the worst down are written as "this
/// level and worse".
fn write_bands(tree: Tree, on: &[bool]) -> Tree {
    let options: Vec<_> = bands().into_iter().map(|(_, t)| t).collect();
    let tree = query::pick(query::with_floor(tree, None), &options, &[false; 4]);
    let least = match on {
        [true, false, false, false] => Some("ERROR"),
        [true, true, false, false] => Some("WARNING"),
        [true, true, true, false] => Some("INFO"),
        _ => None,
    };
    match least {
        Some(level) => query::with_floor(tree, Some(level)),
        None => query::pick(tree, &options, on),
    }
}

fn severities(lines: &[Line], tree: Option<&Tree>, narrowed: bool) -> Counts {
    let options: Vec<_> = bands().into_iter().map(|(_, t)| t).collect();
    let on = tree.map_or_else(
        || vec![false; 4],
        |tree| match query::floor(tree).as_deref() {
            Some("ERROR") => vec![true, false, false, false],
            Some("WARNING") => vec![true, true, false, false],
            Some("INFO") => vec![true, true, true, false],
            _ => query::picked(tree, &options),
        },
    );
    let row = |(i, (label, _)): (usize, (&str, Tree))| {
        let found = lines.iter().filter(|l| band(l.severity) == i).count();
        let mut next = on.clone();
        next[i] = !next[i];
        let worse = if i == 0 { " and worse" } else { "" };
        // Without lines nothing is counted: "0" would read as if Google had none.
        let counted = !lines.is_empty() && (!narrowed || found > 0);
        let said = match counted {
            false => format!("Severity {label}{worse}"),
            true => format!("Severity {label}{worse}: {}", lines_read(found)),
        };
        Counted {
            said,
            label: label.to_string(),
            found,
            counted,
            on: on[i],
            write: tree.map(|tree| one_line(&write_bands(tree.clone(), &next))),
            hide: None,
        }
    };
    Counts {
        name: "Severity",
        rows: bands().into_iter().enumerate().map(row).collect(),
    }
}

fn by_source(sources: &[Source], search: &str) -> Counts {
    let options: Vec<_> = sources.iter().map(Source::option).collect();
    let tree = query::parse(search).ok();
    let on = tree.as_ref().map(|t| query::picked(t, &options)).unwrap_or_default();
    let row = |(i, source): (usize, &Source)| {
        let ticked = on.get(i).copied().unwrap_or_default();
        let hidden = source.kept == Some(Keep::Hidden);
        let label = source.label();
        let write = tree.clone().map(|tree| {
            let mut next = on.clone();
            next[i] = !ticked;
            let tree = query::keep(tree, &source.field, &source.value, None);
            one_line(&query::pick(tree, &options, &next))
        });
        Counted {
            said: format!("Source {}", source.said()),
            label,
            found: source.found,
            counted: source.counted,
            on: ticked,
            write,
            hide: Some((hidden, keep_source(search, sources, source, Keep::Hidden))),
        }
    };
    Counts {
        name: "Source",
        rows: sources.iter().enumerate().map(row).collect(),
    }
}

fn by_field(facet: Facet, lines: &[Line], seen: &[(Facet, String)], search: &str) -> Counts {
    let tree = query::parse(search).ok();
    let narrowed = !search.trim().is_empty();
    // One pass over the lines: a busy service has thousands of paths.
    let mut tally: HashMap<String, usize> = HashMap::new();
    for value in lines.iter().filter_map(|line| facet.of(line)) {
        *tally.entry(value).or_default() += 1;
    }
    let values = seen.iter().filter(|(f, _)| *f == facet).map(|(_, value)| value);
    let mut all: Vec<(String, usize)> = values
        .map(|value| (value.clone(), tally.get(value).copied().unwrap_or_default()))
        .collect();
    let options: Vec<_> = all.iter().map(|(v, _)| facet.option(v)).collect();
    let mut on = tree.as_ref().map(|t| query::picked(t, &options)).unwrap_or_default();
    on.resize(all.len(), false);
    // Cut before the searches are written: each row writes one with every row that is left.
    // They stay in the order they were seen, so a written search keeps its order.
    if facet == Facet::Path {
        let mut busiest: Vec<usize> = (0..all.len()).collect();
        busiest.sort_by(|a, b| all[*b].1.cmp(&all[*a].1).then_with(|| all[*a].0.cmp(&all[*b].0)));
        let shown: HashSet<usize> = busiest.into_iter().take(PATHS).collect();
        let keep: Vec<bool> = (0..all.len()).map(|i| on[i] || shown.contains(&i)).collect();
        let mut at = keep.iter();
        all.retain(|_| at.next() == Some(&true));
        let mut at = keep.iter();
        on.retain(|_| at.next() == Some(&true));
    }
    let options: Vec<_> = all.iter().map(|(v, _)| facet.option(v)).collect();
    let row = |(i, (value, found)): (usize, &(String, usize))| {
        let ticked = on.get(i).copied().unwrap_or_default();
        let label = facet.label(value);
        let write = tree.clone().map(|tree| {
            let mut next = on.clone();
            next[i] = !ticked;
            one_line(&query::pick(tree, &options, &next))
        });
        let counted = !narrowed || *found > 0;
        let said = match counted {
            true => format!("{} {label}: {}", facet.name(), lines_read(*found)),
            false => format!("{} {label}", facet.name()),
        };
        Counted {
            said,
            label,
            found: *found,
            counted,
            on: ticked,
            write,
            hide: None,
        }
    };
    let mut rows: Vec<_> = all.iter().enumerate().map(row).collect();
    // Status and method read in their own order; the others with the most lines first.
    match facet {
        Facet::Status | Facet::Method => rows.sort_by(|a, b| a.label.cmp(&b.label)),
        _ => rows.sort_by(|a, b| b.found.cmp(&a.found).then_with(|| a.label.cmp(&b.label))),
    }
    Counts {
        name: facet.name(),
        rows,
    }
}

/// The filters: what the lines read hold, with counts. Groups without a box are left out.
pub fn counts(lines: &[Line], sources: &[Source], seen: &[(Facet, String)], search: &str) -> Vec<Counts> {
    let tree = query::parse(search).ok();
    let narrowed = !search.trim().is_empty();
    let mut all = vec![severities(lines, tree.as_ref(), narrowed), by_source(sources, search)];
    all.extend(Facet::ALL.map(|facet| by_field(facet, lines, seen, search)));
    all.retain(|group| !group.rows.is_empty());
    all
}

/// What is kept for a project between visits.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// How far back the list looks.
    pub span: String,
    /// How wide the panel was left.
    pub panel: Option<f32>,
    /// The searches that ran last, the newest first.
    pub recent: Vec<String>,
    /// The searches the user kept: a name and the search.
    pub saved: Vec<(String, String)>,
    /// The panel of filters was hidden.
    pub hide_filters: bool,
    /// Every time is shown in UTC.
    pub utc: bool,
    /// The fields that have a column of their own, as a search writes them.
    pub columns: Vec<String>,
    /// A long message goes on in its row, for up to three lines.
    pub wrap: bool,
    /// The rows stand closer to each other.
    pub close: bool,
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
        if memory == before {
            return;
        }
        let value = serde_json::to_value(&memory).unwrap_or_default();
        AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
    }

    pub fn time(&self) -> Time {
        Time::of(&self.span).unwrap_or_default()
    }
}

/// The zones of the times on the screen.
#[derive(Debug, Clone, Copy)]
pub struct Zones {
    pub now: OffsetDateTime,
    /// The one the times are shown in: the reader's, or UTC when that was chosen.
    pub shown: UtcOffset,
    /// The one of the reader.
    pub local: UtcOffset,
}

impl Zones {
    pub fn clock(&self) -> Clock {
        (self.now, self.shown)
    }
}

/// What pointing at a time shows: local, UTC, how long ago, and the text as Google sent it.
pub fn time_told(line: &Line, zones: &Zones) -> Option<String> {
    let t = line.time?;
    let sent = line.raw["timestamp"].as_str().unwrap_or_default();
    Some(format!(
        "Local: {}\nUTC: {}\n{}\nAs Google sent it: {sent}",
        exact_time(t, zones.local),
        exact_time(t, UtcOffset::UTC),
        ago(t, zones.now),
    ))
}

/// So many stretches of time the chart has.
pub const BARS: usize = 60;

/// One stretch of time in the chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub from: OffsetDateTime,
    pub to: OffsetDateTime,
    /// The lines read: errors and worse, warnings, and the rest.
    pub found: [usize; 3],
    /// Nothing of this stretch was read yet.
    pub unread: bool,
    pub said: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub bars: Vec<Bar>,
    /// The most lines of one stretch, and at least one.
    pub most: usize,
    /// The ends of the time, as they stand under the chart.
    pub from: String,
    pub to: String,
    /// What the counts are of.
    pub said: String,
    /// "Not read yet before 13:45".
    pub unread: Option<String>,
}

/// A moment under the chart: with seconds when the stretches are that short, and the zone when it is UTC.
fn at(t: OffsetDateTime, (now, zone): Clock, seconds: bool) -> String {
    let local = t.to_offset(zone);
    let day = match local.date() == now.to_offset(zone).date() {
        true => String::new(),
        false => format!("{}, ", cloud_core::format::day(t, zone)),
    };
    let upto = if seconds { Upto::Second } else { Upto::Minute };
    format!("{day}{}", clock(local, upto))
}

/// "5 s", "1 min", "2 h 48 min": how long a stretch is.
fn length_said(seconds: i64) -> String {
    let (h, m, s) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    let parts = [(h, "h"), (m, "min"), (s, "s")];
    let said: Vec<_> = parts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n} {unit}"))
        .collect();
    said.join(" ")
}

/// The lines read for each stretch of the time, by severity, and which stretches were not read.
pub fn chart(reading: &Reading, clock: Clock) -> Chart {
    let (from, to) = reading.window();
    let whole = (to - from).whole_milliseconds().max(BARS as i128) as i64;
    let seconds = whole < 3_600_000;
    let step = |i: usize| from + time::Duration::milliseconds(whole * i as i64 / BARS as i64);
    let mut found = vec![[0usize; 3]; BARS];
    for line in reading.lines() {
        let Some(t) = line.time.filter(|t| *t >= from && *t <= to) else {
            continue;
        };
        let i = ((t - from).whole_milliseconds() as i64 * BARS as i64 / whole) as usize;
        let kind = match line.severity {
            s if s >= Severity::Error => 0,
            Severity::Warning => 1,
            _ => 2,
        };
        found[i.min(BARS - 1)][kind] += 1;
    }
    let limit = reading.unread_before();
    let bars: Vec<_> = found
        .into_iter()
        .enumerate()
        .map(|(i, found)| {
            let (start, end) = (step(i), step(i + 1));
            let unread = limit.is_some_and(|limit| end <= limit);
            let time = format!("{} to {}", at(start, clock, seconds), at(end, clock, seconds));
            let [errors, warnings, rest] = found;
            let mut said = match unread {
                true => format!("{time}: not read yet"),
                false => format!("{time}: {}", lines_read(errors + warnings + rest)),
            };
            if errors > 0 {
                said += &format!(", {}", plural(errors as u64, "error", "errors"));
            }
            if warnings > 0 {
                said += &format!(", {}", plural(warnings as u64, "warning", "warnings"));
            }
            Bar {
                from: start,
                to: end,
                found,
                unread,
                said,
            }
        })
        .collect();
    let utc = if clock.1 == UtcOffset::UTC { " UTC" } else { "" };
    Chart {
        most: bars.iter().map(|b| b.found.iter().sum()).max().unwrap_or(0).max(1),
        from: format!("{}{utc}", at(from, clock, seconds)),
        to: format!("{}{utc}", at(to, clock, seconds)),
        said: format!(
            "Lines read for each {}",
            length_said((whole / BARS as i64 / 1000).max(1))
        ),
        unread: limit
            .filter(|limit| *limit > from)
            .map(|limit| format!("Not read yet before {}", at(limit, clock, seconds))),
        bars,
    }
}

/// The sign of a severity, and the colour when it is one to look at.
pub fn sign(severity: Severity) -> (IconName, Option<Tone>) {
    match severity {
        Severity::Default => (IconName::Minus, None),
        Severity::Debug => (IconName::Terminal, None),
        Severity::Info | Severity::Notice => (IconName::Info, None),
        Severity::Warning => (IconName::TriangleAlert, Some(Tone::Warning)),
        Severity::Error => (IconName::CircleX, Some(Tone::Danger)),
        Severity::Critical | Severity::Alert | Severity::Emergency => (IconName::CircleSlash, Some(Tone::Danger)),
    }
}

/// The time of day to the millisecond: lines of one request are that close.
pub fn time_of_day(t: OffsetDateTime, zone: UtcOffset) -> String {
    clock(t.to_offset(zone), Upto::Milli)
}

/// What a line has in a field, as it is written: nothing when it has no such field.
pub fn value_at(line: &Line, path: &str) -> String {
    let mut value = &line.raw;
    for step in query::steps(path) {
        value = &value[step.as_str()];
    }
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

impl Memory {
    /// How high a row of the list is.
    /// At the standard density: the list draws it as the chosen one asks.
    pub fn line(&self) -> Rems {
        match (self.wrap, self.close) {
            (false, false) => height::ROW,
            (false, true) => height::CLOSE_ROW,
            (true, false) => height::WRAPPED_ROW,
            (true, true) => height::CLOSE_WRAPPED_ROW,
        }
    }
}

/// The added columns that say something: one that is empty in all lines read hides itself.
/// Before anything was read, nothing is known and all of them stand.
pub fn telling(added: &[String], lines: &[Line]) -> Vec<String> {
    let says = |path: &String| lines.is_empty() || lines.iter().any(|l| !value_at(l, path).is_empty());
    added.iter().filter(|path| says(path)).cloned().collect()
}

/// What is counted over all lines read. There can be a hundred thousand of them, so each is
/// counted once and not for every frame.
#[derive(Default)]
pub struct Tally {
    pub chart: OnceCell<Chart>,
    /// With the search they were counted for.
    pub counts: RefCell<Option<(String, Rc<Vec<Counts>>)>>,
}

/// So many fields at most are offered as columns.
const OFFERED: usize = 12;

/// What the View menu offers as columns: those there are, then the fields seen most in the lines
/// read. With each, whether it is a column now.
pub fn column_choices(added: &[String], lines: &[Line]) -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = added.iter().map(|path| (path.clone(), true)).collect();
    let seen = super::offers::columns(lines);
    let new = seen.into_iter().filter(|path| !added.contains(path));
    all.extend(new.take(OFFERED.saturating_sub(added.len())).map(|path| (path, false)));
    all
}

/// The words that the search looks for, to mark them where they were found. What it leaves out
/// is not among them, and neither is a level or a number.
pub fn marks(search: &str) -> Vec<String> {
    fn walk(tree: &Tree, found: &mut Vec<String>) {
        match tree {
            Tree::And(all) | Tree::Or(all) => all.iter().for_each(|t| walk(t, found)),
            Tree::Group(inner) => walk(inner, found),
            Tree::Text { value, .. } => found.push(value.clone()),
            Tree::Compare {
                left: Left::Field(field),
                op: Op::Has | Op::Is,
                value: Want::One { value, .. },
                // A filter on the source or its kind holds for every row: nothing to point out.
            } if field != "severity" && !field.starts_with("resource.") => found.push(value.clone()),
            _ => {}
        }
    }
    let mut found = vec![];
    if let Ok(tree) = query::parse(search) {
        walk(&tree, &mut found);
    }
    // One letter or one digit stands everywhere.
    found.retain(|word| word.chars().count() > 1);
    found.dedup();
    found
}

/// What a right click on a line offers, after copying the line itself.
pub const ROW_ACTS: [(&str, &str); 6] = [
    ("copy-message", "Copy message"),
    ("copy-json", "Copy JSON"),
    ("copy-link", "Copy link"),
    ("only-source", "Show only its source"),
    ("hide-source", "Hide its source"),
    ("around", "Show around it"),
];

fn row_acts() -> Vec<Act> {
    let icon = |id: &str| match id {
        "copy-link" => IconName::Link,
        "only-source" => IconName::ListFilter,
        "hide-source" => IconName::EyeOff,
        "around" => IconName::ArrowUpDown,
        _ => IconName::Copy,
    };
    let act = |(id, label): &(&'static str, &'static str)| Act {
        id,
        label,
        icon: icon(id),
    };
    ROW_ACTS.iter().map(act).collect()
}

/// "+11 lines": how much of a message stands below its first line.
pub fn more_lines(more: usize) -> String {
    format!("+{}", plural(more as i128, "line", "lines"))
}

/// The columns of the list: the four of every line, then the fields that the user added.
pub fn columns(added: &[String]) -> Vec<Head> {
    let mut all = heads(&HEADS);
    // The message is what one reads.
    all[3].share = 5.;
    all[3].rest = true;
    all.extend(added.iter().map(|path| Head {
        name: path.clone().into(),
        number: false,
        share: 1.,
        rest: false,
        private: false,
    }));
    all
}

/// So many lines of a message stand in a row that wraps.
const WRAPPED: usize = 3;

pub fn row(line: &Line, zones: &Zones, added: &[String], wrap: bool) -> Row {
    let zone = zones.shown;
    if line.is_note() {
        return note_row(line, zones, added.len());
    }
    let (icon, tone) = sign(line.severity);
    // Enter and a double click show the line in full. The first cell is the name of the line.
    let severity = Item::text(line.severity.word())
        .opens()
        .icon(icon)
        .ordered(line.severity as u8 as f64);
    let time = match line.time {
        Some(t) => {
            let millis = t.unix_timestamp_nanos() as f64 / 1e6;
            Item::number(millis, time_of_day(t, zone)).exact(time_told(line, zones).unwrap_or_default())
        }
        None => Item::text(""),
    };
    let message = match line.more {
        0 => Item::code(line.message.clone()),
        more => {
            let whole = line.whole();
            // A row that wraps has room for some of the lines below the first.
            let below = if wrap { more.min(WRAPPED - 1) } else { 0 };
            let shown = match below {
                0 => line.message.clone(),
                _ => whole.lines().take(below + 1).collect::<Vec<_>>().join("\n"),
            };
            let message = Item::code(shown).exact(whole);
            match more - below {
                0 => message,
                left => message.tail(more_lines(left)),
            }
        }
    };
    let mut items = vec![
        tone.map_or(severity.clone(), |tone| severity.tone(tone)),
        time,
        Item::text(line.source.clone()),
        message,
    ];
    items.extend(added.iter().map(|path| Item::code(value_at(line, path))));
    Row {
        id: line.key.clone(),
        items,
        acts: row_acts(),
    }
}

/// What the app says between the lines: it is no line of the log, and it can't be opened.
fn note_row(note: &Line, zones: &Zones, added: usize) -> Row {
    let word = Item::text("Left out").icon(IconName::TriangleAlert).tone(Tone::Warning);
    let time = note.time.map_or(Item::text(""), |t| {
        let millis = t.unix_timestamp_nanos() as f64 / 1e6;
        Item::number(millis, time_of_day(t, zones.shown))
    });
    let mut items = vec![word, time, Item::text(""), Item::text(note.message.clone())];
    items.extend((0..added).map(|_| Item::text("")));
    Row {
        id: note.key.clone(),
        items,
        acts: vec![],
    }
}

/// "Error at 13:42:07.120": what the panel is called.
pub fn title(line: &Line, zone: UtcOffset) -> String {
    match line.time {
        Some(t) => format!("{} at {}", line.severity.word(), time_of_day(t, zone)),
        None => line.severity.word().to_string(),
    }
}

/// Why the list is not all there is, for a file that is read without this page beside it.
pub fn lacks(reading: &Reading, clock: Clock) -> Option<String> {
    match reading.phase() {
        _ if reading.complete() => None,
        Phase::More => Some("Older lines in this time were not read.".into()),
        Phase::Mistake(_) => Some("The search could not be read, so these lines are from the search before it.".into()),
        Phase::Asking => Some("The lines were still being read.".into()),
        _ => reading.missing(clock, false),
    }
}

/// The lines as a CSV file, with the times as Google wrote them.
pub fn csv<'a>(lines: impl IntoIterator<Item = &'a Line>, missing: Option<&str>) -> String {
    let cells = |line: &Line| {
        vec![
            line.stamp().to_string(),
            line.severity.word().to_uppercase(),
            line.source.clone(),
            line.whole(),
        ]
    };
    table(
        &["Time", "Severity", "Source", "Message"],
        lines.into_iter().map(cells),
        missing,
    )
}

/// One condition of the search, as a chip shows it and as the search writes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chip {
    pub label: String,
    pub text: String,
}

/// A note in a search, after two dashes. Chips can't show one, so a search with one stays text.
fn has_note(search: &str) -> bool {
    let (mut quoted, mut before) = (false, ' ');
    let mut letters = search.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '\\' if quoted => {
                letters.next();
            }
            '"' => quoted = !quoted,
            '-' if !quoted && before.is_whitespace() && letters.peek() == Some(&'-') => return true,
            _ => {}
        }
        before = c;
    }
    false
}

/// What a condition means, in plain words. `None` for one that is clearest as it is written.
fn plain(tree: &Tree) -> Option<String> {
    use query::{Left, Op, Want};
    if let Some((name, _)) = bands().into_iter().skip(1).find(|(_, band)| band == tree) {
        return Some(name.to_string());
    }
    if let Some(class) = (1..6).find(|c| Facet::Status.option(&c.to_string()) == *tree) {
        return Some(format!("Status {class}xx"));
    }
    match tree {
        // Several boxes of one group.
        Tree::Group(inner) => {
            let Tree::Or(sides) = &**inner else { return None };
            let said: Option<Vec<_>> = sides.iter().map(plain).collect();
            Some(said?.join(" or "))
        }
        Tree::Text { value, .. } => Some(format!("\"{value}\"")),
        Tree::Not(part) => match &**part {
            Tree::Text { value, .. } => Some(format!("Not \"{value}\"")),
            is => plain(is)?
                .strip_prefix("Source: ")
                .map(|name| format!("Not from {name}")),
        },
        Tree::Compare {
            left: Left::Field(field),
            op,
            value: Want::One { value, .. },
        } => match (field.as_str(), op) {
            ("severity", Op::AtLeast) => {
                let floor = Floor::ALL.into_iter().find(|f| f.level() == Some(value.as_str()))?;
                Some(format!("{} and worse", floor.word()))
            }
            (field, Op::Is) if entry::names_source(field) => Some(format!("Source: {value}")),
            _ => None,
        },
        _ => None,
    }
}

/// The search as chips. `None` when it can't be read, or when it is more than conditions that all
/// must hold: such a search stays text, and so nothing of it is lost.
pub fn chips(search: &str) -> Option<Vec<Chip>> {
    let tree = query::parse(search).ok().filter(|_| !has_note(search))?;
    let chip = |c: query::Chip| Chip {
        label: plain(&c.tree).unwrap_or_else(|| c.text.clone()),
        text: c.text,
    };
    Some(query::chips(&tree)?.into_iter().map(chip).collect())
}

/// A search as text, and where in it each chip stands.
pub type Spans = (String, Vec<(Range<usize>, Chip)>);

/// The search as the field writes it when it shows chips: one space between two conditions, and
/// where in that text each chip stands, counted in bytes.
pub fn spans(search: &str) -> Option<Spans> {
    let (mut text, mut all) = (String::new(), vec![]);
    for chip in chips(search)? {
        if !text.is_empty() {
            text.push(' ');
        }
        let start = text.len();
        text.push_str(&chip.text);
        all.push((start..text.len(), chip));
    }
    Some((text, all))
}

/// The search without the part that one chip wrote.
pub fn without(search: &str, part: Range<usize>) -> String {
    let before = search.get(..part.start).unwrap_or(search).trim_end();
    let after = search.get(part.end..).unwrap_or_default().trim_start();
    format!("{before} {after}").trim().to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn errors_alone_take_the_place_of_ticked_boxes_and_give_them_back() {
        let before = super::severity_boxes("severity=WARNING deadline");
        let errors = super::Floor::Errors.write("severity=WARNING deadline").unwrap();
        assert_eq!(errors, "severity>=ERROR deadline");
        let back = super::with_severity_boxes(&errors, &before).unwrap();
        assert_eq!(back, "deadline severity=WARNING");
    }

    use super::*;
    use serde_json::json;
    use time::macros::datetime;

    #[test]
    fn two_sources_with_one_name_also_say_what_kind_they_are() {
        let seen = [
            ("resource.labels.service_name".to_string(), "shop-front".to_string()),
            ("resource.labels.job_name".to_string(), "shop-front".to_string()),
            ("resource.labels.service_name".to_string(), "checkout-api".to_string()),
        ];
        let mut labels: Vec<_> = sources(&seen, &[], "").iter().map(Source::label).collect();
        labels.sort();
        assert_eq!(labels, ["checkout-api", "shop-front (job)", "shop-front (service)"]);
    }

    const NOW: OffsetDateTime = datetime!(2026-12-28 14:00 UTC);

    fn zones(shown: UtcOffset) -> Zones {
        Zones {
            now: NOW,
            shown,
            local: UtcOffset::from_hms(2, 0, 0).unwrap(),
        }
    }

    fn at_minute(ago: f64, severity: &str) -> Line {
        let t = NOW - time::Duration::seconds_f64(ago * 60.);
        let stamp = t.format(&time::format_description::well_known::Rfc3339).unwrap();
        Line::read(json!({"insertId": format!("{ago}{severity}"), "timestamp": stamp, "severity": severity}))
    }

    fn page(lines: Vec<Line>, next: Option<&str>) -> Result<cloud_core::logging::read::Page, cloud_core::CloudError> {
        Ok(cloud_core::logging::read::Page {
            lines,
            next: next.map(str::to_string),
        })
    }

    #[test]
    fn thousands_of_paths_give_ten_boxes_and_the_ticked_one() {
        let get = |i: usize, path: String| {
            let url = format!("https://shop.example{path}?x=1");
            Line::read(json!({"insertId": format!("p{i}"), "httpRequest": {"requestUrl": url}}))
        };
        let mut lines: Vec<_> = (0..5000).map(|i| get(i, format!("/item/{i:04}"))).collect();
        lines.extend((5000..5003).map(|i| get(i, "/cart".into())));
        let mut seen = Vec::new();
        see_values(&mut seen, &lines);
        see_values(&mut seen, &lines);
        assert_eq!(seen.len(), 5001, "a value is listed once");

        let search = "httpRequest.requestUrl:\"/item/4999\"";
        let groups = counts(&lines, &[], &seen, search);
        let paths = &groups.iter().find(|g| g.name == "Path").unwrap().rows;
        let labels: Vec<_> = paths.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels.len(), PATHS + 1, "{labels:?}");
        assert_eq!((labels[0], paths[0].found, labels[1]), ("/cart", 3, "/item/0000"));
        let ticked: Vec<_> = paths.iter().filter(|r| r.on).map(|r| r.label.as_str()).collect();
        assert_eq!(ticked, ["/item/4999"]);
        let written = paths[0].write.as_deref().unwrap();
        assert!(written.contains("/item/4999") && written.contains("/cart"), "{written}");
    }

    #[test]
    fn the_chart_counts_the_lines_read_by_severity_and_names_what_was_not_read() {
        let ask = cloud_core::logging::read::Ask::default();
        let mut reading = Reading::new(ask, NOW);
        let lines = vec![
            at_minute(0.5, "ERROR"),
            at_minute(0.6, "CRITICAL"),
            at_minute(0.7, "WARNING"),
            at_minute(0.8, "INFO"),
            at_minute(0.9, "DEBUG"),
            at_minute(20.5, "INFO"),
        ];
        reading.place(page(lines, Some("next")), NOW);
        let clock = (NOW, UtcOffset::from_hms(2, 0, 0).unwrap());
        let chart = chart(&reading, clock);
        assert_eq!(chart.bars.len(), BARS);
        assert_eq!((chart.from.as_str(), chart.to.as_str()), ("15:00", "16:00"));
        assert_eq!(chart.said, "Lines read for each 1 min");
        assert_eq!(chart.most, 5);
        let last = &chart.bars[59];
        assert_eq!(last.found, [2, 1, 2], "errors and worse, warnings, the rest");
        assert_eq!(last.said, "15:59 to 16:00: 5 lines read, 2 errors, 1 warning");
        assert_eq!(chart.bars[39].said, "15:39 to 15:40: 1 line read");
        assert_eq!(chart.bars[45].said, "15:45 to 15:46: 0 lines read");
        // The oldest line that was read is of 15:39:30. Before its stretch nothing was read.
        assert_eq!(chart.unread.as_deref(), Some("Not read yet before 15:39"));
        let unread: Vec<_> = chart.bars.iter().map(|b| b.unread).collect();
        assert!(
            unread[..39].iter().all(|u| *u) && unread[39..].iter().all(|u| !*u),
            "{unread:?}"
        );
        assert_eq!(chart.bars[0].said, "15:00 to 15:01: not read yet");
        // Read to the end: nothing is left out.
        reading.older();
        reading.place(page(vec![at_minute(50.5, "INFO")], None), NOW);
        let whole = super::chart(&reading, (NOW, UtcOffset::UTC));
        assert_eq!(whole.unread, None);
        assert!(whole.bars.iter().all(|b| !b.unread));
        assert_eq!(whole.bars[9].said, "13:09 to 13:10: 1 line read");
        assert_eq!((whole.from.as_str(), whole.to.as_str()), ("13:00 UTC", "14:00 UTC"));
        let total: usize = whole.bars.iter().flat_map(|b| b.found).sum();
        assert_eq!(total, reading.lines().len(), "every line is in one stretch");
    }

    #[test]
    fn short_stretches_have_seconds_and_long_ones_their_day() {
        use cloud_core::logging::read::{Ask, Span};
        let ask = |time| Ask {
            query: String::new(),
            time,
        };
        let short = chart(&Reading::new(ask(Time::Span(Span::Min5)), NOW), (NOW, UtcOffset::UTC));
        assert_eq!(short.said, "Lines read for each 5 s");
        // While the first answer is awaited the foot says that it reads, and nothing is hatched.
        assert_eq!(short.bars[59].said, "13:59:55 to 14:00:00: 0 lines read");
        assert_eq!(short.unread, None);
        let long = chart(&Reading::new(ask(Time::Span(Span::Day7)), NOW), (NOW, UtcOffset::UTC));
        assert_eq!(long.said, "Lines read for each 2 h 48 min");
        assert_eq!(long.from, "21 Dec 2026, 14:00 UTC");
        assert_eq!(long.to, "14:00 UTC");
    }

    #[test]
    fn pointing_at_a_time_shows_local_utc_how_long_ago_and_the_text_of_google() {
        let line = Line::read(json!({"insertId": "a", "timestamp": "2026-12-28T13:42:07.120456Z", "severity": "INFO"}));
        assert_eq!(
            time_told(&line, &zones(UtcOffset::UTC)).unwrap(),
            "Local: 28 Dec 2026, 15:42:07 UTC+02:00\nUTC: 28 Dec 2026, 13:42:07 UTC+00:00\n17 minutes ago\nAs Google sent it: 2026-12-28T13:42:07.120456Z"
        );
        assert_eq!(time_of_day(line.time.unwrap(), UtcOffset::UTC), "13:42:07.120");
        // The time of the zone that was chosen, with thousandths.
        let local = row(&line, &zones(UtcOffset::from_hms(2, 0, 0).unwrap()), &[], false);
        assert!(local.matches("15:42:07.120"));
        assert!(!row(&line, &zones(UtcOffset::UTC), &[], false).matches("15:42:07.120"));
    }

    #[test]
    fn a_mistake_is_said_with_its_place() {
        assert_eq!(
            mistake_said("severity>=", "A value must stand here.", 10, true),
            "The search can't be read after \"severity>=\": A value must stand here. The lines are from the search before it."
        );
        let bracket = mistake_said(" deadline ) timeout", "This bracket closes nothing.", 9, true);
        assert!(
            bracket.starts_with("The search can't be read at \")\": This bracket closes nothing. "),
            "{bracket}"
        );
        assert!(mistake_said("", "The query stops too early.", 0, true).starts_with("The search can't be read: The"));
        assert!(mistake_said("(", "Never closed.", 0, false).ends_with("Never closed."));
    }

    #[test]
    fn the_filter_column_counts_what_was_read_and_a_row_is_taken_back_by_a_second_click() {
        let line = |i: usize, kind: &str, log: &str, severity: &str| {
            Line::read(
                json!({"insertId": format!("{kind}{i}"), "timestamp": "2026-12-28T13:42:07.120Z",
                "severity": severity, "logName": format!("projects/northwind-prod-4481/logs/{log}"),
                "resource": {"type": kind, "labels": {}}}),
            )
        };
        // The rarer ones are read first: the rows are ordered by how many lines they have.
        let mut lines = vec![line(9, "k8s_container", "stderr", "ERROR")];
        lines.extend((0..3).map(|i| line(i, "cloud_run_revision", "stdout", "INFO")));
        let mut request = line(5, "cloud_run_revision", "requests", "WARNING");
        request.raw["httpRequest"] = json!({"status": 503, "requestMethod": "GET",
            "requestUrl": "https://shop.northwind.example/orders?page=2"});
        lines.push(request);
        let mut seen = vec![];
        see_values(&mut seen, &lines);
        see_values(&mut seen, &lines);
        let all = counts(&lines, &[], &seen, "");
        let names: Vec<_> = all.iter().map(|g| g.name).collect();
        let expected = ["Severity", "Resource type", "Log name", "Status", "Method", "Path"];
        assert_eq!(names, expected, "no source was seen, so no group for it");
        let said = |g: &Counts| g.rows.iter().map(|r| r.said.clone()).collect::<Vec<_>>();
        assert_eq!(
            said(&all[0]),
            [
                "Severity Error and worse: 1 line read",
                "Severity Warning: 1 line read",
                "Severity Info: 3 lines read",
                "Severity Debug: 0 lines read"
            ]
        );
        assert_eq!(
            said(&all[1]),
            [
                "Resource type cloud_run_revision: 4 lines read",
                "Resource type k8s_container: 1 line read"
            ]
        );
        assert_eq!(said(&all[3]), ["Status 5xx: 1 line read"]);
        assert_eq!(
            said(&all[5]),
            ["Path /orders: 1 line read"],
            "without what is asked of it"
        );
        assert!(all.iter().all(|g| g.rows.iter().all(|r| !r.on)));

        let after = |search: &str, group: usize, row: usize| {
            counts(&lines, &[], &seen, search)[group].rows[row]
                .write
                .clone()
                .unwrap()
        };
        // From the worst down, the boxes say "this level and worse".
        assert_eq!(after("", 0, 0), "severity>=ERROR");
        assert_eq!(after("severity>=ERROR", 0, 1), "severity>=WARNING");
        assert_eq!(after("severity>=WARNING", 0, 2), "severity>=INFO");
        assert_eq!(after("severity>=WARNING", 0, 0), "severity=WARNING");
        assert_eq!(after("severity=WARNING", 0, 1), "");
        assert_eq!(after("", 0, 3), "severity<INFO");
        let both = after("severity<INFO", 0, 0);
        assert_eq!(both, "(severity>=ERROR OR severity<INFO)");
        assert!(counts(&lines, &[], &seen, &both)[0].rows[0].on);
        assert_eq!(
            after("severity>=INFO", 0, 3),
            "(severity>=ERROR OR severity=WARNING OR (severity>=INFO AND severity<WARNING) OR severity<INFO)"
        );

        let pods = after("", 1, 1);
        assert_eq!(pods, "resource.type=\"k8s_container\"");
        let two = after(&pods, 1, 0);
        assert_eq!(
            two,
            "(resource.type=\"k8s_container\" OR resource.type=\"cloud_run_revision\")"
        );
        let ticked = counts(&lines, &[], &seen, &two);
        assert!(ticked[1].rows.iter().all(|r| r.on));
        assert_eq!(after(&two, 1, 0), pods, "the other stays");
        assert_eq!(after("", 3, 0), "(httpRequest.status>=500 AND httpRequest.status<600)");
        assert_eq!(after("", 4, 0), "httpRequest.requestMethod=GET");
        assert_eq!(after("", 5, 0), "httpRequest.requestUrl:\"/orders\"");
        assert_eq!(
            after("", 2, 2),
            "logName=\"projects/northwind-prod-4481/logs/stderr\"",
            "the whole name is asked for"
        );
        // A search that can't be read is not written over.
        let unread = counts(&lines, &[], &seen, "severity>=");
        assert!(unread.iter().all(|g| g.rows.iter().all(|r| r.write.is_none())));
        let said = |search: &str| chips(search).unwrap().into_iter().map(|c| c.label).collect::<Vec<_>>();
        assert_eq!(said("severity=WARNING"), ["Warning"]);
        assert_eq!(
            said("(httpRequest.status>=500 AND httpRequest.status<600)"),
            ["Status 5xx"]
        );
        assert_eq!(
            said("(severity>=ERROR OR severity<INFO)"),
            ["Errors and worse or Debug"]
        );
    }

    fn from(service: &str, n: usize) -> Vec<Line> {
        let line = |i| {
            Line::read(
                json!({"insertId": format!("{service}{i}"), "timestamp": "2026-12-28T13:42:07.120Z",
                "resource": {"type": "cloud_run_revision", "labels": {"service_name": service}}}),
            )
        };
        (0..n).map(line).collect()
    }

    #[test]
    fn the_source_menu_counts_keeps_one_alone_and_hides() {
        use Keep::{Hidden, Only};
        let mut lines = from("checkout-api", 2);
        lines.extend(from("shop-front", 3));
        let mut seen = vec![];
        see(&mut seen, &lines);
        see(&mut seen, &lines);
        assert_eq!(seen.len(), 2, "a source is listed once");
        let all = sources(&seen, &lines, "");
        let told: Vec<_> = all.iter().map(Source::said).collect();
        assert_eq!(told, ["shop-front: 3 lines read", "checkout-api: 2 lines read"]);
        assert_eq!(named(&all, " CHECK ").len(), 1);
        assert_eq!(named(&all, "").len(), 2);
        let capital = from("Report-Builder", 1);
        let mut big = vec![];
        see(&mut big, &capital);
        assert_eq!(
            named(&sources(&big, &capital, ""), "report").len(),
            1,
            "the case of a name doesn't count"
        );

        let only = keep_source("timeout", &all, &all[1], Only).unwrap();
        assert_eq!(only, "timeout resource.labels.service_name=\"checkout-api\"");
        // The lines of the other source are gone, and it is still in the menu.
        let mute = sources(&seen, &lines[..2], "deadline");
        assert!(!mute[1].counted, "a search read no line of it: not a zero");
        assert_eq!(
            marks("resource.labels.service_name=\"checkout-api\" deadline"),
            ["deadline"]
        );
        let all = sources(&seen, &lines[..2], &only);
        assert_eq!(
            (&*all[0].name(), all[0].kept, all[1].found),
            ("checkout-api", Some(Only), 0)
        );
        let other = keep_source(&only, &all, &all[1], Only).unwrap();
        assert_eq!(
            other, "timeout resource.labels.service_name=\"shop-front\"",
            "one source alone"
        );
        assert_eq!(
            keep_source(&only, &all, &all[0], Only).unwrap(),
            "timeout",
            "pressed again"
        );
        let hidden = keep_source(&only, &all, &all[0], Hidden).unwrap();
        assert_eq!(hidden, "timeout -resource.labels.service_name=\"checkout-api\"");
        assert_eq!(
            keep_source("a OR", &all, &all[0], Only),
            None,
            "a search that can't be read stays"
        );
    }

    #[test]
    fn a_floor_is_the_nearest_that_leaves_nothing_of_the_search_out() {
        assert_eq!(Floor::of(""), Floor::All);
        assert_eq!(Floor::of("severity>=DEBUG"), Floor::All);
        assert_eq!(Floor::of("severity>=NOTICE x"), Floor::Info);
        assert_eq!(Floor::of("severity>=warning"), Floor::Warnings);
        assert_eq!(Floor::of("severity>=CRITICAL"), Floor::Errors);
        assert_eq!(Floor::of("severity>=ERROR OR x"), Floor::All);
        assert_eq!(
            Floor::Errors.write("x severity>=INFO").as_deref(),
            Some("severity>=ERROR x")
        );
        assert_eq!(Floor::All.write("x severity>=INFO").as_deref(), Some("x"));
        assert_eq!(Floor::Errors.write("x OR"), None);
    }

    fn line() -> Line {
        Line::read(json!({
            "insertId": "a1",
            "timestamp": "2026-12-28T13:42:07.120Z",
            "severity": "ERROR",
            "resource": {"type": "cloud_run_revision", "labels": {"service_name": "checkout-api"}},
            "textPayload": "DeadlineExceeded: no answer\n  at pay (pay.js:10)",
            "labels": {"tries": 3},
        }))
    }

    #[test]
    fn a_row_has_the_severity_as_icon_word_and_colour_and_the_time_to_the_millisecond() {
        let row = row(&line(), &zones(UtcOffset::UTC), &[], false);
        assert_eq!(row.id, "2026-12-28T13:42:07.120Z a1");
        assert!(row.items[0].stands_out(), "an error is to be looked at");
        assert!(row.matches("Error") && row.matches("13:42:07.120") && row.matches("checkout-api"));
        // The list has the first line, and the rest on pointing and in the copy.
        assert!(row.matches("at pay (pay.js:10)"));
        let quiet = Line::read(json!({"severity": "INFO", "textPayload": "fine"}));
        assert!(!super::row(&quiet, &zones(UtcOffset::UTC), &[], false).items[0].stands_out());
    }

    #[test]
    fn only_warnings_and_worse_are_coloured_and_the_text_stays_as_written() {
        const MIXED: &str = "GeT /Cart FAILED quietly";
        for (severity, coloured) in [
            ("DEFAULT", false),
            ("DEBUG", false),
            ("INFO", false),
            ("NOTICE", false),
            ("WARNING", true),
            ("ERROR", true),
            ("CRITICAL", true),
            ("ALERT", true),
            ("EMERGENCY", true),
        ] {
            let line = Line::read(json!({"severity": severity, "textPayload": MIXED}));
            let row = super::row(&line, &zones(UtcOffset::UTC), &[], false);
            // The severity alone may stand out: never the words of the log.
            let out: Vec<_> = row.items.iter().map(|i| i.tone.is_some()).collect();
            assert_eq!(out[0], coloured, "{severity}");
            assert!(out[1..].iter().all(|o| !o), "{severity}: {out:?}");
            assert!(row.matches(MIXED), "{severity}");
        }
    }

    #[test]
    fn the_time_is_told_in_the_zone_of_the_reader() {
        let zone = UtcOffset::from_hms(2, 0, 0).unwrap();
        assert_eq!(
            time_of_day(datetime!(2026-12-28 23:59:59.007 UTC), zone),
            "01:59:59.007"
        );
        assert_eq!(title(&line(), zone), "Error at 15:42:07.120");
    }

    #[test]
    fn a_field_that_was_added_is_a_column_with_what_each_line_has_there() {
        let added = ["resource.labels.service_name".to_string(), "labels.tries".to_string()];
        let heads = columns(&added);
        let names: Vec<_> = heads.iter().map(|h| h.name.to_string()).collect();
        assert_eq!(
            names,
            [
                "Severity",
                "Time",
                "Source",
                "Message",
                "resource.labels.service_name",
                "labels.tries"
            ]
        );
        let row = row(&line(), &zones(UtcOffset::UTC), &added, false);
        let said: Vec<_> = row.items[4..].iter().map(|i| i.copied().to_string()).collect();
        assert_eq!(said, ["checkout-api", "3"]);
        // A line without the field has nothing there, and a name with dots in it is one step.
        assert_eq!(value_at(&line(), "labels.none.at_all"), "");
        let dotted = Line::read(serde_json::json!({"labels": {"run.googleapis.com/revision": "r-7"}}));
        assert_eq!(value_at(&dotted, "labels.\"run.googleapis.com/revision\""), "r-7");
    }

    #[test]
    fn a_file_has_the_whole_message_and_says_when_lines_are_missing() {
        let line = line();
        let whole = csv([&line], None);
        let lines: Vec<&str> = whole.lines().collect();
        assert_eq!(lines[0], "Time,Severity,Source,Message");
        assert!(
            lines[1].starts_with("2026-12-28T13:42:07.120Z,ERROR,checkout-api,"),
            "{}",
            lines[1]
        );
        assert!(whole.contains("at pay (pay.js:10)"));
        assert!(!whole.contains("Not complete"));
        let part = csv([&line], Some("Older lines in this time were not read."));
        assert!(
            part.trim_end()
                .ends_with("Not complete: Older lines in this time were not read."),
            "{part}"
        );
    }

    #[test]
    fn a_search_is_chips_with_plain_labels_when_nothing_would_be_lost() {
        let labels = |search: &str| chips(search).map(|all| all.into_iter().map(|c| c.label).collect::<Vec<_>>());
        let search = r#"severity>=ERROR resource.labels.service_name="checkout-api" deadline -"slow down" httpRequest.status>=500"#;
        let said = [
            "Errors and worse",
            "Source: checkout-api",
            "\"deadline\"",
            "Not \"slow down\"",
            "httpRequest.status>=500",
        ];
        assert_eq!(labels(search), Some(said.map(String::from).to_vec()));
        assert_eq!(
            labels(r#"-resource.labels.job_name="nightly-export""#),
            Some(vec!["Not from nightly-export".into()])
        );
        assert_eq!(labels("severity>=WARNING"), Some(vec!["Warnings and worse".into()]));
        assert_eq!(
            labels("severity>=CRITICAL"),
            Some(vec!["severity>=CRITICAL".into()]),
            "no button means it"
        );
        assert_eq!(labels(""), Some(vec![]));
        // What the chips write is the search again.
        let texts: Vec<_> = chips(search).unwrap().into_iter().map(|c| c.text).collect();
        assert_eq!(texts.join(" "), search);

        // These stay text: chips would lose the brackets, the note, or can't read it.
        assert_eq!(chips("a AND (b OR -c)"), None);
        assert_eq!(chips("severity>=ERROR -- only the bad ones"), None);
        assert_eq!(chips("severity>="), None);
        assert!(chips(r#""a -- b""#).is_some(), "two dashes inside quotes are no note");
        assert!(chips("a--b").is_some(), "two dashes inside a word are no note");
    }

    #[test]
    fn chips_stand_at_their_places_in_the_text_and_one_is_cut_out_cleanly() {
        let (text, all) = spans("severity>=ERROR   deadline AND httpRequest.status>=500").unwrap();
        assert_eq!(text, "severity>=ERROR deadline httpRequest.status>=500");
        let places: Vec<_> = all
            .iter()
            .map(|(at, chip)| (&text[at.clone()], chip.label.as_str()))
            .collect();
        let stand = [
            ("severity>=ERROR", "Errors and worse"),
            ("deadline", "\"deadline\""),
            ("httpRequest.status>=500", "httpRequest.status>=500"),
        ];
        assert_eq!(places, stand);
        assert_eq!(spans(""), Some((String::new(), vec![])));
        assert_eq!(spans("a AND (b OR -c)"), None);

        assert_eq!(
            without(&text, all[1].0.clone()),
            "severity>=ERROR httpRequest.status>=500"
        );
        assert_eq!(without(&text, all[0].0.clone()), "deadline httpRequest.status>=500");
        assert_eq!(without(&text, all[2].0.clone()), "severity>=ERROR deadline");
        assert_eq!(without("deadline", 0..8), "");
    }
}

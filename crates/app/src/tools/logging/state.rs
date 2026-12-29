//! What the Logs tool remembers, and how a line is told in the list, the panel and a file. No drawing.

use crate::state::AppState;
use crate::ui::controls::Tone;
use crate::ui::listing::{Act, Head, Item, Row, heads};
use crate::ui::tokens::height;
use cloud_core::format::{ago, count, exact_time, plural};
use cloud_core::iam::file::table;
use cloud_core::logging::entry::{self, Line, Severity};
use cloud_core::logging::query::{self, Keep, Left, Op, Tree, Want};
use cloud_core::logging::read::{Clock, Phase, Reading, Time};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Rems};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::{OnceCell, RefCell};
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
        (format!("{}{worse}", self.word()), found)
    }

    /// What the button shows, and what it says: its name and how many of the lines read it means.
    /// Without lines it counts nothing: "0" would read as if Google had none.
    pub fn way(self, lines: &[Line]) -> (String, String) {
        let (name, found) = self.found(lines);
        if lines.is_empty() {
            let plus = if self == Self::All { "" } else { "+" };
            return (format!("{}{plus}", self.word()), name);
        }
        let said = match self {
            Self::All => lines_read(found),
            _ => format!("{} of {}", count(found as i128), lines_read(lines.len())),
        };
        (
            // A plus says on the button what the name says: that level and worse.
            format!(
                "{}{} {}",
                self.word(),
                if self == Self::All { "" } else { "+" },
                count(found as i128)
            ),
            format!("{name}: {said}"),
        )
    }

    /// The search with this level in place of the one it had.
    pub fn write(self, search: &str) -> Option<String> {
        let tree = query::parse(search).ok()?;
        Some(one_line(&query::with_floor(tree, self.level())))
    }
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
}

impl Source {
    /// As the list shows it. A log is named with its project before it.
    pub fn name(&self) -> &str {
        match self.field == "logName" {
            true => self.value.rsplit('/').next().unwrap_or_default(),
            false => &self.value,
        }
    }

    pub fn said(&self) -> String {
        match self.counted {
            true => format!("{}: {}", self.name(), lines_read(self.found)),
            false => self.name().to_string(),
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
    };
    let mut all: Vec<_> = seen.iter().zip(found).map(source).collect();
    // A search reads only the lines it matches: the others have no count, which is not zero.
    let narrowed = !search.trim().is_empty();
    for source in &mut all {
        source.counted = !narrowed || source.found > 0;
    }
    all.sort_by(|a, b| b.found.cmp(&a.found).then_with(|| a.name().cmp(b.name())));
    all
}

/// Those with this in their name, in any letter case.
pub fn named<'a>(all: &'a [Source], find: &str) -> Vec<&'a Source> {
    let find = find.trim().to_lowercase();
    all.iter().filter(|s| s.name().to_lowercase().contains(&find)).collect()
}

/// What the button of the menu says: what the search does with the sources.
pub fn source_word(all: &[Source]) -> String {
    let only = all.iter().find(|s| s.kept == Some(Keep::Only));
    let hidden = all.iter().filter(|s| s.kept == Some(Keep::Hidden)).count();
    match (only, hidden) {
        (Some(only), _) => format!("Source: {}", only.name()),
        (None, 0) => "Source".into(),
        (None, hidden) => format!("Source: {hidden} hidden"),
    }
}

/// The search with only this source, or without it. Pressing what holds already takes it back.
/// Only one source can be the only one.
pub fn keep_source(search: &str, all: &[Source], at: &Source, way: Keep) -> Option<String> {
    let mut tree = query::parse(search).ok()?;
    if way == Keep::Only {
        for other in all.iter().filter(|s| s.kept == Some(Keep::Only)) {
            tree = query::keep(tree, &other.field, &other.value, None);
        }
    }
    let way = (at.kept != Some(way)).then_some(way);
    Some(one_line(&query::keep(tree, &at.field, &at.value, way)))
}

/// What is wrong with a search and where: at the word that can't stand there, or after the last one
/// when something is missing.
pub fn mistake_said(search: &str, message: &str, at: usize) -> String {
    let search = search.trim();
    let (before, rest) = search.split_at_checked(at.min(search.len())).unwrap_or((search, ""));
    let here = rest.split_whitespace().next();
    let place = match (here, before.split_whitespace().last()) {
        (Some(word), _) => format!(" at \"{word}\""),
        (None, Some(word)) => format!(" after \"{word}\""),
        (None, None) => String::new(),
    };
    let message = message.trim_end_matches('.');
    format!("The search can't be read{place}: {message}. The lines are from the search before it.")
}

/// One row of the column of filters.
#[derive(Debug, Clone, PartialEq)]
pub struct Counted {
    pub label: String,
    pub found: usize,
    /// The search asks for only this.
    pub on: bool,
    /// The search after a click on the row: with only this, or without it when it is on. `None`
    /// while the search can't be read.
    pub write: Option<String>,
    pub said: String,
}

/// One group of the column of filters.
#[derive(Debug, Clone, PartialEq)]
pub struct Counts {
    pub name: &'static str,
    pub rows: Vec<Counted>,
}

/// The values that a field has in these lines, the most lines first.
fn values(lines: &[Line], search: &str, field: &str, pick: fn(&Line) -> Option<&str>) -> Vec<Source> {
    let mut seen = vec![];
    for value in lines.iter().filter_map(pick) {
        if !seen.iter().any(|(_, v)| v == value) {
            seen.push((field.to_string(), value.to_string()));
        }
    }
    let tree = query::parse(search).unwrap_or(Tree::All);
    let count = |(field, value): (String, String)| Source {
        found: lines.iter().filter(|l| pick(l) == Some(value.as_str())).count(),
        counted: true,
        kept: query::kept(&tree, &field, &value),
        field,
        value,
    };
    let mut all: Vec<_> = seen.into_iter().map(count).collect();
    all.sort_by(|a, b| b.found.cmp(&a.found).then_with(|| a.name().cmp(b.name())));
    all
}

fn counted(name: &'static str, all: &[Source], search: &str) -> Counts {
    let row = |source: &Source| {
        let label = source.name().to_string();
        Counted {
            said: format!("{name} {label}: {}", lines_read(source.found)),
            label,
            found: source.found,
            on: source.kept == Some(Keep::Only),
            write: keep_source(search, all, source, Keep::Only),
        }
    };
    Counts {
        name,
        rows: all.iter().map(row).collect(),
    }
}

/// The column of filters: what the lines read hold, with counts. A click on a row asks for only
/// that, and a second click takes it back. Groups without a row are left out.
pub fn counts(lines: &[Line], sources: &[Source], search: &str) -> Vec<Counts> {
    let now = Floor::of(search);
    let level = |floor: Floor| {
        let (label, found) = floor.found(lines);
        let next = if floor == now { Floor::All } else { floor };
        Counted {
            said: format!("Severity {label}: {}", lines_read(found)),
            label,
            found,
            on: floor == now,
            write: next.write(search),
        }
    };
    let levels = Counts {
        name: "Severity",
        rows: Floor::ALL
            .into_iter()
            .rev()
            .filter(|f| *f != Floor::All)
            .map(level)
            .collect(),
    };
    let kinds = values(lines, search, "resource.type", |l| l.raw["resource"]["type"].as_str());
    let logs = values(lines, search, "logName", |l| l.raw["logName"].as_str());
    let all = [
        levels,
        counted("Source", sources, search),
        counted("Resource type", &kinds, search),
        counted("Log name", &logs, search),
    ];
    all.into_iter().filter(|group| !group.rows.is_empty()).collect()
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
    /// The column of filters is open.
    pub filters: bool,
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
    match seconds {
        true => format!("{day}{:02}:{:02}:{:02}", local.hour(), local.minute(), local.second()),
        false => format!("{day}{:02}:{:02}", local.hour(), local.minute()),
    }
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
    let t = t.to_offset(zone);
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        t.hour(),
        t.minute(),
        t.second(),
        t.millisecond()
    )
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
    pub ways: OnceCell<[(Floor, (String, String)); 4]>,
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
    match tree {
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
    use super::*;
    use serde_json::json;
    use time::macros::datetime;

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
            mistake_said("severity>=", "A value must stand here.", 10),
            "The search can't be read after \"severity>=\": A value must stand here. The lines are from the search before it."
        );
        let bracket = mistake_said(" deadline ) timeout", "This bracket closes nothing.", 9);
        assert!(
            bracket.starts_with("The search can't be read at \")\": This bracket closes nothing. "),
            "{bracket}"
        );
        assert!(mistake_said("", "The query stops too early.", 0).starts_with("The search can't be read: The"));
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
        let all = counts(&lines, &[], "");
        let names: Vec<_> = all.iter().map(|g| g.name).collect();
        assert_eq!(
            names,
            ["Severity", "Resource type", "Log name"],
            "no source was seen, so no group for it"
        );
        let said = |g: &Counts| g.rows.iter().map(|r| r.said.clone()).collect::<Vec<_>>();
        assert_eq!(
            said(&all[0]),
            [
                "Severity Errors and worse: 1 line read",
                "Severity Warnings and worse: 1 line read",
                "Severity Info and worse: 4 lines read"
            ]
        );
        assert_eq!(
            said(&all[1]),
            [
                "Resource type cloud_run_revision: 3 lines read",
                "Resource type k8s_container: 1 line read"
            ]
        );
        assert_eq!(
            said(&all[2]),
            ["Log name stdout: 3 lines read", "Log name stderr: 1 line read"]
        );
        assert!(all.iter().all(|g| g.rows.iter().all(|r| !r.on)));

        let only = all[1].rows[1].write.clone().unwrap();
        assert_eq!(only, "resource.type=\"k8s_container\"");
        let log = all[2].rows[1].write.clone().unwrap();
        assert_eq!(
            log, "logName=\"projects/northwind-prod-4481/logs/stderr\"",
            "the whole name is asked for"
        );
        let errors = counts(&lines, &[], &only)[0].rows[0].write.clone().unwrap();
        assert_eq!(errors, "severity>=ERROR resource.type=\"k8s_container\"");
        let now = counts(&lines, &[], &errors);
        assert!(now[0].rows[0].on && now[1].rows[1].on && !now[1].rows[0].on);
        // Another value of the same field takes the place of the one before, and a second click takes it back.
        assert_eq!(
            now[1].rows[0].write.as_deref(),
            Some("severity>=ERROR resource.type=\"cloud_run_revision\"")
        );
        assert_eq!(now[1].rows[1].write.as_deref(), Some("severity>=ERROR"));
        assert_eq!(now[0].rows[0].write.as_deref(), Some("resource.type=\"k8s_container\""));
        // A search that can't be read is not written over.
        assert!(
            counts(&lines, &[], "severity>=")
                .iter()
                .all(|g| g.rows.iter().all(|r| r.write.is_none()))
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
        assert_eq!(source_word(&all), "Source");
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
            (all[0].name(), all[0].kept, all[1].found),
            ("checkout-api", Some(Only), 0)
        );
        assert_eq!(source_word(&all), "Source: checkout-api");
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
        assert_eq!(source_word(&sources(&seen, &lines, &hidden)), "Source: 1 hidden");
        assert_eq!(
            keep_source("a OR", &all, &all[0], Only),
            None,
            "a search that can't be read stays"
        );
    }

    #[test]
    fn a_severity_button_is_the_nearest_that_leaves_nothing_of_the_search_out() {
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
        let lines = [line()];
        assert_eq!(
            Floor::Errors.way(&lines),
            ("Errors+ 1".into(), "Errors and worse: 1 of 1 line read".into())
        );
        assert_eq!(Floor::Info.way(&from("a", 2)).1, "Info and worse: 0 of 2 lines read");
        assert_eq!(Floor::All.way(&lines), ("All 1".into(), "All: 1 line read".into()));
        assert_eq!(Floor::All.way(&[]), ("All".into(), "All".into()), "no count of nothing");
        assert_eq!(Floor::Errors.way(&[]), ("Errors+".into(), "Errors and worse".into()));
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

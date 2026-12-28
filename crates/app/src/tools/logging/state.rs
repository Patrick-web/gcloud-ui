//! What the Logs tool remembers, and how a line is told in the list, the panel and a file. No drawing.

use crate::state::AppState;
use crate::ui::controls::Tone;
use crate::ui::fact_list::{FactGroup, FactLine};
use crate::ui::listing::{Item, Row};
use cloud_core::format::{count, exact_time};
use cloud_core::iam::file::table;
use cloud_core::logging::entry::{self, Line, Severity};
use cloud_core::logging::query::{self, Keep, Tree};
use cloud_core::logging::read::{Clock, Phase, Reading, Span};
use gpui_kit::App;
use gpui_kit::assets::IconName;
use serde::{Deserialize, Serialize};
use serde_json::Value;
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

    /// What the button shows, and what it says: its name and how many of the lines read it means.
    /// Without lines it counts nothing: "0" would read as if Google had none.
    pub fn way(self, lines: &[Line]) -> (String, String) {
        let worse = if self == Self::All { "" } else { " and worse" };
        let name = format!("{}{worse}", self.word());
        if lines.is_empty() {
            return (self.word().into(), name);
        }
        let found = lines.iter().filter(|l| l.severity >= self.least()).count();
        let said = match self {
            Self::All => lines_read(found),
            _ => format!("{} of {}", count(found as i128), lines_read(lines.len())),
        };
        (
            format!("{} {}", self.word(), count(found as i128)),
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
        format!("{}: {}", self.name(), lines_read(self.found))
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
    };
    let mut all: Vec<_> = seen.iter().zip(found).map(source).collect();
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

/// What is kept for a project between visits.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// How far back the list looks.
    pub span: String,
    /// How wide the panel was left.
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
        if memory == before {
            return;
        }
        let value = serde_json::to_value(&memory).unwrap_or_default();
        AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
    }

    pub fn span(&self) -> Span {
        Span::of(&self.span).unwrap_or_default()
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

pub fn row(line: &Line, zone: UtcOffset) -> Row {
    let (icon, tone) = sign(line.severity);
    // Enter and a double click show the line in full. The first cell is the name of the line.
    let severity = Item::text(line.severity.word())
        .opens()
        .icon(icon)
        .ordered(line.severity as u8 as f64);
    let time = match line.time {
        Some(t) => {
            let millis = t.unix_timestamp_nanos() as f64 / 1e6;
            Item::number(millis, time_of_day(t, zone)).exact(exact_time(t, zone))
        }
        None => Item::text(""),
    };
    let message = Item::code(line.message.clone());
    let message = match line.more {
        0 => message,
        _ => message.exact(line.whole()),
    };
    Row {
        id: line.key.clone(),
        items: vec![
            tone.map_or(severity.clone(), |tone| severity.tone(tone)),
            time,
            Item::text(line.source.clone()),
            message,
        ],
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

fn fact(name: impl Into<String>, value: impl Into<String>) -> FactLine {
    FactLine {
        name: name.into(),
        value: value.into(),
        ..FactLine::default()
    }
}

/// Every value of a line with the way to it, as it is written in a search: `resource.labels.zone`.
fn fields(at: &str, value: &Value, out: &mut Vec<FactLine>) {
    let below = |name: &str| match at.is_empty() {
        true => name.to_string(),
        false => format!("{at}.{name}"),
    };
    match value {
        Value::Object(all) => all.iter().for_each(|(name, v)| fields(&below(name), v, out)),
        Value::Array(all) => {
            let each = all.iter().enumerate();
            each.for_each(|(i, v)| fields(&format!("{at}[{i}]"), v, out));
        }
        Value::String(text) => out.push(FactLine {
            code: true,
            ..fact(at, text.clone())
        }),
        other => out.push(FactLine {
            code: true,
            ..fact(at, other.to_string())
        }),
    }
}

/// The line in full: what the list says, then every field.
pub fn facts(line: &Line, zone: UtcOffset) -> Vec<FactGroup> {
    let (_, tone) = sign(line.severity);
    let time = line.time.map(|t| FactLine {
        raw: Some(line.stamp().to_string()),
        ..fact("Time", exact_time(t, zone))
    });
    let mut top = vec![FactLine {
        tone,
        ..fact("Severity", line.severity.word())
    }];
    top.extend(time);
    top.push(fact("Source", line.source.clone()));
    top.push(FactLine {
        code: true,
        ..fact("Message", line.whole())
    });
    let mut all = vec![];
    fields("", &line.raw, &mut all);
    vec![("Line".to_string(), top), ("Fields".to_string(), all)]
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

/// The whole search: what the chips hold, and what is being written after them.
pub fn whole(held: &str, typed: &str) -> String {
    format!("{} {}", held.trim(), typed.trim()).trim().to_string()
}

/// The search without one of its chips, and what that chip wrote.
pub fn without(search: &str, at: usize) -> Option<(String, String)> {
    let mut all = chips(search)?;
    let gone = (at < all.len()).then(|| all.remove(at))?;
    let rest: Vec<_> = all.iter().map(|c| c.text.as_str()).collect();
    Some((rest.join(" "), gone.text))
}

/// Where a search is shown after it was asked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shown {
    /// All of it as chips.
    Chips,
    /// As text over several lines: chips can't show it.
    Text,
    /// As it stands: it can't be read, and the writer corrects it where it is.
    Same,
}

pub fn shown(search: &str) -> Shown {
    match (query::parse(search).is_ok(), chips(search).is_some()) {
        (false, _) => Shown::Same,
        (true, true) => Shown::Chips,
        (true, false) => Shown::Text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use time::macros::datetime;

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

        let only = keep_source("timeout", &all, &all[1], Only).unwrap();
        assert_eq!(only, "timeout resource.labels.service_name=\"checkout-api\"");
        // The lines of the other source are gone, and it is still in the menu.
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
            ("Errors 1".into(), "Errors and worse: 1 of 1 line read".into())
        );
        assert_eq!(Floor::Info.way(&from("a", 2)).1, "Info and worse: 0 of 2 lines read");
        assert_eq!(Floor::All.way(&lines), ("All 1".into(), "All: 1 line read".into()));
        assert_eq!(Floor::All.way(&[]), ("All".into(), "All".into()), "no count of nothing");
        assert_eq!(Floor::Errors.way(&[]), ("Errors".into(), "Errors and worse".into()));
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
        let row = row(&line(), UtcOffset::UTC);
        assert_eq!(row.id, "2026-12-28T13:42:07.120Z a1");
        assert!(row.items[0].stands_out(), "an error is to be looked at");
        assert!(row.matches("Error") && row.matches("13:42:07.120") && row.matches("checkout-api"));
        // The list has the first line, and the rest on pointing and in the copy.
        assert!(row.matches("at pay (pay.js:10)"));
        let quiet = Line::read(json!({"severity": "INFO", "textPayload": "fine"}));
        assert!(!super::row(&quiet, UtcOffset::UTC).items[0].stands_out());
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
    fn the_panel_has_every_field_with_the_way_to_it() {
        let groups = facts(&line(), UtcOffset::UTC);
        let said = |group: usize, name: &str| {
            let found = groups[group].1.iter().find(|f| f.name == name);
            found.map(|f| f.value.clone())
        };
        assert_eq!(said(0, "Severity").as_deref(), Some("Error"));
        assert_eq!(
            said(0, "Message").as_deref(),
            Some("DeadlineExceeded: no answer\n  at pay (pay.js:10)")
        );
        assert_eq!(said(1, "resource.labels.service_name").as_deref(), Some("checkout-api"));
        assert_eq!(said(1, "labels.tries").as_deref(), Some("3"));
        // The time is copied as Google wrote it, so it can go into a search.
        let time = groups[0].1.iter().find(|f| f.name == "Time").unwrap();
        assert_eq!(time.raw.as_deref(), Some("2026-12-28T13:42:07.120Z"));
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
        assert_eq!(shown("a AND (b OR -c)"), Shown::Text);
        assert_eq!(shown("severity>="), Shown::Same);
        assert_eq!(shown("deadline"), Shown::Chips);
    }

    #[test]
    fn a_chip_is_taken_out_and_the_rest_stays_as_written() {
        let search = r#"severity>=ERROR deadline httpRequest.status>=500"#;
        let rest = (
            "severity>=ERROR httpRequest.status>=500".to_string(),
            "deadline".to_string(),
        );
        assert_eq!(without(search, 1), Some(rest));
        assert_eq!(without("deadline", 0), Some((String::new(), "deadline".into())));
        assert_eq!(without(search, 3), None);
        assert_eq!(whole("severity>=ERROR", " deadline "), "severity>=ERROR deadline");
        assert_eq!(whole("", "deadline"), "deadline");
        assert_eq!(whole("severity>=ERROR", ""), "severity>=ERROR");
    }
}

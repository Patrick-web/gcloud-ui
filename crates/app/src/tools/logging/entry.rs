//! One line of the log in full: its fields in groups, its JSON in lines that fold, and the searches
//! for the lines that belong to it. Nothing here draws.

use super::state::{sign, time_of_day};
use crate::ui::fact_list::{FactGroup, FactLine};
use cloud_core::embedded;
use cloud_core::format::{bytes, count, exact_time, plural};
use cloud_core::logging::entry::Line;
use cloud_core::logging::query::quote;
use cloud_core::logging::read::stamp;
use serde_json::Value;
use std::collections::BTreeSet;
use time::{Duration, OffsetDateTime, UtcOffset};

/// What can be done with one value of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Only,
    Hide,
    Column,
    Copy,
    Path,
}

/// The same five in the menu of a field and of a value in the JSON, in this order.
pub const ACTS: [(Act, &str); 5] = [
    (Act::Only, "Show only"),
    (Act::Hide, "Hide"),
    (Act::Column, "Add as column"),
    (Act::Copy, "Copy"),
    (Act::Path, "Copy path"),
];

/// A part that is longer than this as JSON starts folded, and stands as one line among the fields.
pub const LARGE: usize = 2_000;
/// So many lines before and after are shown around a line.
pub const AROUND: usize = 20;
/// A request is looked for this long before and after its line.
const REQUEST: Duration = Duration::hours(1);
/// What came after a line is looked for this long.
const AFTER: Duration = Duration::minutes(10);

pub const LONE: &str = "Only this line carries the request id. Programs often write their lines without it.";
pub const NONE_AROUND: &str = "Nothing else was written in the hour before and the ten minutes after.";

/// One value and the way to it, as a search writes both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaf {
    /// `resource.labels.service_name`: without the place in a list, which a search can't say.
    pub path: String,
    pub value: String,
}

/// A step of a path. One with a dot or a slash in it stands in quotes.
fn step(name: &str) -> String {
    let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    match plain {
        true => name.to_string(),
        false => format!("\"{name}\""),
    }
}

fn below(at: &str, name: &str) -> String {
    match at.is_empty() {
        true => step(name),
        false => format!("{at}.{}", step(name)),
    }
}

/// A value as a search and the clipboard write it. A text stands without its quotes.
fn written(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The name of a field in plain words: "Service name" for `resource.labels.service_name`.
pub fn plain(path: &str) -> String {
    const KNOWN: [(&str, &str); 14] = [
        ("severity", "Severity"),
        ("timestamp", "Time"),
        ("receiveTimestamp", "Received by Google"),
        ("logName", "Log"),
        ("insertId", "Id of the line"),
        ("trace", "Request id"),
        ("spanId", "Step of the request"),
        ("resource.type", "Kind of resource"),
        ("httpRequest.status", "Status"),
        ("httpRequest.requestMethod", "Method"),
        ("httpRequest.requestUrl", "Address"),
        ("httpRequest.latency", "Took"),
        ("httpRequest.userAgent", "Browser or program"),
        ("httpRequest.remoteIp", "Asked from"),
    ];
    if let Some((_, name)) = KNOWN.iter().find(|(known, _)| *known == path) {
        return name.to_string();
    }
    let last = path.rsplit('.').next().unwrap_or(path).trim_matches('"');
    let last = last.rsplit('/').next().unwrap_or(last);
    let mut words = String::new();
    for c in last.chars() {
        match c {
            '_' | '-' => words.push(' '),
            c if c.is_uppercase() && !words.is_empty() && !words.ends_with(' ') => {
                words.push(' ');
                words.extend(c.to_lowercase());
            }
            c if words.is_empty() => words.extend(c.to_uppercase()),
            c => words.push(c),
        }
    }
    words
}

/// A column that can be chosen: its plain name first, then the field that it is.
pub fn column_name(path: &str) -> String {
    format!("{} · {path}", plain(path))
}

/// How much a part holds: "600 values · 39.1 KB".
fn holds(part: &Value) -> String {
    let n = match part {
        Value::Object(all) => plural(all.len() as i128, "field", "fields"),
        Value::Array(all) => plural(all.len() as i128, "value", "values"),
        _ => String::new(),
    };
    format!("{n} · {}", bytes(part.to_string().len() as u64))
}

/// A part that holds a large part is not large itself: only the smallest one is set aside.
fn large(part: &Value) -> bool {
    match part {
        Value::Object(all) => part.to_string().len() > LARGE && !all.values().any(large),
        Value::Array(_) => part.to_string().len() > LARGE,
        Value::String(text) => text.len() > LARGE,
        _ => false,
    }
}

/// The fields of a line, each with what its menu acts on. A field without one is a part too large
/// to show here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    pub groups: Vec<FactGroup>,
    /// One for every field, in the order of the groups.
    pub leaves: Vec<Option<Leaf>>,
}

const GROUPS: [&str; 6] = [
    "Message",
    "The line",
    "Where it came from",
    "The request",
    "Labels",
    "The payload",
];

fn group_of(path: &str) -> usize {
    let first = path.split('.').next().unwrap_or_default();
    match first {
        "resource" => 2,
        "httpRequest" | "trace" | "spanId" | "traceSampled" => 3,
        "labels" => 4,
        "jsonPayload" | "protoPayload" => 5,
        _ => 1,
    }
}

struct Walk {
    zone: UtcOffset,
    out: Vec<(usize, FactLine, Option<Leaf>)>,
}

impl Walk {
    fn menu() -> Vec<&'static str> {
        ACTS.iter().map(|(_, name)| *name).collect()
    }

    /// `at` is the way for a search, `place` says which of a list it is: " 2".
    fn walk(&mut self, at: &str, place: &str, value: &Value) {
        let name = format!("{}{place}", plain(at));
        let fact = |value: String| FactLine {
            name: name.clone(),
            value,
            note: Some(at.to_string()),
            help: Some(cloud_core::explain::log(at)),
            code: true,
            ..FactLine::default()
        };
        match value {
            part if large(part) => {
                let said = match part {
                    Value::String(text) => format!("A text of {}", bytes(text.len() as u64)),
                    part => holds(part),
                };
                let line = FactLine {
                    code: false,
                    raw: Some(written(part)),
                    way: Some(("Show it in the JSON", at.to_string())),
                    ..fact(said)
                };
                self.out.push((group_of(at), line, None));
            }
            Value::Object(all) => all.iter().for_each(|(name, v)| self.walk(&below(at, name), place, v)),
            Value::Array(all) => {
                let each = all.iter().enumerate();
                each.for_each(|(i, v)| self.walk(at, &format!(" {}", i + 1), v));
            }
            leaf => {
                let leaf = Leaf {
                    path: at.to_string(),
                    value: written(leaf),
                };
                let mut line = FactLine {
                    menu: Self::menu(),
                    ..fact(leaf.value.clone())
                };
                match at {
                    "severity" => {
                        let severity = cloud_core::logging::entry::Severity::read(value);
                        line.value = severity.word().to_string();
                        let (icon, tone) = sign(severity);
                        (line.sign, line.tone) = (tone.map(|_| icon), tone);
                        line.raw = Some(leaf.value.clone());
                        line.code = false;
                    }
                    "timestamp" | "receiveTimestamp" => {
                        if let Some(t) = cloud_core::format::parse_time(&leaf.value) {
                            line.value = exact_time(t, self.zone);
                            line.raw = Some(leaf.value.clone());
                            line.code = false;
                        }
                    }
                    _ => {}
                }
                self.out.push((group_of(at), line, Some(leaf)));
            }
        }
    }
}

/// The line in full: what it says with every line of it, then its fields in groups. Each field has
/// its plain name, and below its value the way to it as a search writes it.
pub fn facts(line: &Line, zone: UtcOffset) -> Shown {
    let mut walk = Walk { zone, out: vec![] };
    if let Value::Object(all) = &line.raw {
        // What a text line says stands on top, in full.
        let fields = all.iter().filter(|(name, _)| *name != "textPayload");
        fields.for_each(|(name, v)| walk.walk(&step(name), "", v));
    }
    let message = FactLine {
        name: "Message".into(),
        value: line.whole(),
        code: true,
        wide: true,
        ..FactLine::default()
    };
    walk.out.insert(0, (0, message, None));
    // The severity and the time first: they are what the list shows.
    let first = |path: &str| ["severity", "timestamp"].iter().position(|p| *p == path).unwrap_or(2);
    let rank = |(_, fact, _): &(usize, FactLine, Option<Leaf>)| first(fact.note.as_deref().unwrap_or_default());
    walk.out.sort_by_key(|part| (part.0, rank(part)));
    let mut shown = Shown::default();
    for (at, name) in GROUPS.iter().enumerate() {
        let of: Vec<_> = walk.out.iter().filter(|(group, _, _)| *group == at).collect();
        if of.is_empty() {
            continue;
        }
        shown.leaves.extend(of.iter().map(|(_, _, leaf)| leaf.clone()));
        let facts = of.into_iter().map(|(_, fact, _)| fact.clone()).collect();
        shown.groups.push((name.to_string(), facts));
    }
    shown
}

/// One line of the JSON of an entry.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonLine {
    pub depth: usize,
    /// The name before the value. A value of a list has none.
    pub key: Option<String>,
    /// The value, or the bracket of a part.
    pub text: String,
    /// For a part: whether what it holds is shown.
    pub open: Option<bool>,
    /// What a click on the value acts on.
    pub leaf: Option<Leaf>,
    /// Where it stands, to fold it and to find it.
    pub at: String,
    /// For a text with JSON in it: whether it is shown as it was written.
    pub original: Option<bool>,
    /// It was read out of a text, so a search can't ask for it.
    pub inside: bool,
}

impl JsonLine {
    /// All of the line in words.
    pub fn said(&self) -> String {
        match &self.key {
            Some(key) => format!("{key}: {}", self.text),
            None => self.text.clone(),
        }
    }
}

/// A part of a part: its place, the way to it, its name and what it holds.
type Inner<'a> = (String, String, Option<String>, &'a Value);

fn json_part(lines: &mut Vec<JsonLine>, turned: &BTreeSet<String>, part: (&str, &str, Option<String>), value: &Value) {
    let (at, path, key) = part;
    let depth = at.matches('/').count();
    let (start, end, inner): (_, _, Vec<Inner>) = match value {
        Value::Object(all) => {
            let each = all
                .iter()
                .map(|(name, v)| (format!("{at}/{name}"), below(path, name), Some(name.clone()), v));
            ("{", "}", each.collect())
        }
        Value::Array(all) => {
            let each = all.iter().enumerate();
            let each = each.map(|(i, v)| (format!("{at}/{i}"), path.to_string(), None, v));
            ("[", "]", each.collect())
        }
        leaf => {
            let found = leaf.as_str().and_then(embedded::find);
            let original = turned.contains(&format!("{at}#original"));
            let leaf_of = (!path.is_empty()).then(|| Leaf {
                path: path.to_string(),
                value: written(leaf),
            });
            let text = match &found {
                Some(found) if !original => match found.before {
                    "" => "JSON in a text".to_string(),
                    before => Value::from(before).to_string(),
                },
                _ => leaf.to_string(),
            };
            lines.push(JsonLine {
                depth,
                key,
                text,
                open: None,
                leaf: leaf_of,
                at: at.to_string(),
                original: found.is_some().then_some(original),
                inside: false,
            });
            if let Some(found) = found.filter(|_| !original) {
                let start = lines.len();
                let at = format!("{at}/json");
                json_part(lines, turned, (&at, path, None), &found.value);
                if !found.after.is_empty() {
                    let after = Value::from(found.after);
                    lines.push(JsonLine {
                        depth: depth + 1,
                        key: None,
                        text: after.to_string(),
                        open: None,
                        leaf: Some(Leaf {
                            path: path.to_string(),
                            value: found.after.to_string(),
                        }),
                        at: format!("{at}/after"),
                        original: None,
                        inside: true,
                    });
                }
                lines[start..].iter_mut().for_each(|l| l.inside = true);
            }
            return;
        }
    };
    // The whole entry is never folded: there would be nothing to see.
    let open = depth == 0 || (large(value) == turned.contains(at));
    let text = match open {
        true => start.to_string(),
        false => format!("{start} … {end}  {}", holds(value)),
    };
    lines.push(JsonLine {
        depth,
        key,
        text,
        open: Some(open),
        leaf: None,
        at: at.to_string(),
        original: None,
        inside: false,
    });
    if open {
        for (at, path, key, v) in &inner {
            json_part(lines, turned, (at, path, key.clone()), v);
        }
        lines.push(JsonLine {
            depth,
            key: None,
            text: end.to_string(),
            open: None,
            leaf: None,
            at: format!("{at}/end"),
            original: None,
            inside: false,
        });
    }
}

/// The entry as Google sent it, a line for each value. A very large part starts folded and says how
/// much it holds; `turned` are the parts that the user folded or opened.
pub fn json(raw: &Value, turned: &BTreeSet<String>) -> Vec<JsonLine> {
    let mut lines = vec![];
    json_part(&mut lines, turned, ("", "", None), raw);
    lines
}

/// Folds a part that is open, and opens one that is folded.
pub fn turn(turned: &mut BTreeSet<String>, at: &str) {
    if !turned.remove(at) {
        turned.insert(at.to_string());
    }
}

/// Where in the JSON the part with this way stands. It is opened, and so is what holds it.
pub fn json_place(raw: &Value, turned: &mut BTreeSet<String>, path: &str) -> Option<usize> {
    let find = |turned: &BTreeSet<String>| {
        let lines = json(raw, turned);
        let at = lines.iter().position(|l| below_path(raw, &l.at) == path)?;
        Some((at, lines[at].clone()))
    };
    let found = find(turned).or_else(|| {
        // The user folded what holds it.
        turned.clear();
        find(turned)
    });
    let (at, line) = found?;
    if line.open == Some(false) {
        turn(turned, &line.at);
    }
    Some(at)
}

/// The way of a search to a place in the JSON.
fn below_path(raw: &Value, at: &str) -> String {
    let (mut value, mut path) = (raw, String::new());
    for name in at.split('/').skip(1) {
        match value {
            Value::Object(all) => {
                path = below(&path, name);
                value = all.get(name).unwrap_or(&Value::Null);
            }
            Value::Array(all) => {
                value = name
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| all.get(i))
                    .unwrap_or(&Value::Null)
            }
            _ => {}
        }
    }
    path
}

/// The id of the request of a line, without the project before it.
pub fn request_id(line: &Line) -> Option<&str> {
    let trace = line.raw["trace"].as_str().filter(|t| !t.is_empty())?;
    Some(trace.rsplit('/').next().unwrap_or(trace))
}

fn between(from: OffsetDateTime, to: OffsetDateTime) -> String {
    format!("timestamp>=\"{}\"\ntimestamp<=\"{}\"", stamp(from), stamp(to))
}

/// The search for every line of the same request. Google writes the id with the project before it,
/// programs often write it alone: both are asked for.
pub fn request_search(line: &Line, project: &str) -> Option<String> {
    let (id, at) = (request_id(line)?, line.time?);
    let long = quote(&format!("projects/{project}/traces/{id}"));
    let both = format!("(trace={long} OR trace={})", quote(id));
    Some(format!("{both}\n{}", between(at - REQUEST, at + REQUEST)))
}

/// The searches for what was written before a line and after it: by the same source, or by all.
pub fn around_searches(line: &Line, all_sources: bool) -> Option<(String, String)> {
    let at = line.time?;
    let source = line.origin().filter(|_| !all_sources);
    let source = source.map(|(field, value)| format!("{field}={}\n", quote(value)));
    let source = source.unwrap_or_default();
    let before = format!("{source}{}", between(at - REQUEST, at));
    let after = format!("{source}{}", between(at, at + AFTER));
    Some((before, after))
}

/// The lines of a request in the order in which they were written, with the open one among them.
pub fn in_order(mut lines: Vec<Line>, open: &Line) -> Vec<Line> {
    if !lines.iter().any(|l| l.key == open.key) {
        lines.push(open.clone());
    }
    lines.sort_by(|a, b| a.time.cmp(&b.time).then_with(|| a.key.cmp(&b.key)));
    lines.dedup_by(|a, b| a.key == b.key);
    lines
}

/// The nearest lines before and after the open one, the oldest first and the open one in the
/// middle. Both come newest first, as Google answers.
pub fn middle(before: Vec<Line>, after: Vec<Line>, open: &Line) -> Vec<Line> {
    let other = |l: &Line| l.key != open.key;
    let mut all: Vec<Line> = before.into_iter().filter(other).take(AROUND).collect();
    all.reverse();
    all.push(open.clone());
    let after: Vec<Line> = after.into_iter().filter(other).collect();
    let nearest = after.len().saturating_sub(AROUND);
    all.extend(after.into_iter().skip(nearest).rev());
    all
}

/// How long after the line before it a line was written: "+120 ms".
fn gap(before: Option<OffsetDateTime>, at: Option<OffsetDateTime>) -> String {
    let (Some(before), Some(at)) = (before, at) else {
        return String::new();
    };
    let ms = (at - before).whole_milliseconds().max(0) as u64;
    match ms {
        0..1_000 => format!("+{ms} ms"),
        1_000..60_000 => format!("+{}.{} s", ms / 1_000, ms % 1_000 / 100),
        _ => format!("+{} min {} s", ms / 60_000, ms % 60_000 / 1_000),
    }
}

/// One line among those that belong to the open one.
#[derive(Debug, Clone, PartialEq)]
pub struct Near {
    pub time: String,
    /// How long after the line above it.
    pub gap: String,
    pub source: String,
    pub message: String,
    pub severity: cloud_core::logging::entry::Severity,
    /// The line that is open.
    pub open: bool,
    pub said: String,
}

pub fn near(lines: &[Line], open: &Line, zone: UtcOffset) -> Vec<Near> {
    let mut before = None;
    let row = |line: &Line| {
        let time = line.time.map(|t| time_of_day(t, zone)).unwrap_or_default();
        let gap = gap(before, line.time);
        before = line.time;
        let is_open = line.key == open.key;
        let mut said = format!("{time}, {}, {}: {}", line.source, line.severity.word(), line.message);
        if !gap.is_empty() {
            said = format!("{said}, {gap}");
        }
        if is_open {
            said.push_str(", the open line");
        }
        Near {
            time,
            gap,
            source: line.source.clone(),
            message: line.message.clone(),
            severity: line.severity,
            open: is_open,
            said,
        }
    };
    lines.iter().map(row).collect()
}

/// What the tab of the request is called: with the number of its lines once they are known.
pub fn request_tab(found: Option<usize>) -> (String, String) {
    match found {
        Some(n) => (
            format!("This request {}", count(n as i128)),
            format!("This request, {}", plural(n as i128, "line", "lines")),
        ),
        None => ("This request".into(), "This request".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cloud_core::logging::query;
    use serde_json::json;

    fn line() -> Line {
        Line::read(json!({
            "insertId": "a1",
            "timestamp": "2026-12-29T05:00:54.058Z",
            "severity": "ERROR",
            "logName": "projects/northwind-prod-4481/logs/stdout",
            "resource": {"type": "cloud_run_revision", "labels": {"service_name": "checkout-api"}},
            "labels": {"run.googleapis.com/revision": "checkout-api-00042"},
            "httpRequest": {"status": 502, "requestMethod": "POST"},
            "trace": "projects/northwind-prod-4481/traces/00ab",
            "textPayload": "DeadlineExceeded\n  at charge (payment.ts:88)",
            "jsonPayload": {"items": [3, 4], "orders": (0..400).map(|i| json!({"id": i})).collect::<Vec<_>>()},
        }))
    }

    fn names(shown: &Shown, group: &str) -> Vec<String> {
        let of = shown.groups.iter().find(|g| g.0 == group);
        of.map(|g| {
            g.1.iter()
                .map(|f| format!("{} = {} ({})", f.name, f.value, f.note.clone().unwrap_or_default()))
        })
        .map(Iterator::collect)
        .unwrap_or_default()
    }

    #[test]
    fn the_fields_stand_in_groups_with_a_plain_name_and_the_way_of_a_search() {
        let shown = facts(&line(), UtcOffset::UTC);
        let groups: Vec<_> = shown.groups.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(groups, GROUPS);
        let message = &shown.groups[0].1[0];
        assert!(message.wide, "every line of it keeps its own line");
        assert_eq!(message.value, "DeadlineExceeded\n  at charge (payment.ts:88)");
        assert_eq!(
            names(&shown, "The line"),
            [
                "Severity = Error (severity)",
                "Time = 29 Dec 2026, 05:00:54 UTC+00:00 (timestamp)",
                "Id of the line = a1 (insertId)",
                "Log = projects/northwind-prod-4481/logs/stdout (logName)",
            ]
        );
        assert_eq!(
            names(&shown, "Where it came from"),
            [
                "Kind of resource = cloud_run_revision (resource.type)",
                "Service name = checkout-api (resource.labels.service_name)",
            ]
        );
        assert_eq!(
            names(&shown, "The request"),
            [
                "Status = 502 (httpRequest.status)",
                "Method = POST (httpRequest.requestMethod)",
                "Request id = projects/northwind-prod-4481/traces/00ab (trace)",
            ]
        );
        // A name with a dot or a slash stands in quotes, or the search would read it as steps.
        assert_eq!(
            names(&shown, "Labels"),
            ["Revision = checkout-api-00042 (labels.\"run.googleapis.com/revision\")"]
        );
        assert_eq!(
            shown.leaves.len(),
            shown.groups.iter().map(|g| g.1.len()).sum::<usize>()
        );
        // The time is copied as Google wrote it, so it can go into a search. So is the severity.
        let line_group = &shown.groups[1].1;
        assert_eq!(line_group[1].raw.as_deref(), Some("2026-12-29T05:00:54.058Z"));
        assert_eq!(line_group[0].raw.as_deref(), Some("ERROR"));
        assert!(line_group[0].tone.is_some());
        assert_eq!(
            line_group[0].sign,
            Some(sign(cloud_core::logging::entry::Severity::Error).0),
            "the sign of the list"
        );
    }

    #[test]
    fn every_field_has_the_five_actions_and_what_it_writes_finds_its_line() {
        let (line, shown) = (line(), facts(&line(), UtcOffset::UTC));
        let facts: Vec<_> = shown.groups.iter().flat_map(|g| &g.1).collect();
        let entry = query::Entry::new(&line.raw);
        let mut tried = 0;
        for (fact, leaf) in facts.iter().zip(&shown.leaves) {
            let Some(leaf) = leaf else {
                assert!(fact.menu.is_empty(), "{}", fact.name);
                continue;
            };
            assert_eq!(
                fact.menu,
                ["Show only", "Hide", "Add as column", "Copy", "Copy path"],
                "{}",
                fact.name
            );
            let only = query::keep(query::Tree::All, &leaf.path, &leaf.value, Some(query::Keep::Only));
            let wanted = query::compile(&only).unwrap_or_else(|e| panic!("{}: {}", leaf.path, e.message));
            assert!(wanted.matches(&entry), "{} = {}", leaf.path, leaf.value);
            tried += 1;
        }
        assert_eq!(tried, 12);
    }

    #[test]
    fn a_very_large_part_is_one_field_that_says_its_size_and_leads_to_the_json() {
        let shown = facts(&line(), UtcOffset::UTC);
        assert_eq!(
            names(&shown, "The payload"),
            [
                "Items 1 = 3 (jsonPayload.items)",
                "Items 2 = 4 (jsonPayload.items)",
                "Orders = 400 values · 4.2 KB (jsonPayload.orders)",
            ]
        );
        let orders = &shown.groups[5].1[2];
        assert_eq!(
            orders.way,
            Some(("Show it in the JSON", "jsonPayload.orders".to_string()))
        );
        assert_eq!(shown.leaves.last(), Some(&None));
    }

    fn told(lines: &[JsonLine]) -> Vec<String> {
        lines
            .iter()
            .map(|l| format!("{}{}", "  ".repeat(l.depth), l.said()))
            .collect()
    }

    #[test]
    fn the_json_is_a_line_for_each_value_and_a_very_large_part_starts_folded() {
        let line = line();
        let mut turned = BTreeSet::new();
        let lines = json(&line.raw, &turned);
        let all = told(&lines);
        assert_eq!(all[0], "{");
        assert_eq!(all.last().unwrap(), "}");
        assert!(all.contains(&"  insertId: \"a1\"".to_string()), "{all:?}");
        assert!(all.contains(&"    status: 502".to_string()));
        assert!(
            all.contains(&"    orders: [ … ]  400 values · 4.2 KB".to_string()),
            "{all:?}"
        );
        assert!(!all.iter().any(|l| l.contains("id: 7")), "what is folded is not there");
        let status = lines.iter().find(|l| l.key.as_deref() == Some("status")).unwrap();
        let leaf = Leaf {
            path: "httpRequest.status".into(),
            value: "502".into(),
        };
        assert_eq!(status.leaf, Some(leaf));
        // Opening it shows every value; folding a small part hides its values.
        let orders = lines.iter().find(|l| l.key.as_deref() == Some("orders")).unwrap();
        assert_eq!(orders.open, Some(false));
        turned.insert(orders.at.clone());
        let open = json(&line.raw, &turned);
        assert_eq!(open.len(), lines.len() + 400 * 3 + 1);
        assert!(told(&open).contains(&"        id: 7".to_string()));
        let resource = lines.iter().find(|l| l.key.as_deref() == Some("resource")).unwrap();
        assert_eq!(resource.open, Some(true));
        turned.insert(resource.at.clone());
        let folded = told(&json(&line.raw, &turned));
        assert!(
            folded.iter().any(|l| l.starts_with("  resource: { … }  2 fields · ")),
            "{folded:?}"
        );
        assert!(!folded.iter().any(|l| l.contains("service_name")));
        // A value in a list is found by the way to the list.
        let item = open.iter().find(|l| l.text == "4").unwrap();
        assert_eq!(item.leaf.as_ref().unwrap().path, "jsonPayload.items");
        // A field leads to its part, which is opened, also when the user folded what holds it.
        let mut turned = BTreeSet::new();
        let payload = lines.iter().find(|l| l.key.as_deref() == Some("jsonPayload")).unwrap();
        turn(&mut turned, &payload.at);
        assert!(!told(&json(&line.raw, &turned)).iter().any(|l| l.contains("orders")));
        let at = json_place(&line.raw, &mut turned, "jsonPayload.orders").unwrap();
        let now = json(&line.raw, &turned);
        assert_eq!((now[at].key.as_deref(), now[at].open), (Some("orders"), Some(true)));
        assert_eq!(json_place(&line.raw, &mut turned, "jsonPayload.nothing"), None);
    }

    #[test]
    fn a_request_is_searched_with_both_forms_of_its_id() {
        let line = line();
        let search = request_search(&line, "northwind-prod-4481").unwrap();
        assert_eq!(
            search,
            "(trace=projects/northwind-prod-4481/traces/00ab OR trace=00ab)\n\
             timestamp>=\"2026-12-29T04:00:54.058Z\"\ntimestamp<=\"2026-12-29T06:00:54.058Z\""
        );
        let wanted = query::compile(&query::parse(&search).unwrap()).unwrap();
        assert!(wanted.matches(&query::Entry::new(&line.raw)));
        // A line that has the id alone is found too, and asks for both as well.
        let mut alone = line.raw.clone();
        alone["trace"] = json!("00ab");
        assert!(wanted.matches(&query::Entry::new(&alone)));
        assert_eq!(
            request_search(&Line::read(alone), "northwind-prod-4481").unwrap(),
            search
        );
        let mut none = line.raw.clone();
        none["trace"] = json!("");
        assert_eq!(request_search(&Line::read(none), "northwind-prod-4481"), None);
    }

    fn at(second: u8, ms: u16, id: &str) -> Line {
        Line::read(json!({
            "insertId": id,
            "timestamp": format!("2026-12-29T05:00:{second:02}.{ms:03}Z"),
            "severity": "INFO",
            "resource": {"type": "cloud_run_revision", "labels": {"service_name": "checkout-api"}},
            "textPayload": id,
        }))
    }

    #[test]
    fn the_lines_of_a_request_stand_in_order_with_the_time_between_them() {
        let open = at(10, 0, "b");
        let lines = in_order(vec![at(21, 500, "d"), at(10, 120, "c"), at(9, 0, "a")], &open);
        let rows = near(&lines, &open, UtcOffset::UTC);
        let told: Vec<_> = rows
            .iter()
            .map(|r| format!("{} {} {}", r.time, r.message, r.gap))
            .collect();
        assert_eq!(
            told,
            [
                "05:00:09.000 a ",
                "05:00:10.000 b +1.0 s",
                "05:00:10.120 c +120 ms",
                "05:00:21.500 d +11.3 s",
            ]
        );
        assert_eq!(
            rows.iter().map(|r| r.open).collect::<Vec<_>>(),
            [false, true, false, false]
        );
        assert_eq!(
            rows[1].said,
            "05:00:10.000, checkout-api, Info: b, +1.0 s, the open line"
        );
        assert_eq!(request_tab(Some(4)).0, "This request 4");
        assert_eq!(request_tab(Some(1)).1, "This request, 1 line");
        assert_eq!(request_tab(None).0, "This request");
    }

    #[test]
    fn around_a_line_are_the_nearest_before_and_after_with_it_in_the_middle() {
        let open = at(30, 0, "open");
        // As Google answers: the newest first.
        let before: Vec<_> = (0..25).map(|i| at(29 - i, 0, &format!("b{i}"))).collect();
        let mut after: Vec<_> = (0..25).map(|i| at(31 + i, 0, &format!("a{i}"))).collect();
        after.reverse();
        after.push(open.clone());
        let all = middle(before, after, &open);
        assert_eq!(all.len(), 2 * AROUND + 1);
        assert_eq!(all[AROUND].key, open.key);
        assert_eq!(all[0].message, "b19");
        assert_eq!(all[AROUND - 1].message, "b0");
        assert_eq!(all[AROUND + 1].message, "a0");
        assert_eq!(all.last().unwrap().message, "a19");
        let (same, every) = (
            around_searches(&open, false).unwrap(),
            around_searches(&open, true).unwrap(),
        );
        assert_eq!(
            same.0,
            "resource.labels.service_name=checkout-api\n\
             timestamp>=\"2026-12-29T04:00:30Z\"\ntimestamp<=\"2026-12-29T05:00:30Z\""
        );
        assert_eq!(
            every.1,
            "timestamp>=\"2026-12-29T05:00:30Z\"\ntimestamp<=\"2026-12-29T05:10:30Z\""
        );
    }
}

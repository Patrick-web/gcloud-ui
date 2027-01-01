//! What the search field offers to write: searches of before, examples, filters, and the fields of the
//! lines read with their values. No drawing.

use super::state::{Floor, Memory, Source, keep_source};
use cloud_core::format::count;
use cloud_core::logging::entry::Line;
use cloud_core::logging::query::{self, Keep};
use serde_json::Value;
use std::collections::BTreeMap;

pub const RECENT: &str = "Recent";
pub const SAVED: &str = "Saved";
pub const EXAMPLES: &str = "Examples";
pub const FILTERS: &str = "Filters";
pub const FIELDS: &str = "Fields";
pub const VALUES: &str = "Values seen";

/// Searches that work in every project, with what they find in plain words.
pub const TRY: [(&str, &str); 4] = [
    ("Errors and worse", "severity>=ERROR"),
    ("Requests that failed (status 500 and up)", "httpRequest.status>=500"),
    ("Slow requests (over 1 second)", "httpRequest.latency>\"1s\""),
    (
        "Who changed something (audit log)",
        "log_id(\"cloudaudit.googleapis.com/activity\")",
    ),
];

/// So many searches of before are kept, the newest first.
const KEPT: usize = 5;
/// The newest lines are looked through for fields. More would make every key press wait.
const LOOKED: usize = 1000;
/// So many rows of one kind are offered.
const MOST: usize = 8;
/// A field with more values than this tells lines apart, as an id does. It is found by typing it.
const VARIED: usize = 24;
/// A search that is shown beside a name is cut here.
const LONG: usize = 48;

/// One row of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub group: &'static str,
    pub name: String,
    /// The name is a search or a field, and stands in code letters.
    pub code: bool,
    /// What stands at the end of the row: a search, or a count.
    pub end: Option<String>,
    /// The row in words.
    pub said: String,
    /// The whole search field after the row was taken.
    pub write: String,
    /// Taking it asks Google at once. A field waits for its value.
    pub runs: bool,
    /// The name of a saved search, which can be removed.
    pub saved: Option<String>,
}

impl Memory {
    /// A search ran: it is the newest of the recent ones.
    pub fn ran(&mut self, search: &str) {
        let search = search.trim();
        if search.is_empty() {
            return;
        }
        self.recent.retain(|r| r != search);
        self.recent.insert(0, search.to_string());
        self.recent.truncate(KEPT);
    }

    /// Keeps a search under a name. A name that is taken gets the new search.
    pub fn save(&mut self, name: &str, search: &str) {
        self.forget(name);
        self.saved.push((name.trim().to_string(), search.trim().to_string()));
    }

    pub fn forget(&mut self, name: &str) {
        self.saved.retain(|(n, _)| n != name.trim());
    }

    /// The name this search is saved under.
    pub fn saved_as(&self, search: &str) -> Option<&str> {
        let found = self.saved.iter().find(|(_, s)| s == search.trim());
        found.map(|(n, _)| n.as_str())
    }
}

fn cut(search: &str) -> String {
    let one = search.split_whitespace().collect::<Vec<_>>().join(" ");
    match one.chars().count() > LONG {
        true => format!("{}…", one.chars().take(LONG).collect::<String>()),
        false => one,
    }
}

fn search(group: &'static str, search: &str) -> Offer {
    Offer {
        group,
        name: cut(search),
        code: true,
        end: None,
        said: format!("Recent search: {search}"),
        write: search.to_string(),
        runs: true,
        saved: None,
    }
}

fn named(group: &'static str, kind: &str, name: &str, query: &str) -> Offer {
    Offer {
        name: name.to_string(),
        code: false,
        end: Some(cut(query)),
        said: format!("{kind}: {name}, {query}"),
        ..search(group, query)
    }
}

/// Without lines it counts nothing: "0" would read as if Google had none.
fn counted(group: &'static str, name: String, found: Option<usize>, write: String) -> Offer {
    Offer {
        said: found.map_or(name.clone(), |found| format!("{name}: {}", lines_of(found))),
        name,
        code: false,
        end: found.map(|found| count(found as i128)),
        ..search(group, &write)
    }
}

fn lines_of(n: usize) -> String {
    match n {
        1 => "1 of the lines read".into(),
        n => format!("{} of the lines read", count(n as i128)),
    }
}

/// A value as a search says it: a text in quotes where it needs them, a number as it is.
fn written(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if text.len() <= 120 && !text.contains('\n') => Some(query::quote(text)),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

type Seen = BTreeMap<String, BTreeMap<String, usize>>;

fn walk(at: &str, value: &Value, seen: &mut Seen) {
    if let Value::Object(all) = value {
        for (name, inner) in all {
            let below = match at.is_empty() {
                true => name.clone(),
                false => format!("{at}.{name}"),
            };
            walk(&below, inner, seen);
        }
    } else if let Some(text) = written(value) {
        *seen.entry(at.to_string()).or_default().entry(text).or_default() += 1;
    }
}

/// Every field of the lines read with the values it had, and in how many lines.
fn fields(lines: &[Line]) -> Seen {
    // The time and the id differ in every line, and the level has its own buttons.
    const NOT: [&str; 4] = ["timestamp", "receiveTimestamp", "insertId", "severity"];
    let mut seen = Seen::new();
    for line in lines.iter().take(LOOKED) {
        walk("", &line.raw, &mut seen);
    }
    seen.retain(|name, _| !NOT.contains(&name.as_str()));
    seen
}

/// The fields that could stand in a column of their own: those in the most lines first. What
/// the list shows already is left out.
pub fn columns(lines: &[Line]) -> Vec<String> {
    const SHOWN: [&str; 2] = ["textPayload", "logName"];
    let mut all: Vec<(String, usize)> = fields(lines)
        .into_iter()
        .filter(|(name, _)| !SHOWN.contains(&name.as_str()))
        .map(|(name, values)| (name, values.values().sum()))
        .collect();
    most_first(&mut all, |name| name.as_str());
    all.into_iter().map(|(name, _)| name).collect()
}

/// The most lines first, then by name.
fn most_first<T>(rows: &mut [(T, usize)], name: impl Fn(&T) -> &str) {
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| name(&a.0).cmp(name(&b.0))));
}

fn field_rows(seen: &Seen, part: &str, before: &str) -> Vec<Offer> {
    let part = part.to_lowercase();
    let fits = |name: &str, values: usize| match part.is_empty() {
        true => values <= VARIED,
        false => name.to_lowercase().contains(&part),
    };
    let mut rows: Vec<_> = seen
        .iter()
        .filter(|(name, values)| fits(name, values.len()))
        .map(|(name, values)| ((name, values.len()), values.values().sum::<usize>()))
        .collect();
    most_first(&mut rows, |(name, _)| name.as_str());
    let row = |((name, values), _): &((&String, usize), usize)| {
        let seen = match values {
            1 => "1 value".to_string(),
            n => format!("{n} values"),
        };
        Offer {
            name: name.to_string(),
            said: format!("Field {name}: {seen} seen"),
            end: Some(seen),
            runs: false,
            ..search(FIELDS, &format!("{before}{name}="))
        }
    };
    rows.iter().take(MOST).map(row).collect()
}

/// `name` ends with the sign that was written: `=` for "is", `:` for "has".
fn value_rows(name: &str, values: &BTreeMap<String, usize>, part: &str, before: &str) -> Vec<Offer> {
    let part = part.trim_matches('"').to_lowercase();
    let mut rows: Vec<_> = values
        .iter()
        .filter(|(v, _)| v.to_lowercase().contains(&part))
        .map(|(v, n)| (v, *n))
        .collect();
    most_first(&mut rows, |v| v.as_str());
    let row = |(value, found): &(&String, usize)| Offer {
        code: true,
        ..counted(
            VALUES,
            format!("{name}{value}"),
            Some(*found),
            format!("{before}{name}{value}"),
        )
    };
    rows.iter().take(MOST).map(row).collect()
}

fn filter_rows(lines: &[Line], sources: &[Source]) -> Vec<Offer> {
    let levels = [Floor::Errors, Floor::Warnings, Floor::Info].into_iter();
    let mut rows: Vec<_> = levels
        .filter_map(|floor| {
            let (name, found) = floor.found(lines);
            let found = (!lines.is_empty()).then_some(found);
            Some(counted(FILTERS, name, found, floor.write("")?))
        })
        .collect();
    let most = sources.iter().take(3);
    rows.extend(most.filter_map(|source| {
        let write = keep_source("", &[], source, Keep::Only)?;
        let name = format!("Source: {}", source.label());
        Some(counted(FILTERS, name, Some(source.found), write))
    }));
    rows
}

/// What the field offers for what is written in it. An empty field offers everything; the start of
/// a field's name offers the fields, and a field with `=` its values. Anything else offers nothing.
pub fn offers(memory: &Memory, lines: &[Line], sources: &[Source], text: &str) -> Vec<Offer> {
    let last = text.rfind(char::is_whitespace).map_or(0, |at| at + 1);
    let (before, word) = text.split_at(last);
    if text.trim().is_empty() {
        let recent = memory.recent.iter().map(|r| search(RECENT, r));
        let saved = memory.saved.iter().map(|(name, query)| Offer {
            saved: Some(name.clone()),
            ..named(SAVED, "Saved search", name, query)
        });
        let examples = TRY.iter().map(|(name, query)| named(EXAMPLES, "Example", name, query));
        let mut all: Vec<_> = recent.chain(saved).chain(examples).collect();
        all.extend(filter_rows(lines, sources));
        all.extend(field_rows(&fields(lines), "", ""));
        return all;
    }
    // In quotes it is a text to look for, and after a bracket the search is more than words in a row.
    if word.is_empty() || word.starts_with(['"', '-', '(']) {
        return vec![];
    }
    let seen = fields(lines);
    match word.find(['=', ':']) {
        Some(sign) => {
            let (name, part) = (&word[..sign], &word[sign + 1..]);
            let values = seen
                .get(name)
                .map(|values| value_rows(&word[..=sign], values, part, before));
            values.unwrap_or_default()
        }
        None => field_rows(&seen, word, before),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lines() -> Vec<Line> {
        let line = |i: usize| {
            let service = if i < 3 { "checkout-api" } else { "shop-front" };
            Line::read(json!({
                "insertId": format!("id{i}"),
                "timestamp": format!("2026-12-28T13:42:{i:02}Z"),
                "severity": if i == 0 { "ERROR" } else { "INFO" },
                "resource": {"type": "cloud_run_revision", "labels": {"service_name": service}},
                "httpRequest": {"status": if i == 0 { 503 } else { 200 }},
                "textPayload": format!("Request {i} was answered"),
            }))
        };
        (0..5).map(line).collect()
    }

    fn groups(all: &[Offer]) -> Vec<&'static str> {
        let mut groups: Vec<_> = all.iter().map(|o| o.group).collect();
        groups.dedup();
        groups
    }

    fn told(all: &[Offer]) -> Vec<&str> {
        all.iter().map(|o| o.said.as_str()).collect()
    }

    #[test]
    fn an_empty_field_offers_examples_filters_and_the_fields_seen() {
        let all = offers(&Memory::default(), &lines(), &[], "  ");
        assert_eq!(groups(&all), [EXAMPLES, FILTERS, FIELDS]);
        let said = told(&all);
        assert!(said.contains(&"Example: Errors and worse, severity>=ERROR"), "{said:?}");
        assert!(said.contains(&"Errors and worse: 1 of the lines read"), "{said:?}");
        assert!(said.contains(&"Info and worse: 5 of the lines read"), "{said:?}");
        assert!(
            said.contains(&"Field resource.labels.service_name: 2 values seen"),
            "{said:?}"
        );
        assert!(said.contains(&"Field resource.type: 1 value seen"), "{said:?}");
        // What differs in every line is not a way to narrow down.
        assert!(
            !said.iter().any(|s| s.contains("insertId") || s.contains("timestamp")),
            "{said:?}"
        );
        let field = all.iter().find(|o| o.name == "resource.type").unwrap();
        assert_eq!((field.write.as_str(), field.runs), ("resource.type=", false));
        let level = all
            .iter()
            .find(|o| o.name == "Errors and worse" && o.group == FILTERS)
            .unwrap();
        assert_eq!((level.write.as_str(), level.runs), ("severity>=ERROR", true));
    }

    #[test]
    fn every_example_is_a_search_that_can_be_read() {
        for (name, example) in TRY {
            let tree = query::parse(example).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert!(query::compile(&tree).is_ok(), "{name}");
        }
    }

    #[test]
    fn a_field_with_its_sign_offers_the_values_seen_with_their_lines() {
        let all = offers(
            &Memory::default(),
            &lines(),
            &[],
            "deadline resource.labels.service_name=",
        );
        let said = [
            "resource.labels.service_name=checkout-api: 3 of the lines read",
            "resource.labels.service_name=shop-front: 2 of the lines read",
        ];
        assert_eq!(told(&all), said);
        assert_eq!(all[0].write, "deadline resource.labels.service_name=checkout-api");
        assert!(all[0].runs);
        let some = offers(&Memory::default(), &lines(), &[], "httpRequest.status=5");
        assert_eq!(told(&some), ["httpRequest.status=503: 1 of the lines read"]);
        // The sign that was written stays: "has" is not made "is".
        let texts = offers(&Memory::default(), &lines(), &[], "textPayload:");
        assert_eq!(texts[0].name, "textPayload:\"Request 0 was answered\"");
    }

    #[test]
    fn the_start_of_a_name_offers_fields_and_other_words_nothing() {
        let all = offers(&Memory::default(), &lines(), &[], "severity>=ERROR SERVICE");
        assert_eq!(told(&all), ["Field resource.labels.service_name: 2 values seen"]);
        assert_eq!(all[0].write, "severity>=ERROR resource.labels.service_name=");
        for nothing in ["deadline", "severity>=ERROR ", "\"type", "-type", "nothing.here="] {
            assert_eq!(offers(&Memory::default(), &lines(), &[], nothing), vec![], "{nothing}");
        }
    }

    #[test]
    fn searches_of_before_come_first_the_newest_on_top_and_each_once() {
        let mut memory = Memory::default();
        for ran in ["one", "two", " one ", "", "three", "four", "five", "six"] {
            memory.ran(ran);
        }
        assert_eq!(memory.recent, ["six", "five", "four", "three", "one"]);
        memory.save("Checkout errors", "severity>=ERROR checkout");
        memory.save("Slow", "httpRequest.latency>\"1s\"");
        memory.save("Checkout errors", "severity>=ERROR");
        assert_eq!(memory.saved_as(" severity>=ERROR "), Some("Checkout errors"));
        assert_eq!(memory.saved_as("severity>=ERROR checkout"), None);
        let all = offers(&memory, &[], &[], "");
        assert_eq!(groups(&all), [RECENT, SAVED, EXAMPLES, FILTERS]);
        // Nothing was read, so nothing is counted.
        assert!(told(&all).contains(&"Errors and worse"), "{:?}", told(&all));
        assert_eq!(all[0].said, "Recent search: six");
        let saved: Vec<_> = all.iter().filter(|o| o.group == SAVED).collect();
        assert_eq!(saved[1].said, "Saved search: Checkout errors, severity>=ERROR");
        assert_eq!(saved[1].saved.as_deref(), Some("Checkout errors"));
        assert_eq!((saved[1].write.as_str(), saved[1].runs), ("severity>=ERROR", true));
        memory.forget("Checkout errors");
        assert_eq!(
            memory.saved,
            [("Slow".to_string(), "httpRequest.latency>\"1s\"".to_string())]
        );
    }

    #[test]
    fn a_long_search_beside_a_name_is_cut_and_said_in_full() {
        let long = format!("severity>=ERROR {}", "word ".repeat(20));
        let mut memory = Memory::default();
        memory.save("Long", &long);
        let all = offers(&memory, &[], &[], "");
        let end = all[0].end.clone().unwrap();
        assert!(end.ends_with('…') && end.chars().count() == LONG + 1, "{end}");
        assert_eq!(all[0].write, long.trim());
    }
}

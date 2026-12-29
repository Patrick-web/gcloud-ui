//! A view of the log to hand over: as a link, as a command for gcloud, and as a file.

use super::entry::Line;
use super::read::{PAGE, Time, stamp};
use crate::format::{count, plural};
use crate::iam::file::line as csv_line;
use time::{Duration, OffsetDateTime};

/// Every link to a view of the log starts with this.
pub const LINK: &str = "gcloud-ui://logs";

/// What a link holds: a search in a time, and the line to open.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub project: String,
    pub query: String,
    pub time: Time,
    /// The line that is opened once it was read.
    pub line: Option<String>,
}

/// Letters, digits and four marks stand as they are. Everything else is written as its bytes.
fn coded(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn plain(text: &str) -> Option<String> {
    let mut bytes = vec![];
    let mut rest = text.bytes();
    while let Some(b) = rest.next() {
        match b {
            b'%' => {
                let pair = [rest.next()?, rest.next()?];
                bytes.push(u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?);
            }
            b'+' => bytes.push(b' '),
            _ => bytes.push(b),
        }
    }
    String::from_utf8(bytes).ok()
}

impl View {
    pub fn link(&self) -> String {
        let mut link = format!(
            "{LINK}?project={}&time={}",
            coded(&self.project),
            coded(&self.time.key())
        );
        if !self.query.is_empty() {
            link.push_str(&format!("&q={}", coded(&self.query)));
        }
        if let Some(line) = &self.line {
            link.push_str(&format!("&line={}", coded(line)));
        }
        link
    }

    /// Reads a link. None for every other text, so that a search is never taken for one.
    pub fn read(text: &str) -> Option<Self> {
        let parts = text.trim().strip_prefix(LINK)?.strip_prefix('?')?;
        let (mut project, mut time, mut query, mut line) = (None, None, String::new(), None);
        for part in parts.split('&') {
            let (name, value) = part.split_once('=')?;
            let value = plain(value)?;
            match name {
                "project" => project = Some(value),
                "time" => time = Some(Time::of(&value)?),
                "q" => query = value,
                "line" => line = Some(value),
                // A newer version of the app may say more.
                _ => {}
            }
        }
        Some(Self {
            project: project.filter(|p| !p.is_empty())?,
            query,
            time: time?,
            line,
        })
    }

    /// The same view, with the time as it is now: a link to it shows the same lines later.
    pub fn fixed(mut self, now: OffsetDateTime) -> Self {
        if matches!(self.time, Time::Between(..)) {
            return self;
        }
        let (from, to) = self.time.window(now);
        let whole = |t: OffsetDateTime| t.replace_nanosecond(0).unwrap_or(t);
        // A link holds whole seconds, so the end is the second after.
        self.time = Time::Between(whole(from), whole(to) + Duration::SECOND);
        self
    }

    /// One line alone, in the minute around it. None for a line without a time.
    pub fn of_line(project: &str, line: &Line) -> Option<Self> {
        let at = line.time?.replace_nanosecond(0).ok()?;
        let query = match line.raw["insertId"].as_str().filter(|id| !id.is_empty()) {
            Some(id) => format!("insertId={}", serde_json::Value::from(id)),
            None => format!("timestamp=\"{}\"", line.stamp()),
        };
        Some(Self {
            project: project.to_string(),
            query,
            time: Time::Between(at - Duration::MINUTE, at + Duration::MINUTE),
            line: Some(line.key.clone()),
        })
    }
}

/// One word for a shell: in single quotes, where nothing has a meaning.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The command that reads the same lines with gcloud. `wanted` is the search as Google reads it.
/// A search without brackets around all of it: they say nothing.
fn bare(wanted: &str) -> &str {
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    for (at, c) in wanted.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    let whole = at + 1 == wanted.len() && wanted.starts_with('(');
                    return if whole { bare(&wanted[1..at]) } else { wanted };
                }
            }
            _ => {}
        }
        if depth == 0 {
            return wanted;
        }
    }
    wanted
}

pub fn command(project: &str, wanted: &str, time: Time, now: OffsetDateTime) -> String {
    let wanted = bare(wanted.trim());
    let (filter, fresh) = match time {
        Time::Between(from, to) => {
            let time = format!("timestamp>=\"{}\" AND timestamp<=\"{}\"", stamp(from), stamp(to));
            let filter = match wanted.trim() {
                "" => time,
                // A note after two dashes would take the bracket with it.
                w if w.contains("--") || w.contains('\n') => format!("(\n{w}\n)\nAND {time}"),
                w => format!("({w}) AND {time}"),
            };
            (filter, None)
        }
        _ => {
            let (from, to) = time.window(now);
            let seconds = (to - from).whole_seconds();
            let fresh = match seconds {
                s if s % 86_400 == 0 => format!("{}d", s / 86_400),
                s if s % 3600 == 0 => format!("{}h", s / 3600),
                s if s % 60 == 0 => format!("{}m", s / 60),
                s => format!("{s}s"),
            };
            (wanted.trim().to_string(), Some(fresh))
        }
    };
    let mut command = "gcloud logging read".to_string();
    if !filter.is_empty() {
        command.push_str(&format!(" {}", quoted(&filter)));
    }
    command.push_str(&format!(" --project={}", quoted(project).trim_matches('\'')));
    if let Some(fresh) = fresh {
        command.push_str(&format!(" --freshness={fresh}"));
    }
    command.push_str(" --format=json");
    command
}

/// The form of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    JsonLines,
    Json,
}

impl Format {
    pub const ALL: [Self; 3] = [Self::Csv, Self::JsonLines, Self::Json];

    pub fn label(self) -> &'static str {
        match self {
            Self::Csv => "CSV",
            Self::JsonLines => "JSON Lines",
            Self::Json => "JSON",
        }
    }

    pub fn ending(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::JsonLines => "jsonl",
            Self::Json => "json",
        }
    }

    /// What stands before the first line.
    pub fn start(self) -> String {
        match self {
            Self::Csv => csv_line(&["Time", "Severity", "Source", "Message"]),
            Self::JsonLines => String::new(),
            Self::Json => "[".to_string(),
        }
    }

    /// One line of the log. CSV has what the list shows, the two others everything Google sent.
    pub fn line(self, line: &Line, first: bool) -> String {
        match self {
            Self::Csv => csv_line(&[
                line.stamp().to_string(),
                line.severity.word().to_uppercase(),
                line.source.clone(),
                line.whole(),
            ]),
            Self::JsonLines => format!("{}\n", line.raw),
            Self::Json => format!("{}\n  {}", if first { "" } else { "," }, line.raw),
        }
    }

    /// What stands after the last line. Only a CSV file can say in itself why it is not complete.
    pub fn end(self, missing: Option<&str>) -> String {
        match self {
            Self::Csv => missing.map_or(String::new(), |why| csv_line(&[format!("Not complete: {why}")])),
            Self::JsonLines => String::new(),
            Self::Json => "\n]\n".to_string(),
        }
    }
}

/// The name of a file: the project and the time of the reader's clock.
pub fn file_name(project: &str, at: OffsetDateTime, whole: bool, format: Format) -> String {
    let safe: String = project
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let (date, end) = (at.date(), if whole { "" } else { ", not complete" });
    format!(
        "Logs {safe} {}-{:02}-{:02} {:02}.{:02}.{:02}{end}.{}",
        date.year(),
        date.month() as u8,
        date.day(),
        at.hour(),
        at.minute(),
        at.second(),
        format.ending()
    )
}

/// How many lines there may be in all, and how long reading the rest takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guess {
    pub lines: usize,
    pub seconds: i64,
}

/// Google allows 60 reads a minute, so a page of lines a second.
pub fn guess(
    read: usize,
    (from, to): (OffsetDateTime, OffsetDateTime),
    unread_before: Option<OffsetDateTime>,
) -> Option<Guess> {
    let unread = unread_before?;
    let (all, done) = ((to - from).as_seconds_f64(), (to - unread).as_seconds_f64());
    // Nothing says how full the rest is before a part of the time was read.
    if read == 0 || done <= 0. || all <= done {
        return None;
    }
    let lines = (read as f64 * all / done).round() as usize;
    let pages = (lines - read).div_ceil(PAGE).max(1);
    Some(Guess {
        lines,
        seconds: pages as i64,
    })
}

fn about(seconds: i64) -> String {
    match seconds {
        s if s < 60 => plural(s, "second", "seconds"),
        s if s < 3600 => plural((s + 59) / 60, "minute", "minutes"),
        s => plural((s + 3599) / 3600, "hour", "hours"),
    }
}

/// What a file of the lines read holds.
pub fn says_read(read: usize) -> String {
    format!("Writes {}.", plural(read as i128, "line", "lines"))
}

/// What a file of everything that matches holds. `guess` is None when it can't be said.
pub fn says_all(read: usize, complete: bool, guess: Option<Guess>) -> String {
    match (complete, guess) {
        (true, _) => format!("Writes {}: all that match.", plural(read as i128, "line", "lines")),
        (false, Some(g)) => format!(
            "Writes at least {}. About {} if the rest of the time holds as many: reading them takes about {}, \
             at the 60 reads a minute that Google allows.",
            plural(read as i128, "line", "lines"),
            count(g.lines as i128),
            about(g.seconds)
        ),
        (false, None) => format!(
            "Writes at least {}. How many more there are is only known when they are read: \
             Google allows 60 reads a minute, of {} lines each.",
            plural(read as i128, "line", "lines"),
            count(PAGE as i128)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::read::Span;
    use serde_json::json;
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-12-29 09:10:44.5 UTC);

    fn view(query: &str, time: Time) -> View {
        View {
            project: "northwind-prod-4481".into(),
            query: query.into(),
            time,
            line: None,
        }
    }

    #[test]
    fn a_link_holds_the_project_the_search_and_the_time_and_reads_back_the_same() {
        let hour = view("severity>=ERROR \"time out\"", Time::Span(Span::Hour1));
        assert_eq!(
            hour.link(),
            "gcloud-ui://logs?project=northwind-prod-4481&time=1%20hour&q=severity%3E%3DERROR%20%22time%20out%22"
        );
        let all = [
            hour.clone(),
            view("", Time::Last(5400)),
            view("jsonPayload.note=\"ü & more\"\n-- why", Time::Span(Span::Day1)).fixed(NOW),
        ];
        for v in all {
            assert_eq!(View::read(&format!("  {}\n", v.link())), Some(v));
        }
        // A fixed time holds the whole of the last second.
        let fixed = hour.fixed(NOW);
        assert_eq!(
            fixed.time,
            Time::Between(datetime!(2026-12-29 08:10:44 UTC), datetime!(2026-12-29 09:10:45 UTC))
        );
    }

    #[test]
    fn a_text_that_is_no_link_is_not_read_as_one() {
        let no = [
            "",
            "severity>=ERROR",
            "gcloud-ui://logs",
            "gcloud-ui://logs?project=&time=1%20hour",
            "gcloud-ui://logs?project=p",
            "gcloud-ui://logs?project=p&time=never",
            "gcloud-ui://logs?project=p&time=1%20hour&q=%ZZ",
            "https://console.cloud.google.com/logs/query",
        ];
        for text in no {
            assert_eq!(View::read(text), None, "{text}");
        }
        // What a newer version adds is passed over.
        assert!(View::read("gcloud-ui://logs?project=p&time=1%20hour&later=1").is_some());
    }

    #[test]
    fn a_link_to_one_line_finds_it_by_its_id_in_the_minute_around_it() {
        let line = Line::read(json!({
            "insertId": "a\"1", "timestamp": "2026-12-29T09:00:30.25Z", "textPayload": "x"
        }));
        let v = View::of_line("p", &line).unwrap();
        assert_eq!(v.query, r#"insertId="a\"1""#);
        assert_eq!(
            v.time,
            Time::Between(datetime!(2026-12-29 08:59:30 UTC), datetime!(2026-12-29 09:01:30 UTC))
        );
        assert_eq!(v.line.as_deref(), Some(line.key.as_str()));
        assert_eq!(View::read(&v.link()), Some(v));
        let no_id = Line::read(json!({"timestamp": "2026-12-29T09:00:30.25Z"}));
        assert_eq!(
            View::of_line("p", &no_id).unwrap().query,
            "timestamp=\"2026-12-29T09:00:30.25Z\""
        );
        assert_eq!(View::of_line("p", &Line::read(json!({"insertId": "a"}))), None);
    }

    #[test]
    fn the_command_reads_the_same_search_in_the_same_time() {
        let p = "northwind-prod-4481";
        assert_eq!(
            command(p, "severity>=ERROR", Time::Span(Span::Hour1), NOW),
            "gcloud logging read 'severity>=ERROR' --project=northwind-prod-4481 --freshness=1h --format=json"
        );
        assert_eq!(
            command(p, "", Time::Last(5400), NOW),
            "gcloud logging read --project=northwind-prod-4481 --freshness=90m --format=json"
        );
        assert_eq!(bare("(a=1)"), "a=1");
        assert_eq!(bare("((a=1))"), "a=1");
        assert_eq!(bare("(a=1) OR (b=2)"), "(a=1) OR (b=2)");
        assert_eq!(bare("(a=\")\" OR b=2)"), "a=\")\" OR b=2");
        assert_eq!(bare("(a=1"), "(a=1");
        assert_eq!(
            command(p, "", Time::Span(Span::Day7), NOW),
            "gcloud logging read --project=northwind-prod-4481 --freshness=7d --format=json"
        );
        let between = Time::Between(datetime!(2026-12-29 08:00 UTC), datetime!(2026-12-29 08:30 UTC));
        assert_eq!(
            command(p, "a OR b", between, NOW),
            "gcloud logging read '(a OR b) AND timestamp>=\"2026-12-29T08:00:00Z\" AND \
             timestamp<=\"2026-12-29T08:30:00Z\"' --project=northwind-prod-4481 --format=json"
        );
        // A quote ends the word, stands alone, and the word goes on.
        assert!(
            command(p, "textPayload:\"it's\"", Time::Span(Span::Hour1), NOW).contains(r#"'textPayload:"it'\''s"'"#)
        );
        // The bracket is not part of a note.
        assert!(
            command(p, "a -- why", between, NOW).starts_with("gcloud logging read '(\na -- why\n)\nAND timestamp>=")
        );
    }

    #[test]
    fn each_form_of_a_file_holds_every_line_and_can_be_read_back() {
        let lines: Vec<Line> = [("a", "one, \"two\"\nthree"), ("b", "four")]
            .into_iter()
            .map(|(id, text)| {
                Line::read(json!({
                    "insertId": id, "timestamp": "2026-12-29T09:00:30Z", "severity": "ERROR", "textPayload": text
                }))
            })
            .collect();
        let file = |format: Format, missing: Option<&str>| {
            let mut text = format.start();
            for (i, l) in lines.iter().enumerate() {
                text.push_str(&format.line(l, i == 0));
            }
            text + &format.end(missing)
        };
        let csv = file(Format::Csv, Some("stopped"));
        assert!(
            csv.starts_with("Time,Severity,Source,Message\n2026-12-29T09:00:30Z,ERROR,"),
            "{csv}"
        );
        assert!(csv.contains("\"one, \"\"two\"\"\nthree\""), "{csv}");
        assert!(csv.ends_with("Not complete: stopped\n"), "{csv}");
        assert!(!file(Format::Csv, None).contains("Not complete"));
        let each: Vec<serde_json::Value> = file(Format::JsonLines, Some("stopped"))
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(each, [lines[0].raw.clone(), lines[1].raw.clone()]);
        let all: Vec<serde_json::Value> = serde_json::from_str(&file(Format::Json, Some("stopped"))).unwrap();
        assert_eq!(all, each);
        // No line at all is still a file that can be read.
        let none = Format::Json.start() + &Format::Json.end(None);
        assert_eq!(serde_json::from_str::<Vec<serde_json::Value>>(&none).unwrap().len(), 0);
    }

    #[test]
    fn the_name_of_a_file_holds_the_project_the_time_and_whether_it_is_complete() {
        let at = datetime!(2026-12-29 09:05:07 +2);
        assert_eq!(
            file_name("northwind-prod-4481", at, true, Format::Csv),
            "Logs northwind-prod-4481 2026-12-29 09.05.07.csv"
        );
        assert_eq!(
            file_name("example.com:shop/1", at, false, Format::JsonLines),
            "Logs example.com-shop-1 2026-12-29 09.05.07, not complete.jsonl"
        );
    }

    #[test]
    fn the_rest_is_guessed_from_the_part_of_the_time_that_was_read() {
        let window = (datetime!(2026-12-29 08:00 UTC), datetime!(2026-12-29 09:00 UTC));
        // A fifth of the hour held 1,000 lines.
        let g = guess(1000, window, Some(datetime!(2026-12-29 08:48 UTC))).unwrap();
        assert_eq!(
            g,
            Guess {
                lines: 5000,
                seconds: 4
            }
        );
        assert_eq!(
            says_all(1000, false, Some(g)),
            "Writes at least 1,000 lines. About 5,000 if the rest of the time holds as many: reading them takes \
             about 4 seconds, at the 60 reads a minute that Google allows."
        );
        assert_eq!(guess(1000, window, None), None);
        assert_eq!(guess(0, window, Some(datetime!(2026-12-29 08:48 UTC))), None);
        assert_eq!(guess(1000, window, Some(window.1)), None);
        assert_eq!(says_all(36, true, None), "Writes 36 lines: all that match.");
        assert!(says_all(0, false, None).starts_with("Writes at least 0 lines. How many more"));
        assert_eq!(says_read(1), "Writes 1 line.");
        assert_eq!(about(59), "59 seconds");
        assert_eq!(about(61), "2 minutes");
        assert_eq!(about(7200), "2 hours");
    }
}

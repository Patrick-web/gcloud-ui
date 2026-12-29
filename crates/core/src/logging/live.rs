//! Live: the lines that are written now, as they come.

use super::entry::Line;
use super::read::{Reading, Step, stamp};
use crate::CloudError;
use crate::format::plural;
use time::{Duration, OffsetDateTime};

/// How often the log is read again when Google gives no stream.
pub const EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// A line can reach Google some seconds after it was written, so each reading looks back this far.
const LATE: Duration = Duration::seconds(10);

/// Why Google left lines out of the stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// More were written than a stream carries.
    TooMany,
    /// They were not taken fast enough.
    TooSlow,
    Unsaid,
}

impl Why {
    /// From the word of Google.
    pub fn read(reason: &str) -> Self {
        match reason {
            "RATE_LIMIT" => Self::TooMany,
            "NOT_CONSUMED" => Self::TooSlow,
            _ => Self::Unsaid,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Self::TooMany => "more were written than Live can carry",
            Self::TooSlow => "they came faster than this app took them",
            Self::Unsaid => "Google gave no reason",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftOut {
    pub why: Why,
    pub lines: u64,
}

impl LeftOut {
    pub fn said(self) -> String {
        let lines = plural(self.lines, "line was", "lines were");
        format!("{lines} left out here: {}", self.why.words())
    }
}

/// What came at once.
#[derive(Debug, Clone, Default)]
pub struct Heard {
    pub lines: Vec<Line>,
    pub left_out: Vec<LeftOut>,
}

/// How the new lines come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Google sends them.
    Stream,
    /// The log is read again every few seconds.
    Again,
}

#[derive(Debug, Clone)]
pub struct Live {
    way: Way,
    /// New lines that the list has not taken, the newest first.
    waiting: Vec<Line>,
    /// The time of the newest line that came.
    last: OffsetDateTime,
    notes: usize,
    /// Why the last reading failed.
    trouble: Option<String>,
}

impl Live {
    pub fn new(now: OffsetDateTime) -> Self {
        Self {
            way: Way::Stream,
            waiting: vec![],
            last: now,
            notes: 0,
            trouble: None,
        }
    }

    pub fn way(&self) -> Way {
        self.way
    }

    /// The stream was refused or it ended: from now on the log is read again every few seconds.
    pub fn fall_back(&mut self) {
        self.way = Way::Again;
    }

    /// Takes what came. It waits until the list takes it.
    pub fn hear(&mut self, heard: Heard, reading: &Reading, now: OffsetDateTime) {
        self.trouble = None;
        for left_out in heard.left_out {
            self.notes += 1;
            let key = format!("left out {}", self.notes);
            self.waiting.insert(0, Line::note(key, now, left_out.said()));
        }
        for line in heard.lines {
            if reading.has(&line) || self.waiting.iter().any(|w| w.key == line.key) {
                continue;
            }
            self.last = self.last.max(line.time.unwrap_or(self.last));
            self.waiting.push(line);
        }
        self.waiting.sort_by_key(|a| std::cmp::Reverse(a.time));
    }

    /// A reading failed. The next one is tried all the same.
    pub fn failed(&mut self, e: &CloudError) {
        self.trouble = Some(e.title());
    }

    /// The last reading failed.
    pub fn troubled(&self) -> bool {
        self.trouble.is_some()
    }

    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// What the button says behind which the new lines wait.
    pub fn offer(&self) -> Option<String> {
        let n = self.waiting.len() as u64;
        (n > 0).then(|| plural(n, "new line", "new lines"))
    }

    /// Hands the waiting lines to the list.
    pub fn bring(&mut self, reading: &mut Reading, now: OffsetDateTime) {
        reading.add(std::mem::take(&mut self.waiting), now);
    }

    /// The question for what was written since the last reading, the oldest first.
    pub fn step(&self, reading: &Reading, token: Option<String>) -> Step {
        let since = format!("timestamp>=\"{}\"", stamp(self.last - LATE));
        let filter = match reading.wanted() {
            "" => since,
            wanted => format!("{wanted}\n{since}"),
        };
        Step {
            filter,
            token,
            oldest_first: true,
        }
    }

    /// What stands beside the button while the stream is not there.
    pub fn said(&self) -> Option<String> {
        let every = format!("Reading every {} seconds", EVERY.as_secs());
        match (self.way, &self.trouble) {
            (Way::Stream, _) => None,
            (Way::Again, None) => Some(every),
            (Way::Again, Some(why)) => Some(format!("{every}. The last time failed: {why}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorKind;
    use crate::logging::read::{Ask, HELD, Page, Phase, Span, Time};
    use serde_json::json;

    fn now() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_800_000_000).unwrap()
    }

    fn line(after: i64, id: &str, severity: &str) -> Line {
        Line::read(json!({
            "insertId": id,
            "timestamp": stamp(now() + Duration::seconds(after)),
            "severity": severity,
            "textPayload": format!("line {id}"),
        }))
    }

    /// A reading of the last hour that has two lines.
    fn reading(query: &str) -> Reading {
        let ask = Ask {
            query: query.into(),
            time: Time::Span(Span::Hour1),
        };
        let mut reading = Reading::new(ask, now());
        let lines = vec![line(-10, "b", "ERROR"), line(-20, "a", "ERROR")];
        reading.place(Ok(Page { lines, next: None }), now());
        reading
    }

    fn heard(lines: Vec<Line>) -> Heard {
        Heard {
            lines,
            left_out: vec![],
        }
    }

    fn ids(reading: &Reading) -> Vec<String> {
        let id = |l: &&Line| l.raw["insertId"].as_str().unwrap_or("note").to_string();
        reading.listed().iter().map(id).collect()
    }

    #[test]
    fn new_lines_wait_until_they_are_brought_and_then_stand_on_top() {
        let mut reading = reading("");
        let mut live = Live::new(now());
        assert_eq!(live.offer(), None);
        live.hear(heard(vec![line(1, "c", "INFO")]), &reading, now());
        assert_eq!(live.offer().as_deref(), Some("1 new line"));
        // The same line again, and one that the list has, are not counted twice.
        live.hear(
            heard(vec![
                line(1, "c", "INFO"),
                line(-10, "b", "ERROR"),
                line(3, "d", "INFO"),
            ]),
            &reading,
            now(),
        );
        assert_eq!(live.offer().as_deref(), Some("2 new lines"));
        assert_eq!(ids(&reading), ["b", "a"]);
        let later = now() + Duration::seconds(4);
        live.bring(&mut reading, later);
        assert_eq!(ids(&reading), ["d", "c", "b", "a"]);
        assert_eq!(live.waiting(), 0);
        // The time that is looked at reaches to now, so the chart has a place for them.
        assert_eq!(reading.window().1, later);
        assert_eq!(reading.tally().as_deref(), Some("4 lines in the last hour"));
    }

    #[test]
    fn a_line_that_arrives_late_stands_at_its_time() {
        let mut reading = reading("");
        let mut live = Live::new(now());
        live.hear(
            heard(vec![line(-15, "late", "INFO"), line(2, "new", "INFO")]),
            &reading,
            now(),
        );
        live.bring(&mut reading, now());
        assert_eq!(ids(&reading), ["new", "b", "late", "a"]);
    }

    #[test]
    fn lines_that_google_left_out_are_a_line_with_the_number_and_the_reason() {
        let mut reading = reading("");
        let mut live = Live::new(now());
        let left_out = vec![LeftOut {
            why: Why::read("RATE_LIMIT"),
            lines: 120,
        }];
        let came = Heard {
            lines: vec![line(1, "c", "INFO")],
            left_out,
        };
        live.hear(came, &reading, now() + Duration::seconds(2));
        live.bring(&mut reading, now() + Duration::seconds(2));
        assert_eq!(ids(&reading), ["note", "c", "b", "a"]);
        let note = reading.listed()[0];
        assert!(note.is_note());
        // It is no line: nothing counts it.
        assert_eq!(reading.lines().len(), 3);
        assert_eq!(reading.tally().as_deref(), Some("3 lines in the last hour"));
        assert_eq!(
            note.message,
            "120 lines were left out here: more were written than Live can carry"
        );
        let one = LeftOut {
            why: Why::read("NOT_CONSUMED"),
            lines: 1,
        };
        assert_eq!(
            one.said(),
            "1 line was left out here: they came faster than this app took them"
        );
        assert_eq!(Why::read("SOMETHING_NEW"), Why::Unsaid);
        // A new search drops the note: it belongs to no search.
        let ask = reading.ask().clone();
        reading.search(ask, now());
        assert_eq!(ids(&reading), ["c", "b", "a"]);
    }

    #[test]
    fn without_a_stream_the_log_is_asked_for_what_came_since_the_newest_line() {
        let reading = reading("severity>=ERROR");
        let mut live = Live::new(now());
        assert_eq!((live.way(), live.said()), (Way::Stream, None));
        live.fall_back();
        assert_eq!(live.said().as_deref(), Some("Reading every 5 seconds"));
        let step = live.step(&reading, None);
        let since = stamp(now() - Duration::seconds(10));
        assert_eq!(step.filter, format!("(severity>=ERROR)\ntimestamp>=\"{since}\""));
        assert!(step.oldest_first);
        live.hear(heard(vec![line(7, "c", "ERROR")]), &reading, now());
        let since = stamp(now() - Duration::seconds(3));
        let step = live.step(&reading, Some("next".into()));
        assert_eq!(step.filter, format!("(severity>=ERROR)\ntimestamp>=\"{since}\""));
        assert_eq!(step.token.as_deref(), Some("next"));
        // Every line, when nothing is searched for.
        let every = super::super::read::Reading::new(Ask::default(), now());
        assert!(live.step(&every, None).filter.starts_with("timestamp>="));
        live.failed(&CloudError::new(ErrorKind::Offline, ""));
        assert!(live.troubled());
        let said = live.said().unwrap();
        assert!(
            said.starts_with("Reading every 5 seconds. The last time failed: "),
            "{said}"
        );
        live.hear(Heard::default(), &reading, now());
        assert_eq!(live.said().as_deref(), Some("Reading every 5 seconds"));
    }

    #[test]
    fn what_live_brought_stays_when_the_answer_to_a_new_search_comes() {
        let mut reading = reading("");
        let ask = reading.ask().clone();
        reading.search(ask, now());
        let mut live = Live::new(now());
        live.hear(heard(vec![line(2, "c", "INFO")]), &reading, now());
        live.bring(&mut reading, now() + Duration::seconds(3));
        // The answer has that line too, and the two from before.
        let lines = vec![line(2, "c", "INFO"), line(-10, "b", "ERROR"), line(-20, "a", "ERROR")];
        reading.place(Ok(Page { lines, next: None }), now() + Duration::seconds(4));
        assert_eq!(ids(&reading), ["c", "b", "a"]);
    }

    #[test]
    fn stopping_makes_the_time_a_fixed_one_and_keeps_the_lines() {
        let mut reading = reading("");
        let mut live = Live::new(now());
        live.hear(heard(vec![line(2, "c", "INFO")]), &reading, now());
        live.bring(&mut reading, now() + Duration::seconds(3));
        let end = now() + Duration::seconds(30);
        reading.fix(end);
        assert_eq!(reading.ask().time, Time::Between(now() - Duration::HOUR, end));
        assert_eq!(ids(&reading), ["c", "b", "a"]);
        assert!(matches!(reading.phase(), Phase::All));
        assert_eq!(reading.step(), None);
    }

    #[test]
    fn the_list_holds_no_more_than_its_most_and_says_what_it_let_go() {
        let mut reading = reading("");
        let many = (0..HELD as i64)
            .map(|n| line(1 + n, &format!("n{n}"), "INFO"))
            .collect();
        reading.add(many, now());
        assert_eq!(reading.lines().len(), HELD);
        assert_eq!(ids(&reading).last().map(String::as_str), Some("n0"));
        let zone = time::UtcOffset::UTC;
        let foot = reading.foot((now(), zone), false).unwrap();
        assert!(foot.ends_with(" · 2 older lines were let go"), "{foot}");
    }
}

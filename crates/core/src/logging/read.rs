//! Reading the lines of a log: which are on the screen, how far back was read, what is missing,
//! and the words for each of these. A failure never looks like "no lines".

use super::entry::Line;
use super::query::{self, Entry, QueryError, Tree};
use crate::format::{at_time, plural};
use crate::{CloudError, ErrorKind};
use time::{Duration, OffsetDateTime, UtcOffset};

/// So many lines are asked for at a time.
pub const PAGE: usize = 1000;

/// How far back a search looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Span {
    Min5,
    Min15,
    #[default]
    Hour1,
    Hour6,
    Day1,
    Day7,
}

impl Span {
    pub const ALL: [Self; 6] = [
        Self::Min5,
        Self::Min15,
        Self::Hour1,
        Self::Hour6,
        Self::Day1,
        Self::Day7,
    ];

    pub fn length(self) -> Duration {
        match self {
            Self::Min5 => Duration::minutes(5),
            Self::Min15 => Duration::minutes(15),
            Self::Hour1 => Duration::hours(1),
            Self::Hour6 => Duration::hours(6),
            Self::Day1 => Duration::days(1),
            Self::Day7 => Duration::days(7),
        }
    }

    /// On its button.
    pub fn label(self) -> &'static str {
        match self {
            Self::Min5 => "5 min",
            Self::Min15 => "15 min",
            Self::Hour1 => "1 hour",
            Self::Hour6 => "6 hours",
            Self::Day1 => "1 day",
            Self::Day7 => "7 days",
        }
    }

    /// In a sentence, after "in the".
    pub fn words(self) -> &'static str {
        match self {
            Self::Min5 => "last 5 minutes",
            Self::Min15 => "last 15 minutes",
            Self::Hour1 => "last hour",
            Self::Hour6 => "last 6 hours",
            Self::Day1 => "last day",
            Self::Day7 => "last 7 days",
        }
    }

    /// As it is kept between visits.
    pub fn key(self) -> &'static str {
        self.label()
    }

    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }

    /// The next longer time, to look further when nothing was found.
    pub fn longer(self) -> Option<Self> {
        let at = Self::ALL.iter().position(|s| *s == self)?;
        Self::ALL.get(at + 1).copied()
    }

    /// The offer to look this far: "Last 6 hours".
    pub fn offer(self) -> String {
        format!("L{}", &self.words()[1..])
    }
}

/// What is searched for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ask {
    /// In Google's query language. Empty is every line.
    pub query: String,
    pub span: Span,
}

/// One question to Google.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub filter: String,
    pub token: Option<String>,
}

/// One answer of Google. It can be empty and still have a next page.
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub lines: Vec<Line>,
    pub next: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Phase {
    /// An answer is awaited.
    Asking,
    /// There are older lines, and the user decides whether to read them.
    More,
    /// Everything in the time was read.
    All,
    Failed(CloudError),
    /// The user stopped it.
    Stopped,
    /// The search can't be read, so nothing was asked.
    Mistake(QueryError),
}

/// What stands in the place of the list when it has no lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nothing {
    Asking,
    /// Everything was read and there is nothing.
    NoLines,
    /// Google could not be asked, and no line read before matches. There may be lines all the same.
    NoMatch,
    Failed,
    Stopped,
    Mistake,
}

#[derive(Debug, Clone)]
pub struct Reading {
    ask: Ask,
    from: OffsetDateTime,
    filter: String,
    token: Option<String>,
    phase: Phase,
    lines: Vec<Line>,
    /// The lines on the screen are from an earlier reading.
    old: bool,
    /// Everything of that earlier reading. A wider search brings back what a narrow one left out.
    known: Vec<Line>,
    read_at: Option<OffsetDateTime>,
    /// So many lines were here when the search began.
    had: usize,
}

fn stamp(t: OffsetDateTime) -> String {
    let format = &time::format_description::well_known::Rfc3339;
    t.to_offset(UtcOffset::UTC).format(format).unwrap_or_default()
}

/// The time of day, and the day with it when it is not today.
fn when(t: OffsetDateTime, (now, offset): Clock) -> String {
    let local = t.to_offset(offset);
    match local.date() == now.to_offset(offset).date() {
        true => format!("{:02}:{:02}", local.hour(), local.minute()),
        false => at_time(t, offset),
    }
}

/// Now, and the zone of the reader.
pub type Clock = (OffsetDateTime, UtcOffset);

/// Why it failed, in one short sentence.
fn why(e: &CloudError) -> String {
    match &e.kind {
        ErrorKind::PermissionDenied {
            permission: Some(permission),
            ..
        } => format!("You need {permission}."),
        _ => format!("{}.", e.title()),
    }
}

impl Reading {
    pub fn new(ask: Ask, now: OffsetDateTime) -> Self {
        let mut new = Self {
            ask: Ask::default(),
            from: now,
            filter: String::new(),
            token: None,
            phase: Phase::All,
            lines: vec![],
            old: false,
            known: vec![],
            read_at: None,
            had: 0,
        };
        new.search(ask, now);
        new
    }

    /// Starts over. The lines that are here and still match stay until the new ones arrive.
    pub fn search(&mut self, ask: Ask, now: OffsetDateTime) {
        let read = query::parse(&ask.query).and_then(|tree| Ok((query::compile(&tree)?, tree)));
        let span = ask.span;
        self.ask = ask;
        let (wanted, tree) = match read {
            Ok(read) => read,
            // Nothing is asked, and what is on the screen stays as it is.
            Err(mistake) => {
                self.phase = Phase::Mistake(mistake);
                return;
            }
        };
        if !std::mem::replace(&mut self.old, true) {
            self.known = std::mem::take(&mut self.lines);
        }
        self.had = self.known.len();
        self.from = now - span.length();
        let from = self.from;
        let stays = |line: &&Line| line.time.is_none_or(|t| t >= from) && wanted.matches(&Entry::new(&line.raw));
        self.lines = self.known.iter().filter(stays).cloned().collect();
        let time = format!("timestamp>=\"{}\"", stamp(from));
        self.filter = match tree {
            Tree::All => time,
            tree => format!("({})\n{time}", query::text(&tree).replace('\n', " AND ")),
        };
        self.token = None;
        self.phase = Phase::Asking;
    }

    /// What to ask Google next, while an answer is awaited.
    pub fn step(&self) -> Option<Step> {
        matches!(self.phase, Phase::Asking).then(|| Step {
            filter: self.filter.clone(),
            token: self.token.clone(),
        })
    }

    pub fn place(&mut self, answer: Result<Page, CloudError>, now: OffsetDateTime) {
        if !matches!(self.phase, Phase::Asking) {
            return;
        }
        let page = match answer {
            Ok(page) => page,
            Err(e) => {
                self.phase = Phase::Failed(e);
                return;
            }
        };
        let got = !page.lines.is_empty();
        self.token = page.next.filter(|t| !t.is_empty());
        if got || self.token.is_none() {
            if std::mem::take(&mut self.old) {
                self.lines.clear();
                self.known.clear();
            }
            self.lines.extend(page.lines);
            self.read_at = Some(now);
        }
        self.phase = match (&self.token, got) {
            (None, _) => Phase::All,
            (Some(_), true) => Phase::More,
            // Google answers with nothing and "go on" when a search takes long.
            (Some(_), false) => Phase::Asking,
        };
    }

    /// Reads the next older lines.
    pub fn older(&mut self) {
        if matches!(self.phase, Phase::More) {
            self.phase = Phase::Asking;
        }
    }

    /// Goes on where it failed or was stopped.
    pub fn again(&mut self) {
        if matches!(self.phase, Phase::Failed(_) | Phase::Stopped) {
            self.phase = Phase::Asking;
        }
    }

    pub fn stop(&mut self) {
        if matches!(self.phase, Phase::Asking) {
            self.phase = Phase::Stopped;
        }
    }

    pub fn ask(&self) -> &Ask {
        &self.ask
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    pub fn asking(&self) -> bool {
        matches!(self.phase, Phase::Asking)
    }

    /// Every line in the time is here.
    pub fn complete(&self) -> bool {
        matches!(self.phase, Phase::All) && !self.old
    }

    /// Something was read, also when the search of now leaves all of it out.
    pub fn knows(&self) -> bool {
        !self.lines.is_empty() || !self.known.is_empty()
    }

    pub fn failure(&self) -> Option<&CloudError> {
        match &self.phase {
            Phase::Failed(e) => Some(e),
            _ => None,
        }
    }

    pub fn mistake(&self) -> Option<&QueryError> {
        match &self.phase {
            Phase::Mistake(mistake) => Some(mistake),
            _ => None,
        }
    }

    pub fn nothing(&self) -> Option<Nothing> {
        let known = self.had > 0;
        Some(match &self.phase {
            _ if !self.lines.is_empty() => return None,
            Phase::Asking | Phase::More => Nothing::Asking,
            Phase::All => Nothing::NoLines,
            Phase::Failed(_) | Phase::Stopped if known => Nothing::NoMatch,
            Phase::Failed(_) => Nothing::Failed,
            Phase::Stopped => Nothing::Stopped,
            Phase::Mistake(_) => Nothing::Mistake,
        })
    }

    /// "No lines in the last hour with these filters". Only said when everything was read.
    pub fn no_lines(&self) -> String {
        let filtered = if self.ask.query.trim().is_empty() {
            ""
        } else {
            " with these filters"
        };
        format!("No lines in the {}{filtered}", self.ask.span.words())
    }

    /// How many lines there are: "at least" until every one was read.
    pub fn tally(&self) -> Option<String> {
        let n = self.lines.len();
        let lines = plural(n as u64, "line", "lines");
        match n {
            0 => None,
            _ if self.complete() => Some(format!("{lines} in the {}", self.ask.span.words())),
            _ => Some(format!("At least {lines}")),
        }
    }

    /// The time of the oldest line of this reading.
    fn back_to(&self) -> Option<OffsetDateTime> {
        self.lines.last().filter(|_| !self.old).and_then(|line| line.time)
    }

    /// The line below the list: the count, and how far back was read.
    pub fn foot(&self, clock: Clock) -> Option<String> {
        let tally = self.tally()?;
        let back = self.back_to().map(|t| when(t, clock));
        Some(match (&self.phase, back) {
            (Phase::Asking, _) if self.old => format!("{tally} · reading again…"),
            (Phase::Asking, _) => format!("{tally} · reading older lines…"),
            (Phase::More, Some(back)) => format!("{tally} · read back to {back}"),
            _ => tally,
        })
    }

    /// What is missing and why, and from when the lines are that stayed. One text for the one bar.
    /// `said` is true when the reason stands elsewhere on the screen already.
    pub fn missing(&self, clock: Clock, said: bool) -> Option<String> {
        let why = match &self.phase {
            Phase::Failed(_) if said => Some(String::new()),
            Phase::Failed(e) => Some(why(e)),
            Phase::Stopped => None,
            _ => return None,
        };
        let from = self.read_at.map(|t| when(t, clock)).unwrap_or_default();
        let back = self.back_to().map(|t| when(t, clock));
        let (what, rest) = match (self.lines.is_empty(), back) {
            (true, _) if self.had == 0 => return None,
            (true, _) => (
                "The log could not be read",
                "There may be more lines than were read before.".to_string(),
            ),
            (false, Some(back)) => {
                let text = format!("Lines before {back} could not be read");
                return Some(match why {
                    Some(why) => format!("{text}. {why}").trim_end().to_string(),
                    None => format!("Reading was stopped at {back}."),
                });
            }
            (false, None) => (
                "The log could not be read again",
                format!("These lines are from {from}."),
            ),
        };
        Some(match why {
            Some(why) if why.is_empty() => format!("{what}. {rest}"),
            Some(why) => format!("{what}. {why} {rest}"),
            None => format!("Reading was stopped. {rest}"),
        })
    }

    /// The same lines again when they were kept: only what Google sent, in its order.
    pub fn read_at(&self) -> Option<OffsetDateTime> {
        self.read_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-12-28 14:00 UTC);
    const UTC: Clock = (datetime!(2026-12-28 14:10 UTC), UtcOffset::UTC);

    fn line(minutes_ago: i64, severity: &str, text: &str) -> Line {
        Line::read(json!({
            "insertId": format!("{minutes_ago}{severity}"),
            "timestamp": stamp(NOW - Duration::minutes(minutes_ago)),
            "severity": severity,
            "textPayload": text,
        }))
    }

    fn page(lines: Vec<Line>, next: Option<&str>) -> Result<Page, CloudError> {
        Ok(Page {
            lines,
            next: next.map(str::to_string),
        })
    }

    fn ask(query: &str) -> Ask {
        Ask {
            query: query.into(),
            span: Span::Hour1,
        }
    }

    fn refused() -> CloudError {
        let kind = ErrorKind::PermissionDenied {
            permission: Some("logging.logEntries.list".into()),
            resource: None,
        };
        CloudError::new(kind, "no")
    }

    /// Two lines read, and older ones to come.
    fn begun() -> Reading {
        let mut reading = Reading::new(ask(""), NOW);
        reading.place(
            page(
                vec![line(1, "ERROR", "payment failed"), line(15, "INFO", "started")],
                Some("t1"),
            ),
            NOW,
        );
        reading
    }

    #[test]
    fn the_question_names_the_search_and_the_time() {
        let all = Reading::new(ask(" "), NOW);
        let step = all.step().unwrap();
        assert_eq!(step.filter, "timestamp>=\"2026-12-28T13:00:00Z\"");
        assert_eq!(step.token, None);
        let some = Reading::new(ask("severity>=ERROR OR timeout -- mine"), NOW);
        let filter = some.step().unwrap().filter;
        assert_eq!(
            filter,
            "(severity>=ERROR OR timeout)\ntimestamp>=\"2026-12-28T13:00:00Z\""
        );
        // What is sent reads as the search and the time together, never as one of them alone.
        let tree = query::parse(&filter).unwrap();
        assert!(matches!(tree, Tree::And(parts) if parts.len() == 2));
        let two = Reading::new(ask("severity>=ERROR\nresource.type=\"gcs_bucket\""), NOW);
        assert_eq!(two.step().unwrap().filter.lines().count(), 2);
    }

    #[test]
    fn the_count_says_at_least_until_every_line_was_read() {
        let mut reading = begun();
        assert!(matches!(reading.phase(), Phase::More));
        assert_eq!(reading.step(), None);
        assert_eq!(reading.tally().unwrap(), "At least 2 lines");
        assert_eq!(reading.foot(UTC).unwrap(), "At least 2 lines · read back to 13:45");
        reading.older();
        assert_eq!(reading.step().unwrap().token.as_deref(), Some("t1"));
        assert_eq!(reading.foot(UTC).unwrap(), "At least 2 lines · reading older lines…");
        reading.place(page(vec![line(50, "INFO", "ready")], None), NOW);
        assert!(reading.complete());
        assert_eq!(reading.foot(UTC).unwrap(), "3 lines in the last hour");
        assert_eq!(reading.missing(UTC, false), None);
    }

    #[test]
    fn an_empty_answer_with_more_to_come_is_not_the_end() {
        let mut reading = Reading::new(ask("timeout"), NOW);
        assert_eq!(reading.nothing(), Some(Nothing::Asking));
        reading.place(page(vec![], Some("go-on")), NOW);
        assert_eq!(reading.nothing(), Some(Nothing::Asking));
        assert_eq!(reading.step().unwrap().token.as_deref(), Some("go-on"));
        reading.place(page(vec![], None), NOW);
        assert_eq!(reading.nothing(), Some(Nothing::NoLines));
        assert_eq!(reading.no_lines(), "No lines in the last hour with these filters");
        assert_eq!(Reading::new(ask(""), NOW).no_lines(), "No lines in the last hour");
        assert_eq!(reading.tally(), None);
    }

    #[test]
    fn a_failure_keeps_what_was_read_and_says_what_is_missing() {
        // From the start: nothing is known, so the failure stands in the place of the list.
        let mut first = Reading::new(ask(""), NOW);
        first.place(Err(refused()), NOW);
        assert_eq!(first.nothing(), Some(Nothing::Failed));
        assert_eq!(first.missing(UTC, false), None);
        assert_eq!(first.tally(), None);
        // While reading older lines: the lines stay, the count stays "at least".
        let mut reading = begun();
        reading.older();
        reading.place(Err(refused()), NOW);
        assert_eq!(reading.nothing(), None);
        assert_eq!(reading.tally().unwrap(), "At least 2 lines");
        let missing = reading.missing(UTC, false).unwrap();
        assert_eq!(
            missing,
            "Lines before 13:45 could not be read. You need logging.logEntries.list."
        );
        // Trying again goes on where it stopped.
        reading.again();
        assert_eq!(reading.step().unwrap().token.as_deref(), Some("t1"));
        reading.place(page(vec![], None), NOW);
        assert!(reading.complete());
        // After everything was read: a refresh that fails keeps the lines, with their time.
        let later = NOW + Duration::minutes(5);
        reading.search(ask(""), later);
        assert_eq!(reading.foot(UTC).unwrap(), "At least 2 lines · reading again…");
        reading.place(Err(CloudError::new(ErrorKind::Offline, "dns")), later);
        assert_eq!(reading.lines().len(), 2);
        assert!(!reading.complete());
        assert_eq!(reading.tally().unwrap(), "At least 2 lines");
        assert_eq!(
            reading.missing(UTC, false).unwrap(),
            "The log could not be read again. Can't reach Google Cloud. These lines are from 14:00."
        );
    }

    #[test]
    fn a_search_shows_the_old_lines_that_match_until_new_ones_arrive() {
        let mut reading = begun();
        reading.search(ask("severity>=ERROR"), NOW);
        let shown: Vec<_> = reading.lines().iter().map(|l| l.message.as_str()).collect();
        assert_eq!(shown, ["payment failed"]);
        assert_eq!(reading.tally().unwrap(), "At least 1 line");
        // Google can't be asked: the line stays, and the bar says there may be more.
        reading.place(Err(CloudError::new(ErrorKind::Offline, "dns")), NOW);
        assert_eq!(reading.lines().len(), 1);
        assert!(
            reading
                .missing(UTC, false)
                .unwrap()
                .ends_with("These lines are from 14:00.")
        );
        // Without a match it is "no match in what was read", never "no lines".
        reading.search(ask("nothing-like-this"), NOW);
        reading.place(Err(CloudError::new(ErrorKind::Offline, "dns")), NOW);
        assert_eq!(reading.nothing(), Some(Nothing::NoMatch));
        assert_eq!(
            reading.missing(UTC, false).unwrap(),
            "The log could not be read. Can't reach Google Cloud. There may be more lines than were read before."
        );
        // A shorter time drops the lines that are older.
        let mut short = begun();
        short.search(
            Ask {
                query: String::new(),
                span: Span::Min5,
            },
            NOW,
        );
        assert_eq!(short.lines().len(), 1);
        // The new answer takes the place of the old lines, also when it is empty.
        short.place(page(vec![], None), NOW);
        assert_eq!(short.nothing(), Some(Nothing::NoLines));
        assert_eq!(short.no_lines(), "No lines in the last 5 minutes");
    }

    #[test]
    fn a_search_that_cannot_be_read_asks_nothing_and_keeps_the_lines() {
        let mut reading = begun();
        reading.search(ask("severity>=("), NOW);
        assert!(reading.mistake().is_some());
        assert_eq!(reading.step(), None);
        assert_eq!(reading.lines().len(), 2);
        assert_eq!(reading.tally().unwrap(), "At least 2 lines");
        let mut empty = Reading::new(ask("a.b=~\"(\""), NOW);
        assert_eq!(empty.nothing(), Some(Nothing::Mistake));
        empty.search(ask("a"), NOW);
        assert_eq!(empty.nothing(), Some(Nothing::Asking));
    }

    #[test]
    fn stopping_keeps_the_lines_and_can_go_on() {
        let mut reading = begun();
        reading.older();
        reading.stop();
        assert_eq!(reading.step(), None);
        assert_eq!(reading.missing(UTC, false).unwrap(), "Reading was stopped at 13:45.");
        // An answer that arrives after the stop changes nothing.
        reading.place(page(vec![line(59, "INFO", "late")], None), NOW);
        assert_eq!(reading.lines().len(), 2);
        reading.again();
        assert_eq!(reading.step().unwrap().token.as_deref(), Some("t1"));
        let mut first = Reading::new(ask(""), NOW);
        first.stop();
        assert_eq!(first.nothing(), Some(Nothing::Stopped));
    }

    #[test]
    fn a_time_on_another_day_says_the_day() {
        let reading = begun();
        let tomorrow = (NOW + Duration::days(1), UtcOffset::UTC);
        assert_eq!(
            reading.foot(tomorrow).unwrap(),
            "At least 2 lines · read back to 28 Dec 2026, 13:45"
        );
        let east = (NOW, UtcOffset::from_hms(2, 0, 0).unwrap());
        assert_eq!(reading.foot(east).unwrap(), "At least 2 lines · read back to 15:45");
    }

    #[test]
    fn a_longer_time_is_offered_until_the_longest() {
        assert_eq!(Span::Hour1.longer(), Some(Span::Hour6));
        assert_eq!(Span::Hour1.longer().unwrap().offer(), "Last 6 hours");
        assert_eq!(Span::Day7.longer(), None);
        assert_eq!(Span::of("15 min"), Some(Span::Min15));
        assert_eq!(Span::default().length(), Duration::hours(1));
    }
}

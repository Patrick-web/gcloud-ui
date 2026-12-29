//! Reading the lines of a log: which are on the screen, how far back was read, what is missing,
//! and the words for each of these. A failure never looks like "no lines".

use super::entry::Line;
use super::query::{self, Entry, QueryError, Tree};
use crate::format::{at_time, plural};
use crate::{CloudError, ErrorKind};
use std::collections::HashSet;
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

/// The time a search looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Time {
    /// One of the six buttons.
    Span(Span),
    /// A typed span: so many seconds back from now.
    Last(i64),
    /// From a moment to a later one.
    Between(OffsetDateTime, OffsetDateTime),
}

impl Default for Time {
    fn default() -> Self {
        Self::Span(Span::default())
    }
}

/// The longest typed span: Google keeps lines for thirty days unless told otherwise.
const LONGEST: i64 = 30 * 86_400;

impl Time {
    /// The button that is pressed in, when it is one of the six.
    pub fn span(self) -> Option<Span> {
        match self {
            Self::Span(span) => Some(span),
            _ => None,
        }
    }

    /// A span as it is typed: `2h`, `90 min`, `3 days`. At most thirty days.
    pub fn typed(text: &str) -> Option<Self> {
        let text = text.trim().to_lowercase();
        let digits = text.chars().take_while(char::is_ascii_digit).count();
        let n: i64 = text[..digits].parse().ok()?;
        let unit = match text[digits..].trim() {
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
            "d" | "day" | "days" => 86_400,
            "w" | "week" | "weeks" => 7 * 86_400,
            _ => return None,
        };
        let seconds = n.checked_mul(unit)?;
        (1..=LONGEST).contains(&seconds).then_some(Self::Last(seconds))
    }

    /// From when to when it looks, asked now.
    pub fn window(self, now: OffsetDateTime) -> (OffsetDateTime, OffsetDateTime) {
        match self {
            Self::Span(span) => (now - span.length(), now),
            Self::Last(seconds) => (now - Duration::seconds(seconds), now),
            Self::Between(from, to) => (from, to),
        }
    }

    /// In a sentence, after "in the".
    pub fn words(self) -> String {
        match self {
            Self::Span(span) => span.words().to_string(),
            Self::Last(seconds) => {
                let (n, one, many) = match seconds {
                    s if s % 86_400 == 0 => (s / 86_400, "day", "days"),
                    s if s % 3600 == 0 => (s / 3600, "hour", "hours"),
                    s if s % 60 == 0 => (s / 60, "minute", "minutes"),
                    s => (s, "second", "seconds"),
                };
                match n {
                    1 => format!("last {one}"),
                    _ => format!("last {}", plural(n, one, many)),
                }
            }
            Self::Between(..) => "chosen time".to_string(),
        }
    }

    /// On a button: "Last 2 hours", "13:00 to 13:30".
    pub fn label(self, clock: Clock) -> String {
        match self {
            Self::Between(from, to) => format!("{} to {}", when(from, clock), when(to, clock)),
            _ => {
                let words = self.words();
                format!("L{}", &words[1..])
            }
        }
    }

    /// As it is kept between visits.
    pub fn key(self) -> String {
        match self {
            Self::Span(span) => span.key().to_string(),
            Self::Last(seconds) => format!("last:{seconds}"),
            Self::Between(from, to) => format!("between:{}:{}", from.unix_timestamp(), to.unix_timestamp()),
        }
    }

    pub fn of(key: &str) -> Option<Self> {
        if let Some(seconds) = key.strip_prefix("last:") {
            let seconds = seconds.parse().ok().filter(|s| (1..=LONGEST).contains(s))?;
            return Some(Self::Last(seconds));
        }
        if let Some((from, to)) = key.strip_prefix("between:").and_then(|k| k.split_once(':')) {
            let at = |t: &str| OffsetDateTime::from_unix_timestamp(t.parse().ok()?).ok();
            let (from, to) = (at(from)?, at(to)?);
            return (from < to).then_some(Self::Between(from, to));
        }
        Span::of(key).map(Self::Span)
    }

    /// The next longer time, to look further when nothing was found.
    pub fn longer(self) -> Option<Span> {
        match self {
            Self::Span(span) => span.longer(),
            Self::Last(seconds) => Span::ALL.into_iter().find(|s| s.length().whole_seconds() > seconds),
            Self::Between(..) => None,
        }
    }
}

/// A moment as it is typed: `13:00`, `13:00:30`, `2026-12-29` or `2026-12-29 13:00`. A time alone is of today.
pub fn moment(text: &str, (now, offset): Clock) -> Option<OffsetDateTime> {
    let number = |t: &str| t.parse::<u8>().ok();
    let day = |text: &str| {
        let mut parts = text.split('-');
        let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
        let month = time::Month::try_from(number(m)?).ok()?;
        let date = time::Date::from_calendar_date(y.parse().ok()?, month, number(d)?).ok();
        date.filter(|_| parts.next().is_none())
    };
    let hour = |text: &str| {
        let mut parts = text.split(':');
        let (h, m) = (number(parts.next()?)?, number(parts.next()?)?);
        let s = parts.next().map_or(Some(0), number)?;
        let time = time::Time::from_hms(h, m, s).ok();
        time.filter(|_| parts.next().is_none())
    };
    let text = text.trim().replace('T', " ");
    let mut parts = text.split_whitespace();
    let (first, second) = (parts.next()?, parts.next());
    if parts.next().is_some() {
        return None;
    }
    let today = now.to_offset(offset).date();
    let (date, time) = match (second, first.contains(':')) {
        (Some(second), _) => (day(first)?, hour(second)?),
        (None, true) => (today, hour(first)?),
        (None, false) => (day(first)?, time::Time::MIDNIGHT),
    };
    Some(time::PrimitiveDateTime::new(date, time).assume_offset(offset))
}

/// A moment as `moment` reads it: `2026-12-29 13:00`, with the seconds when it has some.
pub fn moment_text(t: OffsetDateTime, offset: UtcOffset) -> String {
    let t = t.to_offset(offset);
    let (date, h, m) = (t.date(), t.hour(), t.minute());
    let day = format!("{}-{:02}-{:02}", date.year(), date.month() as u8, date.day());
    match t.second() {
        0 => format!("{day} {h:02}:{m:02}"),
        s => format!("{day} {h:02}:{m:02}:{s:02}"),
    }
}

/// What is searched for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ask {
    /// In Google's query language. Empty is every line.
    pub query: String,
    pub time: Time,
}

/// One question to Google.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub filter: String,
    pub token: Option<String>,
    /// The oldest lines first: for what was written after a moment. The list reads the newest first.
    pub oldest_first: bool,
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
    /// The end of the time: now when the search began, unless an end was chosen.
    to: OffsetDateTime,
    filter: String,
    token: Option<String>,
    phase: Phase,
    lines: Vec<Line>,
    /// The lines on the screen are from an earlier reading.
    old: bool,
    /// While the same search is read for another time: how far back that was read before.
    covered: Option<OffsetDateTime>,
    /// The count of a whole answer, which a search that can't be read leaves as it was.
    counted: Option<String>,
    /// Everything of that earlier reading. A wider search brings back what a narrow one left out.
    known: Vec<Line>,
    read_at: Option<OffsetDateTime>,
    /// So many lines were here when the search began.
    had: usize,
    /// The search as Google reads it, without the time. Empty is every line.
    wanted: String,
    /// When the search began. What Live brings after it stays when the answer comes.
    began: OffsetDateTime,
    /// So many of the oldest lines were let go, because the list holds no more than `HELD`.
    let_go: usize,
    /// What the app says between the lines, the newest first.
    notes: Vec<Line>,
    goes_on: Option<OffsetDateTime>,
}

/// The permission for the Data Access lines of the audit log.
pub const DATA_ACCESS: &str = "logging.privateLogEntries.list";

/// The list holds at most so many lines. Live lets the oldest go.
pub const HELD: usize = 100_000;

/// A time as a search writes it.
pub fn stamp(t: OffsetDateTime) -> String {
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
            to: now,
            filter: String::new(),
            token: None,
            phase: Phase::All,
            lines: vec![],
            old: false,
            covered: None,
            counted: None,
            known: vec![],
            read_at: None,
            had: 0,
            wanted: String::new(),
            began: now,
            let_go: 0,
            notes: vec![],
            goes_on: None,
        };
        new.search(ask, now);
        new
    }

    /// Starts over. The lines that are here and still match stay until the new ones arrive.
    pub fn search(&mut self, ask: Ask, now: OffsetDateTime) {
        let read = query::parse(&ask.query).and_then(|tree| Ok((query::compile(&tree)?, tree)));
        let time = ask.time;
        let again = ask.query == self.ask.query && self.read_at.is_some();
        self.covered = again.then(|| self.unread_before().unwrap_or(self.from));
        if self.complete() {
            self.counted = self.tally();
        } else if !matches!(self.phase, Phase::Mistake(_)) {
            self.counted = None;
        }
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
        (self.from, self.to) = time.window(now);
        let (from, to) = (self.from, self.to);
        let ends = matches!(time, Time::Between(..));
        let stays = |line: &&Line| {
            let inside = line.time.is_none_or(|t| t >= from && (!ends || t <= to));
            inside && wanted.matches(&Entry::new(&line.raw))
        };
        self.lines = self.known.iter().filter(stays).cloned().collect();
        let time = match ends {
            true => format!("timestamp>=\"{}\"\ntimestamp<=\"{}\"", stamp(from), stamp(to)),
            false => format!("timestamp>=\"{}\"", stamp(from)),
        };
        self.wanted = match tree {
            Tree::All => String::new(),
            tree => format!("({})", query::text(&tree).replace('\n', " AND ")),
        };
        self.filter = match self.wanted.is_empty() {
            true => time,
            false => format!("{}\n{time}", self.wanted),
        };
        self.began = now;
        self.let_go = 0;
        // A note belongs to the stream it came from, and to no search.
        self.notes.clear();
        self.token = None;
        self.phase = Phase::Asking;
    }

    /// What to ask Google next, while an answer is awaited.
    pub fn step(&self) -> Option<Step> {
        matches!(self.phase, Phase::Asking).then(|| Step {
            filter: self.filter.clone(),
            token: self.token.clone(),
            oldest_first: false,
        })
    }

    pub fn place(&mut self, answer: Result<Page, CloudError>, now: OffsetDateTime) {
        if !matches!(self.phase, Phase::Asking) {
            return;
        }
        let page = match answer {
            Ok(page) => page,
            Err(e) => {
                // A time of an earlier limit says nothing about this failure.
                self.goes_on = None;
                if let ErrorKind::Quota { retry_after_secs } = e.kind {
                    // Google counts the reads of a minute.
                    let secs = retry_after_secs.filter(|s| *s > 0).unwrap_or(60);
                    self.goes_on = Some(now + Duration::seconds(secs as i64));
                }
                self.phase = Phase::Failed(e);
                return;
            }
        };
        let got = !page.lines.is_empty();
        self.token = page.next.filter(|t| !t.is_empty());
        if got || self.token.is_none() {
            let mut new = page.lines;
            if std::mem::take(&mut self.old) {
                // What Live brought after the search began stays: the answer can be older than that.
                let began = self.began;
                self.lines.retain(|l| l.time.is_some_and(|t| t > began));
                self.known.clear();
            }
            // Google can repeat lines on the next page, and Live can have brought them already.
            if let Some(newest) = new.first().map(|l| l.time) {
                let near = self.lines.iter().rev().take_while(|l| l.time <= newest);
                let here: HashSet<&str> = near.map(|l| l.key.as_str()).collect();
                new.retain(|l| !here.contains(l.key.as_str()));
            }
            self.lines.extend(new);
            self.read_at = Some(now);
        }
        self.phase = match (&self.token, got) {
            (None, _) => Phase::All,
            (Some(_), true) => Phase::More,
            // Google answers with nothing and "go on" when a search takes long.
            (Some(_), false) => Phase::Asking,
        };
    }

    /// The search as Google reads it, without the time. Empty is every line.
    pub fn wanted(&self) -> &str {
        &self.wanted
    }

    /// Whether this line stands in the list. A new line is looked for among the newest only.
    pub fn has(&self, line: &Line) -> bool {
        let newer = self.lines.iter().take_while(|l| l.time >= line.time);
        newer.into_iter().any(|l| l.key == line.key)
    }

    /// New lines of Live, above the others. A line that is here already is not taken twice.
    pub fn add(&mut self, new: Vec<Line>, now: OffsetDateTime) {
        self.to = self.to.max(now);
        let (notes, new): (Vec<Line>, Vec<Line>) = new.into_iter().partition(Line::is_note);
        self.notes.splice(0..0, notes);
        let mut new: Vec<Line> = new.into_iter().filter(|l| !self.has(l)).collect();
        if new.is_empty() || matches!(self.phase, Phase::Mistake(_)) {
            return;
        }
        new.sort_by_key(|a| std::cmp::Reverse(a.time));
        // A line can arrive late, with a time before one that stands here.
        let late = new.last().map(|l| l.time) < self.lines.first().map(|l| l.time);
        self.lines.splice(0..0, new);
        if late {
            self.lines.sort_by_key(|a| std::cmp::Reverse(a.time));
        }
        let over = self.lines.len().saturating_sub(HELD);
        self.lines.truncate(HELD);
        self.let_go += over;
        self.read_at = Some(now);
    }

    /// Live was stopped: the time is from where the search began to now, and moves no more.
    pub fn fix(&mut self, now: OffsetDateTime) {
        self.to = self.to.max(now);
        self.ask.time = Time::Between(self.from, self.to);
    }

    /// Reads the next older lines.
    pub fn older(&mut self) {
        if matches!(self.phase, Phase::More) {
            self.phase = Phase::Asking;
        }
    }

    /// When reading goes on by itself, after Google's limit on reads.
    pub fn goes_on(&self) -> Option<OffsetDateTime> {
        self.goes_on.filter(|_| matches!(self.phase, Phase::Failed(_)))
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

    /// What the list shows: the lines, and between them the notes of the app, each at its time.
    pub fn listed(&self) -> Vec<&Line> {
        let mut notes = self.notes.iter().peekable();
        let mut all = Vec::with_capacity(self.lines.len() + self.notes.len());
        for line in &self.lines {
            while let Some(note) = notes.next_if(|note| note.time >= line.time) {
                all.push(note);
            }
            all.push(line);
        }
        all.extend(notes);
        all
    }

    pub fn asking(&self) -> bool {
        matches!(self.phase, Phase::Asking)
    }

    /// Every line in the time is here.
    pub fn complete(&self) -> bool {
        matches!(self.phase, Phase::All) && !self.old
    }

    /// The lines of this search. None while the screen still holds those of the search before.
    pub fn own(&self) -> &[Line] {
        match self.old {
            true => &[],
            false => &self.lines,
        }
    }

    /// The question for everything older than the lines of this search. None when all was read,
    /// and while the search can't be read.
    pub fn rest(&self) -> Option<Step> {
        let read = self.complete() || matches!(self.phase, Phase::Mistake(_));
        (!read).then(|| Step {
            filter: self.filter.clone(),
            token: self.token.clone().filter(|_| !self.old),
            oldest_first: false,
        })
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
        format!("No lines in the {}{filtered}", self.ask.time.words())
    }

    /// How many lines there are: "at least" until every one was read.
    pub fn tally(&self) -> Option<String> {
        let n = self.lines.len();
        let lines = plural(n as u64, "line", "lines");
        match n {
            0 => None,
            _ if matches!(self.phase, Phase::Mistake(_)) && self.counted.is_some() => self.counted.clone(),
            _ if self.complete() => Some(format!("{lines} in the {}", self.ask.time.words())),
            _ => Some(format!("At least {lines}")),
        }
    }

    /// From when to when the search looks.
    pub fn window(&self) -> (OffsetDateTime, OffsetDateTime) {
        (self.from, self.to)
    }

    /// Before this moment the time was not read yet. Nothing when all of it was read.
    pub fn unread_before(&self) -> Option<OffsetDateTime> {
        match self.phase {
            Phase::All | Phase::Mistake(_) => None,
            // The first answer is awaited: the foot says that it reads.
            // What a wider time adds to what was read before is known to be unread.
            Phase::Asking if self.old => self.covered.filter(|c| *c > self.from),
            // Also with the lines of an earlier read: blank would look like a time without lines.
            _ => Some(self.lines.last().and_then(|l| l.time).unwrap_or(self.to)),
        }
    }

    /// The time of the oldest line of this reading.
    fn back_to(&self) -> Option<OffsetDateTime> {
        self.lines.last().filter(|_| !self.old).and_then(|line| line.time)
    }

    /// The line below the list: the count, and how far back was read.
    pub fn foot(&self, clock: Clock, slow: bool) -> Option<String> {
        let tally = self.tally()?;
        let back = self.back_to().map(|t| when(t, clock));
        let tally = match self.let_go {
            0 => tally,
            n => format!(
                "{tally} · {} let go",
                plural(n as u64, "older line was", "older lines were")
            ),
        };
        Some(match (&self.phase, back) {
            (Phase::Asking, _) if slow => format!("{tally} · still reading…"),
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
        let next = self
            .goes_on()
            .map(|t| format!(" Reading goes on at {}.", when(t, clock)));
        let next = next.unwrap_or_default();
        let back = self.back_to().map(|t| when(t, clock));
        let (what, rest) = match (self.lines.is_empty(), back) {
            (true, _) if self.had == 0 => return None,
            (true, _) => (
                "The log could not be read",
                "There may be more lines than were read before.".to_string(),
            ),
            (false, Some(back)) => {
                let whole = format!("Complete from {back} to {}.", when(self.to, clock));
                return Some(match why {
                    Some(why) => {
                        let text = format!("{whole} Older lines could not be read. {why}");
                        format!("{}{next}", text.trim_end())
                    }
                    None => format!("Reading was stopped. {whole} Nothing can be said about older lines."),
                });
            }
            (false, None) => (
                "The log could not be read again",
                format!("These lines are from {from}."),
            ),
        };
        Some(match why {
            Some(why) if why.is_empty() => format!("{what}. {rest}{next}"),
            Some(why) => format!("{what}. {why} {rest}{next}"),
            None => format!("Reading was stopped. {rest} Nothing can be said about the rest."),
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
            time: Time::Span(Span::Hour1),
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
        assert_eq!(
            reading.foot(UTC, false).unwrap(),
            "At least 2 lines · read back to 13:45"
        );
        reading.older();
        assert_eq!(reading.step().unwrap().token.as_deref(), Some("t1"));
        assert_eq!(
            reading.foot(UTC, false).unwrap(),
            "At least 2 lines · reading older lines…"
        );
        reading.place(page(vec![line(50, "INFO", "ready")], None), NOW);
        assert!(reading.complete());
        assert_eq!(reading.foot(UTC, false).unwrap(), "3 lines in the last hour");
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
            "Complete from 13:45 to 14:00. Older lines could not be read. You need logging.logEntries.list."
        );
        // Trying again goes on where it stopped.
        reading.again();
        assert_eq!(reading.step().unwrap().token.as_deref(), Some("t1"));
        reading.place(page(vec![], None), NOW);
        assert!(reading.complete());
        // After everything was read: a refresh that fails keeps the lines, with their time.
        let later = NOW + Duration::minutes(5);
        reading.search(ask(""), later);
        assert_eq!(reading.foot(UTC, false).unwrap(), "At least 2 lines · reading again…");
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
                time: Time::Span(Span::Min5),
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
    fn while_a_wider_time_is_read_what_it_adds_is_not_read() {
        let hour = Ask {
            query: String::new(),
            time: Time::Span(Span::Hour1),
        };
        let mut reading = Reading::new(hour.clone(), NOW);
        reading.place(page(vec![line(1, "INFO", "one")], None), NOW);
        let day = Ask {
            time: Time::Span(Span::Day1),
            ..hour.clone()
        };
        reading.search(day.clone(), NOW);
        assert_eq!(reading.unread_before(), Some(NOW - Duration::hours(1)));
        // Asked once more before the answer came: still only that hour was read.
        reading.search(day, NOW);
        assert_eq!(reading.unread_before(), Some(NOW - Duration::hours(1)));
        reading.search(hour, NOW);
        assert_eq!(reading.unread_before(), None);
    }

    #[test]
    fn a_search_that_cannot_be_read_leaves_the_count_as_it_was() {
        let mut reading = Reading::new(ask(""), NOW);
        reading.place(page(vec![line(1, "INFO", "one")], None), NOW);
        reading.search(ask("severity>=("), NOW);
        reading.search(ask("severity>=(("), NOW);
        assert_eq!(reading.tally().unwrap(), "1 line in the last hour");
    }

    #[test]
    fn after_a_first_read_that_failed_the_whole_time_is_not_read() {
        let ask = Ask {
            query: String::new(),
            time: Time::Span(Span::Hour1),
        };
        let mut reading = Reading::new(ask.clone(), NOW);
        reading.search(ask, NOW);
        reading.place(Err(CloudError::unexpected("broken")), NOW);
        assert_eq!(reading.unread_before(), Some(NOW));
    }

    #[test]
    fn after_a_failed_read_again_the_time_before_the_oldest_line_is_not_read() {
        let ask = Ask {
            query: String::new(),
            time: Time::Span(Span::Hour1),
        };
        let mut reading = Reading::new(ask.clone(), NOW);
        let oldest = NOW - Duration::minutes(20);
        let line = Line::read(json!({"insertId": "a", "timestamp": stamp(oldest)}));
        let page = Page {
            lines: vec![line],
            next: Some("2".into()),
        };
        reading.place(Ok(page), NOW);
        reading.search(ask, NOW);
        reading.place(Err(CloudError::unexpected("broken")), NOW);
        assert_eq!(reading.unread_before(), Some(oldest));
    }

    #[test]
    fn a_page_that_repeats_lines_adds_them_once() {
        let ask = Ask {
            query: String::new(),
            time: Time::Span(Span::Hour1),
        };
        let mut reading = Reading::new(ask, NOW);
        let page = |lines, next: Option<&str>| {
            Ok(Page {
                lines,
                next: next.map(str::to_string),
            })
        };
        let line = |ago: i64, id: &str| {
            let stamp = stamp(NOW - Duration::minutes(ago));
            Line::read(json!({"insertId": id, "timestamp": stamp}))
        };
        reading.place(page(vec![line(1, "a"), line(2, "b"), line(2, "c")], Some("2")), NOW);
        reading.older();
        reading.place(page(vec![line(2, "b"), line(2, "c"), line(3, "d")], None), NOW);
        let ids: Vec<_> = reading.lines().iter().map(|l| l.raw["insertId"].clone()).collect();
        assert_eq!(ids, ["a", "b", "c", "d"]);
    }

    #[test]
    fn at_the_limit_on_reads_the_bar_says_when_reading_goes_on() {
        let limited = |secs| {
            Err(CloudError {
                kind: ErrorKind::Quota { retry_after_secs: secs },
                ..CloudError::unexpected("limit")
            })
        };
        let ask = Ask {
            query: String::new(),
            time: Time::Span(Span::Hour1),
        };
        let mut reading = Reading::new(ask, NOW);
        reading.place(limited(Some(120)), NOW);
        assert_eq!(reading.goes_on(), Some(NOW + Duration::seconds(120)));
        reading.again();
        assert_eq!(reading.goes_on(), None, "it is being asked");
        // Google does not always say how long: it counts the reads of a minute.
        reading.place(limited(None), NOW);
        assert_eq!(reading.goes_on(), Some(NOW + Duration::seconds(60)));
        reading.again();
        reading.place(Err(CloudError::unexpected("broken")), NOW);
        assert_eq!(reading.goes_on(), None, "the limit is of the past");
    }

    #[test]
    fn stopping_keeps_the_lines_and_can_go_on() {
        let mut reading = begun();
        reading.older();
        reading.stop();
        assert_eq!(reading.step(), None);
        assert_eq!(
            reading.missing(UTC, false).unwrap(),
            "Reading was stopped. Complete from 13:45 to 14:00. Nothing can be said about older lines."
        );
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
            reading.foot(tomorrow, false).unwrap(),
            "At least 2 lines · read back to 28 Dec 2026, 13:45"
        );
        let east = (NOW, UtcOffset::from_hms(2, 0, 0).unwrap());
        assert_eq!(
            reading.foot(east, false).unwrap(),
            "At least 2 lines · read back to 15:45"
        );
    }

    #[test]
    fn a_longer_time_is_offered_until_the_longest() {
        assert_eq!(Span::Hour1.longer(), Some(Span::Hour6));
        assert_eq!(Span::Hour1.longer().unwrap().offer(), "Last 6 hours");
        assert_eq!(Span::Day7.longer(), None);
        assert_eq!(Span::of("15 min"), Some(Span::Min15));
        assert_eq!(Span::default().length(), Duration::hours(1));
    }

    #[test]
    fn a_time_is_a_button_a_typed_span_or_a_from_and_a_to() {
        assert_eq!(Time::default(), Time::Span(Span::Hour1));
        assert_eq!(Time::typed("2h"), Some(Time::Last(7200)));
        assert_eq!(Time::typed(" 90 Min "), Some(Time::Last(5400)));
        assert_eq!(Time::typed("3 days"), Some(Time::Last(259_200)));
        assert_eq!(Time::typed("30d"), Some(Time::Last(LONGEST)));
        for wrong in ["", "h", "0h", "2", "2x", "31d", "-2h", "99999999999999999999h"] {
            assert_eq!(Time::typed(wrong), None, "{wrong}");
        }
        assert_eq!(Time::Last(7200).words(), "last 2 hours");
        assert_eq!(Time::Last(3600).words(), "last hour");
        assert_eq!(Time::Last(5400).words(), "last 90 minutes");
        assert_eq!(Time::Last(90).words(), "last 90 seconds");
        assert_eq!(Time::Last(7200).window(NOW), (NOW - Duration::hours(2), NOW));
        assert_eq!(Time::Last(7200).longer(), Some(Span::Hour6));
        assert_eq!(Time::Last(LONGEST).longer(), None);
        let clock = (NOW, UtcOffset::UTC);
        assert_eq!(Time::Last(7200).label(clock), "Last 2 hours");
        let (from, to) = (NOW - Duration::minutes(30), NOW - Duration::minutes(10));
        let between = Time::Between(from, to);
        assert_eq!(
            between.window(NOW + Duration::days(1)),
            (from, to),
            "it does not move with the clock"
        );
        assert_eq!(
            between.label(clock),
            format!("{} to {}", when(from, clock), when(to, clock))
        );
        assert_eq!(between.longer(), None);
        for time in [Time::Span(Span::Day7), Time::Last(5400), between] {
            assert_eq!(Time::of(&time.key()), Some(time));
        }
        assert_eq!(Time::of("between:20:10"), None, "an end before its start");
        assert_eq!(Time::of("last:0"), None);
    }

    #[test]
    fn a_moment_is_read_as_it_is_typed_in_the_zone_of_the_reader() {
        let zone = UtcOffset::from_hms(2, 0, 0).unwrap();
        let clock = (NOW, zone);
        let today = NOW.to_offset(zone).date();
        let at =
            |h, m, s| time::PrimitiveDateTime::new(today, time::Time::from_hms(h, m, s).unwrap()).assume_offset(zone);
        assert_eq!(moment("13:05", clock), Some(at(13, 5, 0)));
        assert_eq!(moment(" 13:05:30 ", clock), Some(at(13, 5, 30)));
        let day = moment("2026-02-03", clock).unwrap();
        assert_eq!(moment_text(day, zone), "2026-02-03 00:00");
        let full = moment("2026-02-03 04:05:06", clock).unwrap();
        assert_eq!(moment_text(full, zone), "2026-02-03 04:05:06");
        assert_eq!(moment("2026-02-03T04:05:06", clock), Some(full));
        assert_eq!(full.to_offset(UtcOffset::UTC).hour(), 2, "two hours earlier in UTC");
        for wrong in [
            "",
            "13",
            "25:00",
            "13:61",
            "2026-13-01",
            "2026-02-30",
            "13:00 13:00 13:00",
            "1:2:3:4",
        ] {
            assert_eq!(moment(wrong, clock), None, "{wrong}");
        }
    }

    #[test]
    fn a_search_with_an_end_asks_for_it_and_leaves_out_what_comes_later() {
        let mut reading = Reading::new(ask(""), NOW);
        reading.place(
            page(
                vec![line(1, "INFO", "a"), line(5, "INFO", "b"), line(30, "INFO", "c")],
                None,
            ),
            NOW,
        );
        assert_eq!(reading.unread_before(), None, "everything was read");
        let (from, to) = (NOW - Duration::minutes(40), NOW - Duration::minutes(3));
        let between = Ask {
            query: String::new(),
            time: Time::Between(from, to),
        };
        reading.search(between, NOW);
        assert_eq!(reading.window(), (from, to));
        let filter = reading.step().unwrap().filter;
        assert_eq!(
            filter,
            format!("timestamp>=\"{}\"\ntimestamp<=\"{}\"", stamp(from), stamp(to))
        );
        assert_eq!(reading.lines().len(), 2, "the line of a minute ago is after the end");
        assert_eq!(reading.unread_before(), None, "these are from the search before");
        reading.place(page(vec![line(5, "INFO", "b")], Some("next")), NOW);
        assert_eq!(reading.unread_before(), Some(NOW - Duration::minutes(5)));
        assert_eq!(reading.tally().unwrap(), "At least 1 line");
        reading.older();
        reading.place(page(vec![line(30, "INFO", "c")], None), NOW);
        assert_eq!(reading.unread_before(), None);
        assert_eq!(reading.tally().unwrap(), "2 lines in the chosen time");
    }
}

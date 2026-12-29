//! A time as it is said in English: "2h", "yesterday", "last friday 2pm to 4pm". Read on this
//! computer, against the clock and the zone of the reader.

use crate::logging::read::{Clock, LONGEST, Time};
use time::{Date, Duration, Month, PrimitiveDateTime};

pub const NOT_UNDERSTOOD: &str = "Not understood yet. Try \"yesterday\" or \"30 min\".";
pub const WRONG_ORDER: &str = "The end must be after the start.";
pub const TO_COME: &str = "That time is still to come.";

const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];
const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
/// What "around" takes on each side.
const AROUND: Duration = Duration::minutes(15);

/// What was written, as a time to look at.
pub fn read(text: &str, clock: Clock) -> Result<Time, &'static str> {
    let text = text.to_lowercase().replace([',', '.'], " ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = text.replace(" am", "am").replace(" pm", "pm").replace(" at ", " ");
    let text = text.strip_prefix("from ").unwrap_or(&text);
    if let Some(seconds) = back(text) {
        return Ok(Time::Last(seconds));
    }
    let said = Said::new(clock);
    if let Some(rest) = text.strip_prefix("since ") {
        let (day, time) = said.point(rest, false).ok_or(NOT_UNDERSTOOD)?;
        let from = said.at(day.unwrap_or(said.today), time.unwrap_or(time::Time::MIDNIGHT));
        return said.between(from, clock.0);
    }
    if let Some(rest) = text.strip_prefix("around ") {
        let (day, time) = said.point(rest, false).ok_or(NOT_UNDERSTOOD)?;
        let at = said.at(day.unwrap_or(said.today), time.ok_or(NOT_UNDERSTOOD)?);
        return said.between(at - AROUND, at + AROUND);
    }
    let parts = match text.strip_prefix("between ") {
        Some(rest) => Some(rest.split_once(" and ").ok_or(NOT_UNDERSTOOD)?),
        None => text.split_once(" to "),
    };
    if let Some((first, second)) = parts {
        let first = said.point(first, true).ok_or(NOT_UNDERSTOOD)?;
        let second = said.point(second, true).ok_or(NOT_UNDERSTOOD)?;
        // A day that is written once holds for both ends.
        let start = first.0.or(second.0).unwrap_or(said.today);
        let from = said.at(start, first.1.unwrap_or(time::Time::MIDNIGHT));
        let to = said.at(second.0.unwrap_or(start), second.1.unwrap_or(LAST_SECOND));
        return said.between(from, to);
    }
    let (first, last) = said.days(text).ok_or(NOT_UNDERSTOOD)?;
    said.between(said.at(first, time::Time::MIDNIGHT), said.at(last, LAST_SECOND))
}

const LAST_SECOND: time::Time = match time::Time::from_hms(23, 59, 59) {
    Ok(time) => time,
    Err(_) => time::Time::MIDNIGHT,
};

/// So many seconds back from now: "2h", "last 15 minutes", "30 min ago", "last hour".
fn back(text: &str) -> Option<i64> {
    let after = text.strip_prefix("last ").or_else(|| text.strip_prefix("past "));
    let rest = after.unwrap_or(text);
    let rest = rest.strip_suffix(" ago").unwrap_or(rest);
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let unit = match rest[digits..].trim() {
        "s" | "sec" | "secs" | "second" | "seconds" => 1,
        "m" | "min" | "mins" | "minute" | "minutes" => 60,
        "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
        "d" | "day" | "days" => 86_400,
        // "last week" alone is the week of the calendar, which `days` reads.
        "w" | "week" | "weeks" if digits > 0 => 7 * 86_400,
        _ => return None,
    };
    let count: i64 = match digits {
        0 => after.map(|_| 1)?,
        _ => rest[..digits].parse().ok()?,
    };
    let seconds = count.checked_mul(unit)?;
    (1..=LONGEST).contains(&seconds).then_some(seconds)
}

/// A time of day: "14:00", "2pm", "noon". A number alone is an hour only where `bare` allows it.
pub fn time_of_day(text: &str, bare: bool) -> Option<time::Time> {
    let text = text.trim().to_lowercase().replace(' ', "");
    let hms = |h, m, s| time::Time::from_hms(h, m, s).ok();
    match text.as_str() {
        "noon" => return hms(12, 0, 0),
        "midnight" => return hms(0, 0, 0),
        _ => {}
    }
    let after = text.strip_suffix("pm").map(|t| (t, true));
    let half = after.or_else(|| text.strip_suffix("am").map(|t| (t, false)));
    let digits = half.map_or(text.as_str(), |(t, _)| t);
    let mut parts = digits.split(':');
    let number = |t: &str| t.parse::<u8>().ok().filter(|_| t.len() <= 2);
    let mut hour = number(parts.next()?)?;
    let minute = parts.next().map(number);
    let second = parts.next().map(number);
    if parts.next().is_some() || (minute.is_none() && half.is_none() && !bare) {
        return None;
    }
    if let Some((_, pm)) = half {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if pm { 12 } else { 0 };
    }
    hms(hour, minute.unwrap_or(Some(0))?, second.unwrap_or(Some(0))?)
}

struct Said {
    clock: Clock,
    today: Date,
}

impl Said {
    fn new(clock: Clock) -> Self {
        let today = clock.0.to_offset(clock.1).date();
        Self { clock, today }
    }

    fn at(&self, day: Date, time: time::Time) -> time::OffsetDateTime {
        PrimitiveDateTime::new(day, time).assume_offset(self.clock.1)
    }

    /// An end that has not come yet is now.
    fn between(&self, from: time::OffsetDateTime, to: time::OffsetDateTime) -> Result<Time, &'static str> {
        let now = self.clock.0;
        match () {
            _ if from >= now => Err(TO_COME),
            _ if from >= to => Err(WRONG_ORDER),
            _ => Ok(Time::Between(from, to.min(now))),
        }
    }

    /// A day, a time, or both in either order.
    fn point(&self, text: &str, bare: bool) -> Option<(Option<Date>, Option<time::Time>)> {
        // As Google writes it: 2026-12-29T13:00.
        let text = match text.as_bytes().get(10) {
            Some(b't') => text.replacen('t', " ", 1),
            _ => text.to_string(),
        };
        if let Some(time) = time_of_day(&text, bare) {
            return Some((None, Some(time)));
        }
        if let Some(day) = self.day(&text) {
            return Some((Some(day), None));
        }
        text.match_indices(' ').find_map(|(at, _)| {
            let (left, right) = (&text[..at], &text[at + 1..]);
            let both = |day: &str, time: &str| Some((Some(self.day(day)?), Some(time_of_day(time, bare)?)));
            both(left, right).or_else(|| both(right, left))
        })
    }

    /// The first and the last day of what is named.
    fn days(&self, text: &str) -> Option<(Date, Date)> {
        let monday = self.today - Duration::days(self.today.weekday().number_days_from_monday().into());
        let first = self.today.replace_day(1).ok()?;
        Some(match text {
            "this week" => (monday, self.today),
            "last week" => (monday - Duration::days(7), monday - Duration::days(1)),
            "this month" => (first, self.today),
            "last month" => {
                let last = first - Duration::days(1);
                (last.replace_day(1).ok()?, last)
            }
            _ => {
                let day = self.day(text)?;
                (day, day)
            }
        })
    }

    /// "today", "last monday", "2026-12-12", "12 dec", "dec 12 2026".
    fn day(&self, text: &str) -> Option<Date> {
        match text {
            "today" => return Some(self.today),
            "yesterday" => return self.today.previous_day(),
            _ => {}
        }
        let name = text.strip_prefix("last ").unwrap_or(text);
        if let Some(wanted) = named(&WEEKDAYS, name) {
            let now = self.today.weekday().number_days_from_monday() as usize;
            // The last one before today.
            let back = (now + 6 - wanted) % 7 + 1;
            return Some(self.today - Duration::days(back as i64));
        }
        let number = |t: &str| t.parse::<i32>().ok();
        let date = |year, month: usize, day: i32| {
            let month = Month::try_from(u8::try_from(month + 1).ok()?).ok()?;
            Date::from_calendar_date(year, month, u8::try_from(day).ok()?).ok()
        };
        let iso: Vec<&str> = text.split('-').collect();
        if let [y, m, d] = iso[..] {
            let month = usize::try_from(number(m)?).ok()?.checked_sub(1)?;
            return date(number(y).filter(|_| y.len() == 4)?, month, number(d)?);
        }
        let words: Vec<&str> = text.split(' ').collect();
        let (day, month, year) = match words[..] {
            [a, b] => (a, b, None),
            [a, b, c] => (a, b, Some(number(c).filter(|_| c.len() == 4)?)),
            _ => return None,
        };
        let (day, month) = match named(&MONTHS, month) {
            Some(month) => (number(day)?, month),
            None => (number(month)?, named(&MONTHS, day)?),
        };
        match year {
            Some(year) => date(year, month, day),
            // Without a year it is the last time that day came.
            None => date(self.today.year(), month, day)
                .filter(|d| *d <= self.today)
                .or_else(|| date(self.today.year() - 1, month, day)),
        }
    }
}

/// Where a name stands in a list, written in full or by its first three letters or more.
fn named(list: &[&str], text: &str) -> Option<usize> {
    let at = list.iter().position(|name| name.starts_with(text));
    at.filter(|_| text.len() >= 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::UtcOffset;
    use time::macros::datetime;

    /// A Tuesday.
    const NOW: time::OffsetDateTime = datetime!(2026-12-29 13:14 UTC);

    fn said(text: &str) -> Result<Time, &'static str> {
        read(text, (NOW, UtcOffset::UTC))
    }

    fn between(from: time::OffsetDateTime, to: time::OffsetDateTime) -> Result<Time, &'static str> {
        Ok(Time::Between(from, to))
    }

    #[test]
    fn a_span_back_from_now_keeps_moving_with_the_clock() {
        for (text, seconds) in [
            ("2h", 7200),
            (" 90 Min ", 5400),
            ("3 days", 259_200),
            ("30d", LONGEST),
            ("last 15 minutes", 900),
            ("30 min ago", 1800),
            ("last hour", 3600),
            ("past 2 weeks", 1_209_600),
        ] {
            assert_eq!(said(text), Ok(Time::Last(seconds)), "{text}");
        }
    }

    #[test]
    fn days_weeks_and_months_are_those_of_the_calendar() {
        let day = |from, to| between(from, to);
        assert_eq!(said("today"), day(datetime!(2026-12-29 0:00 UTC), NOW));
        assert_eq!(
            said("Yesterday"),
            day(datetime!(2026-12-28 0:00 UTC), datetime!(2026-12-28 23:59:59 UTC))
        );
        assert_eq!(said("last monday"), said("yesterday"), "the Monday before a Tuesday");
        assert_eq!(
            said("tuesday"),
            day(datetime!(2026-12-22 0:00 UTC), datetime!(2026-12-22 23:59:59 UTC))
        );
        assert_eq!(said("this week"), day(datetime!(2026-12-28 0:00 UTC), NOW));
        assert_eq!(
            said("last week"),
            day(datetime!(2026-12-21 0:00 UTC), datetime!(2026-12-27 23:59:59 UTC))
        );
        assert_eq!(said("this month"), day(datetime!(2026-12-01 0:00 UTC), NOW));
        assert_eq!(
            said("last month"),
            day(datetime!(2026-11-01 0:00 UTC), datetime!(2026-11-30 23:59:59 UTC))
        );
        assert_eq!(said("12 dec"), said("2026-12-12"));
        assert_eq!(said("December 12 2026"), said("12 dec"));
        assert_eq!(
            said("31 dec"),
            day(datetime!(2025-12-31 0:00 UTC), datetime!(2025-12-31 23:59:59 UTC)),
            "a day that has not come this year was last year's"
        );
    }

    #[test]
    fn a_start_and_an_end_are_read_with_the_day_said_once_or_twice() {
        assert_eq!(
            said("last friday 2pm to 4pm"),
            between(datetime!(2026-12-25 14:00 UTC), datetime!(2026-12-25 16:00 UTC))
        );
        assert_eq!(
            said("between 9 and 11 yesterday"),
            between(datetime!(2026-12-28 9:00 UTC), datetime!(2026-12-28 11:00 UTC))
        );
        assert_eq!(
            said("12 dec 14:00 to 13 dec"),
            between(datetime!(2026-12-12 14:00 UTC), datetime!(2026-12-13 23:59:59 UTC))
        );
        assert_eq!(
            said("2026-12-29 12:00 to 2026-12-29T12:30:15"),
            between(datetime!(2026-12-29 12:00 UTC), datetime!(2026-12-29 12:30:15 UTC))
        );
        assert_eq!(
            said("since yesterday 3pm"),
            between(datetime!(2026-12-28 15:00 UTC), NOW)
        );
        assert_eq!(
            said("around 9am"),
            between(datetime!(2026-12-29 8:45 UTC), datetime!(2026-12-29 9:15 UTC))
        );
        assert_eq!(
            said("9:00 to 18:00"),
            between(datetime!(2026-12-29 9:00 UTC), NOW),
            "an end still to come is now"
        );
    }

    #[test]
    fn the_zone_of_the_reader_says_which_day_it_is() {
        let east = UtcOffset::from_hms(14, 0, 0).unwrap();
        assert_eq!(read("today", (NOW, east)), between(datetime!(2026-12-30 0:00 +14), NOW));
    }

    #[test]
    fn what_cannot_be_read_says_why() {
        for text in [
            "",
            "h",
            "0h",
            "2",
            "2x",
            "31d",
            "-2h",
            "soon",
            "half past",
            "around monday",
            "since",
            "99999999999999999999h",
            "13pm",
            "25:00 to 26:00",
            "32 dec",
        ] {
            assert_eq!(said(text), Err(NOT_UNDERSTOOD), "{text}");
        }
        assert_eq!(said("12:00 to 11:00"), Err(WRONG_ORDER));
        assert_eq!(said("since 3pm"), Err(TO_COME));
        assert_eq!(said("14:00 to 15:00"), Err(TO_COME));
    }
}

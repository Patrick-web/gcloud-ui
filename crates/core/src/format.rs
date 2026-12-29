//! Numbers, sizes and times, the way people read them.

use std::cell::Cell;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime, UtcOffset};

/// `1234567` becomes `1,234,567`.
pub fn count(n: impl Into<i128>) -> String {
    let n = n.into();
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// `1 row`, `2 rows`.
pub fn plural(n: impl Into<i128>, one: &str, many: &str) -> String {
    let n = n.into();
    format!("{} {}", count(n), if n == 1 { one } else { many })
}

/// Sizes in powers of 1024, as Google Cloud shows them.
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if n < 1024 {
        return format!("{n} B");
    }
    let mut value = n as f64;
    let mut unit = "B";
    for u in UNITS {
        if value < 1023.95 {
            break;
        }
        value /= 1024.0;
        unit = u;
    }
    format!("{value:.1} {unit}")
}

pub fn parse_time(rfc3339: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(rfc3339, &Rfc3339).ok()
}

thread_local! {
    static TWELVE_HOURS: Cell<bool> = const { Cell::new(false) };
}

/// How the times of day are written from now on. The interface thread writes all that is shown.
pub fn set_twelve_hours(on: bool) {
    TWELVE_HOURS.set(on);
}

pub fn twelve_hours() -> bool {
    TWELVE_HOURS.get()
}

/// How exact a time of day is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upto {
    Minute,
    Second,
    Milli,
}

/// `15:09`, `15:09:27` or `15:09:27.195`; or `3:09 pm`. The time is in the zone it is to be read in.
pub fn clock(t: OffsetDateTime, upto: Upto) -> String {
    let twelve = twelve_hours();
    let mut text = match twelve {
        true => format!("{}:{:02}", (t.hour() + 11) % 12 + 1, t.minute()),
        false => format!("{:02}:{:02}", t.hour(), t.minute()),
    };
    if upto != Upto::Minute {
        text += &format!(":{:02}", t.second());
    }
    if upto == Upto::Milli {
        text += &format!(".{:03}", t.millisecond());
    }
    if twelve {
        text += if t.hour() < 12 { " am" } else { " pm" };
    }
    text
}

/// `24 Dec 2026, 08:03`, in the given offset.
pub fn date_time(rfc3339: &str, offset: UtcOffset) -> String {
    parse_time(rfc3339).map_or_else(|| rfc3339.to_string(), |t| at_time(t, offset))
}

/// The same, of a time that was calculated.
pub fn at_time(t: OffsetDateTime, offset: UtcOffset) -> String {
    format!("{}, {}", day(t, offset), clock(t.to_offset(offset), Upto::Minute))
}

/// `24 Dec 2026, 08:03:12 UTC+01:00`.
pub fn exact_time(t: OffsetDateTime, offset: UtcOffset) -> String {
    let (h, m, _) = offset.as_hms();
    let sign = if offset.is_negative() { '-' } else { '+' };
    let zone = format!("UTC{sign}{:02}:{:02}", h.abs(), m.abs());
    let time = clock(t.to_offset(offset), Upto::Second);
    format!("{}, {time} {zone}", day(t, offset))
}

/// `24 Dec 2026`.
pub fn day(t: OffsetDateTime, offset: UtcOffset) -> String {
    let t = t.to_offset(offset);
    format!("{} {} {}", t.day(), &t.month().to_string()[..3], t.year())
}

/// `3 minutes ago`, `in 2 days`.
pub fn relative(rfc3339: &str, now: OffsetDateTime) -> String {
    parse_time(rfc3339).map_or_else(|| rfc3339.to_string(), |t| ago(t, now))
}

pub fn ago(t: OffsetDateTime, now: OffsetDateTime) -> String {
    let d = now - t;
    let (d, future) = if d.is_negative() { (-d, true) } else { (d, false) };
    let text = if d < Duration::seconds(45) {
        return if future { "in a moment" } else { "just now" }.into();
    } else if d < Duration::minutes(60) {
        plural(d.whole_minutes().max(1), "minute", "minutes")
    } else if d < Duration::hours(24) {
        plural(d.whole_hours(), "hour", "hours")
    } else if d < Duration::days(60) {
        plural(d.whole_days(), "day", "days")
    } else if d < Duration::days(730) {
        plural(d.whole_days() / 30, "month", "months")
    } else {
        plural(d.whole_days() / 365, "year", "years")
    };
    if future {
        format!("in {text}")
    } else {
        format!("{text} ago")
    }
}

/// `840 ms`, `3.2 s`, `2 min 5 s`.
pub fn duration_ms(ms: u64) -> String {
    match ms {
        0..=999 => format!("{ms} ms"),
        1000..=59_999 => format!("{:.1} s", ms as f64 / 1000.0),
        _ => format!("{} min {} s", ms / 60_000, ms % 60_000 / 1000),
    }
}

/// The last part of a resource name such as `projects/p/instances/i`.
pub fn short_name(resource: &str) -> &str {
    resource.rsplit('/').next().unwrap_or(resource)
}

/// Shortens in the middle, where names that belong together are most alike.
pub fn shorten_middle(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max || max < 3 {
        return text.to_string();
    }
    let head = (max - 1).div_ceil(2);
    let tail = max - 1 - head;
    chars[..head]
        .iter()
        .chain(&['…'])
        .chain(&chars[chars.len() - tail..])
        .collect()
}

/// With a capital at the start.
pub fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn a_day_is_the_day_where_the_reader_is() {
        let t = datetime!(2026-12-24 23:30 UTC);
        assert_eq!(day(t, time::UtcOffset::UTC), "24 Dec 2026");
        assert_eq!(day(t, time::macros::offset!(+2)), "25 Dec 2026");
    }

    #[test]
    fn counts_are_grouped() {
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1000), "1,000");
        assert_eq!(count(-1234567), "-1,234,567");
        assert_eq!(plural(1, "row", "rows"), "1 row");
        assert_eq!(plural(2000, "row", "rows"), "2,000 rows");
    }

    #[test]
    fn sizes_pick_a_readable_unit() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(1024 * 1024 - 1), "1.0 MB");
        assert_eq!(bytes(5 * 1024 * 1024 * 1024), "5.0 GB");
    }

    #[test]
    fn a_time_of_day_is_written_in_12_or_24_hours() {
        let zone = UtcOffset::from_hms(3, 0, 0).unwrap();
        let (noon, night) = ("2026-12-29T09:05:07.040Z", "2026-12-28T21:00:00Z");
        set_twelve_hours(true);
        assert_eq!(date_time(noon, zone), "29 Dec 2026, 12:05 pm");
        assert_eq!(date_time(night, zone), "29 Dec 2026, 12:00 am");
        let t = parse_time(noon).unwrap();
        assert_eq!(exact_time(t, zone), "29 Dec 2026, 12:05:07 pm UTC+03:00");
        assert_eq!(clock(t.to_offset(zone), Upto::Milli), "12:05:07.040 pm");
        set_twelve_hours(false);
        assert_eq!(date_time(noon, zone), "29 Dec 2026, 12:05");
        assert_eq!(clock(t.to_offset(zone), Upto::Second), "12:05:07");
    }

    #[test]
    fn times_read_as_distance() {
        let now = datetime!(2026-12-24 08:00 UTC);
        assert_eq!(relative("2026-12-24T07:59:50Z", now), "just now");
        assert_eq!(relative("2026-12-24T07:58:50Z", now), "1 minute ago");
        assert_eq!(relative("2026-12-20T08:00:00Z", now), "4 days ago");
        assert_eq!(relative("2026-12-26T09:00:00Z", now), "in 2 days");
        assert_eq!(relative("not a date", now), "not a date");
        assert_eq!(
            date_time("2026-01-05T23:30:00Z", UtcOffset::from_hms(2, 0, 0).unwrap()),
            "6 Jan 2026, 01:30"
        );
    }

    #[test]
    fn durations_are_short() {
        assert_eq!(duration_ms(840), "840 ms");
        assert_eq!(duration_ms(3210), "3.2 s");
        assert_eq!(duration_ms(125_000), "2 min 5 s");
    }

    #[test]
    fn long_names_lose_their_middle() {
        assert_eq!(shorten_middle("harbour-booking-widget-eu-w1", 15), "harbour…t-eu-w1");
        assert_eq!(shorten_middle("short", 15), "short");
        assert_eq!(shorten_middle("ééééééé", 5), "éé…éé");
    }

    #[test]
    fn an_exact_time_has_its_seconds_and_its_zone() {
        let t = datetime!(2026-12-24 02:14:07 UTC);
        assert_eq!(
            exact_time(t, UtcOffset::from_hms(5, 30, 0).unwrap()),
            "24 Dec 2026, 07:44:07 UTC+05:30"
        );
        assert_eq!(
            exact_time(t, UtcOffset::from_hms(-3, 0, 0).unwrap()),
            "23 Dec 2026, 23:14:07 UTC-03:00"
        );
    }
}

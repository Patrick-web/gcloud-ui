//! Rules for names of databases and backups, and for how long a backup may be kept.

use time::{Duration, OffsetDateTime};

/// Why Spanner would refuse this id, in words. The last part of a name may hold up to `most` characters.
fn id_problem(id: &str, what: &str, most: usize) -> Option<String> {
    let ends =
        |c: Option<char>, digits: bool| c.is_some_and(|c| c.is_ascii_lowercase() || digits && c.is_ascii_digit());
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-';
    if id.is_empty() {
        Some(format!("Give the {what} a name"))
    } else if !ends(id.chars().next(), false) {
        Some("Start with a small letter".into())
    } else if let Some(c) = id.chars().find(|c| !allowed(*c)) {
        Some(format!("“{c}” can't be used: only small letters, digits, _ and -"))
    } else if !ends(id.chars().last(), true) {
        Some("End with a letter or a digit".into())
    } else if id.len() < 2 || id.len() > most {
        Some(format!("Use 2 to {most} characters"))
    } else {
        None
    }
}

pub fn backup_id_problem(id: &str) -> Option<String> {
    id_problem(id, "backup", 60)
}

pub fn database_id_problem(id: &str) -> Option<String> {
    id_problem(id, "database", 30)
}

pub const MOST_DAYS: i64 = 366;

/// When a backup made now expires after this many days. Spanner keeps one for at most 366 days.
pub fn expiry(days: &str, now: OffsetDateTime) -> Result<OffsetDateTime, String> {
    let range = || format!("Keep it for 1 to {MOST_DAYS} days");
    let days: i64 = days.trim().parse().map_err(|_| range())?;
    match (1..=MOST_DAYS).contains(&days) {
        true => Ok(now + Duration::days(days)),
        false => Err(range()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn names_are_checked_before_they_are_sent() {
        assert_eq!(backup_id_problem("before-pricing_2"), None);
        assert_eq!(backup_id_problem("").unwrap(), "Give the backup a name");
        assert_eq!(backup_id_problem("2nd").unwrap(), "Start with a small letter");
        assert!(backup_id_problem("my backup").unwrap().contains("“ ”"));
        assert!(backup_id_problem("Été").is_some());
        assert_eq!(backup_id_problem("a-").unwrap(), "End with a letter or a digit");
        assert!(backup_id_problem("a").is_some());
        assert_eq!(backup_id_problem(&"a".repeat(60)), None);
        assert!(backup_id_problem(&"a".repeat(61)).is_some());
        assert!(
            database_id_problem(&"a".repeat(31)).is_some(),
            "databases have shorter names"
        );
    }

    #[test]
    fn a_backup_is_kept_for_at_most_366_days() {
        let now = datetime!(2026-12-24 10:00 UTC);
        assert_eq!(expiry("14", now), Ok(datetime!(2027-01-07 10:00 UTC)));
        assert!(expiry("366", now).is_ok());
        for wrong in ["0", "-1", "367", "", "two", "1.5", "99999999999999999999"] {
            assert!(expiry(wrong, now).is_err(), "{wrong}");
        }
    }
}

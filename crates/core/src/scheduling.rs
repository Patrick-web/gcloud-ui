//! Cloud Scheduler and Cloud Tasks: what jobs, queues and tasks are, and the words for them.

use crate::copies::{is_secret, is_secret_name};
use serde_json::Value;

/// What can be done to a job, a queue or a task. Nothing else is ever sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Run,
    Pause,
    Resume,
}

impl Verb {
    /// As the APIs name it at the end of an address.
    pub fn word(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Pause => "pause",
            Self::Resume => "resume",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Running,
    Paused,
    /// Switched off by Google, for example because the queue was deleted.
    Disabled,
    /// A job whose last change could not be applied.
    Broken,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Paused => "Paused",
            Self::Disabled => "Disabled",
            Self::Broken => "Update failed",
        }
    }
}

/// How the last try went. Google gives a status and no more: no HTTP line and no duration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Succeeded,
    Failed(String),
}

impl Outcome {
    /// From the code and message of a status. The code 0 means that it worked.
    pub fn of(code: i64, message: &str) -> Self {
        if code == 0 {
            return Self::Succeeded;
        }
        let name = CODES.get(code as usize).copied().unwrap_or("Failed");
        Self::Failed(match message.trim() {
            "" => name.to_string(),
            message => format!("{name}: {message}"),
        })
    }
}

/// The status codes of Google, by number.
const CODES: [&str; 17] = [
    "OK",
    "Cancelled",
    "Unknown error",
    "Invalid argument",
    "Deadline exceeded",
    "Not found",
    "Already exists",
    "Permission denied",
    "Resource exhausted",
    "Failed precondition",
    "Aborted",
    "Out of range",
    "Not implemented",
    "Internal error",
    "Unavailable",
    "Data loss",
    "Not signed in",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// The full name, `projects/…/locations/…/jobs/…`.
    pub resource: String,
    pub id: String,
    pub location: String,
    pub description: String,
    pub cron: String,
    pub zone: String,
    pub state: State,
    /// When it runs next, and when it last ran. Empty when there is no such time.
    pub next: String,
    pub last: String,
    /// Nothing for a job that never ran.
    pub outcome: Option<Outcome>,
    /// What it sends, in one line. Headers and bodies are never read.
    pub sends: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Queue {
    pub resource: String,
    pub id: String,
    pub location: String,
    pub state: State,
    pub per_second: f64,
    pub at_once: u64,
    /// -1 for no limit.
    pub attempts: i64,
    pub min_backoff: f64,
    pub max_backoff: f64,
    pub numbers: Option<Numbers>,
}

/// What waits in a queue right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbers {
    pub waiting: u64,
    /// When the oldest task was to be sent. Empty when nothing waits.
    pub oldest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub resource: String,
    pub id: String,
    /// When it is tried next.
    pub next: String,
    pub tries: u64,
    pub outcome: Option<Outcome>,
    pub sends: String,
}

/// The body of one task, which needs a permission of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Empty,
    Text(String),
    /// Bytes that are no text, by their number.
    Binary(usize),
}

const DAYS: [(&str, &str); 7] = [
    ("SUN", "Sundays"),
    ("MON", "Mondays"),
    ("TUE", "Tuesdays"),
    ("WED", "Wednesdays"),
    ("THU", "Thursdays"),
    ("FRI", "Fridays"),
    ("SAT", "Saturdays"),
];

/// A body with its passwords and tokens covered, to show until they are asked for. None when it
/// has none.
pub fn covered(body: &str) -> Option<String> {
    const COVER: &str = "••••••";
    fn cover(value: &mut Value) -> bool {
        match value {
            Value::Object(fields) => fields.iter_mut().fold(false, |found, (name, value)| {
                if is_secret_name(name) && !value.is_null() {
                    *value = Value::from(COVER);
                    return true;
                }
                cover(value) || found
            }),
            Value::Array(all) => all.iter_mut().map(cover).fold(false, |found, one| found | one),
            Value::String(text) if is_secret(text) => {
                *value = Value::from(COVER);
                true
            }
            _ => false,
        }
    }
    if let Ok(mut value) = serde_json::from_str::<Value>(body)
        && cover(&mut value)
    {
        let shown = serde_json::to_string_pretty(&value).unwrap_or_default();
        // A token written as a name is still there.
        return Some(match is_secret_in_names(&value) {
            true => HIDDEN.to_string(),
            false => shown,
        });
    }
    is_secret(body).then(|| HIDDEN.to_string())
}

const HIDDEN: &str = "Hidden: this body holds what looks like a password or a token.";

fn is_secret_in_names(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields
            .iter()
            .any(|(name, value)| is_secret(name) || is_secret_in_names(value)),
        Value::Array(all) => all.iter().any(is_secret_in_names),
        _ => false,
    }
}

/// A body set out over lines when it is JSON, as it is shown while its secrets are covered.
pub fn laid_out(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .and_then(|value| serde_json::to_string_pretty(&value))
        .unwrap_or_else(|_| body.to_string())
}

/// "Saturdays", of `SAT` or `6`.
fn day_name(text: &str) -> Option<&'static str> {
    let named = DAYS.iter().position(|(short, _)| short.eq_ignore_ascii_case(text));
    // Sunday is 0, and also 7.
    let index = named.or_else(|| text.parse::<usize>().ok().filter(|n| *n <= 7).map(|n| n % 7))?;
    Some(DAYS[index].1)
}

/// How many minutes apart a minute field is, when it is the same all through the hour from :00.
fn steps(minute: &str) -> Option<u8> {
    let apart = match minute.strip_prefix("*/") {
        Some(n) => n.parse::<u8>().ok()?,
        None => {
            let all: Option<Vec<u8>> = minute.split(',').map(|m| m.parse().ok()).collect();
            let all = all?;
            let apart = u8::try_from(60 / all.len().max(1)).ok()?;
            let even = all
                .iter()
                .enumerate()
                .all(|(i, m)| usize::from(*m) == i * usize::from(apart));
            even.then_some(apart)?
        }
    };
    (apart > 0 && 60 % apart == 0).then_some(apart)
}

/// A schedule in words, when it is one of the usual kinds. Anything else is shown as it is.
pub fn cron_words(cron: &str) -> Option<String> {
    let parts: Vec<&str> = cron.split_whitespace().collect();
    let [minute, hour, day, month, weekday] = parts[..] else {
        return None;
    };
    let number = |text: &str, most: u8| text.parse::<u8>().ok().filter(|n| *n <= most);
    let every = |text: &str, most: u8| text.strip_prefix("*/").and_then(|n| number(n, most)).filter(|n| *n > 1);
    if month != "*" {
        return None;
    }
    if day == "*" && weekday == "*" {
        if hour == "*" {
            return match (minute, every(minute, 59), number(minute, 59)) {
                ("*", ..) => Some("Every minute".into()),
                (_, Some(n), _) => Some(format!("Every {n} minutes")),
                (_, _, Some(0)) => Some("Every hour".into()),
                (_, _, Some(n)) => Some(format!("Every hour, at {n} minutes past")),
                _ => None,
            };
        }
        if let Some(n) = every(hour, 23) {
            return (minute == "0").then(|| format!("Every {n} hours"));
        }
    }
    if day == "*"
        && let Some((from, to)) = hour.split_once('-')
    {
        let (from, to) = (number(from, 23)?, number(to, 23)?);
        let apart = steps(minute)?;
        let days = match weekday {
            "*" => ", every day".to_string(),
            "1-5" | "MON-FRI" => ", Monday to Friday".to_string(),
            one => format!(" on {}", day_name(one)?),
        };
        let often = match apart {
            60 => "Every hour".to_string(),
            n => format!("Every {n} minutes"),
        };
        let last = 60 - apart;
        return (from < to).then(|| format!("{often} from {from:02}:00 to {to:02}:{last:02}{days}"));
    }
    let at = format!("{:02}:{:02}", number(hour, 23)?, number(minute, 59)?);
    match (day, weekday) {
        ("*", "*") => Some(format!("Every day at {at}")),
        ("*", "1-5" | "MON-FRI") => Some(format!("Weekdays at {at}")),
        ("*", one) => Some(format!("{} at {at}", day_name(one)?)),
        (one, "*") => {
            let day = number(one, 31).filter(|d| *d > 0)?;
            Some(format!("On day {day} of every month at {at}"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usual_schedules_are_said_in_words() {
        for (cron, words) in [
            ("* * * * *", "Every minute"),
            ("*/15 * * * *", "Every 15 minutes"),
            ("0 * * * *", "Every hour"),
            ("20 * * * *", "Every hour, at 20 minutes past"),
            ("0 */6 * * *", "Every 6 hours"),
            ("0 2 * * *", "Every day at 02:00"),
            ("30 6 * * 1", "Mondays at 06:30"),
            ("0 9 * * 0", "Sundays at 09:00"),
            ("0 9 * * MON", "Mondays at 09:00"),
            ("0 8 * * 1-5", "Weekdays at 08:00"),
            ("15 3 1 * *", "On day 1 of every month at 03:15"),
            (
                "0,30 9-17 * * 1-5",
                "Every 30 minutes from 09:00 to 17:30, Monday to Friday",
            ),
            ("*/15 8-10 * * *", "Every 15 minutes from 08:00 to 10:45, every day"),
            ("0 9-17 * * MON-FRI", "Every hour from 09:00 to 17:00, Monday to Friday"),
            ("0 9-17 * * 6", "Every hour from 09:00 to 17:00 on Saturdays"),
        ] {
            assert_eq!(cron_words(cron).as_deref(), Some(words), "{cron}");
        }
    }

    #[test]
    fn a_token_in_a_body_is_covered_and_the_rest_stays() {
        let token = format!("ya29.{}", "a".repeat(30));
        let body = format!(r#"{{"order": "ord_1", "auth": "Bearer {token}", "api_key": "k"}}"#);
        let shown = covered(&body).unwrap();
        assert!(shown.contains("ord_1"), "{shown}");
        assert!(!shown.contains(&token) && !shown.contains(r#""k""#), "{shown}");
        assert!(!covered(&format!("token {token}")).unwrap().contains(&token));
        assert_eq!(covered(r#"{"order": "ord_1"}"#), None);
        // A token written as a name can't be covered in its place, so nothing is shown.
        let named = format!(r#"{{"{token}": 1, "password": "p"}}"#);
        assert!(!covered(&named).unwrap().contains(&token));
    }

    #[test]
    fn other_schedules_are_left_as_they_are() {
        for cron in [
            "",
            "every 5 mins",
            "0 2 * 1 *",
            "0,30 * * * *",
            "0 25 * * *",
            "70 * * * *",
            "*/0 * * * *",
            "0 2 1 * 1",
            "0 2 * * 9",
            "0,20 9-17 * * *",
            "0 17-9 * * *",
            "0 9-25 * * *",
        ] {
            assert_eq!(cron_words(cron), None, "{cron}");
        }
    }
}

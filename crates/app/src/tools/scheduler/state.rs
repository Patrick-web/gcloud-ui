//! Where one is in Scheduler and Tasks, and the words for what is there. Nothing here draws.

use crate::state::AppState;
use cloud_core::format::{ago, count, date_time};
use cloud_core::scheduling::Queue;
use gpui_kit::App;
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, UtcOffset};

/// Which of the two lists is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    #[default]
    Jobs,
    Queues,
}

/// The page on screen: the jobs, the queues, or the tasks of one queue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub view: View,
    /// "location/name".
    pub queue: Option<String>,
}

impl Place {
    pub fn view(view: View) -> Self {
        Self { view, queue: None }
    }

    pub fn queue(key: impl Into<String>) -> Self {
        Self {
            view: View::Queues,
            queue: Some(key.into()),
        }
    }

    /// The page above this one. None on the two lists.
    pub fn up(&self) -> Option<Self> {
        self.queue.as_ref().map(|_| Self::view(View::Queues))
    }
}

/// What the app remembers of this tool, for each project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub place: Place,
    /// The width of the panel of a job or a task, as it was left.
    pub panel: Option<f32>,
}

impl Memory {
    pub fn read(project: &str, cx: &App) -> Self {
        let kept = AppState::settings(cx).tool_state(project, super::ID).cloned();
        kept.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub fn edit(project: &str, cx: &mut App, change: impl FnOnce(&mut Self)) {
        let before = Self::read(project, cx);
        let mut memory = before.clone();
        change(&mut memory);
        if memory != before {
            let value = serde_json::to_value(memory).unwrap_or_default();
            AppState::edit_settings(cx, |s| s.set_tool_state(project, super::ID, value));
        }
    }
}

/// How fast a queue sends.
pub fn rate(per_second: f64) -> String {
    format!("{per_second} per second")
}

/// `10 s`, `10 min`, `1 h`.
fn wait(seconds: f64) -> String {
    match seconds {
        s if s >= 3600.0 && s % 3600.0 == 0.0 => format!("{} h", s / 3600.0),
        s if s >= 60.0 && s % 60.0 == 0.0 => format!("{} min", s / 60.0),
        s => format!("{s} s"),
    }
}

/// Of a task whose time has come and that is still there.
pub fn overdue(due: OffsetDateTime, now: OffsetDateTime) -> String {
    match ago(due, now).as_str() {
        "just now" => "Due now".to_string(),
        past => format!("Due {past}"),
    }
}

/// `UTC`, `UTC+3` or `UTC+5:30`.
fn offset_name(zone: UtcOffset) -> String {
    let (hours, minutes, _) = zone.as_hms();
    let sign = if zone.is_negative() { '-' } else { '+' };
    match (hours.unsigned_abs(), minutes.unsigned_abs()) {
        (0, 0) => "UTC".to_string(),
        (h, 0) => format!("UTC{sign}{h}"),
        (h, m) => format!("UTC{sign}{h}:{m:02}"),
    }
}

/// A date and a time that say by which clock they are.
pub fn zoned(rfc3339: &str, zone: UtcOffset) -> String {
    format!("{} {}", date_time(rfc3339, zone), offset_name(zone))
}

/// The same moment by the clock of a job. None for a zone that this Mac doesn't know.
pub fn time_there(rfc3339: &str, zone: &str) -> Option<String> {
    let at: jiff::Timestamp = rfc3339.parse().ok()?;
    let there = at.in_tz(zone).ok()?;
    Some(format!("{} in {zone}", there.strftime("%-d %b %Y, %H:%M")))
}

/// What a queue does with its tasks, in one sentence each.
pub fn facts(queue: &Queue) -> String {
    let waiting = match &queue.numbers {
        Some(numbers) => format!("{} waiting. ", count(i128::from(numbers.waiting))),
        None => String::new(),
    };
    let (least, most) = (wait(queue.min_backoff), wait(queue.max_backoff));
    let apart = match least == most {
        true => format!("{least} apart"),
        false => format!("{least} to {most} apart"),
    };
    let retries = match queue.attempts {
        -1 => format!("Tries again without limit, {apart}"),
        1 => "Tries once".to_string(),
        n => format!("Up to {n} tries, {apart}"),
    };
    let paused = match queue.state {
        cloud_core::scheduling::State::Paused => " Paused: nothing is sent.",
        _ => "",
    };
    format!(
        "{waiting}{}, {} at once. {retries}.{paused}",
        rate(queue.per_second),
        count(i128::from(queue.at_once))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Duration;

    #[test]
    fn a_time_says_by_which_clock_it_is() {
        let at = "2026-12-30T01:00:00Z";
        let india = UtcOffset::from_hms(5, 30, 0).unwrap();
        assert_eq!(zoned(at, UtcOffset::UTC), "30 Dec 2026, 01:00 UTC");
        assert_eq!(zoned(at, india), "30 Dec 2026, 06:30 UTC+5:30");
        let berlin = "30 Dec 2026, 02:00 in Europe/Berlin";
        assert_eq!(time_there(at, "Europe/Berlin").as_deref(), Some(berlin));
        assert_eq!(time_there(at, "Nowhere/Much"), None);
    }

    #[test]
    fn a_task_whose_time_has_passed_is_due() {
        let now = OffsetDateTime::UNIX_EPOCH + Duration::days(100);
        assert_eq!(overdue(now - Duration::seconds(5), now), "Due now");
        assert_eq!(overdue(now - Duration::hours(3), now), "Due 3 hours ago");
    }
}

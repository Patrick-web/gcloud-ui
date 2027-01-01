//! How a state is shown, wherever it is shown: icon, word and colour together.

use crate::load::Load;
use crate::shell::actions::Visit;
use crate::ui::controls::Tone;
use crate::ui::desk;
use crate::ui::listing::Item;
use crate::ui::{self, states};
use cloud_core::run::{Health, RunState};
use cloud_core::run::{Logs, log_link};
use cloud_gcp::registry::Missed;
use gpui_kit::assets::IconName;
use gpui_kit::{AnyElement, App, IntoElement, ParentElement, Window, div};

/// A refresh that failed, above what was read before it.
pub fn stale<T>(load: &Load<T>, retry: ui::Handler, cx: &App) -> Option<AnyElement> {
    let (error, at) = load.value.error().zip(load.read_at())?;
    let bar = states::stale_bar("run-stale", error, at, retry, cx)?;
    Some(div().child(bar).into_any_element())
}

pub fn health(health: Health) -> Item {
    let (icon, tone) = health_mark(health);
    Item::text(health.word()).icon(icon).tone(tone)
}

pub fn health_mark(health: Health) -> (IconName, Tone) {
    match health {
        Health::Ready => (IconName::CircleCheck, Tone::Good),
        Health::Failed => (IconName::CircleX, Tone::Danger),
        Health::Deploying => (IconName::LoaderCircle, Tone::Busy),
        Health::Unknown => (IconName::CircleQuestionMark, Tone::Quiet),
    }
}

/// How the last run went, or that there was none.
pub fn run_state(state: Option<RunState>) -> Item {
    let Some(state) = state else {
        return Item::text("Never ran").icon(IconName::Minus).tone(Tone::Quiet);
    };
    let (icon, tone) = match state {
        RunState::Pending => (IconName::Clock, Tone::Quiet),
        RunState::Running => (IconName::LoaderCircle, Tone::Busy),
        RunState::Succeeded => (IconName::CircleCheck, Tone::Good),
        RunState::Failed => (IconName::CircleX, Tone::Danger),
        RunState::Cancelled => (IconName::CircleSlash, Tone::Quiet),
    };
    Item::text(state.word()).icon(icon).tone(tone)
}

/// The way to the Logs tool with the search for it filled in.
pub fn logs_visit(project: &str, of: Logs, location: &str) -> Box<Visit> {
    Box::new(Visit {
        tool: "logging".into(),
        place: log_link(project, of, location),
    })
}

/// What stands above the settings of one group, on the settings page and in the comparison.
pub fn heading(group: &'static str) -> &'static str {
    match group {
        "Variable" => "Variables",
        other => other,
    }
}

/// Copies the address of a service and says so: nothing else on the screen changes.
pub fn copy_address(uri: String, window: &mut Window, cx: &mut App) {
    ui::copy("Address", uri, cx);
    ui::notice::done("Copied the address", window, cx);
}

/// "Orders of europe-west1 could not be read", as one line.
pub fn unread(what: &str, missed: &[Missed]) -> Option<String> {
    let first = missed.first()?;
    let places: Vec<&str> = missed.iter().map(|m| m.location.as_str()).collect();
    Some(format!(
        "The {what} of {} could not be read. {}",
        places.join(", "),
        first.error.explanation()
    ))
}

/// Says above an open page that what it shows is old, because its location could not be read.
pub fn kept(missed: &[Missed], location: &str, retry: ui::Handler) -> Option<AnyElement> {
    let missed = missed.iter().find(|m| m.location == location)?;
    let text = format!(
        "{location} could not be read. What is shown was read earlier. {}",
        missed.error.explanation()
    );
    let bar = desk::missing("run-missed", text, ("run-again", &retry), []);
    Some(div().child(bar).into_any_element())
}

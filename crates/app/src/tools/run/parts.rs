//! How a state is shown, wherever it is shown: icon, word and colour together.

use crate::shell::actions::Visit;
use crate::ui::controls::Tone;
use crate::ui::listing::Item;
use cloud_core::run::{Health, RunState};
use cloud_core::run::{Logs, log_link};
use gpui_kit::assets::IconName;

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

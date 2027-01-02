//! One query job beside the list: what it did, its whole SQL and what can be done with it.

use crate::ui::controls::{Fitted as _, Tone, icon_button};
use crate::ui::desk::Side;
use crate::ui::details::Head;
use crate::ui::dialog::{code, says};
use crate::ui::facts::Facts;
use crate::ui::tokens::space;
use crate::ui::{self, states};
use cloud_core::bigquery::{Job, Outcome};
use cloud_core::format::{at_time, bytes, duration_ms};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, Rems, Role, TestSupportExt as _, Window, div, rems,
};
use time::OffsetDateTime;

const SQL: Rems = rems(20.);

pub enum Asked {
    Step(isize),
    Close,
    Open,
    Cancel,
}

pub struct JobPanel {
    shown: Option<Job>,
    cancelling: bool,
    keyboard: FocusHandle,
}

impl EventEmitter<Asked> for JobPanel {}

pub fn word(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Queued => "Queued",
        Outcome::Running => "Running",
        Outcome::Succeeded => "Succeeded",
        Outcome::Failed => "Failed",
        Outcome::Cancelled => "Cancelled",
    }
}

pub fn look(outcome: Outcome) -> (IconName, Tone) {
    match outcome {
        Outcome::Queued => (IconName::Clock, Tone::Quiet),
        Outcome::Running => (IconName::LoaderCircle, Tone::Busy),
        Outcome::Succeeded => (IconName::CircleCheck, Tone::Good),
        Outcome::Failed => (IconName::CircleX, Tone::Danger),
        Outcome::Cancelled => (IconName::CircleSlash, Tone::Quiet),
    }
}

/// A time of a job, which comes as milliseconds since 1970.
pub fn when(ms: Option<i64>) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms?) * 1_000_000).ok()
}

/// How long it ran, once it has ended.
pub fn took(job: &Job) -> Option<u64> {
    u64::try_from(job.ended?.checked_sub(job.started?)?).ok()
}

impl JobPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            shown: None,
            cancelling: false,
            keyboard: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, job: Job, cancelling: bool, cx: &mut Context<Self>) {
        self.shown = Some(job);
        self.cancelling = cancelling;
        cx.notify();
    }

    fn render_job(&self, job: &Job, cx: &mut Context<Self>) -> AnyElement {
        let running = matches!(job.outcome(), Outcome::Queued | Outcome::Running);
        let cancel = running.then(|| {
            Button::new("cancel-job")
                .fitted()
                .outline()
                .icon(IconName::CircleStop)
                .label("Cancel job")
                .loading(self.cancelling)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Cancel)))
        });
        let open = Button::new("open-job")
            .fitted()
            .outline()
            .icon(IconName::SquareTerminal)
            .label("Open in a tab")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Open)));
        let said = |n: Option<u64>, say: fn(u64) -> String| n.map_or_else(|| "Unknown".into(), say);
        let started = when(job.started.or(job.created));
        let started = started.map_or_else(|| "Unknown".into(), |t| at_time(t, ui::local_offset()));
        let mut facts = Facts::default()
            .explained(cloud_core::explain::bigquery)
            .fact("State", word(job.outcome()))
            .fact("Started", started)
            .fact("User", job.user.clone().unwrap_or_else(|| "Not shown to you".into()))
            .fact("Billed", said(job.bytes_billed, bytes))
            .fact("Duration", said(took(job), duration_ms));
        if job.cache_hit {
            facts = facts.fact("Cache", "Answered from the cache");
        }
        facts = facts
            .fact(
                "Location",
                job.name.location.clone().unwrap_or_else(|| "Unknown".into()),
            )
            .fact("Job ID", job.name.id.clone());
        let failed = job
            .error
            .as_ref()
            .filter(|_| job.outcome() == Outcome::Failed)
            .map(|e| says("job-error", Tone::Danger, e.message.clone(), cx));
        v_flex()
            .id("job-scroll")
            .size_full()
            .overflow_y_scroll()
            .p(space::MD)
            .gap(space::MD)
            .child(h_flex().flex_wrap().gap(space::SM).child(open).children(cancel))
            .children(failed)
            .child(facts)
            .child(code("job-sql", job.sql.clone(), SQL))
            .into_any_element()
    }
}

impl Side for JobPanel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.shown = None;
        cx.notify();
    }

    fn back(&mut self, _: &mut Context<Self>) -> bool {
        false
    }
}

impl Focusable for JobPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.keyboard.clone()
    }
}

impl Render for JobPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            icon_button(id, icon, label).tooltip(format!("{label} ({keys})"))
        };
        let head = Head::new("panel-title", "Query job")
            .icon(IconName::SquareTerminal)
            .button(
                button(
                    "row-before",
                    IconName::ChevronUp,
                    "The row above",
                    cloud_core::platform::on_mac("⌥↑", "Alt+↑"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(-1)))),
            )
            .button(
                button(
                    "row-after",
                    IconName::ChevronDown,
                    "The row below",
                    cloud_core::platform::on_mac("⌥↓", "Alt+↓"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(1)))),
            )
            .button(
                button("close-panel", IconName::X, "Close the panel", "Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Close))),
            );
        let body = match self.shown.clone() {
            Some(job) => self.render_job(&job, cx),
            None => states::empty(
                IconName::MousePointerClick,
                "No job chosen",
                "Choose one in the list.",
                cx,
            )
            .into_any_element(),
        };
        v_flex()
            .id("job-panel")
            .key_context("BigQueryJob")
            .test_support()
            .role(Role::Region)
            .aria_label("Job")
            .track_focus(&self.keyboard)
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}

//! The panel beside the list of jobs: one job, how it last ran and when it runs.

use super::act;
use super::catalog::Catalog;
use super::state;
use crate::shell::actions::Visit;
use crate::ui::controls::{Fitted as _, icon_button};
use crate::ui::desk::Side;
use crate::ui::details::Head;
use crate::ui::dialog::code;
use crate::ui::facts::Facts;
use crate::ui::states;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self};
use cloud_core::logging::read::{Span, Time};
use cloud_core::logging::share::View;
use cloud_core::scheduling::{Job, Outcome, cron_words};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Rems, Role, Subscription,
    TestSupportExt as _, Window, div, rems,
};

/// As high as a long target grows before it scrolls.
const TARGET: Rems = rems(8.);

pub enum Asked {
    Step(isize),
    Close,
}

pub struct JobPanel {
    project: String,
    shown: Option<Job>,
    keyboard: FocusHandle,
    catalog: Entity<Catalog>,
    _sending: Subscription,
}

impl EventEmitter<Asked> for JobPanel {}

/// The log of the runs of one job, over the last week.
fn runs(project: &str, job: &Job) -> String {
    let query = format!(
        "resource.type=\"cloud_scheduler_job\"\nresource.labels.job_id=\"{}\"\nresource.labels.location=\"{}\"",
        job.id, job.location
    );
    View {
        project: project.to_string(),
        query,
        time: Time::Span(Span::Day7),
        line: None,
    }
    .link()
}

fn section(title: &'static str) -> impl IntoElement {
    div().text_label().child(title)
}

impl JobPanel {
    pub fn new(project: String, catalog: Entity<Catalog>, cx: &mut Context<Self>) -> Self {
        Self {
            project,
            _sending: cx.observe(&catalog, |_, _, cx| cx.notify()),
            catalog,
            shown: None,
            keyboard: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, job: Job, cx: &mut Context<Self>) {
        self.shown = Some(job);
        cx.notify();
    }

    /// What can be done with it now.
    fn render_actions(&self, job: &Job, cx: &App) -> AnyElement {
        let buttons = act::of_job(job)
            .into_iter()
            .map(|(id, action)| act::button(id, action, &self.catalog, cx));
        v_flex()
            .gap(space::XS)
            .child(h_flex().gap(space::SM).children(buttons))
            .into_any_element()
    }

    fn render_job(&self, job: &Job, cx: &App) -> AnyElement {
        let zone = ui::local_offset();
        let when = |time: &str, none: &str| match time.is_empty() {
            true => none.to_string(),
            false => state::zoned(time, zone),
        };
        let last = match &job.outcome {
            None => Facts::default().fact("Result", "Never ran"),
            Some(outcome) => {
                let facts = match outcome {
                    Outcome::Succeeded => Facts::default().fact("Result", "Succeeded"),
                    Outcome::Failed(why) => Facts::default().fact("Result", "Failed").fact("Answer", why.clone()),
                };
                facts.fact("Started", when(&job.last, "Unknown"))
            }
        };
        let mut schedule = Facts::default();
        if let Some(words) = cron_words(&job.cron) {
            schedule = schedule.fact("When", words);
        }
        schedule = schedule
            .fact("Cron", job.cron.clone())
            .fact("Time zone", job.zone.clone())
            .fact("Next run", when(&job.next, "Not while paused"));
        if let Some(there) = state::time_there(&job.next, &job.zone) {
            schedule = schedule.fact("Job's time", there);
        }
        let mut about = Facts::default()
            .fact("State", job.state.word())
            .fact("Location", job.location.clone());
        if !job.description.is_empty() {
            about = about.fact("Description", job.description.clone());
        }
        let link = runs(&self.project, job);
        let logs = Button::new("job-logs")
            .fitted()
            .icon(IconName::FileText)
            .label("Earlier runs in Logs")
            .on_click(move |_, window, cx| {
                let visit = Visit {
                    tool: "logging".into(),
                    place: link.clone(),
                };
                window.dispatch_action(Box::new(visit), cx);
            });
        v_flex()
            .id("job-body")
            .size_full()
            .overflow_y_scroll()
            .p(space::MD)
            .gap(space::MD)
            .child(self.render_actions(job, cx))
            .child(about)
            .child(section("Last run"))
            .child(last)
            // In a row, so that it is as wide as its words.
            .child(h_flex().child(logs))
            .child(section("Schedule"))
            .child(schedule)
            .child(section("Sends"))
            .child(code("job-sends", job.sends.clone(), TARGET))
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
        let title = self.shown.as_ref().map(|j| j.id.clone()).unwrap_or_default();
        let head = Head::new("panel-title", title)
            .icon(IconName::Clock)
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
        let body = match &self.shown {
            Some(job) => self.render_job(job, cx),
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
            .key_context("JobPanel")
            .test_support()
            .role(Role::Region)
            .aria_label("Job")
            .track_focus(&self.keyboard)
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}

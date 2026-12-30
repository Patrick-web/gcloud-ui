//! The panel beside the list of tasks: one task and its body.

use super::act;
use super::catalog::Catalog;
use super::state;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::{Fitted as _, Tone, icon_button};
use crate::ui::desk::Side;
use crate::ui::details::Head;
use crate::ui::dialog::code;
use crate::ui::facts::Facts;
use crate::ui::note::Note;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::format::bytes;
use cloud_core::scheduling::{Body, Outcome, Queue, State, Task, covered, laid_out};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Rems, Role, Subscription,
    TestSupportExt as _, Window, div, rems,
};
use std::time::Duration;

/// As high as a target and a body grow before they scroll.
const TARGET: Rems = rems(8.);
const BODY: Rems = rems(16.);

pub enum Asked {
    Step(isize),
    Close,
}

/// How long secrets that were asked for stay on the screen.
const SHOWN_FOR: Duration = Duration::from_secs(30);

pub struct TaskPanel {
    project: String,
    shown: Option<Task>,
    body: Load<Body>,
    /// The secrets of this body were asked for. They hide again when this runs out.
    revealed: Option<gpui_kit::Task<()>>,
    keyboard: FocusHandle,
    catalog: Entity<Catalog>,
    _sending: Subscription,
}

impl EventEmitter<Asked> for TaskPanel {}

impl TaskPanel {
    pub fn new(project: String, catalog: Entity<Catalog>, cx: &mut Context<Self>) -> Self {
        Self {
            project,
            _sending: cx.observe(&catalog, |_, _, cx| cx.notify()),
            catalog,
            shown: None,
            body: Load::default(),
            revealed: None,
            keyboard: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, task: Task, cx: &mut Context<Self>) {
        let other = self.shown.as_ref().is_none_or(|t| t.resource != task.resource);
        self.shown = Some(task);
        if other {
            self.revealed = None;
            self.body = Load::default();
            self.read_body(cx);
        }
        cx.notify();
    }

    fn read_body(&mut self, cx: &mut Context<Self>) {
        let Some(task) = &self.shown else {
            return;
        };
        let (cloud, project, task) = (AppState::cloud(cx), self.project.clone(), task.resource.clone());
        let work = async move { cloud.tasks.body(&project, &task).await };
        load::start(self, cx, load::place(|p: &mut Self| &mut p.body), work);
    }

    fn reveal(&mut self, cx: &mut Context<Self>) {
        self.revealed = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHOWN_FOR).await;
            this.update(cx, |this, cx| {
                this.revealed = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn render_body_of(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.body.value {
            Remote::Failed(e, _) => {
                let text = format!("The body could not be read. {}", e.explanation());
                Note::new("task-body-error", Tone::Warning, text).into_any_element()
            }
            _ => match self.body.get() {
                None => states::loading_rows("Loading the body", 3).into_any_element(),
                Some(Body::Empty) => div().text_body().child("This task has no body.").into_any_element(),
                Some(Body::Binary(size)) => {
                    let text = format!("{} that are no text.", bytes(*size as u64));
                    div().text_body().child(text).into_any_element()
                }
                Some(Body::Text(text)) => {
                    let copied = text.clone();
                    let cover = covered(text);
                    let shown = self.revealed.is_some();
                    let secrets =
                        cover.is_some().then(|| {
                            let (id, label) = match shown {
                                true => ("hide-secrets", "Hide secrets"),
                                false => ("show-secrets", "Show secrets"),
                            };
                            Button::new(id).fitted().outline().label(label).on_click(cx.listener(
                                move |this, _, _, cx| match shown {
                                    true => {
                                        this.revealed = None;
                                        cx.notify();
                                    }
                                    false => this.reveal(cx),
                                },
                            ))
                        });
                    let body = cover.filter(|_| !shown).unwrap_or_else(|| laid_out(text));
                    let button = Button::new("copy-body")
                        .fitted()
                        .icon(IconName::Copy)
                        .label("Copy body")
                        .on_click(cx.listener(move |_, _, window, cx| {
                            ui::copy("Task body", copied.clone(), cx);
                            ui::notice::done("Copied the body".to_string(), window, cx);
                        }));
                    v_flex()
                        .gap(space::SM)
                        .child(code("task-body", body, BODY))
                        .child(h_flex().gap(space::SM).child(button).children(secrets))
                        .into_any_element()
                }
            },
        }
    }

    fn paused(&self, task: &Task, cx: &App) -> bool {
        let queues = self.catalog.read(cx).queues.get().into_iter().flat_map(|q| &q.list);
        let of = |q: &&Queue| task.resource.starts_with(&format!("{}/", q.resource));
        queues.into_iter().find(of).is_some_and(|q| q.state == State::Paused)
    }

    fn render_task(&self, task: &Task, cx: &mut Context<Self>) -> AnyElement {
        let answer = match &task.outcome {
            Some(Outcome::Succeeded) => "Succeeded".to_string(),
            Some(Outcome::Failed(why)) => why.to_string(),
            None => "None".to_string(),
        };
        let next = match self.paused(task, cx) {
            true => "Not while paused".to_string(),
            false => state::zoned(&task.next, ui::local_offset()),
        };
        let facts = Facts::default()
            .fact("Next try", next)
            .fact("Tries", task.tries.to_string())
            .fact("Last answer", answer);
        let body = self.render_body_of(cx);
        let run = act::of_task(task);
        let actions = v_flex()
            .gap(space::XS)
            .child(h_flex().child(act::button("task-run", run, &self.catalog, cx)));
        v_flex()
            .id("task-scroll")
            .size_full()
            .overflow_y_scroll()
            .p(space::MD)
            .gap(space::MD)
            .child(actions)
            .child(facts)
            .child(div().text_label().child("Sends"))
            .child(code("task-sends", task.sends.clone(), TARGET))
            .child(div().text_label().child("Body"))
            .child(body)
            .into_any_element()
    }
}

impl Side for TaskPanel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.shown = None;
        self.body = Load::default();
        cx.notify();
    }

    fn back(&mut self, _: &mut Context<Self>) -> bool {
        false
    }
}

impl Focusable for TaskPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.keyboard.clone()
    }
}

impl Render for TaskPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            icon_button(id, icon, label).tooltip(format!("{label} ({keys})"))
        };
        let title = self.shown.as_ref().map(|t| t.id.clone()).unwrap_or_default();
        let head = Head::new("panel-title", title)
            .icon(IconName::FileText)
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
            Some(task) => self.render_task(&task, cx),
            None => states::empty("No task chosen", "Choose one in the list.", cx).into_any_element(),
        };
        v_flex()
            .id("task-panel")
            .key_context("TaskPanel")
            .test_support()
            .role(Role::Region)
            .aria_label("Task")
            .track_focus(&self.keyboard)
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}

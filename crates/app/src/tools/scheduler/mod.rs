//! Cloud Scheduler and Cloud Tasks: the jobs that run on a timetable, and the queues that send
//! tasks.

mod act;
pub mod actions;
mod catalog;
mod job;
mod jobs;
mod offers;
mod parts;
mod queue;
mod queues;
mod state;
mod task;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use crate::ui::browse::Go;
use crate::ui::controls::Fitted as _;
use crate::ui::{export, states};
use catalog::Catalog;
use cloud_core::{Remote, console};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use jobs::Jobs;
use queue::QueuePage;
use queues::Queues;
use state::{Memory, Place, View};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

const ID: &str = "scheduler";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "Scheduler and Tasks",
    icon: IconName::Clock,
    open,
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

fn open(project: &str, window: &mut Window, cx: &mut App) -> Box<dyn Tool> {
    let project = project.to_string();
    let pages = cx.new(|cx| Pages::new(project, window, cx));
    Box::new(Scheduler(pages))
}

struct Scheduler(Entity<Pages>);

struct Pages {
    project: String,
    catalog: Entity<Catalog>,
    place: Place,
    jobs: Entity<Jobs>,
    queues: Entity<Queues>,
    /// The page of the queue that the place names.
    queue: Option<(Entity<QueuePage>, Subscription)>,
    /// By queue: the search everywhere finds what was once on screen.
    seen: BTreeMap<String, Vec<String>>,
    /// For a page with nothing to type into.
    keyboard: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let jobs = cx.new(|cx| Jobs::new(project.clone(), catalog.clone(), window, cx));
        let queues = cx.new(|cx| Queues::new(project.clone(), catalog.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&jobs, window, |this, _, go: &Go<Place>, window, cx| {
                this.go(go.0.clone(), window, cx);
            }),
            cx.subscribe_in(&queues, window, |this, _, go: &Go<Place>, window, cx| {
                this.go(go.0.clone(), window, cx);
            }),
            // A page that was remembered can only be made once its queue was read.
            cx.observe_in(&catalog, window, |this, _, window, cx| this.arrive(window, cx)),
        ];
        Self {
            place: Memory::read(&project, cx).place,
            project,
            catalog,
            jobs,
            queues,
            queue: None,
            seen: BTreeMap::new(),
            keyboard: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.place = place;
        let place = self.place.clone();
        Memory::edit(&self.project, cx, |m| m.place = place);
        if self.place.queue.is_none() {
            self.queue = None;
        }
        self.arrive(window, cx);
        self.focus_inside(window, cx);
        cx.notify();
    }

    /// Makes the page of the queue that the place names, when the queue was read.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(key) = self.place.queue.clone() else {
            return;
        };
        let Some(queue) = self.catalog.read(cx).queue(&key).cloned() else {
            self.queue = None;
            return;
        };
        if self.queue.as_ref().is_some_and(|(p, _)| p.read(cx).key == key) {
            return;
        }
        let (project, catalog) = (self.project.clone(), self.catalog.clone());
        let queues = self.queues.read(cx).listing();
        let page = cx.new(|cx| QueuePage::new(project, catalog, key, queue, queues, window, cx));
        let read = cx.observe(&page, |this, page, cx| {
            let page = page.read(cx);
            if let Some(tasks) = page.ids() {
                this.seen.insert(page.key.clone(), tasks);
            }
            cx.notify();
        });
        self.queue = Some((page, read));
        self.focus_inside(window, cx);
    }

    fn page_focus(&self, cx: &App) -> FocusHandle {
        match (&self.place.queue, &self.queue, self.place.view) {
            (Some(_), Some((page, _)), _) => page.focus_handle(cx),
            (Some(_), None, _) => self.keyboard.clone(),
            (None, _, View::Jobs) => self.jobs.focus_handle(cx),
            (None, _, View::Queues) => self.queues.focus_handle(cx),
        }
    }

    fn focus_inside(&self, window: &mut Window, cx: &mut App) {
        self.page_focus(cx).focus(window, cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
        if let Some((page, _)) = &self.queue {
            page.update(cx, |p, cx| p.load(cx));
        }
    }

    fn busy(&self, cx: &App) -> bool {
        let catalog = self.catalog.read(cx);
        let queue = self.queue.as_ref().is_some_and(|(p, _)| p.read(cx).busy());
        catalog.jobs.value.is_busy() || catalog.queues.value.is_busy() || queue
    }

    /// Whether the page on screen has something to show. A page without tells its own failure and
    /// its own loading.
    fn has_data(&self, cx: &App) -> bool {
        match (&self.place.queue, &self.queue, self.place.view) {
            (Some(_), Some((page, _)), _) => page.read(cx).has_data(),
            (Some(_), None, _) => false,
            (None, _, View::Jobs) => self.catalog.read(cx).jobs.get().is_some(),
            (None, _, View::Queues) => self.catalog.read(cx).queues.get().is_some(),
        }
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.place.queue, &self.queue, self.place.view) {
            (Some(_), Some((page, _)), _) => page.update(cx, |p, cx| export::save(p, window, cx)),
            (Some(_), None, _) => {}
            (None, _, View::Jobs) => self.jobs.update(cx, |p, cx| export::save(p, window, cx)),
            (None, _, View::Queues) => self.queues.update(cx, |p, cx| export::save(p, window, cx)),
        }
    }

    fn render_waiting(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let load = &self.catalog.read(cx).queues;
        let retry = crate::ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_queues(cx));
        });
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = crate::ui::handler(cx, |this: &mut Self, window, cx| {
                    this.go(Place::view(View::Queues), window, cx);
                });
                return states::loading_stoppable("Loading the queue", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => {
                let words = ("You can't list task queues", "the queues of Cloud Tasks");
                return parts::failed(&self.project, words, e, retry, cx);
            }
            _ => {}
        }
        // It may be in the one location that was not answered.
        let key = self.place.queue.as_deref().unwrap_or_default();
        let missed = load
            .get()
            .and_then(|q| q.missed.iter().find(|m| key.starts_with(&format!("{}/", m.location))));
        if let Some(missed) = missed {
            return states::error("scheduler-error", &missed.error, retry, cx).into_any_element();
        }
        states::empty(
            IconName::FileQuestionMark,
            "This queue could not be found",
            "It may have been deleted, or its location could not be read.",
            cx,
        )
        .child(
            Button::new("all-queues")
                .fitted()
                .label("All queues")
                .on_click(cx.listener(|this, _, window, cx| this.go(Place::view(View::Queues), window, cx))),
        )
        .into_any_element()
    }
}

impl Render for Pages {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match (&self.place.queue, &self.queue, self.place.view) {
            (Some(_), Some((page, _)), _) => page.clone().into_any_element(),
            (Some(_), None, _) => div()
                .track_focus(&self.keyboard)
                .size_full()
                .child(self.render_waiting(window, cx))
                .into_any_element(),
            (None, _, View::Jobs) => self.jobs.clone().into_any_element(),
            (None, _, View::Queues) => self.queues.clone().into_any_element(),
        };
        v_flex()
            .key_context("Scheduler")
            .size_full()
            // What no page had a use for leads one page up.
            .on_action(
                cx.listener(|this, _: &actions::Stop, window, cx| match this.place.up() {
                    Some(up) => this.go(up, window, cx),
                    None => cx.propagate(),
                }),
            )
            .child(page)
    }
}

impl Tool for Scheduler {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, cx: &App) -> Vec<PathPart> {
        let pages = self.0.read(cx);
        let Some(key) = &pages.place.queue else {
            return vec![];
        };
        let name = key.rsplit('/').next().unwrap_or(key).to_string();
        let (to, place) = (self.0.downgrade(), pages.place.clone());
        let back = self.0.downgrade();
        let queues = PathPart {
            id: "path-queues",
            spoken: "Task queues".into(),
            name: "Task queues".into(),
            icon: IconName::Clock,
            mark: None,
            open: Rc::new(move |window, cx| {
                back.update(cx, |p, cx| p.go(Place::view(View::Queues), window, cx))
                    .ok();
            }),
            switch: None,
        };
        vec![
            queues,
            PathPart {
                id: "path-queue",
                spoken: format!("Queue {name}").into(),
                name: name.into(),
                icon: IconName::Clock,
                mark: None,
                open: Rc::new(move |window, cx| {
                    let place = place.clone();
                    to.update(cx, |p, cx| p.go(place, window, cx)).ok();
                }),
                switch: None,
            },
        ]
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.go(Place::default(), window, cx));
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.read(cx).page_focus(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.refresh(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).busy(cx)
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).has_data(cx)
    }

    fn cancel(&self, _: &mut Window, cx: &mut App) {
        let catalog = self.0.read(cx).catalog.clone();
        catalog.update(cx, |c, cx| c.cancel(cx));
    }

    fn unsaved(&self, _: &App) -> Vec<String> {
        vec![]
    }

    fn unsaved_for(&self, _: &App) -> Option<Duration> {
        None
    }

    fn abandon(&self, _: &mut App) {}

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        offers::entries(&self.0, cx)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        let catalog = self.0.read(cx).catalog.clone();
        cx.observe(&catalog, move |_, cx| changed(cx))
    }

    fn palette_gap(&self, cx: &App) -> Option<String> {
        let catalog = self.0.read(cx).catalog.read(cx);
        if let Some(e) = catalog.jobs.value.error() {
            return Some(format!("Jobs are not listed: {}", e.title()));
        }
        if let Some(e) = catalog.queues.value.error() {
            return Some(format!("Queues are not listed: {}", e.title()));
        }
        let jobs = catalog.jobs.get().and_then(|j| j.missed.first());
        let missed = jobs.or_else(|| catalog.queues.get()?.missed.first())?;
        Some(format!("Jobs and queues of {} are not all listed", missed.location))
    }

    fn console_url(&self, cx: &App) -> String {
        let pages = self.0.read(cx);
        match pages.place.view {
            View::Jobs => console::scheduler(&pages.project),
            View::Queues => console::task_queues(&pages.project),
        }
    }

    fn place(&self, cx: &App) -> Option<String> {
        serde_json::to_string(&self.0.read(cx).place).ok()
    }

    fn return_to(&self, place: &str, window: &mut Window, cx: &mut App) {
        if let Ok(place) = serde_json::from_str(place) {
            self.0.update(cx, |p, cx| p.go(place, window, cx));
        }
    }
}

//! Cloud Run: services and jobs, and how they are doing. It only reads.

pub mod actions;
mod catalog;
mod list;
mod offers;
mod parts;
mod state;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use crate::ui::browse::Go;
use catalog::Catalog;
use cloud_core::console;
use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Context, Entity, Focusable, Subscription, Window};
use list::List;
use state::{Memory, Place};
use std::time::Duration;

const ID: &str = "run";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "Cloud Run",
    icon: IconName::Server,
    open,
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

fn open(project: &str, window: &mut Window, cx: &mut App) -> Box<dyn Tool> {
    let project = project.to_string();
    let pages = cx.new(|cx| Pages::new(project, window, cx));
    Box::new(CloudRun(pages))
}

struct CloudRun(Entity<Pages>);

struct Pages {
    project: String,
    catalog: Entity<Catalog>,
    place: Place,
    services: Entity<List>,
    jobs: Entity<List>,
    _subscriptions: Vec<Subscription>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let mut list = |jobs| {
            let (project, catalog) = (project.clone(), catalog.clone());
            cx.new(|cx| List::new(project, catalog, jobs, window, cx))
        };
        let (services, jobs) = (list(false), list(true));
        let subscriptions = [&services, &jobs]
            .map(|page| {
                cx.subscribe_in(page, window, |this, _, go: &Go<Place>, window, cx| {
                    this.go(go.0.clone(), window, cx);
                })
            })
            .into();
        Self {
            place: Memory::read(&project, cx).place,
            project,
            catalog,
            services,
            jobs,
            _subscriptions: subscriptions,
        }
    }

    fn list(&self) -> &Entity<List> {
        match self.place.jobs {
            true => &self.jobs,
            false => &self.services,
        }
    }

    fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.place = place.clone();
        Memory::edit(&self.project, cx, |m| m.place = place);
        if let Some(row) = self.place.open.clone() {
            self.list().update(cx, |l, cx| l.reveal(&row, window, cx));
        }
        self.list().focus_handle(cx).focus(window, cx);
        cx.notify();
    }
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex().key_context("CloudRun").size_full().child(self.list().clone())
    }
}

impl Tool for CloudRun {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, _: &App) -> Vec<PathPart> {
        vec![]
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.go(Place::default(), window, cx));
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        let list = self.0.read(cx).list().clone();
        list.focus_handle(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        let catalog = self.0.read(cx).catalog.clone();
        catalog.update(cx, |c, cx| c.load(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).catalog.read(cx).busy()
    }

    fn has_data(&self, cx: &App) -> bool {
        let pages = self.0.read(cx);
        let catalog = pages.catalog.read(cx);
        match pages.place.jobs {
            true => catalog.jobs.get().is_some(),
            false => catalog.services.get().is_some(),
        }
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
        let failed = catalog.services.value.error().or(catalog.jobs.value.error());
        if let Some(e) = failed {
            return Some(format!("Cloud Run is not listed: {}", e.title()));
        }
        let missed = catalog.services.get()?.missed.first()?;
        Some(format!("Services of {} are not listed", missed.location))
    }

    fn console_url(&self, cx: &App) -> String {
        console::run(&self.0.read(cx).project)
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

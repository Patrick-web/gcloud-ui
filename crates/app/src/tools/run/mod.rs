//! Cloud Run: services and jobs, and how they are doing. It only reads.

pub mod actions;
mod catalog;
mod detail;
mod list;
mod offers;
mod parts;
mod settings;
mod state;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use crate::ui::browse::Go;
use actions::Stop;
use catalog::Catalog;
use cloud_core::console;
use detail::ServicePage;
use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Window};
use list::List;
use state::{Memory, Place};
use std::rc::Rc;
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
    /// The page of one service, over the list.
    service: Option<(Entity<ServicePage>, Subscription)>,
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
        let mut this = Self {
            place: Memory::read(&project, cx).place,
            project,
            catalog,
            services,
            jobs,
            service: None,
            _subscriptions: subscriptions,
        };
        this.arrive(window, cx);
        this
    }

    /// Makes the page that the place asks for.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.place.open.clone().filter(|_| !self.place.jobs);
        if self.service.as_ref().map(|(p, _)| p.read(cx).key().to_string()) == wanted {
            return;
        }
        self.service = wanted.map(|key| {
            let (project, catalog) = (self.project.clone(), self.catalog.clone());
            let page = cx.new(|cx| ServicePage::new(project, catalog, key, window, cx));
            // It draws from the catalog, and the shell asks the tool what it is doing.
            let told = cx.observe(&page, |_, _, cx| cx.notify());
            (page, told)
        });
    }

    fn page_focus(&self, cx: &App) -> FocusHandle {
        match &self.service {
            Some((page, _)) => page.focus_handle(cx),
            None => self.list().focus_handle(cx),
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
        self.arrive(window, cx);
        self.page_focus(cx).focus(window, cx);
        cx.notify();
    }
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match &self.service {
            Some((page, _)) => page.clone().into_any_element(),
            None => self.list().clone().into_any_element(),
        };
        v_flex()
            .key_context("CloudRun")
            .size_full()
            .on_action(cx.listener(|this, _: &Stop, window, cx| match this.place.open {
                Some(_) => this.go(Place::list(this.place.jobs), window, cx),
                None => cx.propagate(),
            }))
            .child(page)
    }
}

impl Tool for CloudRun {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, cx: &App) -> Vec<PathPart> {
        let pages = self.0.read(cx);
        let open = pages.place.open.as_ref().filter(|_| !pages.place.jobs);
        let Some((_, name)) = open.and_then(|k| k.split_once('/')) else {
            return vec![];
        };
        let (to, place) = (self.0.downgrade(), pages.place.clone());
        vec![PathPart {
            id: "path-service",
            spoken: format!("Service {name}").into(),
            name: name.to_string().into(),
            icon: IconName::Server,
            mark: None,
            open: Rc::new(move |window, cx| {
                let place = place.clone();
                to.update(cx, |p, cx| p.go(place, window, cx)).ok();
            }),
            switch: None,
        }]
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.go(Place::default(), window, cx));
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.read(cx).page_focus(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| {
            p.catalog.update(cx, |c, cx| c.load(cx));
            if let Some((page, _)) = &p.service {
                page.update(cx, |page, cx| page.load(cx));
            }
        });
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

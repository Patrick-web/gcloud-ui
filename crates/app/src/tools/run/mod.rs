//! Cloud Run: services and jobs, and how they are doing. It only reads.

pub mod access;
mod actions;
mod catalog;
mod detail;
mod health;
mod job;
mod list;
mod offers;
mod parts;
mod settings;
mod state;
mod tasks;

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
use gpui_kit::{AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Window};
use job::JobPage;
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
    detail: Option<(Detail, Subscription)>,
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
            detail: None,
            _subscriptions: subscriptions,
        };
        this.arrive(window, cx);
        this
    }

    /// Makes the page that the place asks for.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.place.open.clone().map(|key| (self.place.jobs, key));
        if self.detail.as_ref().map(|(d, _)| d.of(cx)) == wanted {
            return;
        }
        self.detail = wanted.map(|(jobs, key)| {
            let (project, catalog) = (self.project.clone(), self.catalog.clone());
            // It draws from the catalog, and the shell asks the tool what it is doing.
            match jobs {
                true => {
                    let page = cx.new(|cx| JobPage::new(project, catalog, key, window, cx));
                    let told = cx.observe(&page, |_, _, cx| cx.notify());
                    (Detail::Job(page), told)
                }
                false => {
                    let page = cx.new(|cx| ServicePage::new(project, catalog, key, window, cx));
                    let told = cx.observe(&page, |_, _, cx| cx.notify());
                    (Detail::Service(page), told)
                }
            }
        });
    }

    fn page_focus(&self, cx: &App) -> FocusHandle {
        match &self.detail {
            Some((Detail::Service(page), _)) => page.focus_handle(cx),
            Some((Detail::Job(page), _)) => page.focus_handle(cx),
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
        let left = (place.jobs == self.place.jobs)
            .then(|| self.place.open.clone())
            .flatten();
        self.place = place.clone();
        Memory::edit(&self.project, cx, |m| m.place = place);
        // Back on the list, what was open is still the chosen row, and in view.
        if let Some(row) = self.place.open.clone().or(left) {
            self.list().update(cx, |l, cx| l.reveal(&row, window, cx));
        }
        self.arrive(window, cx);
        self.page_focus(cx).focus(window, cx);
        cx.notify();
    }
}

/// The page of the one thing that is open.
enum Detail {
    Service(Entity<ServicePage>),
    Job(Entity<JobPage>),
}

impl Detail {
    /// The page of the web console for the service or job, once it is read.
    fn console_url(&self, project: &str, cx: &App) -> Option<String> {
        match self {
            Self::Service(p) => {
                let s = p.read(cx).service(cx)?;
                Some(console::run_service(project, &s.location, &s.id))
            }
            Self::Job(p) => {
                let j = p.read(cx).job(cx)?;
                Some(console::run_job(project, &j.location, &j.id))
            }
        }
    }

    /// Whether it is a job, and which.
    fn of(&self, cx: &App) -> (bool, String) {
        match self {
            Self::Service(p) => (false, p.read(cx).key().to_string()),
            Self::Job(p) => (true, p.read(cx).key().to_string()),
        }
    }

    fn view(&self) -> AnyElement {
        match self {
            Self::Service(p) => p.clone().into_any_element(),
            Self::Job(p) => p.clone().into_any_element(),
        }
    }

    fn cover(&self, cx: &mut App) {
        match self {
            Self::Service(p) => p.update(cx, |p, cx| p.cover(cx)),
            Self::Job(p) => p.update(cx, |p, cx| p.cover(cx)),
        }
    }

    fn load(&self, cx: &mut App) {
        match self {
            Self::Service(p) => p.update(cx, |p, cx| p.load(cx)),
            Self::Job(p) => p.update(cx, |p, cx| p.load(cx)),
        }
    }

    fn busy(&self, cx: &App) -> bool {
        match self {
            Self::Service(p) => p.read(cx).busy(cx),
            Self::Job(p) => p.read(cx).busy(cx),
        }
    }

    fn stop(&self, cx: &mut App) {
        match self {
            Self::Service(p) => p.update(cx, |p, cx| p.stop(cx)),
            Self::Job(p) => p.update(cx, |p, cx| p.stop(cx)),
        }
    }
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match &self.detail {
            Some((page, _)) => page.view(),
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

    /// The list this page is of, and then what is open.
    fn path(&self, cx: &App) -> Vec<PathPart> {
        let pages = self.0.read(cx);
        let jobs = pages.place.jobs;
        let part = |id, name: &str, spoken: String, icon, place: Place| {
            let to = self.0.downgrade();
            PathPart {
                id,
                name: name.to_string().into(),
                spoken: spoken.into(),
                icon,
                mark: None,
                open: Rc::new(move |window, cx| {
                    let place = place.clone();
                    to.update(cx, |p, cx| p.go(place, window, cx)).ok();
                }),
                switch: None,
            }
        };
        let (id, list) = match jobs {
            true => ("path-jobs", "Jobs"),
            false => ("path-services", "Services"),
        };
        let spoken = format!("All {}", list.to_lowercase());
        let mut path = vec![part(id, list, spoken, IconName::List, Place::list(jobs))];
        if let Some((_, name)) = pages.place.open.as_ref().and_then(|k| k.split_once('/')) {
            let (id, kind, icon) = match jobs {
                true => ("path-job", "Job", IconName::SquareTerminal),
                false => ("path-service", "Service", IconName::Server),
            };
            path.push(part(id, name, format!("{kind} {name}"), icon, pages.place.clone()));
        }
        path
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.go(Place::default(), window, cx));
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        // A value revealed before another tool was looked at is covered again.
        self.0.update(cx, |p, cx| {
            if let Some((page, _)) = &p.detail {
                page.cover(cx);
            }
        });
        self.0.read(cx).page_focus(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| {
            p.catalog.update(cx, |c, cx| c.load(cx));
            if let Some((page, _)) = &p.detail {
                page.load(cx);
            }
        });
    }

    fn busy(&self, cx: &App) -> bool {
        let pages = self.0.read(cx);
        pages.catalog.read(cx).busy() || pages.detail.as_ref().is_some_and(|(d, _)| d.busy(cx))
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
        self.0.update(cx, |p, cx| {
            if let Some((page, _)) = &p.detail {
                page.stop(cx);
            }
        });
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
        let pages = self.0.read(cx);
        let open = pages
            .detail
            .as_ref()
            .and_then(|(page, _)| page.console_url(&pages.project, cx));
        open.unwrap_or_else(|| console::run(&pages.project))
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

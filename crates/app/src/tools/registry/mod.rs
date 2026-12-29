//! Artifact Registry: repositories, the packages in them, and their versions. It only reads.

pub mod actions;
mod browse;
mod catalog;
mod repositories;
mod repository;
mod state;

use super::{PathPart, Tool, ToolInfo};
use crate::state::{Leads, PaletteEntry};
use crate::ui::controls::Fitted as _;
use crate::ui::states;
use browse::Go;
use catalog::Catalog;
use cloud_core::console;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, WeakEntity, Window, div,
};
use repositories::Repositories;
use repository::Packages;
use state::{Memory, Place};
use std::rc::Rc;
use std::time::Duration;

const ID: &str = "registry";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "Artifact Registry",
    icon: IconName::Package,
    open,
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

fn open(project: &str, window: &mut Window, cx: &mut App) -> Box<dyn Tool> {
    let project = project.to_string();
    let pages = cx.new(|cx| Pages::new(project, window, cx));
    Box::new(Registry(pages))
}

struct Registry(Entity<Pages>);

struct Pages {
    project: String,
    catalog: Entity<Catalog>,
    place: Place,
    repositories: Entity<Repositories>,
    /// Kept while one is in it or below it.
    packages: Option<(Entity<Packages>, Subscription)>,
    /// For a page with nothing to type into.
    keyboard: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let repositories = cx.new(|cx| Repositories::new(project.clone(), catalog.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&repositories, window, |this, _, go: &Go, window, cx| {
                this.go(go.0.clone(), window, cx);
            }),
            // A page that was remembered can only be made once its repository was read.
            cx.observe_in(&catalog, window, |this, _, window, cx| this.arrive(window, cx)),
        ];
        Self {
            place: Memory::read(&project, cx).place,
            project,
            catalog,
            repositories,
            packages: None,
            keyboard: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.place = place;
        let memory = Memory {
            place: self.place.clone(),
        };
        memory.keep(&self.project, cx);
        if self.place.repository.is_none() {
            self.packages = None;
        }
        self.arrive(window, cx);
        self.focus_inside(window, cx);
        cx.notify();
    }

    /// Makes the page that the place names, when what it needs was read.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(key) = &self.place.repository else { return };
        if self
            .packages
            .as_ref()
            .is_some_and(|(p, _)| p.read(cx).repository.key() == *key)
        {
            return;
        }
        let Some(repository) = self.catalog.read(cx).repository(key).cloned() else {
            self.packages = None;
            return;
        };
        let page = cx.new(|cx| Packages::new(repository, window, cx));
        let gone = cx.subscribe_in(&page, window, |this, _, go: &Go, window, cx| {
            this.go(go.0.clone(), window, cx);
        });
        self.packages = Some((page, gone));
        self.focus_inside(window, cx);
    }

    fn page_focus(&self, cx: &App) -> FocusHandle {
        match (&self.place.repository, &self.packages) {
            (None, _) => self.repositories.focus_handle(cx),
            (Some(_), Some((page, _))) => page.focus_handle(cx),
            _ => self.keyboard.clone(),
        }
    }

    fn focus_inside(&self, window: &mut Window, cx: &mut App) {
        self.page_focus(cx).focus(window, cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
        if let Some((page, _)) = &self.packages {
            page.update(cx, |p, cx| p.load(cx));
        }
    }

    fn busy(&self, cx: &App) -> bool {
        let page = self.packages.as_ref().is_some_and(|(p, _)| p.read(cx).busy());
        self.catalog.read(cx).repositories.value.is_busy() || page
    }

    fn palette(&self, pages: &Entity<Self>, cx: &App) -> Vec<PaletteEntry> {
        let all = self
            .catalog
            .read(cx)
            .repositories
            .get()
            .into_iter()
            .flat_map(|r| &r.list);
        let entry = all.map(|r| {
            let (pages, key): (WeakEntity<Self>, String) = (pages.downgrade(), r.key());
            PaletteEntry {
                label: r.id.clone().into(),
                detail: format!("Repository · {} · {}", r.format.word(), r.location).into(),
                icon: IconName::Package,
                production: false,
                keys: None,
                page: None,
                leads: Leads::Run(Rc::new(move |window, cx| {
                    let place = Place::repository(key.clone());
                    pages.update(cx, |p, cx| p.go(place, window, cx)).ok();
                })),
            }
        });
        entry.collect()
    }

    fn render_waiting(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let load = &self.catalog.read(cx).repositories;
        if load.value.is_busy() {
            let stop = crate::ui::handler(cx, |this: &mut Self, window, cx| {
                this.go(Place::default(), window, cx);
            });
            return states::loading("Loading the repository", 8, stop, window, cx).into_any_element();
        }
        states::empty(
            "This repository could not be found",
            "It may have been deleted, or its location could not be read.",
            cx,
        )
        .child(
            Button::new("all-repositories")
                .fitted()
                .label("All repositories")
                .on_click(cx.listener(|this, _, window, cx| this.go(Place::default(), window, cx))),
        )
        .into_any_element()
    }
}

impl Render for Pages {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match (&self.place.repository, &self.packages) {
            (None, _) => self.repositories.clone().into_any_element(),
            (Some(_), Some((page, _))) => page.clone().into_any_element(),
            _ => div()
                .track_focus(&self.keyboard)
                .size_full()
                .child(self.render_waiting(window, cx))
                .into_any_element(),
        };
        v_flex()
            .key_context("Registry")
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

impl Tool for Registry {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, cx: &App) -> Vec<PathPart> {
        let pages = self.0.read(cx);
        let Some(key) = &pages.place.repository else {
            return vec![];
        };
        let name = key.rsplit('/').next().unwrap_or(key).to_string();
        let (to, place) = (self.0.downgrade(), Place::repository(key.clone()));
        vec![PathPart {
            id: "path-repository",
            spoken: format!("Repository {name}").into(),
            name: name.into(),
            icon: IconName::Package,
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
        self.0.update(cx, |p, cx| p.refresh(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).busy(cx)
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).catalog.read(cx).repositories.get().is_some()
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
        self.0.read(cx).palette(&self.0, cx)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        let catalog = self.0.read(cx).catalog.clone();
        cx.observe(&catalog, move |_, cx| changed(cx))
    }

    fn palette_gap(&self, cx: &App) -> Option<String> {
        let load = &self.0.read(cx).catalog.read(cx).repositories;
        if let Some(e) = load.value.error() {
            return Some(format!("Repositories are not listed: {}", e.title()));
        }
        let missed = load.get()?.missed.first()?;
        Some(format!("Repositories of {} are not listed", missed.location))
    }

    fn console_url(&self, cx: &App) -> String {
        let pages = self.0.read(cx);
        let catalog = pages.catalog.read(cx);
        let repository = pages.place.repository.as_deref().and_then(|k| catalog.repository(k));
        match repository {
            Some(r) => {
                let kind = r.format.word().to_lowercase();
                console::registry_repository(&pages.project, &kind, &r.location, &r.id)
            }
            None => console::registry(&pages.project),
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

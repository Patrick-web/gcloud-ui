//! Artifact Registry: repositories, the packages in them, and their versions. It only reads.

pub mod actions;
mod catalog;
mod columns;
mod offers;
mod repositories;
mod repository;
mod state;
mod version;
mod versions;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use crate::ui::browse::Go;
use crate::ui::controls::Fitted as _;
use crate::ui::{export, states};
use catalog::Catalog;
use cloud_core::console;
use cloud_core::remote::Remote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use repositories::Repositories;
use repository::Packages;
use state::{Memory, Place};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;
use versions::Versions;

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

/// The packages of a repository, as they were read.
struct Seen {
    /// "Image" or "Package".
    kind: &'static str,
    packages: Vec<String>,
}

/// A tag or a digest, and the version it names.
struct Named {
    name: String,
    kind: &'static str,
    version: String,
}

struct Pages {
    project: String,
    catalog: Entity<Catalog>,
    place: Place,
    repositories: Entity<Repositories>,
    /// Kept while one is in it or below it.
    packages: Option<(Entity<Packages>, [Subscription; 2])>,
    /// The versions of the package that the place names.
    versions: Option<(Entity<Versions>, Subscription)>,
    /// By the key of their repository: the search everywhere finds what was once on screen.
    seen: BTreeMap<String, Seen>,
    /// By repository and package: the tags and digests of the versions that were read.
    named: BTreeMap<(String, String), Vec<Named>>,
    /// For a page with nothing to type into.
    keyboard: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let repositories = cx.new(|cx| Repositories::new(project.clone(), catalog.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&repositories, window, |this, _, go: &Go<Place>, window, cx| {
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
            versions: None,
            seen: BTreeMap::new(),
            named: BTreeMap::new(),
            keyboard: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.place = place;
        let place = self.place.clone();
        Memory::edit(&self.project, cx, |m| m.place = place);
        if self.place.repository.is_none() {
            self.packages = None;
        }
        if self.place.package.is_none() {
            self.versions = None;
        }
        self.arrive(window, cx);
        self.focus_inside(window, cx);
        cx.notify();
    }

    /// Makes the pages that the place names, when what they need was read.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(key) = self.place.repository.clone() else {
            return;
        };
        let Some(repository) = self.catalog.read(cx).repository(&key).cloned() else {
            (self.packages, self.versions) = (None, None);
            return;
        };
        let mut made = false;
        if !self
            .packages
            .as_ref()
            .is_some_and(|(p, _)| p.read(cx).repository.key() == key)
        {
            let (project, repositories) = (self.project.clone(), self.repositories.read(cx).listing());
            let page = cx.new(|cx| Packages::new(project, repository.clone(), repositories, window, cx));
            let gone = cx.subscribe_in(&page, window, |this, _, go: &Go<Place>, window, cx| {
                this.go(go.0.clone(), window, cx);
            });
            let read = cx.observe(&page, |this, page, cx| this.note(&page, cx));
            self.packages = Some((page, [gone, read]));
            made = true;
        }
        if let Some(package) = self.place.package.clone()
            && !self
                .versions
                .as_ref()
                .is_some_and(|(p, _)| p.read(cx).is_of(&key, &package))
        {
            let project = self.project.clone();
            let repositories = self.repositories.read(cx).listing();
            let packages = self.packages.as_ref().map(|(p, _)| p.read(cx).listing_of());
            let before = [repositories, packages.expect("made above")];
            let page = cx.new(|cx| Versions::new(project, repository, package, before, window, cx));
            // Its path and its title change nothing here, only what is drawn.
            let changed = cx.observe(&page, |this, page, cx| {
                this.keep_names(&page, cx);
                cx.notify();
            });
            self.versions = Some((page, changed));
            made = true;
        }
        if made {
            self.focus_inside(window, cx);
        }
    }

    fn page_focus(&self, cx: &App) -> FocusHandle {
        match (
            &self.place.repository,
            &self.place.package,
            &self.packages,
            &self.versions,
        ) {
            (None, ..) => self.repositories.focus_handle(cx),
            (_, Some(_), _, Some((page, _))) => page.focus_handle(cx),
            (_, None, Some((page, _)), _) => page.focus_handle(cx),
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
        if let Some((page, _)) = &self.versions {
            page.update(cx, |p, cx| p.load(cx));
        }
    }

    fn busy(&self, cx: &App) -> bool {
        let packages = self.packages.as_ref().is_some_and(|(p, _)| p.read(cx).busy());
        let versions = self.versions.as_ref().is_some_and(|(p, _)| p.read(cx).busy());
        self.catalog.read(cx).repositories.value.is_busy() || packages || versions
    }

    /// Whether the page on screen has something to show. A page without tells its own failure and
    /// its own loading.
    fn has_data(&self, cx: &App) -> bool {
        match (
            &self.place.repository,
            &self.place.package,
            &self.packages,
            &self.versions,
        ) {
            (None, ..) => self.catalog.read(cx).repositories.get().is_some(),
            (_, Some(_), _, Some((page, _))) => page.read(cx).has_data(),
            (_, None, Some((page, _)), _) => page.read(cx).has_data(),
            _ => false,
        }
    }

    fn note(&mut self, page: &Entity<Packages>, cx: &mut Context<Self>) {
        let page = page.read(cx);
        if let Some(packages) = page.ids() {
            let kind = page.kind();
            self.seen.insert(page.repository.key(), Seen { kind, packages });
        }
    }

    fn keep_names(&mut self, page: &Entity<Versions>, cx: &mut Context<Self>) {
        let page = page.read(cx);
        if let Some(named) = page.named() {
            self.named.insert(page.of(), named);
        }
    }

    /// Whether the page on screen is a list.
    fn lists(&self, cx: &App) -> bool {
        match (&self.place.repository, &self.place.package, &self.packages) {
            (None, ..) => true,
            (_, Some(_), _) => self.versions.is_some(),
            (_, None, Some((page, _))) => page.read(cx).lists(),
            _ => false,
        }
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (
            &self.place.repository,
            &self.place.package,
            &self.packages,
            &self.versions,
        ) {
            (None, ..) => self.repositories.update(cx, |p, cx| export::save(p, window, cx)),
            (_, Some(_), _, Some((page, _))) => page.update(cx, |p, cx| export::save(p, window, cx)),
            (_, None, Some((page, _)), _) => page.update(cx, |p, cx| export::save(p, window, cx)),
            _ => {}
        }
    }

    fn render_waiting(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let load = &self.catalog.read(cx).repositories;
        let retry = crate::ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
        });
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = crate::ui::handler(cx, |this: &mut Self, window, cx| {
                    this.go(Place::default(), window, cx);
                });
                return states::loading("Loading the repository", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return repositories::failed(&self.project, e, retry, cx),
            _ => {}
        }
        // It may be in the one location that was not answered.
        let key = self.place.repository.as_deref().unwrap_or_default();
        let missed = load
            .get()
            .and_then(|r| r.missed.iter().find(|m| key.starts_with(&format!("{}/", m.location))));
        if let Some(missed) = missed {
            return states::error("registry-error", &missed.error, retry, cx).into_any_element();
        }
        states::empty(
            IconName::FileQuestionMark,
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
        let page = match (
            &self.place.repository,
            &self.place.package,
            &self.packages,
            &self.versions,
        ) {
            (None, ..) => self.repositories.clone().into_any_element(),
            (_, Some(_), _, Some((page, _))) => page.clone().into_any_element(),
            (_, None, Some((page, _)), _) => page.clone().into_any_element(),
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

impl Registry {
    /// A step of the path bar, which leads to its page.
    fn part(&self, id: &'static str, kind: &str, name: String, place: Place) -> PathPart {
        let to = self.0.downgrade();
        PathPart {
            id,
            spoken: format!("{kind} {name}").into(),
            name: name.into(),
            icon: IconName::Package,
            mark: None,
            open: Rc::new(move |window, cx| {
                let place = place.clone();
                to.update(cx, |p, cx| p.go(place, window, cx)).ok();
            }),
            switch: None,
        }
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
        let mut path = vec![self.part("path-repository", "Repository", name, Place::repository(key.clone()))];
        if let Some(package) = &pages.place.package {
            let name = console::decode(package);
            path.push(self.part("path-package", "Package", name, pages.place.clone()));
        }
        path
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

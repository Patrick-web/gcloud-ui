//! IAM: who has access to a project. It only reads.

mod about;
mod access;
mod accounts;
mod actions;
mod catalog;
mod dossier;
mod frame;
mod keys;
mod panel;
mod roster;
mod state;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use access::Access;
use accounts::Accounts;
use catalog::Catalog;
use cloud_core::console;
use frame::{Go, Place};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Window};
use std::rc::Rc;
use std::time::Duration;

const ID: &str = "iam";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "IAM",
    icon: IconName::ShieldCheck,
    open: |project, window, cx| {
        let project = project.to_string();
        Box::new(Iam(cx.new(|cx| Pages::new(project, window, cx))))
    },
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

struct Iam(Entity<Pages>);

/// The pages of the tool, one at a time. What was read about access serves all of them.
struct Pages {
    project: String,
    shown: Place,
    go: Go,
    catalog: Entity<Catalog>,
    access: Entity<Access>,
    /// Made, and read, when it is first opened.
    accounts: Option<Entity<Accounts>>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let this = cx.weak_entity();
        let go: Go = Rc::new(move |place, window, cx| {
            this.update(cx, |this, cx| this.go(place, window, cx)).ok();
        });
        let access = cx.new(|cx| Access::new(project.clone(), catalog.clone(), go.clone(), window, cx));
        Self {
            project,
            shown: Place::default(),
            go,
            catalog,
            access,
            accounts: None,
        }
    }

    fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = place;
        if place == Place::Accounts && self.accounts.is_none() {
            let (project, catalog, go) = (self.project.clone(), self.catalog.clone(), self.go.clone());
            self.accounts = Some(cx.new(|cx| Accounts::new(project, catalog, go, window, cx)));
        }
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn page(&self) -> AnyView {
        match (self.shown, &self.accounts) {
            (Place::Accounts, Some(accounts)) => accounts.clone().into(),
            _ => self.access.clone().into(),
        }
    }

    fn refresh(&self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
        if let Some(accounts) = &self.accounts {
            accounts.update(cx, |a, cx| a.refresh(cx));
        }
    }

    fn busy(&self, cx: &App) -> bool {
        let accounts = self.accounts.as_ref();
        self.catalog.read(cx).busy() || accounts.is_some_and(|a| a.read(cx).roster.read(cx).busy())
    }

    fn cancel(&self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.cancel(cx));
        if let Some(accounts) = &self.accounts {
            let roster = accounts.read(cx).roster.clone();
            roster.update(cx, |r, cx| r.cancel(cx));
        }
    }

    fn has_data(&self, cx: &App) -> bool {
        match (self.shown, &self.accounts) {
            (Place::Accounts, Some(a)) => a.read(cx).roster.read(cx).accounts.get().is_some(),
            _ => self.catalog.read(cx).own.get().is_some(),
        }
    }

    fn console_url(&self) -> String {
        match self.shown {
            Place::Access => console::access(&self.project),
            Place::Accounts => console::service_accounts(&self.project),
        }
    }
}

impl Focusable for Pages {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match (self.shown, &self.accounts) {
            (Place::Accounts, Some(accounts)) => accounts.focus_handle(cx),
            _ => self.access.focus_handle(cx),
        }
    }
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.page()
    }
}

impl Tool for Iam {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, _: &App) -> Vec<PathPart> {
        vec![]
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.focus(window, cx);
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.focus_handle(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.refresh(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).busy(cx)
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).has_data(cx)
    }

    fn cancel(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.cancel(cx));
    }

    fn unsaved(&self, _: &App) -> Vec<String> {
        vec![]
    }

    fn unsaved_for(&self, _: &App) -> Option<Duration> {
        None
    }

    fn abandon(&self, cx: &mut App) {
        self.0.update(cx, |v, cx| v.cancel(cx));
    }

    fn palette(&self, _: &App) -> Vec<PaletteEntry> {
        vec![]
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        cx.observe(&self.0, move |_, cx| changed(cx))
    }

    fn palette_gap(&self, _: &App) -> Option<String> {
        None
    }

    fn console_url(&self, cx: &App) -> String {
        self.0.read(cx).console_url()
    }
}

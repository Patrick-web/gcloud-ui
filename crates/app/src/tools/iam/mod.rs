//! IAM: who has access to a project. It only reads.

mod about;
mod access;
mod accounts;
mod actions;
mod catalog;
mod changes;
mod dossier;
mod entry;
mod frame;
mod keys;
mod panel;
mod roster;
mod state;
mod timeline;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use access::Access;
use accounts::Accounts;
use catalog::Catalog;
use changes::Changes;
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
    changes: Option<Entity<Changes>>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let this = cx.weak_entity();
        let go: Go = Rc::new(move |place, find, window, cx| {
            this.update(cx, |this, cx| this.go(place, find, window, cx)).ok();
        });
        let access = cx.new(|cx| Access::new(project.clone(), catalog.clone(), go.clone(), window, cx));
        Self {
            project,
            shown: Place::default(),
            go,
            catalog,
            access,
            accounts: None,
            changes: None,
        }
    }

    fn go(&mut self, place: Place, find: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = place;
        let (project, catalog, go) = (self.project.clone(), self.catalog.clone(), self.go.clone());
        match place {
            Place::Access => {}
            Place::Accounts => {
                let accounts = self
                    .accounts
                    .get_or_insert_with(|| cx.new(|cx| Accounts::new(project, catalog, go, window, cx)))
                    .clone();
                if let Some(find) = find {
                    accounts.update(cx, |a, cx| a.find(&find, window, cx));
                }
            }
            Place::Changes => {
                self.changes
                    .get_or_insert_with(|| cx.new(|cx| Changes::new(project, catalog, go, window, cx)));
            }
        }
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn page(&self) -> AnyView {
        match (self.shown, &self.accounts, &self.changes) {
            (Place::Accounts, Some(accounts), _) => accounts.clone().into(),
            (Place::Changes, _, Some(changes)) => changes.clone().into(),
            _ => self.access.clone().into(),
        }
    }

    fn refresh(&self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
        if let Some(accounts) = &self.accounts {
            accounts.update(cx, |a, cx| a.refresh(cx));
        }
        if let Some(changes) = &self.changes {
            changes.update(cx, |c, cx| c.refresh(cx));
        }
    }

    fn busy(&self, cx: &App) -> bool {
        let accounts = self.accounts.as_ref();
        self.catalog.read(cx).busy()
            || accounts.is_some_and(|a| a.read(cx).roster.read(cx).busy())
            || self
                .changes
                .as_ref()
                .is_some_and(|c| c.read(cx).timeline.read(cx).busy())
    }

    fn cancel(&self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.cancel(cx));
        if let Some(accounts) = &self.accounts {
            let roster = accounts.read(cx).roster.clone();
            roster.update(cx, |r, cx| r.cancel(cx));
        }
        if let Some(changes) = &self.changes {
            let timeline = changes.read(cx).timeline.clone();
            timeline.update(cx, |t, cx| t.cancel(cx));
        }
    }

    fn has_data(&self, cx: &App) -> bool {
        match (self.shown, &self.accounts, &self.changes) {
            (Place::Accounts, Some(a), _) => a.read(cx).roster.read(cx).accounts.get().is_some(),
            (Place::Changes, _, Some(c)) => c.read(cx).timeline.read(cx).begun(),
            _ => self.catalog.read(cx).own.get().is_some(),
        }
    }

    fn console_url(&self, cx: &App) -> String {
        match self.shown {
            Place::Access => console::access(&self.project),
            Place::Accounts => console::service_accounts(&self.project),
            Place::Changes => {
                let filter = self.changes.as_ref().map(|c| c.read(cx).timeline.read(cx).filter());
                console::log(&self.project, &filter.unwrap_or_default())
            }
        }
    }
}

impl Focusable for Pages {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match (self.shown, &self.accounts, &self.changes) {
            (Place::Accounts, Some(accounts), _) => accounts.focus_handle(cx),
            (Place::Changes, _, Some(changes)) => changes.focus_handle(cx),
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
        self.0.read(cx).console_url(cx)
    }
}

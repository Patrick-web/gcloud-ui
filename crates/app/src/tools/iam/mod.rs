//! IAM: who has access to a project. It only reads.

mod about;
mod access;
mod actions;
mod catalog;
mod panel;
mod state;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use access::Access;
use gpui_kit::assets::IconName;
use gpui_kit::{AnyView, App, AppContext as _, Entity, Focusable as _, Subscription, Window};
use std::time::Duration;

const ID: &str = "iam";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "IAM",
    icon: IconName::ShieldCheck,
    open: |project, window, cx| {
        let project = project.to_string();
        Box::new(Iam(cx.new(|cx| Access::new(project, window, cx))))
    },
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

struct Iam(Entity<Access>);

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
        self.0.read(cx).catalog.read(cx).busy()
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).catalog.read(cx).own.get().is_some()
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

    fn abandon(&self, cx: &mut App) {
        let catalog = self.0.read(cx).catalog.clone();
        catalog.update(cx, |c, cx| c.cancel(cx));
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

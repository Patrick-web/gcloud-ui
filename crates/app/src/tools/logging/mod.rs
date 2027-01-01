//! The Logs tool: the lines of a project, newest first, searched in Google's own language.

mod actions;
mod chart;
mod entry;
mod export;
mod filters;
mod live;
mod offers;
mod page;
mod palette;
mod panel;
mod share;
mod state;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Entity, Focusable as _, Subscription, Window};
use page::Logs;
use std::time::Duration;

const ID: &str = "logging";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "Logs",
    icon: IconName::FileText,
    open: |project, window, cx| {
        let project = project.to_string();
        Box::new(Logging(cx.new(|cx| Logs::new(project, window, cx))))
    },
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

struct Logging(Entity<Logs>);

impl Tool for Logging {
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
        self.0.update(cx, |logs, cx| logs.run(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).reading.asking()
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).reading.knows()
    }

    fn cancel(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |logs, cx| {
            logs.stop(cx);
        });
    }

    fn unsaved(&self, _: &App) -> Vec<String> {
        vec![]
    }

    fn unsaved_for(&self, _: &App) -> Option<Duration> {
        None
    }

    fn abandon(&self, cx: &mut App) {
        self.0.update(cx, |logs, cx| {
            logs.stop(cx);
        });
    }

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        palette::offers(&self.0, cx)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        cx.observe(&self.0, move |_, cx| changed(cx))
    }

    fn palette_gap(&self, _: &App) -> Option<String> {
        None
    }

    fn place(&self, cx: &App) -> Option<String> {
        Some(self.0.read(cx).place(cx))
    }

    fn return_to(&self, place: &str, window: &mut Window, cx: &mut App) {
        if let Some(view) = cloud_core::logging::share::View::read(place) {
            self.0.update(cx, |v, cx| v.follow_link(view, window, cx));
        }
    }

    fn console_url(&self, cx: &App) -> String {
        format!(
            "https://console.cloud.google.com/logs/query?project={}",
            self.0.read(cx).project
        )
    }
}

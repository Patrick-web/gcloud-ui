mod about;
mod actions;
mod ask;
mod buckets;
mod catalog;
mod columns;
mod deeds;
mod details;
mod edit;
mod facts;
mod files;
mod jobs;
mod link;
mod manage;
mod offers;
pub mod preview;
mod reads;
mod restore;
mod size;
mod state;
mod switcher;
mod transfers;
mod undo;
mod upload;
mod versions;
mod view;

use super::{Tool, ToolInfo};
use crate::state::PaletteEntry;
use crate::tools::PathPart;
use gpui_kit::assets::IconName;
use gpui_kit::{AnyView, App, AppContext as _, Entity, Subscription, Window};
use std::time::Duration;
use view::StorageView;

const ID: &str = "storage";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "Cloud Storage",
    icon: IconName::Archive,
    open: |project, window, cx| {
        let project = project.to_string();
        Box::new(Storage(cx.new(|cx| StorageView::new(project, window, cx))))
    },
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

struct Storage(Entity<StorageView>);

impl Tool for Storage {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, cx: &App) -> Vec<PathPart> {
        StorageView::path(&self.0, cx)
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.all_buckets(window, cx));
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.focus_inside(window, cx));
    }

    fn refresh(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.refresh(window, cx));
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

    fn running(&self, cx: &App) -> Vec<String> {
        self.0.read(cx).transfers.read(cx).running()
    }

    fn changing(&self, cx: &App) -> Vec<String> {
        self.0.read(cx).transfers.read(cx).changing()
    }

    fn hold_changing(&self, hold: bool, cx: &mut App) {
        let transfers = self.0.read(cx).transfers.clone();
        transfers.update(cx, |t, cx| t.hold_changes(hold, cx));
    }

    fn stop_changing(&self, cx: &mut App) -> bool {
        let transfers = self.0.read(cx).transfers.clone();
        transfers.update(cx, |t, cx| t.stop_changes(cx))
    }

    fn abandon(&self, cx: &mut App) {
        let transfers = self.0.read(cx).transfers.clone();
        transfers.update(cx, |t, cx| t.stop_all(cx));
    }

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        self.0.read(cx).palette(&self.0, cx)
    }

    fn read_address(&self, text: &str, _: &App) -> Option<PaletteEntry> {
        StorageView::read_address(&self.0, text)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        cx.observe(&self.0, move |_, cx| changed(cx))
    }

    fn palette_gap(&self, cx: &App) -> Option<String> {
        self.0.read(cx).palette_gap(cx)
    }

    fn place(&self, cx: &App) -> Option<String> {
        self.0.read(cx).place(cx)
    }

    fn return_to(&self, place: &str, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.return_to(place, window, cx));
    }

    fn console_url(&self, cx: &App) -> String {
        self.0.read(cx).console_url(cx)
    }
}

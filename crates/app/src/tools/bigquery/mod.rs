//! BigQuery: the datasets and tables of a project, what is in a table, and SQL to write.

pub mod actions;
mod assist;
mod catalog;
mod data;
mod explorer;
mod export;
mod history;
mod job_panel;
mod params;
mod query_doc;
mod run;
mod state;
mod table_doc;
mod view;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use catalog::Catalog;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Entity, Focusable, Subscription, Window};
use std::time::Duration;
use view::BigQueryView;

const ID: &str = "bigquery";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "BigQuery",
    icon: IconName::ChartColumn,
    open,
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

/// What every part of the tool knows.
#[derive(Clone)]
pub struct Common {
    project: String,
    catalog: Entity<Catalog>,
}

/// Something in a tab changed that is remembered.
pub enum DocEvent {
    Changed,
}

fn open(project: &str, window: &mut Window, cx: &mut App) -> Box<dyn Tool> {
    let common = Common {
        project: project.to_string(),
        catalog: cx.new(|cx| Catalog::new(project.to_string(), cx)),
    };
    Box::new(BigQuery(cx.new(|cx| BigQueryView::new(common, window, cx))))
}

struct BigQuery(Entity<BigQueryView>);

impl Tool for BigQuery {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, cx: &App) -> Vec<PathPart> {
        view::path(&self.0, cx)
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.show_explorer(window, cx));
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.focus_handle(cx).focus(window, cx);
        self.0.update(cx, |v, cx| v.focus_inside(window, cx));
    }

    fn refresh(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.refresh(window, cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).busy(cx)
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).common.catalog.read(cx).datasets.get().is_some()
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

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        view::palette(&self.0, cx)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        let catalog = self.0.read(cx).common.catalog.clone();
        // The tables are listed too, so that those of unopened datasets are found.
        catalog.update(cx, |c, cx| c.need_all_tables(cx));
        cx.observe(&catalog, move |catalog, cx| {
            catalog.update(cx, |c, cx| c.need_all_tables(cx));
            changed(cx)
        })
    }

    fn palette_gap(&self, cx: &App) -> Option<String> {
        let catalog = self.0.read(cx).common.catalog.read(cx);
        let error = catalog.datasets.value.error()?;
        Some(format!("BigQuery datasets: {}", error.title()))
    }

    fn console_url(&self, cx: &App) -> String {
        view::console_url(&self.0, cx)
    }

    fn place(&self, cx: &App) -> Option<String> {
        self.0.read(cx).place()
    }

    fn return_to(&self, place: &str, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.return_to(place, window, cx));
    }
}

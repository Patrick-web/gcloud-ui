mod actions;
mod assist;
mod catalog;
mod data;
mod ddl_view;
mod explorer;
mod export;
mod filters;
mod grid;
mod long_work;
mod offers;
mod params;
mod picker;
mod picture_draw;
mod picture_find;
mod picture_view;
mod place_doc;
mod plan_view;
mod query_doc;
mod read_as;
mod results;
mod schema_view;
mod selected;
mod session;
mod state;
mod table_doc;
mod transaction;
mod transaction_bar;
mod view;

use super::{Tool, ToolInfo};
use crate::state::PaletteEntry;
use crate::tools::PathPart;
use crate::ui::queries::Shelf;
use gpui_kit::assets::IconName;
use gpui_kit::{AnyView, App, AppContext as _, Entity, Subscription, Window};
use std::rc::Rc;
use std::time::Duration;
use view::SpannerView;

pub const INFO: ToolInfo = ToolInfo {
    id: "spanner",
    name: "Spanner",
    icon: IconName::Database,
    open: |project, window, cx| {
        let project = project.to_string();
        Box::new(Spanner(cx.new(|cx| SpannerView::new(project, window, cx))))
    },
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

/// What every part of the tool needs, for one project.
#[derive(Clone)]
pub struct Common {
    pub project: Rc<str>,
    pub catalog: Entity<catalog::Catalog>,
    pub prefs: Entity<state::Prefs>,
}

/// Where the queries of this project are kept.
fn shelf(common: &Common) -> Shelf {
    Shelf {
        tool: INFO.id,
        project: common.project.to_string().into(),
        place: "database",
    }
}

struct Spanner(Entity<SpannerView>);

impl Tool for Spanner {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, cx: &App) -> Vec<PathPart> {
        SpannerView::path(&self.0, cx)
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.all_databases(window, cx));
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

    fn cancel(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.cancel(window, cx));
    }

    fn unsaved(&self, cx: &App) -> Vec<String> {
        self.0.read(cx).unsaved(cx)
    }

    fn unsaved_for(&self, cx: &App) -> Option<Duration> {
        self.0.read(cx).unsaved_for(cx)
    }

    fn abandon(&self, cx: &mut App) {
        self.0.update(cx, |v, cx| v.abandon(cx));
    }

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        self.0.read(cx).palette(&self.0, cx)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        self.0.update(cx, |v, cx| v.want_all(cx));
        cx.observe(&self.0, move |_, cx| changed(cx))
    }

    fn palette_gap(&self, cx: &App) -> Option<String> {
        self.0.read(cx).palette_gap(cx)
    }

    fn place(&self, cx: &App) -> Option<String> {
        self.0.read(cx).place()
    }

    fn return_to(&self, place: &str, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.return_to(place, window, cx));
    }

    fn console_url(&self, cx: &App) -> String {
        self.0.read(cx).console_url(cx)
    }
}

/// What a tab asks of the tool around it.
pub enum DocEvent {
    /// It was worked with, so the next table does not take its place.
    Keep,
    /// What it shows changed, and has to be remembered.
    Changed,
    Open(state::Doc),
    /// The page of a database or an instance, on one of its parts.
    Place {
        doc: state::Doc,
        part: state::Part,
    },
    /// Another look at a table, in a tab of its own.
    Beside {
        doc: state::Doc,
        filters: Vec<cloud_core::spanner::filter::Filter>,
    },
    Query {
        database: String,
        sql: String,
    },
    /// Rows of this database were changed for good.
    Written(String),
    /// A query was kept under this name.
    Saved(String),
}

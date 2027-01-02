//! The grid of the rows of a Spanner table or query.

use super::Common;
use crate::ui;
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::value::Zone;
use gpui_kit::{App, Context, Window};

pub use super::data::{Source, TableAsk, TableData};

pub type Grid = ui::grid::Grid<TableData>;
pub type GridEvent = ui::grid::GridEvent<TableAsk>;

impl ui::grid::Grid<TableData> {
    /// `remembered` is the name under which the choice of columns is kept.
    pub fn new(
        common: Common,
        remembered: Option<String>,
        sortable: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let data = TableData::new(common, remembered, cx);
        Self::with(data, sortable, window, cx)
    }

    pub fn set_source(&mut self, source: Option<Source>, cx: &mut Context<Self>) {
        self.edit_data(|d| d.source = source, cx);
    }

    pub fn set_types(&mut self, types: Types, cx: &mut Context<Self>) {
        self.edit_data(|d| d.types = types, cx);
        self.refit(cx);
    }
}

pub fn zone(common: &Common, cx: &App) -> Zone {
    match common.prefs.read(cx).utc {
        true => Zone::UTC,
        false => Zone(ui::local_offset()),
    }
}

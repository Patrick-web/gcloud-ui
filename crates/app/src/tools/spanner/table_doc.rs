//! A table: its rows, its schema and its DDL.

use super::{Common, DocEvent};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, EventEmitter, FocusHandle, Focusable, Window, div};

pub struct TableDoc {
    _common: Common,
    _database: String,
    table: String,
    focus: FocusHandle,
}

impl EventEmitter<DocEvent> for TableDoc {}

impl Focusable for TableDoc {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TableDoc {
    pub fn new(common: Common, database: String, table: String, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            _common: common,
            _database: database,
            table,
            focus: cx.focus_handle(),
        }
    }
}

impl Render for TableDoc {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).size_full().child(self.table.clone())
    }
}

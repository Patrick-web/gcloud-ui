//! Several selected rows of a table or of a result: what is exported of them.

use super::export::{self, Exporter, Rows};
use super::grid::Grid;
use crate::ui::selected;
use crate::ui::toolbar::Selection;
use cloud_core::format::plural;
use gpui_kit::{App, Entity};

/// `name` is what the rows are of, and names the file.
pub fn selection(
    grid: &Entity<Grid>,
    exporter: &Entity<Exporter>,
    name: &str,
    database: &str,
    cx: &App,
) -> Option<Selection> {
    let (held, written) = (grid.clone(), exporter.clone());
    let (name, database) = (name.to_string(), database.to_string());
    selected::selection(
        grid,
        exporter.read(cx).is_busy(),
        move |rows, window, cx| {
            let cells = held.read(cx).cells(cx);
            let chosen = Rows {
                title: format!("{} of {name}", plural(rows.len() as i128, "row", "rows")),
                name: name.clone(),
                database: database.clone(),
                fields: cells.data.fields.clone(),
                loaded: rows.iter().filter_map(|r| cells.rows.get(*r)).cloned().collect(),
                every: None,
                every_label: String::new(),
                types: cells.data.types.clone(),
            };
            export::ask(&written, chosen, window, cx);
        },
        cx,
    )
}

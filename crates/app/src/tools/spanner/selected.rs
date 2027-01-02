//! Several selected rows of a table or of a result, and what can be done with them.

use super::export::{self, Exporter, Rows};
use super::grid::Grid;
use crate::ui::controls::Fitted as _;
use crate::ui::toolbar::Selection;
use cloud_core::format::plural;
use cloud_core::spanner::export::Format;
use gpui_kit::assets::IconName;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, Window};
use std::rc::Rc;

/// `name` is what the rows are of, and names the file.
pub fn selection(
    grid: &Entity<Grid>,
    exporter: &Entity<Exporter>,
    name: &str,
    database: &str,
    cx: &App,
) -> Option<Selection> {
    let rows = grid.read(cx).several(cx)?;
    let words = format!("{} selected", plural(rows.len() as i128, "row", "rows"));
    let held = grid.clone();
    let clear = Rc::new(move |window: &mut Window, cx: &mut App| held.update(cx, |g, cx| g.let_go(window, cx)));
    let (copied, copies) = (grid.clone(), rows.clone());
    let copy = Button::new("copy-rows")
        .fitted()
        .outline()
        .icon(IconName::Copy)
        .label("Copy")
        .dropdown_menu(move |menu, _, _| {
            let formats = [Format::Text].into_iter().chain(Format::ALL);
            formats.fold(menu, |menu, format| {
                let (grid, rows) = (copied.clone(), copies.clone());
                menu.item(
                    PopupMenuItem::new(format!("Copy as {}", format.label())).on_click(move |_, window, cx| {
                        let rows = rows.clone();
                        grid.update(cx, |g, cx| g.copy_rows(rows, format, window, cx))
                    }),
                )
            })
        });
    let export = Button::new("export-rows")
        .fitted()
        .outline()
        .icon(IconName::Download)
        .label("Export…")
        .disabled(exporter.read(cx).is_busy())
        .on_click({
            let (grid, exporter) = (grid.clone(), exporter.clone());
            let (name, database) = (name.to_string(), database.to_string());
            move |_, window, cx| {
                let cells = grid.read(cx).cells(cx);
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
                export::ask(&exporter, chosen, window, cx);
            }
        });
    Some(
        Selection::new(words, clear)
            .actions([copy.into_any_element()])
            .actions([export]),
    )
}

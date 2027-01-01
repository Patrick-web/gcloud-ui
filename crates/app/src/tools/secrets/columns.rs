//! The levels of the tool side by side: secrets, versions.

use super::state::Memory;
use crate::ui::columns;
use crate::ui::controls::Tone;
use crate::ui::listing::{self, Item, Listing, Note, Row};
use gpui_kit::{AnyElement, App, Context, Entity};

/// Under the name of a secret: when it runs out or rotates, or else where it is stored.
pub fn secret(row: &Row) -> Item {
    let due = row.item(3);
    let said = if due.words().is_empty() { row.item(1) } else { due };
    said.clone().tone(Tone::Quiet)
}

/// Under the number of a version: its state.
pub fn version(row: &Row) -> Item {
    row.item(1).clone().and_then_said(row.item(3).words())
}

pub fn show(project: &str, listing: &Entity<Listing>, note: Note, cx: &mut App) {
    listing::in_columns(listing, note, Memory::read(project, cx).list, cx);
}

/// The choice between columns and lists.
pub fn layout<V: 'static>(project: &str, cx: &mut Context<V>) -> AnyElement {
    let (list, project) = (Memory::read(project, cx).list, project.to_string());
    let keep = move |list, cx: &mut App| Memory::edit(&project, cx, |m| m.list = list);
    columns::switch(list, keep, cx)
}

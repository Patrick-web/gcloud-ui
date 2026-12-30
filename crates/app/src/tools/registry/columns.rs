//! The levels of the tool side by side: repositories, packages, versions.

use super::state::Memory;
use crate::ui::columns;
use crate::ui::controls::Tone;
use crate::ui::listing::{self, Item, Listing, Note, Row};
use gpui_kit::{AnyElement, App, Context, Entity};

/// Under the name of a repository: what it holds.
pub fn repository(row: &Row) -> Item {
    row.item(2).clone().tone(Tone::Quiet)
}

/// Under the name of a package: how many versions, or else when it was last pushed.
pub fn package(row: &Row) -> Item {
    // Only an image is counted.
    let counted = (row.items.len() == 4).then(|| row.item(1).words());
    match counted.filter(|c| !c.is_empty()) {
        Some("1") => Item::text("1 version").tone(Tone::Quiet),
        Some(c) => Item::text(format!("{c} versions")).tone(Tone::Quiet),
        None => row.item(row.items.len() - 1).clone().tone(Tone::Quiet),
    }
}

/// Under the tags of a version: when it was pushed.
pub fn version(row: &Row) -> Item {
    row.item(row.items.len() - 1).clone().tone(Tone::Quiet)
}

pub fn show(project: &str, listing: &Entity<Listing>, note: Note, cx: &mut App) {
    listing::in_columns(listing, note, Memory::read(project, cx).list, cx);
}

/// A level that was come through: in columns, with the way that was taken marked.
pub fn way(project: &str, listing: &Entity<Listing>, note: Note, taken: &str, cx: &mut App) {
    show(project, listing, note, cx);
    listing.update(cx, |l, cx| {
        l.behind(true);
        l.select_id(taken, cx);
    });
}

/// The choice between columns and lists.
pub fn layout<V: 'static>(project: &str, cx: &mut Context<V>) -> AnyElement {
    let (list, project) = (Memory::read(project, cx).list, project.to_string());
    let keep = move |list, cx: &mut App| Memory::edit(&project, cx, |m| m.list = list);
    columns::switch(list, keep, cx)
}

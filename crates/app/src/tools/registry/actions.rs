//! Commands of the Artifact Registry tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::{App, KeyBinding};

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "Artifact Registry",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-f", "Find a repository, a package or a version"),
    s("down", "Into the list from the search, and the row below"),
    s("up", "The row above"),
    s("enter", "Open the repository or package, or show the version"),
    s("space", "Show or hide the panel of a version"),
    s("cmd-e", "Export the list to a CSV file"),
    s(
        "escape",
        "Close the panel, clear the search, stop loading, or go up a page",
    ),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("Registry");
    cx.bind_keys([
        KeyBinding::new("cmd-f", Find, tool),
        KeyBinding::new("cmd-e", Export, tool),
        // As every other list has it.
        KeyBinding::new("cmd-shift-s", Export, tool),
        KeyBinding::new("up", RowAbove, Some("VersionPanel")),
        KeyBinding::new("down", RowBelow, Some("VersionPanel")),
        KeyBinding::new("escape", Stop, tool),
        KeyBinding::new("space", ShowPanel, Some("Registry > Listing")),
        KeyBinding::new("alt-down", RowBelow, tool),
        KeyBinding::new("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        KeyBinding::new("escape", Stop, Some("Registry > DataTable")),
        KeyBinding::new("enter", OpenCursor, Some("Registry > Input")),
        KeyBinding::new("up", CursorUp, Some("Registry > Input")),
        KeyBinding::new("down", CursorDown, Some("Registry > Input")),
    ]);
}

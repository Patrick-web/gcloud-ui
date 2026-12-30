//! Commands of the Artifact Registry tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::App;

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
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-e", Export, tool),
        // As every other list has it.
        crate::ui::keys::bind("cmd-shift-s", Export, tool),
        crate::ui::keys::bind("up", RowAbove, Some("VersionPanel")),
        crate::ui::keys::bind("down", RowBelow, Some("VersionPanel")),
        crate::ui::keys::bind("escape", Stop, tool),
        crate::ui::keys::bind("space", ShowPanel, Some("Registry > Listing")),
        crate::ui::keys::bind("alt-down", RowBelow, tool),
        crate::ui::keys::bind("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, Some("Registry > DataTable")),
        crate::ui::keys::bind("enter", OpenCursor, Some("Registry > Input")),
        crate::ui::keys::bind("up", CursorUp, Some("Registry > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("Registry > Input")),
    ]);
}

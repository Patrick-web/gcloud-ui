//! Commands of the Logs tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorUp, Export, Find, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::{App, KeyBinding, actions};

actions!(logs, [Run, IntoList]);

/// The key context of the tool.
pub const KEYS: &str = "Logs";

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "Logs",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-f", "Write a search"),
    s("enter", "Run the search, or show the selected line"),
    s("down", "Into the list from the search, and the line below"),
    s("up", "The line above"),
    s("space", "Show or hide the panel"),
    s("alt-down", "The line below, also from the panel"),
    s("alt-up", "The line above, also from the panel"),
    s("cmd-shift-s", "Export the list to a CSV file"),
    s("escape", "Close the panel, clear the search, or stop reading"),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some(KEYS);
    cx.bind_keys([
        KeyBinding::new("cmd-f", Find, tool),
        KeyBinding::new("cmd-shift-s", Export, tool),
        KeyBinding::new("escape", Stop, tool),
        KeyBinding::new("space", ShowPanel, Some("Logs > Listing")),
        KeyBinding::new("alt-down", RowBelow, tool),
        KeyBinding::new("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        KeyBinding::new("escape", Stop, Some("Logs > DataTable")),
        // A search is a question to Google, so it waits for Enter.
        KeyBinding::new("enter", Run, Some("Logs > Input")),
        KeyBinding::new("down", IntoList, Some("Logs > Input")),
        KeyBinding::new("up", CursorUp, Some("Logs > Input")),
    ]);
}

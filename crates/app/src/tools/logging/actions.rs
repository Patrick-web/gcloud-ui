//! Commands of the Logs tool and their keys.

use crate::shell::actions::Shortcut;
use crate::shell::actions::ShowShortcuts;
pub use crate::ui::actions::{CursorUp, Export, Find, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::{App, KeyBinding, actions};

actions!(
    logs,
    [Run, IntoList, Live, ExportAs, OnlyErrors, SourceNext, SourcePrevious]
);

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
    s("/", "Write a search, from the list"),
    s("enter", "Run the search, or show the selected line"),
    s("cmd-enter", "Run the search from the search field"),
    s("down", "Into the list from the search, and the line below"),
    s("up", "The line above"),
    s("j", "The line below"),
    s("k", "The line above"),
    s("space", "Show or hide the panel"),
    s("alt-down", "The line below, also from the panel"),
    s("alt-up", "The line above, also from the panel"),
    s("cmd-c", "Copy the selected line"),
    s("e", "Only errors and worse, and back"),
    s("l", "Live, and back"),
    s("cmd-e", "Export the lines to a file, in a form to choose"),
    s("cmd-shift-s", "Export the list to a CSV file at once"),
    s("escape", "Close the panel, or stop reading"),
    s("?", "This list of keys"),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some(KEYS);
    cx.bind_keys([
        KeyBinding::new("cmd-f", Find, tool),
        KeyBinding::new("cmd-e", ExportAs, tool),
        KeyBinding::new("cmd-shift-s", Export, tool),
        // Only from the list: everywhere else the letter is one that is written.
        KeyBinding::new("l", Live, Some("Logs > Listing")),
        KeyBinding::new("e", OnlyErrors, Some("Logs > Listing")),
        KeyBinding::new("j", RowBelow, Some("Logs > Listing")),
        KeyBinding::new("k", RowAbove, Some("Logs > Listing")),
        KeyBinding::new("/", Find, Some("Logs > Listing")),
        KeyBinding::new("?", ShowShortcuts, Some("Logs > Listing")),
        KeyBinding::new("escape", Stop, tool),
        KeyBinding::new("space", ShowPanel, Some("Logs > Listing")),
        KeyBinding::new("alt-down", RowBelow, tool),
        KeyBinding::new("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        KeyBinding::new("escape", Stop, Some("Logs > DataTable")),
        // A search is a question to Google, so it waits for Enter.
        KeyBinding::new("enter", Run, Some("Logs > Input")),
        KeyBinding::new("cmd-enter", Run, Some("Logs > Input")),
        KeyBinding::new("down", IntoList, Some("Logs > Input")),
        KeyBinding::new("up", CursorUp, Some("Logs > Input")),
        // In the Source menu the arrows walk its rows, not the lines behind it.
        KeyBinding::new("down", SourceNext, Some("SourceMenu > Input")),
        KeyBinding::new("up", SourcePrevious, Some("SourceMenu > Input")),
        KeyBinding::new("down", SourceNext, Some("SourceMenu")),
        KeyBinding::new("up", SourcePrevious, Some("SourceMenu")),
    ]);
}

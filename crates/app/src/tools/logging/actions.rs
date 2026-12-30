//! Commands of the Logs tool and their keys.

use crate::shell::actions::Shortcut;
use crate::shell::actions::ShowShortcuts;
pub use crate::ui::actions::{CursorUp, Export, Find, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::{App, actions};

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
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-e", ExportAs, tool),
        crate::ui::keys::bind("cmd-shift-s", Export, tool),
        // Only from the list: everywhere else the letter is one that is written.
        crate::ui::keys::bind("l", Live, Some("Logs > Listing")),
        crate::ui::keys::bind("e", OnlyErrors, Some("Logs > Listing")),
        crate::ui::keys::bind("j", RowBelow, Some("Logs > Listing")),
        crate::ui::keys::bind("k", RowAbove, Some("Logs > Listing")),
        crate::ui::keys::bind("/", Find, Some("Logs > Listing")),
        crate::ui::keys::bind("?", ShowShortcuts, Some("Logs > Listing")),
        crate::ui::keys::bind("escape", Stop, tool),
        crate::ui::keys::bind("space", ShowPanel, Some("Logs > Listing")),
        crate::ui::keys::bind("alt-down", RowBelow, tool),
        crate::ui::keys::bind("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, Some("Logs > DataTable")),
        // A search is a question to Google, so it waits for Enter.
        crate::ui::keys::bind("enter", Run, Some("Logs > Input")),
        crate::ui::keys::bind("cmd-enter", Run, Some("Logs > Input")),
        crate::ui::keys::bind("down", IntoList, Some("Logs > Input")),
        crate::ui::keys::bind("up", CursorUp, Some("Logs > Input")),
        // In the Source menu the arrows walk its rows, not the lines behind it.
        crate::ui::keys::bind("down", SourceNext, Some("SourceMenu > Input")),
        crate::ui::keys::bind("up", SourcePrevious, Some("SourceMenu > Input")),
        crate::ui::keys::bind("down", SourceNext, Some("SourceMenu")),
        crate::ui::keys::bind("up", SourcePrevious, Some("SourceMenu")),
    ]);
}

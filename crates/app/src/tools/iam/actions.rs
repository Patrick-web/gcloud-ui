//! Commands of the IAM tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Find, OpenCursor, Stop};
use gpui_kit::{App, KeyBinding, actions};

actions!(
    iam,
    [Back, CopyAddress, Export, OpenPage, ShowPanel, RowAbove, RowBelow]
);

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "IAM",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-f", "Find an account, a role or a level"),
    s("down", "Into the list from the search, and the row below"),
    s("up", "The row above"),
    s("enter", "Show everything about the account or role"),
    s("cmd-enter", "Open the account as a page"),
    s("cmd-[", "Back from the page of an account"),
    s("space", "Show or hide the panel"),
    s("shift-f10", "The menu of the selected row"),
    s("alt-down", "The row below, also from the panel"),
    s("alt-up", "The row above, also from the panel"),
    s("cmd-shift-c", "Copy the address of the account"),
    s("cmd-shift-s", "Export the access list to a CSV file"),
    s(
        "escape",
        "Close the panel, clear the search, then the filter, or stop loading",
    ),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("Iam");
    cx.bind_keys([
        KeyBinding::new("cmd-f", Find, tool),
        KeyBinding::new("cmd-shift-c", CopyAddress, tool),
        KeyBinding::new("cmd-shift-s", Export, tool),
        KeyBinding::new("cmd-[", Back, tool),
        KeyBinding::new("cmd-enter", OpenPage, tool),
        // Before the field, which takes it for a new line.
        KeyBinding::new("cmd-enter", OpenPage, Some("Iam > Input")),
        KeyBinding::new("escape", Stop, tool),
        KeyBinding::new("space", ShowPanel, Some("Iam > Listing")),
        KeyBinding::new("alt-down", RowBelow, tool),
        KeyBinding::new("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        KeyBinding::new("escape", Stop, Some("Iam > DataTable")),
        KeyBinding::new("enter", OpenCursor, Some("Iam > Input")),
        KeyBinding::new("up", CursorUp, Some("Iam > Input")),
        KeyBinding::new("down", CursorDown, Some("Iam > Input")),
    ]);
}

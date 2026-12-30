//! Commands of the IAM tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::{App, actions};

actions!(iam, [Back, CopyAddress, OpenPage]);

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
    s("cmd-shift-s", "Export the list to a CSV file"),
    s(
        "escape",
        "Close the panel, clear the search, then the filter, or stop loading",
    ),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("Iam");
    cx.bind_keys([
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-shift-c", CopyAddress, tool),
        crate::ui::keys::bind("cmd-shift-s", Export, tool),
        crate::ui::keys::bind("cmd-[", Back, tool),
        crate::ui::keys::bind("cmd-enter", OpenPage, tool),
        // Before the field, which takes it for a new line.
        crate::ui::keys::bind("cmd-enter", OpenPage, Some("Iam > Input")),
        crate::ui::keys::bind("escape", Stop, tool),
        crate::ui::keys::bind("space", ShowPanel, Some("Iam > Listing")),
        crate::ui::keys::bind("alt-down", RowBelow, tool),
        crate::ui::keys::bind("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, Some("Iam > DataTable")),
        crate::ui::keys::bind("enter", OpenCursor, Some("Iam > Input")),
        crate::ui::keys::bind("up", CursorUp, Some("Iam > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("Iam > Input")),
    ]);
}

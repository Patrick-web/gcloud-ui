//! Commands of the Secret Manager tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::{App, actions};

actions!(secrets, [Reveal, CopyValue, New]);

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "Secret Manager",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-f", "Find a secret by name or label, or a version"),
    s("down", "Into the list from the search, and the row below"),
    s("up", "The row above"),
    s("enter", "Open the secret, or show the version"),
    s("space", "Show or hide the panel of a version"),
    s("r", "Reveal the value of the chosen version, or hide it"),
    s("cmd-c", "Copy the value of the chosen version"),
    s("cmd-n", "Create a secret, or add a version to the open one"),
    s("cmd-e", "Export the list, never a value, to a CSV file"),
    s(
        "escape",
        "Hide the value, close the panel, clear the search, or go back to the secrets",
    ),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("Secrets");
    cx.bind_keys([
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-e", Export, tool),
        crate::ui::keys::bind("cmd-n", New, tool),
        // As every other list has it.
        crate::ui::keys::bind("cmd-shift-s", Export, tool),
        crate::ui::keys::bind("up", RowAbove, Some("SecretVersionPanel")),
        crate::ui::keys::bind("down", RowBelow, Some("SecretVersionPanel")),
        crate::ui::keys::bind("escape", Stop, tool),
        crate::ui::keys::bind("space", ShowPanel, Some("Secrets > Listing")),
        crate::ui::keys::bind("r", Reveal, Some("Secrets > Listing")),
        crate::ui::keys::bind("r", Reveal, Some("SecretVersionPanel")),
        crate::ui::keys::bind("cmd-c", CopyValue, Some("Secrets > DataTable")),
        crate::ui::keys::bind("cmd-c", CopyValue, Some("Secrets > Column")),
        crate::ui::keys::bind("cmd-c", CopyValue, Some("SecretVersionPanel")),
        crate::ui::keys::bind("alt-down", RowBelow, tool),
        crate::ui::keys::bind("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, Some("Secrets > DataTable")),
        crate::ui::keys::bind("enter", OpenCursor, Some("Secrets > Input")),
        crate::ui::keys::bind("up", CursorUp, Some("Secrets > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("Secrets > Input")),
    ]);
}

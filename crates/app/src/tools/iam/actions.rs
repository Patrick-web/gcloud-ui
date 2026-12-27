//! Commands of the IAM tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Find, Stop};
use gpui_kit::{App, KeyBinding, actions};

actions!(iam, [CopyAddress]);

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "IAM",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-f", "Find an account, a role or a level"),
    s("cmd-shift-c", "Copy the address of the account"),
    s("escape", "Clear the search, then the filter, or stop loading"),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("Iam");
    cx.bind_keys([
        KeyBinding::new("cmd-f", Find, tool),
        KeyBinding::new("cmd-shift-c", CopyAddress, tool),
        KeyBinding::new("escape", Stop, tool),
        // Before the table's own Escape, which only lets go of the selection.
        KeyBinding::new("escape", Stop, Some("Iam > DataTable")),
        KeyBinding::new("up", CursorUp, Some("Iam > Input")),
        KeyBinding::new("down", CursorDown, Some("Iam > Input")),
    ]);
}

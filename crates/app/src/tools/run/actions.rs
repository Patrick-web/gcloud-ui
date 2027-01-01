//! Commands of the Cloud Run tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, Stop};
use gpui_kit::{App, actions};

actions!(cloud_run, [CopyAddress, OpenLogs]);

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "Cloud Run",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-f", "Find a service or a job"),
    s("down", "Into the list from the search, and the row below"),
    s("up", "The row above"),
    s("cmd-l", "The logs of the chosen service or job"),
    s("cmd-c", "Copy the address of the chosen service"),
    s("cmd-e", "Export the list to a CSV file"),
    s("escape", "Clear the search, stop loading, or go up a page"),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("CloudRun");
    cx.bind_keys([
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-e", Export, tool),
        // As every other list has it.
        crate::ui::keys::bind("cmd-shift-s", Export, tool),
        crate::ui::keys::bind("cmd-l", OpenLogs, tool),
        crate::ui::keys::bind("cmd-l", OpenLogs, Some("CloudRun > Input")),
        crate::ui::keys::bind("cmd-c", CopyAddress, tool),
        crate::ui::keys::bind("cmd-c", CopyAddress, Some("CloudRun > DataTable")),
        crate::ui::keys::bind("escape", Stop, tool),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, Some("CloudRun > DataTable")),
        crate::ui::keys::bind("enter", OpenCursor, Some("CloudRun > Input")),
        crate::ui::keys::bind("up", CursorUp, Some("CloudRun > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("CloudRun > Input")),
    ]);
}

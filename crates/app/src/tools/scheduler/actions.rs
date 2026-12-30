//! Commands of Scheduler and Tasks and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::{App, KeyBinding};

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "Scheduler and Tasks",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-f", "Find a job, a queue or a task"),
    s("down", "Into the list from the search, and the row below"),
    s("up", "The row above"),
    s("enter", "Show the job or the task, or open the queue"),
    s("space", "Show or hide the panel of a job or a task"),
    s("cmd-e", "Export the list to a CSV file"),
    s(
        "escape",
        "Close the panel, clear the search, stop loading, or go up a page",
    ),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("Scheduler");
    cx.bind_keys([
        KeyBinding::new("cmd-f", Find, tool),
        KeyBinding::new("cmd-e", Export, tool),
        // As every other list has it.
        KeyBinding::new("cmd-shift-s", Export, tool),
        KeyBinding::new("up", RowAbove, Some("JobPanel")),
        KeyBinding::new("down", RowBelow, Some("JobPanel")),
        KeyBinding::new("up", RowAbove, Some("TaskPanel")),
        KeyBinding::new("down", RowBelow, Some("TaskPanel")),
        KeyBinding::new("escape", Stop, tool),
        KeyBinding::new("space", ShowPanel, Some("Scheduler > Listing")),
        KeyBinding::new("alt-down", RowBelow, tool),
        KeyBinding::new("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        KeyBinding::new("escape", Stop, Some("Scheduler > DataTable")),
        KeyBinding::new("enter", OpenCursor, Some("Scheduler > Input")),
        KeyBinding::new("up", CursorUp, Some("Scheduler > Input")),
        KeyBinding::new("down", CursorDown, Some("Scheduler > Input")),
    ]);
}

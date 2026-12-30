//! Commands of Scheduler and Tasks and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, RowAbove, RowBelow, ShowPanel, Stop};
use gpui_kit::App;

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
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-e", Export, tool),
        // As every other list has it.
        crate::ui::keys::bind("cmd-shift-s", Export, tool),
        crate::ui::keys::bind("up", RowAbove, Some("JobPanel")),
        crate::ui::keys::bind("down", RowBelow, Some("JobPanel")),
        crate::ui::keys::bind("up", RowAbove, Some("TaskPanel")),
        crate::ui::keys::bind("down", RowBelow, Some("TaskPanel")),
        crate::ui::keys::bind("escape", Stop, tool),
        crate::ui::keys::bind("space", ShowPanel, Some("Scheduler > Listing")),
        crate::ui::keys::bind("alt-down", RowBelow, tool),
        crate::ui::keys::bind("alt-up", RowAbove, tool),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, Some("Scheduler > DataTable")),
        crate::ui::keys::bind("enter", OpenCursor, Some("Scheduler > Input")),
        crate::ui::keys::bind("up", CursorUp, Some("Scheduler > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("Scheduler > Input")),
    ]);
}

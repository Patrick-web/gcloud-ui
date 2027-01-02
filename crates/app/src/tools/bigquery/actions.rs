//! The keys of the tool.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Find, FoldCursor, OpenCursor, Stop, UnfoldCursor};
use gpui_kit::{App, actions};

actions!(
    bigquery,
    [Run, NewQuery, CloseTab, ReopenTab, NextTab, PreviousTab, ToggleExplorer]
);

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "BigQuery",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-enter", "Run the statement at the cursor, or the selection"),
    s("cmd-t", "New query"),
    s("cmd-f", "Find a dataset or table"),
    s("cmd-b", "Show or hide the explorer"),
    s("cmd-w", "Close the tab"),
    s("cmd-shift-t", "Reopen the closed tab"),
    s("cmd-shift-f", "Format the SQL"),
    s("cmd-s", "Save the query"),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("BigQuery");
    let list = Some("BigQuery > Explorer");
    cx.bind_keys([
        crate::ui::keys::bind("cmd-enter", Run, Some("BigQuery > Query")),
        crate::ui::keys::bind("cmd-enter", Run, Some("BigQuery > Query > Input")),
        crate::ui::keys::bind("cmd-t", NewQuery, tool),
        crate::ui::keys::bind("cmd-w", CloseTab, tool),
        crate::ui::keys::bind("cmd-shift-t", ReopenTab, tool),
        crate::ui::keys::bind("ctrl-tab", NextTab, tool),
        crate::ui::keys::bind("ctrl-shift-tab", PreviousTab, tool),
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-b", ToggleExplorer, tool),
        crate::ui::keys::bind("escape", Stop, tool),
        crate::ui::keys::bind("up", CursorUp, list),
        crate::ui::keys::bind("down", CursorDown, list),
        crate::ui::keys::bind("up", CursorUp, Some("BigQuery > Explorer > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("BigQuery > Explorer > Input")),
        crate::ui::keys::bind("enter", OpenCursor, list),
        crate::ui::keys::bind("left", FoldCursor, Some("BigQuery > Explorer && !Input")),
        crate::ui::keys::bind("right", UnfoldCursor, Some("BigQuery > Explorer && !Input")),
    ]);
}

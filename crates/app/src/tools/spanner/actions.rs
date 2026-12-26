//! Commands of the Spanner tool and their keys.

use crate::shell::actions::Shortcut;
use cloud_core::spanner::picture::Way;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::input::{Replace, ShowCompletions, ShowHover};
use gpui_kit::component::menu::ShowContextMenu;
use gpui_kit::{Action, App, KeyBinding, actions};

pub use crate::ui::actions::{CopyCell, CursorDown, CursorUp, Find, OpenCursor, Stop};

actions!(
    spanner,
    [
        PickDatabase,
        NewQuery,
        CloseTab,
        ReopenTab,
        NextTab,
        PreviousTab,
        RenameTab,
        ToggleExplorer,
        ShowHistory,
        ShowSaved,
        LookAtCursor,
        FoldCursor,
        UnfoldCursor,
        Run,
        RunAll,
        Explain,
        Commit,
        RollBack,
        Save,
        FormatSql,
        ToggleRow,
        SelectRow,
        FirstRow,
        LastRow,
        NextRow,
        PreviousRow,
        CopyValue,
        AddFilter,
        LookAtData,
        LookAtSchema,
        LookAtDdl,
        PickCell,
        SwapPane,
        CopyRowJson,
        ZoomIn,
        ZoomOut,
        ShowAll,
        FullSize,
    ]
);

/// In the picture of the schema: chooses the table that lies there.
#[derive(Debug, Clone, Copy, PartialEq, Action)]
#[action(namespace = spanner, no_json)]
pub struct NextTable(pub Way);

/// In the picture of the schema: looks further that way.
#[derive(Debug, Clone, Copy, PartialEq, Action)]
#[action(namespace = spanner, no_json)]
pub struct LookFurther(pub Way);

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "Spanner",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-o", "Choose a database"),
    s("cmd-t", "New query"),
    s("cmd-w", "Close the tab"),
    s("cmd-shift-t", "Open the closed tab again"),
    s("ctrl-tab", "Next tab"),
    s("ctrl-shift-tab", "Previous tab"),
    s("cmd-f", "Find a table, or text in a query"),
    s("cmd-b", "Show or hide the table list"),
    s("cmd-y", "Queries that ran"),
    s("alt-cmd-s", "Saved queries"),
    s("cmd-enter", "Run the statement at the cursor, or the selection"),
    s("cmd-shift-enter", "Run every statement"),
    s("alt-cmd-enter", "Show the plan without running"),
    s("ctrl-cmd-enter", "Commit the open transaction"),
    s("ctrl-cmd-backspace", "Roll the open transaction back"),
    s("escape", "Stop what is running, or close the row panel"),
    s(
        "cmd-j",
        "Go to the rows, and from there back to the SQL or the table list",
    ),
    s("cmd-s", "Save the query"),
    s("cmd-shift-f", "Format the SQL"),
    s("alt-cmd-r", "Find and replace in the SQL"),
    s("ctrl-space", "Offer names while writing SQL"),
    s("cmd-i", "Explain the name at the cursor"),
    s("alt-cmd-f", "Add a filter to a table"),
    s("space", "Show every value of the selected row"),
    s("cmd-down", "The last loaded row"),
    s("cmd-up", "The first row"),
    s("shift-space", "Select the whole row"),
    s("alt-down", "In the row panel: the next row"),
    s("alt-up", "In the row panel: the row before"),
    s("alt-cmd-1", "In a table tab: its rows"),
    s("alt-cmd-2", "In a table tab: its schema"),
    s("alt-cmd-3", "In a table tab: its DDL"),
    s("shift-f10", "The menu of the selected cell or value"),
    s("cmd-c", "Copy the cell, or the selected rows"),
    s("alt-cmd-c", "Copy the row as JSON"),
    s("right", "In the schema: the next table that way"),
    s("shift-right", "In the schema: look further that way"),
    s("f", "In the schema: find a table"),
    s("+", "In the schema: larger"),
    s("-", "In the schema: smaller"),
    s("0", "In the schema: show everything"),
    s("1", "In the schema: full size"),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("Spanner");
    let list = Some("Explorer");
    let query = Some("Query");
    // The table is deeper than the tool, so its keys are given to it.
    let grid = Some("Grid");
    let picture = Some("Picture");
    let editor = Some("Input && mode == editor");
    cx.bind_keys([
        KeyBinding::new("cmd-o", PickDatabase, tool),
        KeyBinding::new("cmd-t", NewQuery, tool),
        KeyBinding::new("cmd-w", CloseTab, tool),
        KeyBinding::new("cmd-shift-t", ReopenTab, tool),
        KeyBinding::new("ctrl-tab", NextTab, tool),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, tool),
        KeyBinding::new("cmd-f", Find, tool),
        KeyBinding::new("cmd-b", ToggleExplorer, tool),
        KeyBinding::new("cmd-y", ShowHistory, tool),
        // The editor would take this key for "do again", which also has cmd-shift-z.
        KeyBinding::new("cmd-y", ShowHistory, editor),
        KeyBinding::new("alt-cmd-s", ShowSaved, tool),
        KeyBinding::new("up", CursorUp, list),
        KeyBinding::new("down", CursorDown, list),
        KeyBinding::new("up", CursorUp, Some("Explorer > Input")),
        KeyBinding::new("down", CursorDown, Some("Explorer > Input")),
        KeyBinding::new("enter", OpenCursor, list),
        KeyBinding::new("space", LookAtCursor, Some("Explorer && !Input")),
        KeyBinding::new("left", FoldCursor, Some("Explorer && !Input")),
        KeyBinding::new("right", UnfoldCursor, Some("Explorer && !Input")),
        KeyBinding::new("cmd-enter", Run, query),
        KeyBinding::new("cmd-enter", Run, editor),
        KeyBinding::new("cmd-shift-enter", RunAll, query),
        KeyBinding::new("cmd-shift-enter", RunAll, editor),
        KeyBinding::new("alt-cmd-enter", Explain, query),
        KeyBinding::new("alt-cmd-enter", Explain, editor),
        KeyBinding::new("ctrl-cmd-enter", Commit, query),
        KeyBinding::new("ctrl-cmd-enter", Commit, editor),
        KeyBinding::new("ctrl-cmd-backspace", RollBack, query),
        KeyBinding::new("ctrl-cmd-backspace", RollBack, editor),
        KeyBinding::new("cmd-j", SwapPane, query),
        KeyBinding::new("cmd-j", SwapPane, editor),
        KeyBinding::new("cmd-j", SwapPane, tool),
        KeyBinding::new("escape", Stop, tool),
        KeyBinding::new("cmd-s", Save, query),
        KeyBinding::new("cmd-shift-f", FormatSql, query),
        KeyBinding::new("cmd-shift-f", FormatSql, editor),
        // The editor has its own replace on the key that formats here.
        KeyBinding::new("alt-cmd-r", Replace, editor),
        KeyBinding::new("ctrl-space", ShowCompletions, editor),
        KeyBinding::new("cmd-i", ShowHover, editor),
        KeyBinding::new("alt-cmd-f", AddFilter, tool),
        KeyBinding::new("alt-cmd-1", LookAtData, tool),
        KeyBinding::new("alt-cmd-2", LookAtSchema, tool),
        KeyBinding::new("alt-cmd-3", LookAtDdl, tool),
        KeyBinding::new("space", ToggleRow, grid),
        KeyBinding::new("enter", ToggleRow, grid),
        KeyBinding::new("shift-space", SelectRow, grid),
        KeyBinding::new("cmd-up", FirstRow, grid),
        KeyBinding::new("cmd-down", LastRow, grid),
        // Before the table's own arrows, which would choose whole rows.
        KeyBinding::new("up", PickCell, Some("Grid > DataTable")),
        KeyBinding::new("down", PickCell, Some("Grid > DataTable")),
        KeyBinding::new("left", PickCell, Some("Grid > DataTable")),
        KeyBinding::new("right", PickCell, Some("Grid > DataTable")),
        // The choice under the cursor is taken, as with Enter.
        KeyBinding::new("tab", Confirm { secondary: false }, Some("FilterLine > List")),
        KeyBinding::new("up", CursorUp, Some("FilterLine > Input")),
        KeyBinding::new("down", CursorDown, Some("FilterLine > Input")),
        // Before the table's own Escape, which only lets go of the selection.
        KeyBinding::new("escape", Stop, Some("Grid > DataTable")),
        KeyBinding::new("up", CursorUp, Some("RowPanel && !Input")),
        KeyBinding::new("down", CursorDown, Some("RowPanel")),
        // A field of one line has no use for this key, but would keep it.
        KeyBinding::new("down", CursorDown, Some("RowPanel > Input")),
        KeyBinding::new("left", FoldCursor, Some("RowPanel && !Input")),
        KeyBinding::new("right", UnfoldCursor, Some("RowPanel && !Input")),
        KeyBinding::new("shift-f10", ShowContextMenu, Some("RowPanel && !Input")),
        KeyBinding::new("alt-down", NextRow, Some("RowPanel")),
        KeyBinding::new("alt-up", PreviousRow, Some("RowPanel")),
        KeyBinding::new("cmd-c", CopyValue, Some("RowPanel && !Input")),
        KeyBinding::new("cmd-c", CopyCell, grid),
        KeyBinding::new("alt-cmd-c", CopyRowJson, grid),
        KeyBinding::new("left", NextTable(Way::Left), picture),
        KeyBinding::new("right", NextTable(Way::Right), picture),
        KeyBinding::new("up", NextTable(Way::Up), picture),
        KeyBinding::new("down", NextTable(Way::Down), picture),
        KeyBinding::new("shift-left", LookFurther(Way::Left), picture),
        KeyBinding::new("shift-right", LookFurther(Way::Right), picture),
        KeyBinding::new("shift-up", LookFurther(Way::Up), picture),
        KeyBinding::new("shift-down", LookFurther(Way::Down), picture),
        KeyBinding::new("enter", OpenCursor, picture),
        KeyBinding::new("f", AddFilter, picture),
        KeyBinding::new("+", ZoomIn, picture),
        KeyBinding::new("=", ZoomIn, picture),
        KeyBinding::new("shift-=", ZoomIn, picture),
        KeyBinding::new("-", ZoomOut, picture),
        KeyBinding::new("0", ShowAll, picture),
        KeyBinding::new("1", FullSize, picture),
    ]);
}

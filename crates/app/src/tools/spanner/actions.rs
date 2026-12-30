//! Commands of the Spanner tool and their keys.

use crate::shell::actions::Shortcut;
use cloud_core::spanner::picture::Way;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::input::{Replace, ShowCompletions, ShowHover};
use gpui_kit::component::menu::ShowContextMenu;
use gpui_kit::{Action, App, actions};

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
        crate::ui::keys::bind("cmd-o", PickDatabase, tool),
        crate::ui::keys::bind("cmd-t", NewQuery, tool),
        crate::ui::keys::bind("cmd-w", CloseTab, tool),
        crate::ui::keys::bind("cmd-shift-t", ReopenTab, tool),
        crate::ui::keys::bind("ctrl-tab", NextTab, tool),
        crate::ui::keys::bind("ctrl-shift-tab", PreviousTab, tool),
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-b", ToggleExplorer, tool),
        crate::ui::keys::bind("cmd-y", ShowHistory, tool),
        // The editor would take this key for "do again", which also has cmd-shift-z.
        crate::ui::keys::bind("cmd-y", ShowHistory, editor),
        crate::ui::keys::bind("alt-cmd-s", ShowSaved, tool),
        crate::ui::keys::bind("up", CursorUp, list),
        crate::ui::keys::bind("down", CursorDown, list),
        crate::ui::keys::bind("up", CursorUp, Some("Explorer > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("Explorer > Input")),
        crate::ui::keys::bind("enter", OpenCursor, list),
        crate::ui::keys::bind("space", LookAtCursor, Some("Explorer && !Input")),
        crate::ui::keys::bind("left", FoldCursor, Some("Explorer && !Input")),
        crate::ui::keys::bind("right", UnfoldCursor, Some("Explorer && !Input")),
        crate::ui::keys::bind("cmd-enter", Run, query),
        crate::ui::keys::bind("cmd-enter", Run, editor),
        crate::ui::keys::bind("cmd-shift-enter", RunAll, query),
        crate::ui::keys::bind("cmd-shift-enter", RunAll, editor),
        crate::ui::keys::bind("alt-cmd-enter", Explain, query),
        crate::ui::keys::bind("alt-cmd-enter", Explain, editor),
        crate::ui::keys::bind("ctrl-cmd-enter", Commit, query),
        crate::ui::keys::bind("ctrl-cmd-enter", Commit, editor),
        crate::ui::keys::bind("ctrl-cmd-backspace", RollBack, query),
        crate::ui::keys::bind("ctrl-cmd-backspace", RollBack, editor),
        crate::ui::keys::bind("cmd-j", SwapPane, query),
        crate::ui::keys::bind("cmd-j", SwapPane, editor),
        crate::ui::keys::bind("cmd-j", SwapPane, tool),
        crate::ui::keys::bind("escape", Stop, tool),
        crate::ui::keys::bind("cmd-s", Save, query),
        crate::ui::keys::bind("cmd-shift-f", FormatSql, query),
        crate::ui::keys::bind("cmd-shift-f", FormatSql, editor),
        // The editor has its own replace on the key that formats here.
        crate::ui::keys::bind("alt-cmd-r", Replace, editor),
        crate::ui::keys::bind("ctrl-space", ShowCompletions, editor),
        crate::ui::keys::bind("cmd-i", ShowHover, editor),
        crate::ui::keys::bind("alt-cmd-f", AddFilter, tool),
        crate::ui::keys::bind("alt-cmd-1", LookAtData, tool),
        crate::ui::keys::bind("alt-cmd-2", LookAtSchema, tool),
        crate::ui::keys::bind("alt-cmd-3", LookAtDdl, tool),
        crate::ui::keys::bind("space", ToggleRow, grid),
        crate::ui::keys::bind("enter", ToggleRow, grid),
        crate::ui::keys::bind("shift-space", SelectRow, grid),
        crate::ui::keys::bind("cmd-up", FirstRow, grid),
        crate::ui::keys::bind("cmd-down", LastRow, grid),
        // Before the table's own arrows, which would choose whole rows.
        crate::ui::keys::bind("up", PickCell, Some("Grid > DataTable")),
        crate::ui::keys::bind("down", PickCell, Some("Grid > DataTable")),
        crate::ui::keys::bind("left", PickCell, Some("Grid > DataTable")),
        crate::ui::keys::bind("right", PickCell, Some("Grid > DataTable")),
        // The choice under the cursor is taken, as with Enter.
        crate::ui::keys::bind("tab", Confirm { secondary: false }, Some("FilterLine > List")),
        crate::ui::keys::bind("up", CursorUp, Some("FilterLine > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("FilterLine > Input")),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, Some("Grid > DataTable")),
        crate::ui::keys::bind("up", CursorUp, Some("RowPanel && !Input")),
        crate::ui::keys::bind("down", CursorDown, Some("RowPanel")),
        // A field of one line has no use for this key, but would keep it.
        crate::ui::keys::bind("down", CursorDown, Some("RowPanel > Input")),
        crate::ui::keys::bind("left", FoldCursor, Some("RowPanel && !Input")),
        crate::ui::keys::bind("right", UnfoldCursor, Some("RowPanel && !Input")),
        crate::ui::keys::bind("shift-f10", ShowContextMenu, Some("RowPanel && !Input")),
        crate::ui::keys::bind("alt-down", NextRow, Some("RowPanel")),
        crate::ui::keys::bind("alt-up", PreviousRow, Some("RowPanel")),
        crate::ui::keys::bind("cmd-c", CopyValue, Some("RowPanel && !Input")),
        crate::ui::keys::bind("cmd-c", CopyCell, grid),
        crate::ui::keys::bind("alt-cmd-c", CopyRowJson, grid),
        crate::ui::keys::bind("left", NextTable(Way::Left), picture),
        crate::ui::keys::bind("right", NextTable(Way::Right), picture),
        crate::ui::keys::bind("up", NextTable(Way::Up), picture),
        crate::ui::keys::bind("down", NextTable(Way::Down), picture),
        crate::ui::keys::bind("shift-left", LookFurther(Way::Left), picture),
        crate::ui::keys::bind("shift-right", LookFurther(Way::Right), picture),
        crate::ui::keys::bind("shift-up", LookFurther(Way::Up), picture),
        crate::ui::keys::bind("shift-down", LookFurther(Way::Down), picture),
        crate::ui::keys::bind("enter", OpenCursor, picture),
        crate::ui::keys::bind("f", AddFilter, picture),
        crate::ui::keys::bind("+", ZoomIn, picture),
        crate::ui::keys::bind("=", ZoomIn, picture),
        crate::ui::keys::bind("shift-=", ZoomIn, picture),
        crate::ui::keys::bind("-", ZoomOut, picture),
        crate::ui::keys::bind("0", ShowAll, picture),
        crate::ui::keys::bind("1", FullSize, picture),
    ]);
}

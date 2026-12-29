//! Commands of the Cloud Storage tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CopyCell, CursorDown, CursorUp, Find, OpenCursor, Stop};
use gpui_kit::{App, KeyBinding, actions};

actions!(
    storage,
    [
        FolderAbove,
        FolderBefore,
        Back,
        Forward,
        FindBelow,
        FindBucket,
        ToggleDetails,
        Download,
        DownloadTo,
        Upload,
        CopyTo,
        MoveTo,
        Rename,
        ChangeClass,
        EditDetails,
        Delete,
        Restore,
        MakeLink,
        CopyAddress,
        ToggleWhole,
        SelectLoaded,
        ShowFiles,
        ShowSettings,
        ShowAccess,
        NextFile,
        PreviousFile,
        PreviousPage,
        NextPage,
        PlayOrPause,
        EarlierPart,
        LaterPart,
        ExtendUp,
        ExtendDown,
        StepIn,
        ShowColumns,
        ShowList,
    ]
);

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "Cloud Storage",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-o", "Open another bucket"),
    s("cmd-f", "Search this folder"),
    s("cmd-shift-f", "Search in subfolders too"),
    s("enter", "Open the folder, or the details of the file"),
    s("cmd-up", "The folder above, or all buckets"),
    s("left", "In columns: to the folder above"),
    s("right", "In columns: into the folder"),
    s("cmd-[", "Back"),
    s("cmd-]", "Forward"),
    s("space", "Show or hide the details"),
    s("alt-down", "The next file, from the details"),
    s("alt-up", "The file before, from the details"),
    s("cmd-y", "Show the preview in the whole window"),
    s("cmd-d", "Download"),
    s("cmd-shift-d", "Download to another folder"),
    s("cmd-u", "Upload"),
    s("cmd-shift-c", "Copy the gs:// address"),
    s("cmd-shift-l", "Make a link that others can use"),
    s("alt-cmd-c", "Copy the files to another place"),
    s("alt-cmd-m", "Move the files to another place"),
    s("f2", "Rename"),
    s("cmd-i", "Edit the metadata of the file"),
    s("cmd-backspace", "Delete"),
    s("cmd-shift-r", "Restore a deleted file or folder"),
    s("cmd-c", "Copy the selected rows"),
    s("cmd-a", "Select every loaded row"),
    s("shift-f10", "The menu of the selected row"),
    s("alt-cmd-1", "The files of the bucket"),
    s("alt-cmd-2", "The settings of the bucket"),
    s("alt-cmd-3", "Who has access to the bucket"),
    s("escape", "Stop loading, clear the search, or close the details"),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("Storage");
    let files = Some("Files");
    let details = Some("Details");
    let table = Some("Files > DataTable");
    cx.bind_keys([
        KeyBinding::new("cmd-o", FindBucket, tool),
        KeyBinding::new("cmd-f", Find, tool),
        KeyBinding::new("cmd-shift-f", FindBelow, tool),
        KeyBinding::new("cmd-up", FolderAbove, tool),
        KeyBinding::new("cmd-[", Back, tool),
        KeyBinding::new("cmd-]", Forward, tool),
        KeyBinding::new("cmd-y", ToggleWhole, tool),
        KeyBinding::new("cmd-d", Download, tool),
        KeyBinding::new("cmd-shift-d", DownloadTo, tool),
        KeyBinding::new("cmd-u", Upload, tool),
        KeyBinding::new("cmd-shift-c", CopyAddress, tool),
        KeyBinding::new("cmd-shift-l", MakeLink, tool),
        KeyBinding::new("alt-cmd-c", CopyTo, tool),
        KeyBinding::new("alt-cmd-m", MoveTo, tool),
        KeyBinding::new("alt-cmd-1", ShowFiles, tool),
        KeyBinding::new("alt-cmd-2", ShowSettings, tool),
        KeyBinding::new("alt-cmd-3", ShowAccess, tool),
        KeyBinding::new("escape", Stop, tool),
        KeyBinding::new("enter", OpenCursor, files),
        KeyBinding::new("space", ToggleDetails, files),
        KeyBinding::new("backspace", FolderAbove, files),
        KeyBinding::new("cmd-i", EditDetails, tool),
        KeyBinding::new("f2", Rename, files),
        KeyBinding::new("cmd-backspace", Delete, files),
        KeyBinding::new("cmd-shift-r", Restore, files),
        KeyBinding::new("cmd-c", CopyCell, files),
        // In a small window the details cover the files, and are about the same ones.
        KeyBinding::new("f2", Rename, details),
        KeyBinding::new("cmd-backspace", Delete, details),
        KeyBinding::new("cmd-shift-r", Restore, details),
        // Before the table's own Escape, which only lets go of the selection.
        KeyBinding::new("escape", Stop, table),
        // The table's own Cmd+A also takes rows that arrive later.
        KeyBinding::new("cmd-a", SelectLoaded, table),
        KeyBinding::new("up", CursorUp, Some("Buckets > Input")),
        KeyBinding::new("down", CursorDown, Some("Buckets > Input")),
        KeyBinding::new("alt-down", NextFile, details),
        KeyBinding::new("alt-up", PreviousFile, details),
        // Then the list is not there to hear them.
        KeyBinding::new("down", NextFile, Some("Covering")),
        KeyBinding::new("up", PreviousFile, Some("Covering")),
        KeyBinding::new("left", PreviousPage, Some("Pages")),
        KeyBinding::new("right", NextPage, Some("Pages")),
        KeyBinding::new("space", PlayOrPause, Some("Playing")),
        KeyBinding::new("left", EarlierPart, Some("Playing")),
        KeyBinding::new("right", LaterPart, Some("Playing")),
        KeyBinding::new("up", CursorUp, Some("Versions")),
        KeyBinding::new("down", CursorDown, Some("Versions")),
        KeyBinding::new("enter", OpenCursor, Some("Versions")),
        KeyBinding::new("up", CursorUp, Some("Columns")),
        KeyBinding::new("down", CursorDown, Some("Columns")),
        KeyBinding::new("shift-up", ExtendUp, Some("Columns")),
        KeyBinding::new("shift-down", ExtendDown, Some("Columns")),
        KeyBinding::new("left", FolderBefore, Some("Columns")),
        KeyBinding::new("right", StepIn, Some("Columns")),
        KeyBinding::new("cmd-a", SelectLoaded, Some("Columns")),
        // From the search box into what it found.
        KeyBinding::new("down", CursorDown, Some("SearchLine > Input")),
    ]);
}

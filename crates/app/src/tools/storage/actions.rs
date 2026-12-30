//! Commands of the Cloud Storage tool and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CopyCell, CursorDown, CursorUp, Find, OpenCursor, Stop};
use gpui_kit::{App, actions};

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
        crate::ui::keys::bind("cmd-o", FindBucket, tool),
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-shift-f", FindBelow, tool),
        crate::ui::keys::bind("cmd-up", FolderAbove, tool),
        crate::ui::keys::bind("cmd-[", Back, tool),
        crate::ui::keys::bind("cmd-]", Forward, tool),
        crate::ui::keys::bind("cmd-y", ToggleWhole, tool),
        crate::ui::keys::bind("cmd-d", Download, tool),
        crate::ui::keys::bind("cmd-shift-d", DownloadTo, tool),
        crate::ui::keys::bind("cmd-u", Upload, tool),
        crate::ui::keys::bind("cmd-shift-c", CopyAddress, tool),
        crate::ui::keys::bind("cmd-shift-l", MakeLink, tool),
        crate::ui::keys::bind("alt-cmd-c", CopyTo, tool),
        crate::ui::keys::bind("alt-cmd-m", MoveTo, tool),
        crate::ui::keys::bind("alt-cmd-1", ShowFiles, tool),
        crate::ui::keys::bind("alt-cmd-2", ShowSettings, tool),
        crate::ui::keys::bind("alt-cmd-3", ShowAccess, tool),
        crate::ui::keys::bind("escape", Stop, tool),
        crate::ui::keys::bind("enter", OpenCursor, files),
        crate::ui::keys::bind("space", ToggleDetails, files),
        crate::ui::keys::bind("backspace", FolderAbove, files),
        crate::ui::keys::bind("cmd-i", EditDetails, tool),
        crate::ui::keys::bind("f2", Rename, files),
        crate::ui::keys::bind("cmd-backspace", Delete, files),
        crate::ui::keys::bind("cmd-shift-r", Restore, files),
        crate::ui::keys::bind("cmd-c", CopyCell, files),
        // In a small window the details cover the files, and are about the same ones.
        crate::ui::keys::bind("f2", Rename, details),
        crate::ui::keys::bind("cmd-backspace", Delete, details),
        crate::ui::keys::bind("cmd-shift-r", Restore, details),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, table),
        // The table's own Cmd+A also takes rows that arrive later.
        crate::ui::keys::bind("cmd-a", SelectLoaded, table),
        crate::ui::keys::bind("up", CursorUp, Some("Buckets > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("Buckets > Input")),
        crate::ui::keys::bind("alt-down", NextFile, details),
        crate::ui::keys::bind("alt-up", PreviousFile, details),
        // Then the list is not there to hear them.
        crate::ui::keys::bind("down", NextFile, Some("Covering")),
        crate::ui::keys::bind("up", PreviousFile, Some("Covering")),
        crate::ui::keys::bind("left", PreviousPage, Some("Pages")),
        crate::ui::keys::bind("right", NextPage, Some("Pages")),
        crate::ui::keys::bind("space", PlayOrPause, Some("Playing")),
        crate::ui::keys::bind("left", EarlierPart, Some("Playing")),
        crate::ui::keys::bind("right", LaterPart, Some("Playing")),
        crate::ui::keys::bind("up", CursorUp, Some("Versions")),
        crate::ui::keys::bind("down", CursorDown, Some("Versions")),
        crate::ui::keys::bind("enter", OpenCursor, Some("Versions")),
        crate::ui::keys::bind("up", CursorUp, Some("Columns")),
        crate::ui::keys::bind("down", CursorDown, Some("Columns")),
        crate::ui::keys::bind("shift-up", ExtendUp, Some("Columns")),
        crate::ui::keys::bind("shift-down", ExtendDown, Some("Columns")),
        crate::ui::keys::bind("left", FolderBefore, Some("Columns")),
        crate::ui::keys::bind("right", StepIn, Some("Columns")),
        crate::ui::keys::bind("cmd-a", SelectLoaded, Some("Columns")),
        // From the search box into what it found.
        crate::ui::keys::bind("down", CursorDown, Some("SearchLine > Input")),
    ]);
}

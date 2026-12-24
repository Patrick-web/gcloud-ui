//! Commands that lists of every tool share.

use gpui_kit::{App, KeyBinding, actions};

actions!(lists, [CursorUp, CursorDown, OpenCursor, CopyCell, Stop, Find,]);

pub fn bind_keys(cx: &mut App) {
    let listing = Some("Listing");
    cx.bind_keys([
        KeyBinding::new("enter", OpenCursor, listing),
        KeyBinding::new("cmd-c", CopyCell, listing),
    ]);
}

//! Commands of Pub/Sub and their keys.

use crate::shell::actions::Shortcut;
pub use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, Stop};
use gpui_kit::{App, actions};

actions!(pubsub, [Peek, Tick]);

const fn s(keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut {
        section: "Pub/Sub",
        keys,
        what,
    }
}

pub const SHORTCUTS: &[Shortcut] = &[
    s("cmd-f", "Find a subscription or a topic"),
    s("down", "Into the list from the search, and the row below"),
    s("up", "The row above"),
    s("enter", "Open the subscription or the topic"),
    s("cmd-enter", "Peek at the messages of a subscription"),
    s("space", "Pick a dead letter to send it again"),
    s("cmd-e", "Export the list to a CSV file"),
    s("escape", "Clear the search, stop loading, or go up a page"),
];

pub fn bind_keys(cx: &mut App) {
    let tool = Some("PubSub");
    cx.bind_keys([
        crate::ui::keys::bind("cmd-f", Find, tool),
        crate::ui::keys::bind("cmd-enter", Peek, tool),
        crate::ui::keys::bind("cmd-enter", Peek, Some("PubSub > Input")),
        crate::ui::keys::bind("space", Tick, Some("PubSub > Listing")),
        crate::ui::keys::bind("cmd-e", Export, tool),
        // As every other list has it.
        crate::ui::keys::bind("cmd-shift-s", Export, tool),
        crate::ui::keys::bind("escape", Stop, tool),
        // Before the table's own Escape, which only lets go of the selection.
        crate::ui::keys::bind("escape", Stop, Some("PubSub > DataTable")),
        crate::ui::keys::bind("enter", OpenCursor, Some("PubSub > Input")),
        crate::ui::keys::bind("up", CursorUp, Some("PubSub > Input")),
        crate::ui::keys::bind("down", CursorDown, Some("PubSub > Input")),
    ]);
}

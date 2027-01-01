//! Shortcuts are written the Mac way, `cmd-k`. Elsewhere the command key is Ctrl.

use gpui_kit::component::kbd::Kbd;
use gpui_kit::{Action, KeyBinding, Keystroke};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// What `keys` is on a system without a command key.
fn translate(keys: &str) -> String {
    // Ctrl and Cmd together would leave one key. Alt-Cmd is already Ctrl-Alt, so Shift comes too.
    keys.replace("ctrl-cmd-", "ctrl-alt-shift-").replace("cmd-", "ctrl-")
}

/// `keys` as this system writes it.
pub fn native(keys: &'static str) -> &'static str {
    if cfg!(target_os = "macos") || !keys.contains("cmd-") {
        return keys;
    }
    // GPUI wants strings that live for ever: each shortcut is made once.
    static MADE: LazyLock<Mutex<HashMap<&str, &str>>> = LazyLock::new(Mutex::default);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    made.entry(keys)
        .or_insert_with(|| Box::leak(translate(keys).into_boxed_str()))
}

/// `keys` as the mark that stands on a button or beside an entry.
pub fn shown(keys: &'static str) -> Option<Kbd> {
    if keys == "escape" {
        // Its symbol is one that few people know.
        return Some(Kbd::label("esc"));
    }
    Keystroke::parse(native(keys)).ok().map(Kbd::new)
}

/// The same mark on a primary button: in the words' own colour, as its grey can't be read there.
pub fn shown_on_primary(keys: &'static str) -> Option<Kbd> {
    shown(keys).map(|k| k.appearance(false))
}

pub fn bind<A: Action>(keys: &'static str, action: A, context: Option<&str>) -> KeyBinding {
    KeyBinding::new(native(keys), action, context)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_key_is_ctrl_elsewhere() {
        assert_eq!(translate("cmd-shift-k"), "ctrl-shift-k");
        assert_eq!(translate("ctrl-cmd-enter"), "ctrl-alt-shift-enter");
        assert_ne!(translate("ctrl-cmd-enter"), translate("alt-cmd-enter"));
        assert_eq!(translate("ctrl-tab"), "ctrl-tab");
    }
}

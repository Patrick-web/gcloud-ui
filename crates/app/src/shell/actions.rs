//! Commands of the shell and their keys. The shortcut list is made from the same table.

use gpui_kit::{Action, App, actions};
use serde::Deserialize;

actions!(
    shell,
    [
        OpenPalette,
        SwitchProject,
        OpenSettings,
        CheckForUpdates,
        ShowWhatsNew,
        ReportProblem,
        RestartToUpdate,
        TrySampleData,
        LeaveSampleData,
        OpenCopies,
        OpenGuide,
        WhatIsThis,
        ShowShortcuts,
        Refresh,
        ToggleEditing,
        ToggleProduction,
        ToggleFavourite,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        SignIn,
        InstallGcloudHelp,
        OpenInConsole,
        ClosePage,
        OpenLearn,
        LearnLeave,
        CardNext,
        CardPrevious,
        WelcomeNext,
        WelcomeEnter,
        WelcomeBack,
        Quit,
    ]
);

#[derive(Clone, PartialEq, Deserialize, Action)]
#[action(namespace = shell, no_json)]
pub struct SelectTool(pub usize);

/// Goes to a page of another tool. `place` is in that tool's own words.
#[derive(Clone, PartialEq, Deserialize, Action)]
#[action(namespace = shell, no_json)]
pub struct Visit {
    pub tool: String,
    pub place: String,
}

pub struct Shortcut {
    pub section: &'static str,
    pub keys: &'static str,
    pub what: &'static str,
}

const fn s(section: &'static str, keys: &'static str, what: &'static str) -> Shortcut {
    Shortcut { section, keys, what }
}

/// Everything the shortcut list shows, in order.
pub const SHORTCUTS: &[Shortcut] = &[
    s(
        "Everywhere",
        "cmd-k",
        "Find a table, bucket, account, project or action",
    ),
    s("Everywhere", "cmd-p", "Switch project"),
    s("Everywhere", "cmd-1", "Spanner"),
    s("Everywhere", "cmd-2", "Cloud Storage"),
    s("Everywhere", "cmd-3", "IAM"),
    s("Everywhere", "cmd-4", "Logs"),
    s("Everywhere", "cmd-5", "Artifact Registry"),
    s("Everywhere", "cmd-6", "Scheduler and Tasks"),
    s("Everywhere", "cmd-7", "Secret Manager"),
    s("Everywhere", "cmd-8", "Cloud Run"),
    s("Everywhere", "cmd-9", "Pub/Sub"),
    s("Everywhere", "cmd-r", "Refresh what is on screen"),
    s("Everywhere", "cmd-shift-e", "Switch editing on or off"),
    s("Everywhere", "cmd-shift-o", "Open this in the web console"),
    s("Everywhere", "cmd-,", "Settings"),
    s("Learn", "right", "The next step"),
    s("Learn", "left", "The step before"),
    s("Learn", "r", "Play the move again"),
    s("Everywhere", "shift-/", "What is this? Then click a tab or a ?"),
    s("Everywhere", "cmd-/", "Shortcuts"),
    s("Everywhere", "alt-t", "Go to the messages, and back"),
    s("Everywhere", "cmd-=", "Larger"),
    s("Everywhere", "cmd--", "Smaller"),
    s("Everywhere", "cmd-0", "Normal size"),
    s(
        "Everywhere",
        "escape",
        "Close what is open. Clears a list's filter, not the search of Logs",
    ),
    s("Lists", "up", "Move up, in a list or in the fields of a line"),
    s("Lists", "down", "Move down, in a list or in the fields of a line"),
    s("Lists", "enter", "Open a row, or what can be done with a field"),
];

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        crate::ui::keys::bind("cmd-k", OpenPalette, None),
        crate::ui::keys::bind("cmd-p", SwitchProject, None),
        crate::ui::keys::bind("cmd-r", Refresh, None),
        crate::ui::keys::bind("cmd-,", OpenSettings, None),
        crate::ui::keys::bind("cmd-/", ShowShortcuts, None),
        crate::ui::keys::bind("cmd-shift-e", ToggleEditing, None),
        crate::ui::keys::bind("cmd-shift-o", OpenInConsole, None),
        crate::ui::keys::bind("cmd-=", ZoomIn, None),
        crate::ui::keys::bind("cmd-+", ZoomIn, None),
        crate::ui::keys::bind("cmd--", ZoomOut, None),
        crate::ui::keys::bind("cmd-0", ZoomReset, None),
        crate::ui::keys::bind("cmd-d", ToggleFavourite, Some("ProjectSwitcher")),
        crate::ui::keys::bind("escape", ClosePage, Some("Page")),
        crate::ui::keys::bind("down", CardNext, Some("Cards > Input")),
        crate::ui::keys::bind("up", CardPrevious, Some("Cards > Input")),
        crate::ui::keys::bind("down", CardNext, Some("Cards")),
        crate::ui::keys::bind("up", CardPrevious, Some("Cards")),
        crate::ui::keys::bind("shift-/", WhatIsThis, Some("!Input")),
        crate::ui::keys::bind("enter", WelcomeEnter, Some("Welcome")),
        crate::ui::keys::bind("right", WelcomeNext, Some("Welcome")),
        crate::ui::keys::bind("left", WelcomeBack, Some("Welcome")),
        crate::ui::keys::bind("escape", LearnLeave, Some("Learn")),
        crate::ui::keys::bind("cmd-q", Quit, None),
    ]);
    const DIGITS: [&str; 9] = [
        "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
    ];
    cx.bind_keys(
        DIGITS
            .into_iter()
            .enumerate()
            .map(|(i, keys)| crate::ui::keys::bind(keys, SelectTool(i), None)),
    );
}

/// The menu bar. Call after the keys are bound: the menu copies its shortcuts from them.
pub fn set_menus(cx: &mut App) {
    use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    use gpui_kit::{Menu, MenuItem, OsAction};
    cx.set_menus(vec![
        Menu::new("gcloud-ui").items([
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::action("Check for updates…", CheckForUpdates),
            MenuItem::action("What's New", ShowWhatsNew),
            MenuItem::action("Report a Problem…", ReportProblem),
            MenuItem::separator(),
            MenuItem::action("Quit", Quit),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("Go").items([
            MenuItem::action("Find…", OpenPalette),
            MenuItem::action("Switch Project…", SwitchProject),
            MenuItem::action("Refresh", Refresh),
            MenuItem::action("Open in Web Console", OpenInConsole),
            MenuItem::separator(),
            MenuItem::action("Messages", crate::ui::notice::GoToMessages),
        ]),
        Menu::new("View").items([
            MenuItem::action("Larger", ZoomIn),
            MenuItem::action("Smaller", ZoomOut),
            MenuItem::action("Normal Size", ZoomReset),
            MenuItem::separator(),
            MenuItem::action("Shortcuts", ShowShortcuts),
        ]),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::TOOLS;

    #[test]
    fn every_tool_of_the_rail_is_in_the_list_with_its_key() {
        // There are nine number keys. A tool after them is opened from the rail or Cmd+K.
        for (i, tool) in TOOLS.iter().enumerate().take(9) {
            let keys = format!("cmd-{}", i + 1);
            let listed = SHORTCUTS.iter().find(|s| s.keys == keys).map(|s| s.what);
            assert_eq!(listed, Some(tool.name), "{keys}");
        }
        assert!(SHORTCUTS.iter().all(|s| s.keys != "cmd-10"));
    }
}

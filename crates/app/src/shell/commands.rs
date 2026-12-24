//! What the palette offers.

use super::actions::*;
use super::state::Screen;
use super::view::Shell;
use crate::state::{AppState, PaletteEntry};
use crate::tools::TOOLS;
use gpui_kit::assets::IconName;
use gpui_kit::{App, Entity};
use std::rc::Rc;

/// The palette group of the shell's own commands.
pub(super) const ACTIONS: &str = "Actions";

/// The shortcuts of the tools, in the order of the rail.
const TOOL_KEYS: &[&str] = &[
    "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
];

impl Shell {
    /// `shell` is this very entity: the entries run long after this borrow has ended.
    pub(super) fn palette_entries(&self, shell: &Entity<Self>, cx: &App) -> Vec<(&'static str, PaletteEntry)> {
        let mut out = vec![];
        if self.screen() == Screen::Tool
            && let Some(project) = &self.state.project
        {
            // The current tool first, then the others that are open in this project.
            let mut open: Vec<_> = self.tools.iter().filter(|((p, _), _)| p == project).collect();
            open.sort_by_key(|((_, t), _)| (*t != self.state.tool, *t));
            for ((_, index), tool) in open {
                for mut entry in tool.palette(cx) {
                    let (shell, index, run) = (shell.clone(), *index, entry.run.clone());
                    entry.run = Rc::new(move |window, cx| {
                        shell.update(cx, |s, cx| {
                            if s.state.tool != index {
                                s.select_tool(index, window, cx)
                            }
                        });
                        run(window, cx);
                    });
                    out.push((TOOLS[index].name, entry));
                }
            }
        }
        let command = |label: &'static str,
                       detail: &str,
                       keys: Option<&'static str>,
                       icon: IconName,
                       action: Box<dyn gpui_kit::Action>| {
            let action = Rc::new(action);
            (
                ACTIONS,
                PaletteEntry {
                    label: label.into(),
                    detail: detail.to_string().into(),
                    icon,
                    production: false,
                    keys,
                    run: Rc::new(move |window, cx| window.dispatch_action(action.boxed_clone(), cx)),
                },
            )
        };
        let settings = command(
            "Settings…",
            "",
            Some("cmd-,"),
            IconName::Settings,
            Box::new(OpenSettings),
        );
        let shortcuts = command(
            "Shortcuts",
            "",
            Some("cmd-/"),
            IconName::Keyboard,
            Box::new(ShowShortcuts),
        );
        if self.state.account.value().is_none() {
            // Nothing else works before there is a login.
            out.push(command(
                "Sign in with your browser",
                "",
                None,
                IconName::KeyRound,
                Box::new(SignIn),
            ));
            out.push(command(
                "Check the login again",
                "",
                Some("cmd-r"),
                IconName::RotateCw,
                Box::new(Refresh),
            ));
            out.push(settings);
            out.push(shortcuts);
            return out;
        }
        let project = self.state.project.clone().unwrap_or_default();
        for (i, t) in TOOLS.iter().enumerate() {
            let mut entry = command(t.name, "", TOOL_KEYS.get(i).copied(), t.icon, Box::new(SelectTool(i)));
            entry.0 = "Tools";
            out.push(entry);
        }
        if !project.is_empty() {
            let editing = AppState::can_edit(cx, &project);
            let production = AppState::settings(cx).is_production(&project);
            out.push(command(
                if editing {
                    "Switch editing off"
                } else {
                    "Switch editing on…"
                },
                &project,
                Some("cmd-shift-e"),
                IconName::PencilLine,
                Box::new(ToggleEditing),
            ));
            out.push(command(
                if production {
                    "Remove the production mark…"
                } else {
                    "Mark as production"
                },
                &project,
                None,
                IconName::ShieldAlert,
                Box::new(ToggleProduction),
            ));
            out.push(command(
                "Open in the web console",
                &project,
                Some("cmd-shift-o"),
                IconName::ExternalLink,
                Box::new(OpenInConsole),
            ));
        }
        out.push(command(
            "Refresh",
            "",
            Some("cmd-r"),
            IconName::RotateCw,
            Box::new(Refresh),
        ));
        out.push(command(
            "Switch project…",
            "",
            Some("cmd-p"),
            IconName::FolderKanban,
            Box::new(SwitchProject),
        ));
        out.push(settings);
        out.push(shortcuts);
        for listed in self.state.switcher(AppState::settings(cx), "").0 {
            let (shell, id) = (shell.clone(), listed.project.id.clone());
            let production = AppState::settings(cx).is_production(&id);
            out.push((
                "Projects",
                PaletteEntry {
                    label: listed.project.name.into(),
                    detail: listed.project.id.into(),
                    icon: IconName::FolderKanban,
                    production,
                    keys: None,
                    run: Rc::new(move |window, cx| shell.update(cx, |s, cx| s.open_project(&id, window, cx))),
                },
            ));
        }
        out
    }
}

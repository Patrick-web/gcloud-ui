//! What the palette offers.

use super::actions::*;
use super::settings_view::set_appearance;
use super::state::Screen;
use super::view::Shell;
use crate::state::{AppState, Leads, PaletteEntry, PalettePage};
use crate::tools::{TOOLS, Tool};
use crate::{demo, updates};
use cloud_core::learn::{Script, courses};
use cloud_core::settings::Appearance;
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Entity, SharedString, Subscription, Window};
use std::rc::Rc;

/// The palette group of the shell's own commands.
pub(super) const ACTIONS: &str = "Actions";

/// The palette group of the lines that open a page of the palette.
pub(super) const GO_TO: &str = "Go to";

pub(super) const PROJECTS: PalettePage = PalettePage {
    name: "Projects",
    find: "Find a project",
    no_match: "No project matches",
    none: "No projects",
};

/// The shortcuts of the tools, in the order of the rail.
const TOOL_KEYS: &[&str] = &[
    "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
];

/// A command that needs no view to hear it.
fn direct(
    label: impl Into<SharedString>,
    icon: IconName,
    keys: Option<&'static str>,
    run: impl Fn(&mut Window, &mut App) + 'static,
) -> (&'static str, PaletteEntry) {
    let entry = PaletteEntry {
        label: label.into(),
        detail: "".into(),
        icon,
        production: false,
        keys,
        page: None,
        leads: Leads::Run(Rc::new(run)),
    };
    (ACTIONS, entry)
}

/// Every course that opens and every written lesson, so that search finds them by name.
fn learning(shell: &Entity<Shell>) -> Vec<(&'static str, PaletteEntry)> {
    let line = |name: &str, course: usize, lesson: Option<&'static Script>| {
        let shell = shell.clone();
        direct(format!("Learn: {name}"), IconName::BookOpen, None, move |window, cx| {
            shell.update(cx, |s, cx| s.open_learn_at(course, lesson, window, cx))
        })
    };
    let mut out = vec![];
    for (i, course) in courses().iter().enumerate() {
        if course.lessons().next().is_some() {
            out.push(line(&course.name, i, None));
        }
        out.extend(
            course
                .lessons()
                .filter_map(|l| l.script())
                .map(|s| line(&s.title, i, Some(s))),
        );
    }
    out
}

fn looks() -> Vec<(&'static str, PaletteEntry)> {
    let appearance = |label, icon, value| direct(label, icon, None, move |_, cx| set_appearance(value, cx));
    let size = |label, icon, keys, action: fn() -> Box<dyn gpui_kit::Action>| {
        direct(label, icon, Some(keys), move |window, cx| {
            window.dispatch_action(action(), cx)
        })
    };
    vec![
        appearance("Light appearance", IconName::Sun, Appearance::Light),
        appearance("Dark appearance", IconName::Moon, Appearance::Dark),
        appearance("Appearance of the system", IconName::Monitor, Appearance::System),
        size("Larger", IconName::ZoomIn, "cmd-=", || Box::new(ZoomIn)),
        size("Smaller", IconName::ZoomOut, "cmd--", || Box::new(ZoomOut)),
        size("Normal size", IconName::Search, "cmd-0", || Box::new(ZoomReset)),
    ]
}

/// Brings the tool to the front first.
fn in_tool(shell: &Entity<Shell>, index: usize, mut entry: PaletteEntry) -> (&'static str, PaletteEntry) {
    let Leads::Run(run) = entry.leads.clone() else {
        return (TOOLS[index].name, entry);
    };
    let shell = shell.clone();
    entry.leads = Leads::Run(Rc::new(move |window, cx| {
        shell.update(cx, |s, cx| {
            if s.state.tool != index || s.page_name().is_some() {
                s.select_tool(index, window, cx)
            }
        });
        run(window, cx);
    }));
    (TOOLS[index].name, entry)
}

impl Shell {
    /// Where a pasted address leads.
    pub(super) fn palette_address(
        &self,
        shell: &Entity<Self>,
        text: &str,
        cx: &App,
    ) -> Option<(&'static str, PaletteEntry)> {
        let mut open = self.open_tools().into_iter();
        open.find_map(|(i, t)| Some(in_tool(shell, i, t.read_address(text, cx)?)))
    }

    /// The tools that are open in this project, the current one first.
    fn open_tools(&self) -> Vec<(usize, &dyn Tool)> {
        let Some(project) = self.state.project.as_ref().filter(|_| self.screen() == Screen::Tool) else {
            return vec![];
        };
        let mine = self.tools.iter().filter(|((p, _), _)| p == project);
        let mut open: Vec<(usize, &dyn Tool)> = mine.map(|((_, i), t)| (*i, t.as_ref())).collect();
        open.sort_by_key(|(i, _)| (*i != self.state.tool, *i));
        open
    }

    /// The palette is open: the tools load what they offer, and tell when that changes.
    pub(super) fn feed_palette(
        shell: &Entity<Self>,
        changed: impl Fn(&mut App) + Clone + 'static,
        cx: &mut App,
    ) -> Vec<Subscription> {
        let feeds: Vec<_> = shell.read(cx).open_tools().iter().map(|(i, _)| *i).collect();
        let project = shell.read(cx).state.project.clone().unwrap_or_default();
        let mut out = vec![];
        for i in feeds {
            // A tool may need the shell while it starts to load.
            let Some(tool) = shell.read(cx).tools.get(&(project.clone(), i)).cloned() else {
                continue;
            };
            out.push(tool.feed_palette(Box::new(changed.clone()), cx));
        }
        out
    }

    /// What may be missing, with the tool that misses it.
    pub(super) fn palette_gaps(&self, cx: &App) -> Vec<(&'static str, String)> {
        let open = self.open_tools().into_iter();
        open.filter_map(|(i, t)| Some((TOOLS[i].name, t.palette_gap(cx)?)))
            .collect()
    }

    /// `shell` is this very entity: the entries run long after this borrow has ended.
    pub(super) fn palette_entries(&self, shell: &Entity<Self>, cx: &App) -> Vec<(&'static str, PaletteEntry)> {
        let mut out = vec![];
        for (index, tool) in self.open_tools() {
            out.extend(tool.palette(cx).into_iter().map(|e| in_tool(shell, index, e)));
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
                    page: None,
                    leads: Leads::Run(Rc::new(move |window, cx| {
                        window.dispatch_action(action.boxed_clone(), cx)
                    })),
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
        let copies = command("Copies", "", None, IconName::Copy, Box::new(OpenCopies));
        let learn = command("Learn", "", None, IconName::BookOpen, Box::new(OpenLearn));
        let guide = command("Guide", "", None, IconName::BookOpen, Box::new(OpenGuide));
        let what = command(
            "What is this?",
            "",
            Some("shift-/"),
            IconName::CircleQuestionMark,
            Box::new(WhatIsThis),
        );
        let news = command("What's new", "", None, IconName::BookOpen, Box::new(ShowWhatsNew));
        let report = command(
            "Report a problem",
            "",
            None,
            IconName::CircleQuestionMark,
            Box::new(ReportProblem),
        );
        let mut versions = vec![command(
            "Check for updates",
            "",
            None,
            IconName::RotateCw,
            Box::new(CheckForUpdates),
        )];
        if matches!(updates::state(cx), updates::State::Ready(_)) {
            versions.push(command(
                "Restart to update",
                "",
                None,
                IconName::RotateCw,
                Box::new(RestartToUpdate),
            ));
        }
        if demo::offered(cx) && !demo::showing(cx) {
            versions.push(command(
                "Try with sample data",
                "",
                None,
                IconName::Blocks,
                Box::new(TrySampleData),
            ));
        }
        if demo::showing(cx) {
            versions.push(command(
                "Use your own account",
                "",
                None,
                IconName::Blocks,
                Box::new(LeaveSampleData),
            ));
        }
        let shortcuts = command(
            "Shortcuts",
            "",
            Some("cmd-/"),
            IconName::Keyboard,
            Box::new(ShowShortcuts),
        );
        let sign_in = command(
            "Sign in with your browser",
            "",
            None,
            IconName::KeyRound,
            Box::new(SignIn),
        );
        let components = {
            let shell = shell.clone();
            direct("Components", IconName::Blocks, None, move |window, cx| {
                shell.update(cx, |s, cx| s.open_components(window, cx))
            })
        };
        let missing = |e: &CloudError| e.kind == ErrorKind::GcloudMissing;
        if !matches!(self.screen(), Screen::Tool | Screen::ChooseProject) {
            // Nothing else works before there is a login.
            if self.state.account.error().is_some_and(missing) {
                out.push(command(
                    "How to install gcloud",
                    "",
                    None,
                    IconName::ExternalLink,
                    Box::new(InstallGcloudHelp),
                ));
            } else {
                out.push(sign_in);
            }
            out.push(command(
                "Check the login again",
                "",
                Some("cmd-r"),
                IconName::RotateCw,
                Box::new(Refresh),
            ));
            out.push(settings);
            out.extend([copies, learn, guide, what, news, report]);
            out.extend(versions);
            out.push(shortcuts);
            out.push(components);
            out.extend(learning(shell));
            out.extend(looks());
            return out;
        }
        if AppState::trouble(cx).is_some_and(|e| e.is_login() && !missing(e)) && !self.state.signing_in {
            out.insert(0, sign_in);
        }
        if self.current().is_some_and(|t| t.busy(cx)) {
            let shell = shell.clone();
            out.push(direct("Cancel loading", IconName::X, None, move |window, cx| {
                shell.update(cx, |s, cx| {
                    if let Some(tool) = s.current() {
                        tool.cancel(window, cx);
                    }
                });
            }));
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
            let favourite = AppState::settings(cx).favourites.contains(&project);
            let id = project.clone();
            out.push(direct(
                if favourite {
                    "Remove from favourites"
                } else {
                    "Add to favourites"
                },
                IconName::Star,
                None,
                move |_, cx| {
                    AppState::edit_settings(cx, |s| {
                        s.toggle_favourite(&id);
                    })
                },
            ));
            let id = project.clone();
            out.push(direct(
                "Copy the project id",
                IconName::Copy,
                None,
                move |window, cx| {
                    crate::ui::copy("Project id", id.clone(), cx);
                    crate::ui::notice::done(format!("Copied {id}"), window, cx);
                },
            ));
        }
        out.push(command(
            "Refresh",
            "",
            Some("cmd-r"),
            IconName::RotateCw,
            Box::new(Refresh),
        ));
        out.push((
            GO_TO,
            PaletteEntry {
                label: "Switch project…".into(),
                detail: "".into(),
                icon: IconName::FolderKanban,
                production: false,
                keys: Some("cmd-p"),
                page: None,
                leads: Leads::Page(&PROJECTS),
            },
        ));
        out.push(settings);
        out.extend([copies, learn, guide, what, news, report]);
        out.extend(versions);
        out.push(shortcuts);
        out.push(components);
        out.extend(learning(shell));
        out.extend(looks());
        let settings = AppState::settings(cx);
        for listed in self.state.switcher(settings, &settings.favourites, "").0 {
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
                    page: Some(&PROJECTS),
                    leads: Leads::Run(Rc::new(move |window, cx| {
                        shell.update(cx, |s, cx| s.open_project(&id, window, cx))
                    })),
                },
            ));
        }
        out
    }
}

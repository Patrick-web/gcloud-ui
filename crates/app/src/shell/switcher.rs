//! Choosing a project: in a dialog, or in the work area when none is open.

use super::actions::ToggleFavourite;
use super::view::Shell;
use crate::state::AppState;
use crate::ui::controls;
use crate::ui::dialog::Frame as _;
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, states};
use cloud_core::format::shorten_middle;
use cloud_core::projects::{Listed, Section, id_problem};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, Role, SharedString, Subscription, TestSupportExt as _, Window, div};
use std::rc::Rc;

pub struct Switcher {
    shell: Entity<Shell>,
    in_dialog: bool,
    command: Entity<CommandState>,
    query: String,
    /// What the rows on screen stand for, by group.
    rows: Vec<Vec<String>>,
    /// Still has to select the project that was open before.
    preselect: bool,
    _shell: Subscription,
}

impl Switcher {
    pub fn new(shell: Entity<Shell>, in_dialog: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let command = cx.new(|cx| CommandState::new(window, cx));
        // The shell's lock is held while this is created.
        let _shell = cx.observe(&shell, |_, _, cx| cx.notify());
        if !in_dialog {
            // In a dialog, the keyboard moves only once the dialog really opened.
            command.update(cx, |c, cx| c.focus(window, cx));
        }
        Self {
            shell,
            in_dialog,
            command,
            query: String::new(),
            rows: vec![],
            preselect: in_dialog,
            _shell,
        }
    }

    pub fn open(this: Entity<Self>, window: &mut Window, cx: &mut App) {
        let first = std::cell::Cell::new(true);
        crate::state::open_layer(window, cx, move |dialog, window, cx| {
            if first.replace(false) {
                this.read(cx).command.clone().update(cx, |c, cx| c.focus(window, cx));
            }
            let content = this.clone();
            dialog
                .close_button(false)
                .p_0()
                .framed(width::LAYER, window)
                .content(move |c, _, _| c.child(content.clone()))
        });
    }

    fn choose(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.rows.get(index.section).and_then(|g| g.get(index.row)).cloned() else {
            return;
        };
        if self.in_dialog {
            window.close_dialog(cx);
        }
        let shell = self.shell.clone();
        window.defer(cx, move |window, cx| {
            shell.update(cx, |s, cx| s.open_project(&id, window, cx));
        });
    }

    fn toggle_favourite(&mut self, cx: &mut Context<Self>) {
        let at = self.command.read(cx).selected_index();
        if let Some(id) = at.and_then(|i| self.rows.get(i.section)?.get(i.row).cloned()) {
            AppState::edit_settings(cx, |s| {
                s.toggle_favourite(&id);
            });
            cx.notify();
        }
    }

    fn item(row: &Listed, current: bool, cx: &App) -> CommandItem {
        let settings = AppState::settings(cx);
        let favourite = settings.favourites.contains(&row.project.id);
        let production = settings.is_production(&row.project.id);
        let (name, id) = (row.project.name.clone(), row.project.id.clone());
        let mut label = format!("{name} {id}");
        for (on, word) in [
            (production, ", production"),
            (current, ", open now"),
            (favourite, ", favourite"),
        ] {
            if on {
                label.push_str(word);
            }
        }
        CommandItem::new().label(label).child(move |_, cx| {
            let theme = cx.theme();
            let star = id.clone();
            h_flex()
                .group("project-row")
                .w_full()
                .gap(space::MD)
                .child(
                    Icon::new(IconName::FolderKanban)
                        .small()
                        .text_color(theme.muted_foreground),
                )
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .when(current, |r| {
                    r.child(
                        div()
                            .flex_none()
                            .text_body()
                            .text_color(theme.muted_foreground)
                            .child("Open now"),
                    )
                })
                .when(production, |r| r.child(controls::production(cx)))
                .when(name != id, |r| {
                    r.child(
                        div()
                            .flex_none()
                            .text_body()
                            .text_color(theme.muted_foreground)
                            .child(shorten_middle(&id, 32)),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .when(!favourite, |d| {
                            d.opacity(0.25).group_hover("project-row", |d| d.opacity(1.))
                        })
                        .child(
                            Button::new(SharedString::from(format!("star-{id}")))
                                .ghost()
                                .xsmall()
                                .tab_stop(false)
                                .icon(Icon::new(IconName::Star).when(favourite, |i| i.text_color(theme.warning)))
                                .accessibility_label(if favourite {
                                    format!("Remove {name} from favourites")
                                } else {
                                    format!("Add {name} to favourites")
                                })
                                .tooltip(if favourite {
                                    "Remove from favourites"
                                } else {
                                    "Add to favourites"
                                })
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    AppState::edit_settings(cx, |s| {
                                        s.toggle_favourite(&star);
                                    });
                                }),
                        ),
                )
        })
    }
}

/// Says that the project list is not complete, and why. Nothing when all is well.
pub fn projects_note(shell: &Entity<Shell>, cx: &App) -> Option<AnyElement> {
    let projects = &shell.read(cx).state.projects;
    let theme = cx.theme();
    let row = |text: String| {
        h_flex()
            .id("projects-note")
            .test_support()
            .role(Role::Status)
            .aria_label(text.clone())
            .w_full()
            .px(space::MD)
            .py(space::SM)
            .gap(space::SM)
            .text_body()
            .border_b_1()
            .border_color(theme.border)
    };
    if let Some(error) = projects.error() {
        let shell = shell.clone();
        let retry: ui::Handler = Rc::new(move |_, cx| shell.update(cx, |s, cx| s.load_projects(cx)));
        let text = format!("The project list did not load: {}.", error.title());
        return Some(
            row(text.clone())
                .child(Icon::new(IconName::TriangleAlert).small().text_color(theme.warning))
                .child(div().flex_1().min_w_0().child(text))
                .children(states::remedy_button("projects-retry", error, &retry))
                .into_any_element(),
        );
    }
    let signed_in = shell.read(cx).state.account.value().is_some();
    (signed_in && projects.value().is_none()).then(|| {
        row("Projects are still loading.".into())
            .child(Spinner::new().xsmall())
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child("Projects are still loading."),
            )
            .into_any_element()
    })
}

impl Render for Switcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shell = self.shell.read(cx);
        let (listed, direct) = shell.state.switcher(AppState::settings(cx), &self.query);
        let projects = &shell.state.projects;
        let loading = projects.is_busy() && projects.value().is_none();
        let failed = projects.error().is_some();
        let current = shell.state.project.clone();
        let none_at_all = projects.value().is_some_and(Vec::is_empty);

        let mut groups = vec![];
        self.rows.clear();
        for section in [Section::Favourites, Section::Recent, Section::All] {
            let rows: Vec<_> = listed.iter().filter(|l| l.section == section).collect();
            if !rows.is_empty() {
                groups.push(
                    CommandGroup::new().label(section.label()).items(
                        rows.iter()
                            .map(|r| Self::item(r, Some(&r.project.id) == current.as_ref(), cx)),
                    ),
                );
                self.rows.push(rows.iter().map(|r| r.project.id.clone()).collect());
            }
        }
        if let Some(id) = direct {
            groups.push(
                CommandGroup::new().label("Not in the list").item(
                    CommandItem::new()
                        .icon(IconName::CornerDownRight)
                        .label(format!("Open {id}")),
                ),
            );
            self.rows.push(vec![id]);
        }

        if std::mem::take(&mut self.preselect)
            && let Some(id) = AppState::settings(cx)
                .recents
                .iter()
                .find(|p| Some(*p) != current.as_ref())
            && let Some((section, row)) = self
                .rows
                .iter()
                .enumerate()
                .find_map(|(s, g)| Some((s, g.iter().position(|r| r == id)?)))
        {
            let command = self.command.clone();
            // The list knows its rows only once it is drawn.
            window.defer(cx, move |window, cx| {
                command.update(cx, |c, cx| {
                    c.set_selected_index(Some(IndexPath::new(row).section(section)), window, cx)
                });
            });
        }

        let view = cx.entity().downgrade();
        let on_query = {
            let view = view.clone();
            move |query: &str, _: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    this.query = query.to_string();
                    cx.notify();
                })
                .ok();
            }
        };
        let note = projects_note(&self.shell, cx);
        let nothing_typed = self.query.trim().is_empty();
        let problem = id_problem(&self.query);
        let has_rows = !groups.is_empty();
        let mut command = Command::new(&self.command)
            .large()
            .bordered(!self.in_dialog)
            .filterable(false)
            .placeholder("Search projects, or type a project id")
            .aria_label("Search projects")
            .max_h(ui::list_height(26.25, note.is_some(), window))
            .empty(move |_, _, cx| {
                if let Some(problem) = &problem {
                    return states::empty("No project matches", problem, cx);
                }
                let (title, text) = if loading {
                    ("Loading projects", "You can already type a project id.")
                } else if failed && nothing_typed {
                    (
                        "Type a project id",
                        "Any project can be opened by its id, also without the list.",
                    )
                } else if none_at_all {
                    (
                        "No projects",
                        "This account can't see any project. If you know a project id, type it here.",
                    )
                } else {
                    (
                        "No project matches",
                        "Check the spelling, or type a full project id. An id has no spaces or capitals.",
                    )
                };
                states::empty(title, text, cx)
            })
            .on_query(on_query)
            .on_confirm(move |index, window, cx| {
                view.update(cx, |this, cx| this.choose(index, window, cx)).ok();
            });
        if has_rows {
            command = command.footer(|_, _, cx| {
                h_flex()
                    .id("switcher-help")
                    .test_support()
                    .role(Role::Note)
                    .aria_label("Enter to open, Cmd+D to add or remove a favourite")
                    .gap(space::LG)
                    .px(space::MD)
                    .py(space::SM)
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child("Enter to open")
                    .child("⌘D to add or remove a favourite")
            });
        }
        for g in groups {
            command = command.group(g);
        }
        v_flex()
            .key_context("ProjectSwitcher")
            .on_action(cx.listener(|this, _: &ToggleFavourite, _, cx| this.toggle_favourite(cx)))
            .w_full()
            .children(note)
            .child(command)
    }
}

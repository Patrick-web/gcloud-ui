//! Choosing a project: in a dialog, or in the work area when none is open.

use super::actions::ToggleFavourite;
use super::view::Shell;
use crate::state::AppState;
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::projects::{Listed, Section};
use gpui_kit::assets::IconName;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Subscription, Window, div, px};

pub struct Switcher {
    shell: Entity<Shell>,
    in_dialog: bool,
    command: Entity<CommandState>,
    query: String,
    /// What the rows on screen stand for, by group.
    rows: Vec<Vec<String>>,
    _shell: Subscription,
}

impl Switcher {
    pub fn new(shell: Entity<Shell>, in_dialog: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let command = cx.new(|cx| CommandState::new(window, cx));
        // The shell's lock is held while this is created.
        let _shell = cx.observe(&shell, |_, _, cx| cx.notify());
        command.update(cx, |c, cx| c.focus(window, cx));
        Self {
            shell,
            in_dialog,
            command,
            query: String::new(),
            rows: vec![],
            _shell,
        }
    }

    pub fn open(this: Entity<Self>, window: &mut Window, cx: &mut gpui_kit::App) {
        let first = std::cell::Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                this.read(cx).command.clone().update(cx, |c, cx| c.focus(window, cx));
            }
            let content = this.clone();
            dialog
                .close_button(false)
                .p_0()
                .w(px(640.))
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
        cx.defer_in(window, move |_, window, cx| {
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

    fn item(row: &Listed, cx: &gpui_kit::App) -> CommandItem {
        let settings = AppState::settings(cx);
        let favourite = settings.favourites.contains(&row.project.id);
        let production = settings.is_production(&row.project.id);
        let (name, id) = (row.project.name.clone(), row.project.id.clone());
        let label: SharedString = format!("{name} {id}").into();
        CommandItem::new().label(label).child(move |_, cx| {
            h_flex()
                .w_full()
                .gap_3()
                .child(
                    Icon::new(if favourite {
                        IconName::Star
                    } else {
                        IconName::FolderKanban
                    })
                    .small()
                    .text_color(if favourite {
                        cx.theme().warning
                    } else {
                        cx.theme().muted_foreground
                    }),
                )
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .when(production, |r| r.child(Tag::danger().xsmall().child("PRODUCTION")))
                .when(name != id, |r| {
                    r.child(
                        div()
                            .max_w_64()
                            .truncate()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(id.clone()),
                    )
                })
        })
    }
}

impl Render for Switcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shell = self.shell.read(cx);
        let (listed, direct) = shell.state.switcher(AppState::settings(cx), &self.query);
        let projects = &shell.state.projects;
        let loading = projects.is_busy() && projects.value().is_none();
        let error = projects.error().cloned();
        let none_at_all = matches!(projects, Remote::Ready(all) if all.is_empty());

        let mut groups = vec![];
        self.rows.clear();
        for section in [Section::Favourites, Section::Recent, Section::All] {
            let rows: Vec<_> = listed.iter().filter(|l| l.section == section).collect();
            if !rows.is_empty() {
                groups.push(
                    CommandGroup::new()
                        .label(section.label())
                        .items(rows.iter().map(|r| Self::item(r, cx))),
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

        let view = cx.entity().downgrade();
        let on_query = {
            let view = view.clone();
            move |query: &str, _: &mut Window, cx: &mut gpui_kit::App| {
                view.update(cx, |this, cx| {
                    this.query = query.to_string();
                    cx.notify();
                })
                .ok();
            }
        };
        let retry = {
            let shell = self.shell.clone();
            std::rc::Rc::new(move |_: &mut Window, cx: &mut gpui_kit::App| {
                shell.update(cx, |s, cx| s.load_projects(cx))
            }) as ui::Handler
        };
        let mut command = Command::new(&self.command)
            .large()
            .bordered(!self.in_dialog)
            .filterable(false)
            .placeholder("Search projects, or type a project id")
            .aria_label("Search projects")
            .max_h(px(420.))
            .empty(move |_, _, cx| {
                let (title, text) = if loading {
                    ("Loading projects", "You can already type a project id.")
                } else if none_at_all {
                    (
                        "No projects",
                        "This account can't see any project. If you know a project id, type it here.",
                    )
                } else {
                    (
                        "No project matches",
                        "Check the spelling, or type a full project id to open it directly.",
                    )
                };
                states::empty(title, text, cx)
            })
            .on_query(on_query)
            .on_confirm(move |index, window, cx| {
                view.update(cx, |this, cx| this.choose(index, window, cx)).ok();
            })
            .footer(|_, _, cx| {
                h_flex()
                    .gap_4()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Enter to open")
                    .child("⌘D to add or remove a favourite")
            });
        for g in groups {
            command = command.group(g);
        }
        v_flex()
            .key_context("ProjectSwitcher")
            .on_action(cx.listener(|this, _: &ToggleFavourite, _, cx| this.toggle_favourite(cx)))
            .w_full()
            .children(error.map(|e| {
                v_flex().p_3().gap_1().child(
                    h_flex()
                        .gap_2()
                        .text_sm()
                        .child(
                            Icon::new(IconName::TriangleAlert)
                                .small()
                                .text_color(cx.theme().warning),
                        )
                        .child(
                            div()
                                .id("projects-error")
                                .flex_1()
                                .min_w_0()
                                .child(format!("The project list did not load. {}", e)),
                        )
                        .children(states::remedy_button("projects-retry", &e, &retry)),
                )
            }))
            .child(command)
    }
}

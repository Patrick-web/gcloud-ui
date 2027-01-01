//! Choosing a project: in a dialog, or in the work area when none is open.

use super::actions::ToggleFavourite;
use super::view::Shell;
use crate::state::AppState;
use crate::ui::controls;
use crate::ui::roles::roles;
use crate::ui::search_list::SearchList;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, dialog, states};
use cloud_core::format::shorten_middle;
use cloud_core::projects::{Listed, Section, id_problem};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::command::{CommandGroup, CommandItem};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Role, SharedString, Subscription, TestSupportExt as _, Window, div,
};
use std::rc::Rc;

pub struct Switcher {
    shell: Entity<Shell>,
    in_dialog: bool,
    /// Where the keyboard goes after a choice, instead of into the tool.
    back: Option<FocusHandle>,
    /// The project behind every line.
    list: SearchList<String>,
    query: String,
    /// As they were at the start: a line that moves away from its star would put another one there.
    favourites: Vec<String>,
    _shell: Subscription,
}

impl Switcher {
    /// `current` is the open project: the shell can't be read while it makes this.
    pub fn new(
        shell: Entity<Shell>,
        current: Option<String>,
        in_dialog: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut list = SearchList::new(window, cx);
        let settings = AppState::settings(cx);
        let favourites = settings.favourites.clone();
        if let Some(before) = settings
            .recents
            .iter()
            .find(|p| in_dialog && Some(*p) != current.as_ref())
        {
            list = list.start_at(before.clone());
        }
        let _shell = cx.observe(&shell, |_, _, cx| cx.notify());
        if !in_dialog {
            // In a dialog, the keyboard moves only once the dialog really opened.
            list.focus(window, cx);
        }
        Self {
            shell,
            in_dialog,
            back: None,
            list,
            query: String::new(),
            favourites,
            _shell,
        }
    }

    pub fn back_to(mut self, back: Option<FocusHandle>) -> Self {
        self.back = back;
        self
    }

    pub fn open(this: Entity<Self>, window: &mut Window, cx: &mut App) {
        let switcher = this.clone();
        dialog::layer(
            this,
            move |window, cx| switcher.update(cx, |this, cx| this.list.focus(window, cx)),
            window,
            cx,
        );
    }

    fn choose(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.list.at(index) else {
            return;
        };
        if self.in_dialog {
            window.close_dialog(cx);
        }
        let (shell, back) = (self.shell.clone(), self.back.clone());
        window.defer(cx, move |window, cx| {
            shell.update(cx, |s, cx| s.open_project(&id, window, cx));
            if let Some(back) = &back {
                back.focus(window, cx);
            }
        });
    }

    fn toggle_favourite(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.list.selected(cx) {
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
                    div().flex_none().child(
                        Button::new(SharedString::from(format!("star-{id}")))
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(Icon::new(IconName::Star).text_color(if favourite {
                                theme.link
                            } else {
                                roles(cx).quiet
                            }))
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

fn keyed(id: &str) -> (SharedString, String) {
    (id.to_string().into(), id.to_string())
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
        let (listed, direct) = shell
            .state
            .switcher(AppState::settings(cx), &self.favourites, &self.query);
        let projects = &shell.state.projects;
        let loading = projects.is_busy() && projects.value().is_none();
        let failed = projects.error().is_some();
        let current = shell.state.project.clone();
        let none_at_all = projects.value().is_some_and(Vec::is_empty);

        let (mut groups, mut lines) = (vec![], vec![]);
        for section in [Section::Favourites, Section::Recent, Section::All] {
            let rows: Vec<_> = listed.iter().filter(|l| l.section == section).collect();
            if !rows.is_empty() {
                groups.push(
                    CommandGroup::new().label(section.label()).items(
                        rows.iter()
                            .map(|r| Self::item(r, Some(&r.project.id) == current.as_ref(), cx)),
                    ),
                );
                lines.push(rows.iter().map(|r| keyed(&r.project.id)).collect());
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
            lines.push(vec![keyed(&id)]);
        }
        self.list.set(&self.query, lines, window, cx);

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
        let words = "Search projects, or type a project id";
        let mut command = self
            .list
            .command(words, "Search projects", !self.in_dialog, cx)
            .max_h(ui::list_height(26.25, note.is_some(), window))
            .empty(move |_, _, cx| {
                if let Some(problem) = &problem {
                    return states::empty(IconName::SearchX, "No project matches", problem, cx);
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
                states::empty(IconName::SearchX, title, text, cx)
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
                    .aria_label(cloud_core::platform::on_mac(
                        "Enter to open, Cmd+D to add or remove a favourite",
                        "Enter to open, Ctrl+D to add or remove a favourite",
                    ))
                    .gap(space::LG)
                    .px(space::MD)
                    .py(space::SM)
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child("Enter to open")
                    .child(cloud_core::platform::on_mac(
                        "⌘D to add or remove a favourite",
                        "Ctrl+D to add or remove a favourite",
                    ))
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
            .child(self.list.frame(command))
    }
}

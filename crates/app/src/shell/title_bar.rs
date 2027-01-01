//! Which project, how safe, and the way to everything else. The safety signs never give way.

use super::actions::*;
use super::path::{self, fit, share, wide};
use super::state::Screen;
use super::view::Shell;
use crate::state::AppState;
use crate::tools::{PathPart, TOOLS};
use crate::ui::controls::Fitted as _;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space};
use crate::updates;
use cloud_core::format::shorten_middle;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, TitleBar, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Pixels, Role, TestSupportExt as _, Window, div};
use std::rc::Rc;

/// The red, yellow and green button of macOS. They don't grow with the text.
const WINDOW_BUTTONS: Pixels = gpui_kit::px(80.);

/// How the project is written.
struct Named {
    /// In bold.
    first: String,
    /// The id after it, when there is room for both.
    id: Option<String>,
}

impl Named {
    /// The bold letters are a little wider than the measured ones.
    const BOLD: f32 = 1.06;
    /// Between the name and the id.
    const GAP: f32 = 0.5;

    fn wide(name: &str, id: Option<&str>, cx: &App) -> f32 {
        wide(name, cx) * Self::BOLD + id.map_or(0., |id| Self::GAP + wide(id, cx)) + 0.1
    }

    fn fit(name: &str, id: Option<&str>, room: f32, cx: &App) -> Self {
        let id = id.map(|id| fit(id, room * 0.45, cx));
        let taken = id.as_ref().map_or(0., |id| Self::GAP + wide(id, cx));
        Self {
            first: fit(name, (room - taken) / Self::BOLD, cx),
            id,
        }
    }
}

impl Shell {
    /// The tool, as the step of the path after the project.
    fn tool_part(&self, cx: &mut Context<Self>) -> PathPart {
        let tool = &TOOLS[self.state.tool];
        let shell = cx.weak_entity();
        PathPart {
            id: "path-tool",
            name: tool.name.into(),
            spoken: tool.name.into(),
            icon: tool.icon,
            mark: None,
            open: Rc::new(move |window, cx| {
                shell.update(cx, |s, cx| s.open_home(window, cx)).ok();
            }),
            switch: None,
        }
    }

    /// The first step of the path. Its name opens the list of projects.
    fn render_project(
        &self,
        named: Named,
        open: bool,
        icon: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Button {
        let focus = window
            .use_keyed_state("project", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let project = self.state.project.clone();
        let name = self.state.project_name(AppState::settings(cx)).map(str::to_string);
        let muted = cx.theme().muted_foreground;
        Button::new("project")
            .min_w_0()
            .flex_shrink(1.)
            .ghost()
            .fitted()
            .disabled(!open)
            .track_focus(&focus)
            .tooltip("Switch project")
            .accessibility_label(match (&project, name) {
                (Some(p), Some(name)) if name != *p => format!("Project {name}, {p}"),
                (Some(p), _) => format!("Project {p}"),
                (None, _) => "Choose a project".into(),
            })
            .child(
                h_flex()
                    .gap(space::SM)
                    .min_w_0()
                    .when(icon, |row| row.child(Icon::new(IconName::FolderKanban).small()))
                    .child(div().min_w_0().truncate().text_heading().child(named.first))
                    .children(named.id.map(|id| {
                        // Switched off, the whole button has one grey.
                        let id = div().min_w_0().truncate().text_body().child(id);
                        id.when(open, |d| d.text_color(muted))
                    })),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                // The list gives the keyboard back to what had it.
                focus.focus(window, cx);
                this.switch_project(Some(focus.clone()), window, cx);
            }))
    }

    pub(super) fn render_title_bar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let project = self.state.project.clone();
        let production = project
            .as_deref()
            .is_some_and(|p| AppState::settings(cx).is_production(p));
        let editing = project.as_deref().is_some_and(|p| AppState::can_edit(cx, p));
        let open = matches!(self.screen(), Screen::Tool | Screen::ChooseProject);
        let name = self.state.project_name(AppState::settings(cx)).map(str::to_string);

        let elsewhere = self.unsaved_elsewhere(cx).filter(|_| open).map(|key| {
            let settings = AppState::settings(cx);
            let place = match Some(&key.0) == project.as_ref() {
                true => TOOLS[key.1].name.to_string(),
                false => settings.name_of(&key.0).unwrap_or(&key.0).to_string(),
            };
            let waits = self.tools.get(&key).and_then(|t| t.unsaved_for(cx));
            let minutes = waits.map_or(0, |w| w.as_secs() / 60);
            (place, minutes, key)
        });

        // Room in letters rather than pixels, so that a larger text size counts as less room.
        let room = window.viewport_size().width / window.rem_size();
        let search_text = room > 80.;
        let says_unsaved = room > 56.;
        let names_place = room > 80.;
        let status = self.status(room > 80., cx);
        let mut parts = match (self.current(), self.page_name()) {
            (Some(tool), None) if self.screen() == Screen::Tool => {
                let mut parts = tool.path(cx);
                parts.insert(0, self.tool_part(cx));
                parts
            }
            _ => vec![],
        };

        // The path gets what is left over after everything that must stay visible.
        let window_buttons = WINDOW_BUTTONS / window.rem_size();
        let waiting = match &elsewhere {
            None => 0.,
            _ if names_place => 23.,
            _ if says_unsaved => 11.,
            _ => 3.,
        };
        let marks = parts.iter().filter(|p| p.mark.is_some()).count() as f32 * 4.5;
        let mark = if production { 3.8 } else { 0. };
        let search = if search_text { 7.5 } else { 2. };
        // With large text the project gives its icon, so that the last name can stay.
        let tight = room < 56.;
        // The lock, ⋯, and the space between and around what is in the bar.
        let fixed = 4.5;
        let on = if editing { 4.3 } else { 0. };
        let update = match updates::state(cx) {
            updates::State::Ready(_) => 9.,
            _ => 0.,
        };
        let taken = window_buttons + fixed + on + mark + search + waiting + update + status.room + marks;
        let left = room - taken;

        let id = project.as_deref().filter(|_| name != project);
        let title = name.as_deref().unwrap_or("Choose a project");
        let names: Vec<_> = parts.iter().map(|p| wide(&p.name, cx)).collect();
        let both = Named::wide(title, id, cx);
        let around = names.len() as f32 * path::AROUND;
        let whole = both + around + names.iter().sum::<f32>() <= left + 0.01;
        // Without room for both, the id: only that names one project for sure.
        let only_id = id.filter(|_| open && !whole);
        let project_want = only_id.map_or(both, |id| Named::wide(id, None, cx));
        // The first parts go into a menu before a name is cut.
        let hidden = path::folded(project_want, &names, left);
        let folded = (hidden > 0).then(|| path::more(parts.drain(..hidden).collect(), window, cx));
        let wants: Vec<_> = std::iter::once(project_want)
            .chain(names[hidden..].iter().copied())
            .collect();
        let rooms = share(&wants, if hidden > 0 { left - path::MORE } else { left });
        let named = match only_id {
            Some(id) => Named::fit(id, None, rooms[0], cx),
            None if whole => Named {
                first: title.into(),
                id: id.map(str::to_string),
            },
            None => Named::fit(title, id, rooms[0], cx),
        };
        let last = parts.len();
        let parts: Vec<_> = parts
            .into_iter()
            .zip(1..)
            .filter_map(|(p, i)| path::part(p, rooms[i], i == last, window, cx))
            .collect();
        let project_button = self.render_project(named, open, !tight, window, cx);
        let theme = cx.theme();

        TitleBar::new()
            .h(height::TOP_BAR)
            .when(production, |bar| {
                bar.bg(theme.background.blend(roles(cx).danger_soft))
                    .border_color(roles(cx).danger_line)
            })
            .child(
                h_flex()
                    .gap(space::SM)
                    .flex_1()
                    .min_w_0()
                    .child(project_button)
                    .children(folded)
                    .children(parts),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap(space::SM)
                    .pl(space::SM)
                    .pr(space::SM)
                    .children(match updates::state(cx) {
                        updates::State::Ready(found) => Some(
                            Button::new("update-ready")
                                .fitted()
                                .outline()
                                .icon(IconName::Download)
                                .label("Update ready")
                                .accessibility_label(format!("Update ready: version {}", found.version))
                                .tooltip(format!("Version {} is installed. Restart to use it", found.version))
                                .on_click(cx.listener(|this, _, window, cx| this.offer_update(window, cx))),
                        ),
                        _ => None,
                    })
                    .children(elsewhere.map(|(place, minutes, key)| {
                        let full = match minutes {
                            0 => format!("Not saved in {place}"),
                            m => format!("Not saved in {place} for {m} min"),
                        };
                        let short = shorten_middle(&place, 16);
                        let words = match (names_place, minutes) {
                            (true, 0) => format!("Not saved in {short}"),
                            (true, m) => format!("Not saved in {short}, {m} min"),
                            (false, 0) => "Not saved".into(),
                            (false, m) => format!("Not saved, {m} min"),
                        };
                        Button::new("unsaved-elsewhere")
                            .fitted()
                            .icon(IconName::LockOpen)
                            .map(|b| if minutes > 0 { b.danger() } else { b.warning() })
                            .when(says_unsaved, |b| b.label(words))
                            .accessibility_label(full)
                            .tooltip(format!(
                                "An open transaction in {place} is not saved. Click to go there"
                            ))
                            .on_click(cx.listener(move |this, _, window, cx| this.go_to(key.clone(), window, cx)))
                    }))
                    .child(
                        Button::new("palette")
                            .fitted()
                            .outline()
                            .icon(IconName::Search)
                            .accessibility_label("Find anything")
                            .tooltip_with_action("Find a table, bucket, project or action", &OpenPalette, None)
                            .when(search_text, |b| {
                                b.child(
                                    h_flex()
                                        .gap(space::MD)
                                        .text_color(theme.muted_foreground)
                                        .child("Find")
                                        .children(
                                            gpui_kit::Keystroke::parse(crate::ui::keys::native("cmd-k"))
                                                .ok()
                                                .map(gpui_kit::component::kbd::Kbd::new),
                                        ),
                                )
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx))),
                    )
                    .when(production, |row| {
                        row.child(
                            h_flex()
                                .id("production-mark")
                                .flex_none()
                                .gap(space::XS)
                                .text_heading()
                                .text_color(theme.danger)
                                .test_support()
                                .role(Role::Status)
                                .aria_label("Production project")
                                .child(Icon::new(IconName::TriangleAlert).small())
                                .child("Prod"),
                        )
                    })
                    .when(self.open_project_id().is_some(), |row| {
                        row.child(
                            Button::new("editing")
                                .fitted()
                                .icon(if editing { IconName::LockOpen } else { IconName::Lock })
                                // Only the lock while reading: words and colour are for editing.
                                .accessibility_label(if editing { "Editing on" } else { "Read-only" })
                                .map(|b| {
                                    if editing {
                                        b.danger().label("Editing")
                                    } else {
                                        b.ghost()
                                    }
                                })
                                .tooltip_with_action(
                                    if editing {
                                        "Switch editing off"
                                    } else {
                                        "Switch editing on for this project"
                                    },
                                    &ToggleEditing,
                                    None,
                                )
                                .on_click(cx.listener(|this, _, window, cx| this.toggle_editing(window, cx))),
                        )
                    })
                    .children(status.elements)
                    .child(
                        Button::new("more")
                            .ghost()
                            .fitted()
                            .icon(IconName::Ellipsis)
                            .accessibility_label("Project and app menu")
                            .dropdown_menu({
                                let focus = self.focus.clone();
                                move |menu, _, _| {
                                    menu.action_context(focus.clone())
                                        .when(open && project.is_some(), |menu| {
                                            menu.menu(
                                                if production {
                                                    "Remove the production mark…"
                                                } else {
                                                    "Mark as production"
                                                },
                                                Box::new(ToggleProduction),
                                            )
                                            .menu("Open in the web console", Box::new(OpenInConsole))
                                            .separator()
                                        })
                                        .menu("Refresh", Box::new(Refresh))
                                        .menu("Shortcuts", Box::new(ShowShortcuts))
                                        .menu("Settings…", Box::new(OpenSettings))
                                }
                            }),
                    ),
            )
    }
}

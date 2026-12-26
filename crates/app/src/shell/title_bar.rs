//! Which project, how safe, and the way to everything else. The safety signs never give way.

use super::actions::*;
use super::state::Screen;
use super::view::Shell;
use crate::state::AppState;
use crate::tools::TOOLS;
use crate::ui::controls;
use crate::ui::roles::roles;
use crate::ui::text::{TEXT, measure, middle};
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::format::shorten_middle;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, TitleBar, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, TestSupportExt as _, Window, div, rems};

/// Cuts in the middle: copies of one thing differ at the end of their names.
fn fit(text: &str, width: f32) -> String {
    // A letter of this font is a little over half as wide as it is high.
    shorten_middle(text, (width / 0.58) as usize)
}

impl Shell {
    pub(super) fn render_title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let project = self.state.project.clone();
        let production = project
            .as_deref()
            .is_some_and(|p| AppState::settings(cx).is_production(p));
        let editing = project.as_deref().is_some_and(|p| AppState::can_edit(cx, p));
        let open = matches!(self.screen(), Screen::Tool | Screen::ChooseProject);
        let name = self.state.project_name(AppState::settings(cx)).map(str::to_string);
        let shows_name = name.as_ref() != project.as_ref();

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
        let search_text = room > 66.;
        let says_unsaved = room > 56.;
        let names_place = room > 80.;
        // The name gets what is left over after everything that must stay visible.
        let window_buttons = gpui_kit::px(80.) / window.rem_size();
        let waiting = match &elsewhere {
            None => 0.,
            _ if names_place => 23.,
            _ if says_unsaved => 11.,
            _ => 3.,
        };
        let taken =
            waiting + window_buttons + 9.5 + if production { 7. } else { 0. } + 8. + if search_text { 15. } else { 3. };
        let left = (room - taken).max(4.);
        let shows_id = shows_name && left > 22.;
        // Without room for both, the id: only that names one project for sure.
        let only_id = shows_name && !shows_id && open;
        let first = if only_id { project.as_deref() } else { name.as_deref() }.unwrap_or("Choose a project");
        let (name_width, id_width) = if shows_id {
            ((left * 0.55).min(24.), (left * 0.45).min(20.))
        } else {
            (left.min(28.), 0.)
        };

        let first = {
            let mut wide = measure(&theme.font_family, TEXT, cx);
            let mut buffer = [0; 4];
            // The bold letters are a little wider than the measured ones.
            middle(first, name_width, |c| wide(c.encode_utf8(&mut buffer)) * 1.06)
        };

        TitleBar::new()
            .h_11()
            .when(production, |bar| {
                bar.bg(theme.background.blend(roles(cx).danger_soft))
                    .border_color(roles(cx).danger_line)
            })
            .child(
                h_flex()
                    .gap(space::SM)
                    .flex_1()
                    .min_w_0()
                    .child(
                        Button::new("project")
                            .min_w_0()
                            .flex_shrink(1.)
                            .ghost()
                            .small()
                            .disabled(!open)
                            .accessibility_label(match &project {
                                Some(p) if shows_name => format!("Project {}, {p}", name.clone().unwrap_or_default()),
                                Some(p) => format!("Project {p}"),
                                None => "Choose a project".into(),
                            })
                            .child(
                                h_flex()
                                    .gap(space::SM)
                                    .min_w_0()
                                    .child(Icon::new(IconName::FolderKanban).small())
                                    .child(
                                        div()
                                            .max_w(rems(name_width))
                                            .min_w_0()
                                            .truncate()
                                            .text_heading()
                                            .child(first),
                                    )
                                    .when(shows_id, |row| {
                                        row.child(
                                            div()
                                                .max_w(rems(id_width))
                                                .min_w_0()
                                                .truncate()
                                                // Switched off, the whole button has one grey.
                                                .when(open, |d| d.text_color(theme.muted_foreground))
                                                .child(fit(project.as_deref().unwrap_or_default(), id_width)),
                                        )
                                    })
                                    .child(Icon::new(IconName::ChevronsUpDown).xsmall()),
                            )
                            .on_click(cx.listener(|this, _, window, cx| this.open_switcher(window, cx))),
                    )
                    .when(production, |row| {
                        row.child(
                            div()
                                .id("production-mark")
                                .flex_none()
                                .test_support()
                                .role(Role::Status)
                                .aria_label("Production project")
                                .child(controls::production(cx)),
                        )
                    }),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap(space::SM)
                    .pr(space::SM)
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
                            .small()
                            .icon(IconName::LockOpen)
                            .map(|b| if minutes > 0 { b.danger() } else { b.warning() })
                            .when(says_unsaved, |b| b.label(words))
                            .accessibility_label(full)
                            .tooltip(format!(
                                "An open transaction in {place} is not saved. Click to go there"
                            ))
                            .on_click(cx.listener(move |this, _, window, cx| this.go_to(key.clone(), window, cx)))
                    }))
                    .when(self.open_project_id().is_some(), |row| {
                        row.child(
                            Button::new("editing")
                                .small()
                                .icon(if editing { IconName::PencilLine } else { IconName::Lock })
                                .label(if editing { "Editing on" } else { "Read-only" })
                                .map(|b| if editing { b.warning() } else { b.ghost() })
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
                    .child(
                        Button::new("palette")
                            .small()
                            .outline()
                            .icon(IconName::Search)
                            .accessibility_label("Find anything")
                            .tooltip_with_action("Find a table, bucket, project or action", &OpenPalette, None)
                            .when(search_text, |b| {
                                b.child(
                                    h_flex()
                                        .gap(space::XL)
                                        .text_color(theme.muted_foreground)
                                        .child("Find anything")
                                        .children(
                                            gpui_kit::Keystroke::parse("cmd-k")
                                                .ok()
                                                .map(gpui_kit::component::kbd::Kbd::new),
                                        ),
                                )
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx))),
                    )
                    .child(
                        Button::new("more")
                            .ghost()
                            .small()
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

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn regional_copies_stay_different_when_cut() {
        let [a, b] = ["eu-w1", "us-e4"].map(|r| fit(&format!("harbour-booking-widget-integration-{r}"), 14.));
        assert_ne!(a, b);
        assert!(a.ends_with("eu-w1") && a.starts_with("harbour"));
        assert_eq!(fit("shop-prod-1", 14.), "shop-prod-1");
    }
}

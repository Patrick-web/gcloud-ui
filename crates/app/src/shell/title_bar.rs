//! Which project, how safe, and the way to everything else. The safety signs never give way.

use super::actions::*;
use super::view::Shell;
use crate::state::AppState;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, TitleBar, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, TestSupportExt as _, Window, div, rems};

impl Shell {
    pub(super) fn render_title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let project = self.state.project.clone();
        let production = project
            .as_deref()
            .is_some_and(|p| AppState::settings(cx).is_production(p));
        let editing = project.as_deref().is_some_and(|p| AppState::can_edit(cx, p));
        let signed_in = self.state.account.value().is_some();
        let name = self.state.project_name(AppState::settings(cx)).map(str::to_string);
        let shows_name = name.as_ref() != project.as_ref();

        // Room in letters rather than pixels, so that a larger text size counts as less room.
        let room = window.viewport_size().width / window.rem_size();
        let search_text = room > 66.;
        // The name gets what is left over after everything that must stay visible.
        let window_buttons = gpui_kit::px(80.) / window.rem_size();
        let taken = window_buttons + 9.5 + if production { 7. } else { 0. } + 8. + if search_text { 15. } else { 3. };
        let left = (room - taken).max(4.);
        let shows_id = shows_name && left > 22.;
        let (name_width, id_width) = if shows_id {
            ((left * 0.55).min(24.), (left * 0.45).min(20.))
        } else {
            (left.min(28.), 0.)
        };

        TitleBar::new()
            .h_11()
            .when(production, |bar| {
                bar.bg(theme.background.blend(theme.danger.opacity(0.14)))
                    .border_color(theme.danger)
            })
            .child(
                h_flex()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .child(
                        Button::new("project")
                            .min_w_0()
                            .flex_shrink(1.)
                            .ghost()
                            .small()
                            .disabled(!signed_in)
                            .accessibility_label(match &project {
                                Some(p) if shows_name => format!("Project {}, {p}", name.clone().unwrap_or_default()),
                                Some(p) => format!("Project {p}"),
                                None => "Choose a project".into(),
                            })
                            .child(
                                h_flex()
                                    .gap_2()
                                    .min_w_0()
                                    .child(Icon::new(IconName::FolderKanban).small())
                                    .child(
                                        div()
                                            .max_w(rems(name_width))
                                            .min_w_0()
                                            .truncate()
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .child(name.unwrap_or_else(|| "Choose a project".into())),
                                    )
                                    .when(shows_id, |row| {
                                        row.child(
                                            div()
                                                .max_w(rems(id_width))
                                                .min_w_0()
                                                .truncate()
                                                .text_color(theme.muted_foreground)
                                                .child(project.clone().unwrap_or_default()),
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
                                .child(Tag::danger().small().child("PRODUCTION")),
                        )
                    }),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .pr_2()
                    .when(project.is_some() && signed_in, |row| {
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
                                        .gap_6()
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
                                        .when(project.is_some(), |menu| {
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

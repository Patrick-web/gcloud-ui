//! Questions the shell asks before something becomes less safe. None starts on the answer that makes it so.

use crate::state::AppState;
use cloud_core::projects::looks_like_production;
use gpui_kit::component::button::{Button, ButtonVariant};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Role, TestSupportExt as _, Window, div};

pub fn switch_editing_on(project: String, name: String, window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, move |dialog, _, cx| {
        let production = AppState::settings(cx).is_production(&project);
        let suggest = !production && looks_like_production(&name, &project);
        let text = if production {
            "This is a production project. Every change still shows what it will do first, and deleting asks you to type the name. Editing switches off when you quit."
        } else {
            "Every change still shows what it will do first. Editing switches off when you quit."
        };
        let (target, marked, marked_name) = (project.clone(), project.clone(), name.clone());
        dialog
            .confirm()
            .title(format!("Switch editing on for {project}?"))
            .description(text)
            .ok_text("Switch editing on")
            .when(production, |d| d.ok_variant(ButtonVariant::Danger))
            .when(suggest, |d| {
                let hint = "This looks like a production project, but it is not marked as one.";
                d.child(
                    h_flex()
                        .id("suggest-production")
                        .test_support()
                        .role(Role::Note)
                        .aria_label(hint)
                        .gap_3()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().warning.opacity(0.14))
                        .text_sm()
                        .child(div().flex_1().min_w_0().child(hint))
                        .child(Button::new("mark-first").small().outline().label("Mark as production").on_click(
                            move |_, window, cx| {
                                mark_as_production(&marked, cx);
                                // A new question, so that it starts on Cancel again.
                                window.close_dialog(cx);
                                let (project, name) = (marked.clone(), marked_name.clone());
                                window.defer(cx, move |window, cx| switch_editing_on(project, name, window, cx));
                            },
                        )),
                )
            })
            .on_ok(move |_, _, cx| {
                AppState::set_editing(cx, &target, true);
                true
            })
    });
}

/// Editing that was switched on under the weaker question does not carry over.
pub fn mark_as_production(project: &str, cx: &mut App) {
    AppState::set_editing(cx, project, false);
    AppState::edit_settings(cx, |s| s.set_production(project, true));
}

pub fn remove_production_mark(project: String, window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let target = project.clone();
        dialog
            .confirm()
            .title(format!("Remove the production mark from {project}?"))
            .description(
                "The red title bar goes, and deleting no longer asks you to type the name. Editing is switched off.",
            )
            .ok_text("Remove the mark")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                AppState::set_editing(cx, &target, false);
                AppState::edit_settings(cx, |s| s.set_production(&target, false));
                true
            })
    });
}

use crate::state::AppState;
use crate::theme::{ACCENTS, accent_colour, follow_settings};
use crate::ui::dialog::Frame as _;
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::settings::{Accent, Appearance};
use gpui_kit::component::button::{Button, ButtonGroup};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, Window, div};

pub fn open(window: &mut Window, cx: &mut App) {
    crate::state::open_layer(window, cx, |dialog, window, cx| {
        dialog.title("Settings").framed(width::DIALOG, window).child(body(cx))
    });
}

pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    AppState::edit_settings(cx, |s| s.appearance = appearance);
    follow_settings(cx);
}

pub fn set_accent(accent: Accent, cx: &mut App) {
    AppState::edit_settings(cx, |s| s.accent = accent);
    follow_settings(cx);
}

fn row(title: &'static str, text: &'static str, control: impl IntoElement, cx: &App) -> impl IntoElement {
    h_flex()
        .justify_between()
        .gap(space::XL)
        .py(space::MD)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(space::XS)
                .child(title)
                .child(div().text_body().text_color(cx.theme().muted_foreground).child(text)),
        )
        .child(control)
}

fn body(cx: &App) -> impl IntoElement + use<> {
    let s = AppState::settings(cx);
    let (appearance, accent, size, keep) = (s.appearance, s.accent, s.font_size, s.keep_history);
    let queries: usize = s.history.values().map(Vec::len).sum();
    let folder = AppState::data_dir(cx).display().to_string();
    let choices = [
        ("System", Appearance::System),
        ("Light", Appearance::Light),
        ("Dark", Appearance::Dark),
    ];
    let set_size = |size: Option<i32>| {
        move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
            AppState::edit_settings(cx, |s| match size {
                Some(n) => s.zoom(n),
                None => s.font_size = cloud_core::settings::DEFAULT_FONT_SIZE,
            });
            follow_settings(cx);
        }
    };
    v_flex()
        .pb(space::LG)
        .child(row(
            "Appearance",
            "System follows the setting of your Mac.",
            ButtonGroup::new("appearance")
                .small()
                .children(choices.map(|(label, value)| {
                    Button::new(SharedString::from(format!("appearance-{}", label.to_lowercase())))
                        .label(label)
                        .outline()
                        .selected(value == appearance)
                        .on_click(move |_, _, cx| {
                            set_appearance(value, cx);
                        })
                })),
            cx,
        ))
        .child(row(
            "Theme",
            "Red and amber are kept for danger and warnings.",
            ButtonGroup::new("accent")
                .small()
                .children(ACCENTS.map(|(value, label, ..)| {
                    let colour = accent_colour(value, cx.theme().mode.is_dark(), false);
                    Button::new(SharedString::from(format!("accent-{}", label.to_lowercase())))
                        .accessibility_label(label)
                        .child(
                            h_flex()
                                .gap(space::SM)
                                .child(div().size_2p5().rounded_full().bg(colour))
                                .child(label),
                        )
                        .outline()
                        .selected(value == accent)
                        .on_click(move |_, _, cx| set_accent(value, cx))
                })),
            cx,
        ))
        .child(row(
            "Size",
            "Everything grows and shrinks together.",
            h_flex()
                .gap(space::SM)
                .child(
                    Button::new("smaller")
                        .small()
                        .outline()
                        .label("Smaller")
                        .on_click(set_size(Some(-1))),
                )
                .child(
                    Button::new("size-reset")
                        .small()
                        .outline()
                        .label(format!(
                            "{:.0}%",
                            size / cloud_core::settings::DEFAULT_FONT_SIZE * 100.0
                        ))
                        .on_click(set_size(None)),
                )
                .child(
                    Button::new("larger")
                        .small()
                        .outline()
                        .label("Larger")
                        .on_click(set_size(Some(1))),
                ),
            cx,
        ))
        .child(row(
            "Keep query history",
            "The text of your queries stays on this Mac. Results are never saved.",
            Switch::new("keep-history")
                .accessibility_label("Keep query history")
                .checked(keep)
                .on_change(|next, _, cx| {
                    let next = *next;
                    AppState::edit_settings(cx, |s| s.keep_history = next);
                }),
            cx,
        ))
        .when(queries > 0, |col| {
            col.child(row(
                "Clear query history",
                "Saved queries stay.",
                Button::new("clear-history")
                    .small()
                    .outline()
                    .label(format!(
                        "Clear {}",
                        cloud_core::format::plural(queries as i64, "query", "queries")
                    ))
                    .on_click(|_, _, cx| AppState::edit_settings(cx, |s| s.history.clear())),
                cx,
            ))
        })
        .child(
            div()
                .pt(space::SM)
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(format!("Settings are kept in {folder}")),
        )
}

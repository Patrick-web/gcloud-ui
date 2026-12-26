//! The settings of the app: a page in the place of the tool.

use crate::state::AppState;
use crate::theme::{ACCENTS, accent_colour, follow_settings};
use crate::ui::page::{Page, Section, Setting};
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::format::plural;
use cloud_core::settings::{Accent, Appearance, DEFAULT_FONT_SIZE};
use gpui_kit::component::button::{Button, ButtonGroup};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, ClickEvent, Context, FocusHandle, Focusable, SharedString, Subscription, Window, div};

pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    AppState::edit_settings(cx, |s| s.appearance = appearance);
    follow_settings(cx);
}

pub fn set_accent(accent: Accent, cx: &mut App) {
    AppState::edit_settings(cx, |s| s.accent = accent);
    follow_settings(cx);
}

/// `None` is the size at the start.
fn set_size(steps: Option<i32>, cx: &mut App) {
    AppState::edit_settings(cx, |s| match steps {
        Some(n) => s.zoom(n),
        None => s.font_size = DEFAULT_FONT_SIZE,
    });
    follow_settings(cx);
}

pub struct Settings {
    focus: FocusHandle,
    _subscription: Subscription,
}

impl Settings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            _subscription: cx.observe_global::<AppState>(|_, cx| cx.notify()),
        }
    }

    fn look(&self, cx: &App) -> Section {
        let s = AppState::settings(cx);
        let choices = [
            ("System", Appearance::System),
            ("Light", Appearance::Light),
            ("Dark", Appearance::Dark),
        ];
        let appearance = ButtonGroup::new("appearance")
            .small()
            .children(choices.map(|(label, value)| {
                Button::new(SharedString::from(format!("appearance-{}", label.to_lowercase())))
                    .label(label)
                    .outline()
                    .selected(value == s.appearance)
                    .on_click(move |_, _, cx| set_appearance(value, cx))
            }));
        let themes = ButtonGroup::new("accent")
            .small()
            .children(ACCENTS.map(|(value, label, ..)| {
                let colour = accent_colour(value, cx.theme().mode.is_dark(), false);
                let dot = div().size(space::SM).rounded_full().bg(colour);
                Button::new(SharedString::from(format!("accent-{}", label.to_lowercase())))
                    .accessibility_label(label)
                    .child(h_flex().gap(space::SM).child(dot).child(label))
                    .outline()
                    .selected(value == s.accent)
                    .on_click(move |_, _, cx| set_accent(value, cx))
            }));
        let step = |id: &'static str, label: SharedString, steps: Option<i32>| {
            let button = Button::new(id).small().outline().label(label);
            button.on_click(move |_: &ClickEvent, _, cx| set_size(steps, cx))
        };
        let percent = format!("{:.0}%", s.font_size / DEFAULT_FONT_SIZE * 100.);
        let size = h_flex()
            .gap(space::SM)
            .child(step("smaller", "Smaller".into(), Some(-1)))
            .child(step("size-reset", percent.into(), None))
            .child(step("larger", "Larger".into(), Some(1)));
        Section::new("Look")
            .child(Setting::new(
                "Appearance",
                "System follows the setting of your Mac.",
                appearance,
            ))
            .child(Setting::new(
                "Theme",
                "Red and amber are kept for danger and warnings.",
                themes,
            ))
            .child(Setting::new("Size", "Everything grows and shrinks together.", size))
    }

    fn queries(&self, cx: &App) -> Section {
        let s = AppState::settings(cx);
        let kept: usize = s.history.values().map(Vec::len).sum();
        let keep = Switch::new("keep-history")
            .accessibility_label("Keep query history")
            .checked(s.keep_history)
            .on_change(|next, _, cx| {
                let next = *next;
                AppState::edit_settings(cx, |s| s.keep_history = next);
            });
        Section::new("Queries")
            .child(Setting::new(
                "Keep query history",
                "The text of your queries stays on this Mac. Results are never saved.",
                keep,
            ))
            .when(kept > 0, |section| {
                let clear = Button::new("clear-history")
                    .small()
                    .outline()
                    .label(format!("Clear {}", plural(kept as i64, "query", "queries")))
                    .on_click(|_, _, cx| AppState::edit_settings(cx, |s| s.history.clear()));
                section.child(Setting::new("Clear query history", "Saved queries stay.", clear))
            })
    }
}

impl Focusable for Settings {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let folder = AppState::data_dir(cx).display().to_string();
        div().size_full().track_focus(&self.focus).key_context("Page").child(
            Page::new("settings", "Settings")
                .child(self.look(cx))
                .child(self.queries(cx))
                .child(
                    div()
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("Settings are kept in {folder}")),
                ),
        )
    }
}

//! The settings of a service or a job, group by group. A value whose name says that it is secret
//! stays covered until asked for, and covers itself again.

use crate::ui;
use crate::ui::actions::{CopyCell, CursorDown, CursorUp, OpenCursor};
use crate::ui::controls::{Fitted as _, icon_button};
use crate::ui::details::{self, Field};
use crate::ui::passing::{self, Shown};
use cloud_core::run::Setting;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, FocusHandle, Focusable, Role, ScrollHandle, SharedString, TestSupportExt as _, Window, div,
};

const COVERED: &str = "••••••••";

pub struct Settings {
    settings: Vec<Setting>,
    /// The line the arrows are on.
    cursor: usize,
    keyboard: FocusHandle,
    pub scroll: ScrollHandle,
    /// The id of the one value that is uncovered.
    shown: Shown<String>,
}

fn slug(s: &Setting) -> String {
    s.name.to_lowercase().replace(' ', "-")
}

impl Focusable for Settings {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.keyboard.clone()
    }
}

impl Settings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            settings: vec![],
            cursor: 0,
            keyboard: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            shown: Shown::default(),
        }
    }

    /// Where a setting stands among the lines, which also hold the names of the groups.
    fn line_of(&self, at: usize) -> usize {
        let groups = self.settings[..=at].chunk_by(|a, b| a.group == b.group).count();
        at + groups
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.settings.len().saturating_sub(1);
        self.cursor = self.cursor.saturating_add_signed(by).min(last);
        if self.cursor < self.settings.len() {
            self.scroll.scroll_to_item(self.line_of(self.cursor));
        }
        cx.notify();
    }

    fn copy(s: &Setting, cx: &mut App) {
        match s.covered() {
            true => passing::copy_secret(s.value.words(), &s.name, cx),
            false => ui::copy_field(s.name.clone(), &s.name, s.value.words(), cx),
        }
    }

    fn id(s: &Setting) -> String {
        format!("setting-{}-{}", s.group.to_lowercase(), slug(s))
    }

    pub fn set(&mut self, settings: &[Setting], cx: &mut Context<Self>) {
        if self.settings != settings {
            self.settings = settings.to_vec();
            self.cursor = self.cursor.min(self.settings.len().saturating_sub(1));
            self.shown.hide();
            cx.notify();
        }
    }

    pub fn hide(&mut self) {
        self.shown.hide();
    }

    fn reveal(&mut self, id: String, cx: &mut Context<Self>) {
        match self.shown.get() == Some(&id) {
            true => self.shown.hide(),
            false => self.shown.show(id, |s: &mut Self| &mut s.shown, cx),
        }
        cx.notify();
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.keyboard.is_focused(window);
        let mut lines = vec![];
        let mut group = "";
        for (at, s) in self.settings.clone().into_iter().enumerate() {
            if s.group != group {
                group = s.group;
                let id = ui::id(format!("settings-{}", group.to_lowercase()));
                let heading = super::parts::heading(group);
                lines.push(details::group(id, heading, cx).into_any_element());
            }
            let slug = slug(&s);
            let id = Self::id(&s);
            let covered = s.covered() && self.shown.get() != Some(&id);
            let words = s.value.words();
            let shown = match covered {
                true => COVERED.to_string(),
                false => words.clone(),
            };
            let mut field = Field::new(ui::id(id.clone()), s.name.clone(), details::Value::text(shown))
                .chosen(at == self.cursor)
                .stops(at == self.cursor)
                .keyboard(at == self.cursor && focused);
            if covered {
                field = field.spoken(format!("{}: covered", s.name));
            }
            let of = s.clone();
            let copy = icon_button(ui::id(format!("copy-{slug}")), IconName::Copy, "Copy")
                .on_click(move |_, _, cx| Self::copy(&of, cx));
            field = field.end(copy);
            if s.covered() {
                let label: SharedString = if covered { "Reveal" } else { "Hide" }.into();
                let icon = if covered { IconName::Eye } else { IconName::EyeOff };
                field = field.way(
                    Button::new(ui::id(format!("reveal-{slug}")))
                        .fitted()
                        .icon(icon)
                        .label(label)
                        .on_click(cx.listener(move |this, _, _, cx| this.reveal(id.clone(), cx))),
                );
            }
            // The line that is clicked is the one that the keys then act on.
            let line = field.draw(cx).on_click(cx.listener(move |this, _, window, cx| {
                this.cursor = at;
                this.keyboard.focus(window, cx);
                cx.notify();
            }));
            lines.push(line.into_any_element());
        }
        div()
            .id("run-settings")
            .test_support()
            .role(Role::List)
            .aria_label("Settings")
            .key_context("Facts")
            .track_focus(&self.keyboard)
            .track_scroll(&self.scroll)
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &CopyCell, _, cx| {
                if let Some(s) = this.settings.get(this.cursor) {
                    Self::copy(s, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenCursor, window, cx| {
                // Enter on the button of a line presses that button.
                let covered = this.settings.get(this.cursor).filter(|s| s.covered());
                match covered.filter(|_| this.keyboard.is_focused(window)) {
                    Some(s) => this.reveal(Self::id(s), cx),
                    None => cx.propagate(),
                }
            }))
            .children(lines)
    }
}

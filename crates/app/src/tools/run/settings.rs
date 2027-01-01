//! The settings of a service or a job, group by group. A value whose name says that it is secret
//! stays covered until asked for, and covers itself again.

use crate::ui;
use crate::ui::controls::{Fitted as _, icon_button};
use crate::ui::details::{self, Field};
use crate::ui::passing::{self, Shown};
use cloud_core::run::Setting;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, SharedString, TestSupportExt as _, Window, div};

const COVERED: &str = "••••••••";

#[derive(Default)]
pub struct Settings {
    settings: Vec<Setting>,
    /// The id of the one value that is uncovered.
    shown: Shown<String>,
}

fn slug(s: &Setting) -> String {
    s.name.to_lowercase().replace(' ', "-")
}

impl Settings {
    pub fn set(&mut self, settings: &[Setting], cx: &mut Context<Self>) {
        if self.settings != settings {
            self.settings = settings.to_vec();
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut lines = vec![];
        let mut group = "";
        for s in self.settings.clone() {
            if s.group != group {
                group = s.group;
                let id = ui::id(format!("settings-{}", group.to_lowercase()));
                lines.push(details::group(id, group, cx).into_any_element());
            }
            let slug = slug(&s);
            let id = format!("setting-{}-{slug}", s.group.to_lowercase());
            let covered = s.covered() && self.shown.get() != Some(&id);
            let words = s.value.words();
            let shown = match covered {
                true => COVERED.to_string(),
                false => words.clone(),
            };
            let mut field = Field::new(ui::id(id.clone()), s.name.clone(), details::Value::text(shown));
            if covered {
                field = field.spoken(format!("{}: covered", s.name));
            }
            let (name, secret) = (s.name.clone(), s.covered());
            let copy = icon_button(ui::id(format!("copy-{slug}")), IconName::Copy, "Copy").on_click(move |_, _, cx| {
                match secret {
                    true => passing::copy_secret(words.clone(), &name, cx),
                    false => ui::copy_field(name.clone(), &name, words.clone(), cx),
                }
            });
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
            lines.push(field.draw(cx).into_any_element());
        }
        div()
            .id("run-settings")
            .test_support()
            .role(Role::List)
            .aria_label("Settings")
            .size_full()
            .overflow_y_scroll()
            .child(v_flex().w_full().children(lines))
    }
}

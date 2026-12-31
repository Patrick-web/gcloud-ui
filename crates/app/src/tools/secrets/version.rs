//! One version of a secret, beside the list.

use crate::ui::controls::{Tone, icon_button};
use crate::ui::desk::Side;
use crate::ui::details::Head;
use crate::ui::facts::Facts;
use crate::ui::listing::Item;
use crate::ui::tokens::space;
use crate::ui::{self, states};
use cloud_core::format::{ago, at_time};
use cloud_core::secrets::{State, Version};
use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, EventEmitter, FocusHandle, Focusable, Role, TestSupportExt as _, Window, div};
use time::OffsetDateTime;

/// The state as icon, word and colour together, with when a waiting destroy happens.
pub fn state_cell(version: &Version, now: OffsetDateTime) -> Item {
    let (icon, tone) = match version.state {
        State::Enabled => (IconName::CircleCheck, Tone::Good),
        State::Disabled => (IconName::CircleSlash, Tone::Warning),
        State::Destroyed => (IconName::CircleX, Tone::Quiet),
    };
    let item = Item::text(version.state.word()).icon(icon).tone(tone);
    match version.destroy_at {
        Some(at) => item.tail(format!("destroyed {}", ago(at, now))),
        None => item,
    }
}

pub enum Asked {
    Step(isize),
    Close,
}

pub struct VersionPanel {
    shown: Option<(Version, String)>,
    keyboard: FocusHandle,
}

impl EventEmitter<Asked> for VersionPanel {}

impl VersionPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            shown: None,
            keyboard: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, version: Version, aliases: String, cx: &mut Context<Self>) {
        self.shown = Some((version, aliases));
        cx.notify();
    }
}

impl Side for VersionPanel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.shown = None;
        cx.notify();
    }

    fn back(&mut self, _: &mut Context<Self>) -> bool {
        false
    }
}

impl Focusable for VersionPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.keyboard.clone()
    }
}

/// The moment, and how long ago or ahead it is.
fn moment(t: OffsetDateTime, now: OffsetDateTime) -> String {
    format!("{}, {}", at_time(t, ui::local_offset()), ago(t, now))
}

impl Render for VersionPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            icon_button(id, icon, label).tooltip(format!("{label} ({keys})"))
        };
        let title = self.shown.as_ref().map(|(v, _)| format!("Version {}", v.number));
        let head = Head::new("panel-title", title.unwrap_or_default())
            .icon(IconName::KeyRound)
            .button(
                button(
                    "row-before",
                    IconName::ChevronUp,
                    "The row above",
                    cloud_core::platform::on_mac("⌥↑", "Alt+↑"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(-1)))),
            )
            .button(
                button(
                    "row-after",
                    IconName::ChevronDown,
                    "The row below",
                    cloud_core::platform::on_mac("⌥↓", "Alt+↓"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Step(1)))),
            )
            .button(
                button("close-panel", IconName::X, "Close the panel", "Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Asked::Close))),
            );
        let body = match &self.shown {
            Some((version, aliases)) => {
                let now = OffsetDateTime::now_utc();
                let mut facts = Facts::default().fact("State", version.state.word().to_string());
                if !aliases.is_empty() {
                    facts = facts.fact("Aliases", aliases.clone());
                }
                if let Some(t) = version.created {
                    facts = facts.fact("Created", moment(t, now));
                }
                if let Some(t) = version.destroy_at {
                    facts = facts.fact("Will be destroyed", moment(t, now));
                }
                if let Some(t) = version.destroyed {
                    facts = facts.fact("Destroyed", moment(t, now));
                }
                v_flex()
                    .id("secret-version-body")
                    .size_full()
                    .overflow_y_scroll()
                    .p(space::MD)
                    .gap(space::MD)
                    .child(facts)
                    .into_any_element()
            }
            None => states::empty("No version chosen", "Choose one in the list.", cx).into_any_element(),
        };
        v_flex()
            .id("secret-version-panel")
            .key_context("SecretVersionPanel")
            .test_support()
            .role(Role::Region)
            .aria_label("Version")
            .track_focus(&self.keyboard)
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}

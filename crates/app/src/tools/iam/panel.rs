//! The panel beside the list, about one account or one role.

use super::about::Told;
use crate::ui::controls::icon_button;
use crate::ui::details::Head;
use crate::ui::fact_list::FactList;
use crate::ui::states;
use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, TestSupportExt as _, Window, div};

pub enum PanelEvent {
    Step(isize),
    Close,
}

pub struct Panel {
    title: String,
    icon: IconName,
    facts: Entity<FactList>,
    /// Said in place of the facts, when nothing was found.
    nothing: Option<String>,
}

impl EventEmitter<PanelEvent> for Panel {}

impl Panel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            title: String::new(),
            icon: IconName::User,
            facts: cx.new(FactList::new),
            nothing: None,
        }
    }

    pub fn show(&mut self, told: Told, cx: &mut Context<Self>) {
        let other = self.title != told.title;
        (self.title, self.icon, self.nothing) = (told.title, told.icon, None);
        self.facts.update(cx, |f, cx| {
            if other {
                f.restart();
            }
            f.show(told.groups, "Everything about this account or role", cx)
        });
        cx.notify();
    }

    /// What was shown has no role any more in what was read. `gap` says what was not read.
    pub fn nothing(&mut self, gap: Option<&str>, cx: &mut Context<Self>) {
        self.nothing = Some(["No role was found in what was read.", gap.unwrap_or_default()].join(" "));
        cx.notify();
    }
}

impl Focusable for Panel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.facts.focus_handle(cx)
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, icon, label: &'static str, keys: &str| {
            icon_button(id, icon, label).tooltip(format!("{label} ({keys})"))
        };
        let head = Head::new("panel-title", self.title.clone())
            .icon(self.icon)
            .button(
                button("row-before", IconName::ChevronUp, "The row above", "⌥↑")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(-1)))),
            )
            .button(
                button("row-after", IconName::ChevronDown, "The row below", "⌥↓")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(1)))),
            )
            .button(
                button("close-panel", IconName::X, "Close the panel", "Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close))),
            );
        let body = match &self.nothing {
            Some(text) => states::empty("No role here any more", text, cx).into_any_element(),
            None => self.facts.clone().into_any_element(),
        };
        v_flex()
            .id("iam-panel")
            .test_support()
            .role(Role::Region)
            .aria_label(self.title.clone())
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}

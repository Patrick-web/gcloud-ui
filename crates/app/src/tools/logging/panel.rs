//! One line of the log in full, beside the list.

use super::state::GONE;
use crate::ui::controls::{Tone, icon_button};
use crate::ui::desk::{Side, strip};
use crate::ui::details::Head;
use crate::ui::fact_list::{FactGroup, FactList};
use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, TestSupportExt as _, Window, div};

pub enum PanelEvent {
    /// To the line above or below.
    Step(isize),
    Close,
}

pub struct Panel {
    facts: Entity<FactList>,
    title: String,
    icon: IconName,
    /// The list has it no more.
    gone: bool,
}

impl EventEmitter<PanelEvent> for Panel {}

impl Panel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            facts: cx.new(FactList::new),
            title: String::new(),
            icon: IconName::Info,
            gone: false,
        }
    }

    pub fn show(
        &mut self,
        (title, icon): (String, IconName),
        groups: Vec<FactGroup>,
        gone: bool,
        cx: &mut Context<Self>,
    ) {
        (self.title, self.icon, self.gone) = (title, icon, gone);
        self.facts.update(cx, |f, cx| f.show(groups, "Fields of the line", cx));
        cx.notify();
    }
}

impl Side for Panel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.facts.update(cx, |f, _| f.restart());
    }

    fn back(&mut self, _: &mut Context<Self>) -> bool {
        false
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
                button("row-before", IconName::ChevronUp, "The line above", "⌥↑")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(-1)))),
            )
            .button(
                button("row-after", IconName::ChevronDown, "The line below", "⌥↓")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Step(1)))),
            )
            .button(
                button("close-panel", IconName::X, "Close the panel", "Esc")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close))),
            );
        v_flex()
            .id("logs-panel")
            .test_support()
            .role(Role::Region)
            .aria_label(self.title.clone())
            .size_full()
            .child(head)
            .children(self.gone.then(|| strip("line-gone", Tone::Quiet, GONE)))
            .child(div().flex_1().min_h_0().child(self.facts.clone()))
    }
}

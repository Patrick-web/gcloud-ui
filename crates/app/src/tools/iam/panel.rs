//! The panel beside the list, about one account, one role or one change.

use super::about::Told;
use crate::ui::controls::icon_button;
use crate::ui::details::Head;
use crate::ui::fact_list::{FactList, Followed};
use crate::ui::states;
use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _, Window, div,
};

pub enum PanelEvent {
    Step(isize),
    /// What a line leads to.
    Follow(String),
    Close,
}

pub struct Panel {
    title: String,
    icon: IconName,
    facts: Entity<FactList>,
    /// Said in place of the facts, when nothing was found.
    nothing: Option<(&'static str, String)>,
    _follow: Subscription,
}

impl EventEmitter<PanelEvent> for Panel {}

impl Panel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let facts = cx.new(FactList::new);
        let follow = cx.subscribe(&facts, |_, _, Followed(target), cx| {
            cx.emit(PanelEvent::Follow(target.clone()))
        });
        Self {
            title: String::new(),
            icon: IconName::User,
            facts,
            _follow: follow,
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
            f.show(told.groups, "Everything about this line", cx)
        });
        cx.notify();
    }

    /// For another thing that can have the same title.
    pub fn restart(&self, cx: &mut Context<Self>) {
        self.facts.update(cx, |f, _| f.restart());
    }

    /// What was shown is not there any more in what was read.
    pub fn nothing(&mut self, title: &'static str, text: String, cx: &mut Context<Self>) {
        self.nothing = Some((title, text));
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
            Some((title, text)) => states::empty(title, text, cx).into_any_element(),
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

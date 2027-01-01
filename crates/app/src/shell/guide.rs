//! The guide: every card there is, to read and to search, each with a way to where it is about.

use crate::ui::cards;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::search_field;
use crate::ui::page::Page;
use crate::ui::states;
use crate::ui::tokens::{space, width};
use cloud_core::explain::{CARDS, Card};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, TestSupportExt as _, Window, div,
};
use std::rc::Rc;

pub type Show = Rc<dyn Fn(&'static Card, &mut Window, &mut App)>;

pub struct Guide {
    show: Show,
    find: Entity<InputState>,
    focus: FocusHandle,
    _find: Subscription,
}

impl Guide {
    pub fn new(show: Show, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Search the guide"));
        let typed = cx.subscribe(&find, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            show,
            find,
            focus: cx.focus_handle(),
            _find: typed,
        }
    }

    fn card(&self, card: &'static Card, cx: &App) -> AnyElement {
        let show = self.show.clone();
        let button = Button::new(crate::ui::id(format!("show-{}", card.key())))
            .fitted()
            .ghost()
            .label("Show me")
            .accessibility_label(format!("Show me {}", card.name))
            .on_click(move |_, window, cx| show(card, window, cx));
        v_flex()
            .w(width::PANEL)
            .p(space::LG)
            .gap(space::SM)
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .child(cards::body(card, None, cx))
            .child(h_flex().child(button))
            .into_any_element()
    }
}

impl Focusable for Guide {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Guide {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = self.find.read(cx).value().to_string();
        let found: Vec<AnyElement> = CARDS
            .iter()
            .filter(|c| c.says(&words))
            .map(|c| self.card(c, cx))
            .collect();
        let nothing = found.is_empty();
        let field = div()
            .id("guide-find")
            .test_support()
            .w(width::FIELD)
            .child(search_field(&self.find, "Search the guide", cx));
        Page::new("guide", "Guide")
            .about("What the tabs and fields are for. Press ? anywhere to ask about one.")
            .wide()
            .closes(&self.focus)
            .child(field)
            .when(nothing, |page| {
                page.child(states::empty(
                    IconName::SearchX,
                    "Nothing matches",
                    "Try fewer letters.",
                    cx,
                ))
            })
            .child(h_flex().flex_wrap().items_start().gap(space::LG).children(found))
    }
}

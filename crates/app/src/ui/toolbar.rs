//! The bar above what is shown: how to look at it on the left, what to do with it on the right.

use crate::ui::controls::icon_button;
use crate::ui::tokens::{TextStyle as _, height, space};
use crate::ui::{Handler, on_click};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, Role, SharedString, TestSupportExt as _, Window, div};

/// While something is selected, the bar shows what can be done with that instead. It keeps its
/// height, also when it has several lines, so nothing below it moves.
#[derive(IntoElement)]
pub struct Toolbar {
    id: SharedString,
    left: Vec<AnyElement>,
    right: Vec<AnyElement>,
    selection: Option<Selection>,
}

/// What is selected, in words, and what can be done with it.
pub struct Selection {
    words: SharedString,
    clear: Handler,
    actions: Vec<AnyElement>,
}

impl Selection {
    /// `words` say how many of what: "2 files selected".
    pub fn new(words: impl Into<SharedString>, clear: Handler) -> Self {
        Self {
            words: words.into(),
            clear,
            actions: vec![],
        }
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.actions
            .extend(actions.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl Toolbar {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            left: vec![],
            right: vec![],
            selection: None,
        }
    }

    pub fn left(mut self, item: impl IntoElement) -> Self {
        self.left.push(item.into_any_element());
        self
    }

    /// The main action comes last.
    pub fn right(mut self, item: impl IntoElement) -> Self {
        self.right.push(item.into_any_element());
        self
    }

    pub fn selection(mut self, selection: Option<Selection>) -> Self {
        self.selection = selection;
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let bar = h_flex()
            .id(self.id)
            .test_support()
            .role(Role::Toolbar)
            .w_full()
            .min_h(height::toolbar())
            .flex_none()
            // In a small window the actions go to a second line, and are never cut off.
            .flex_wrap()
            // No side gets narrower than its widest item, or it would cover the other.
            // Both start on the first line, also when one of them needs a second.
            .items_start()
            .px(space::MD)
            .py(space::XS)
            .gap(space::SM)
            .border_b_1()
            .border_color(cx.theme().border);
        let line = height::toolbar() - space::XS - space::XS;
        let group = || h_flex().min_h(line).flex_wrap().gap(space::SM);
        let bar = bar
            .child(group().flex_1().children(self.left))
            .child(group().ml_auto().justify_end().children(self.right));
        let Some(s) = self.selection else {
            return bar.into_any_element();
        };
        s.over(bar, cx).into_any_element()
    }
}

impl Selection {
    /// Takes the place of a bar. That gives the height, and is neither seen nor reached.
    pub fn over(self, bar: impl Styled + IntoElement, cx: &App) -> Div {
        let selected = h_flex()
            .absolute()
            .inset_0()
            .px(space::MD)
            .gap(space::SM)
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().list_active)
            .child(
                icon_button("clear-selection", IconName::X, "Clear the selection")
                    .tooltip("Clear the selection (Esc)")
                    .on_click(on_click(&self.clear)),
            )
            .child(
                div()
                    .id("selected")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(self.words.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_label()
                    .child(self.words),
            )
            .child(h_flex().flex_none().gap(space::SM).children(self.actions));
        div()
            .relative()
            .flex_none()
            .w_full()
            .child(bar.invisible())
            .child(selected)
    }
}

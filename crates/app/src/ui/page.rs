//! A page: something with parts of its own, such as a bucket or the settings.

use crate::shell::actions::ClosePage;
use crate::ui::actions::ScrollList;
use crate::ui::controls::icon_button;
use crate::ui::tokens::{TextStyle as _, space, width};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, FocusHandle, Rems, Role, ScrollHandle, SharedString, TestSupportExt as _, Window, div,
};

/// A name, a line about it, and its sections below each other. It scrolls as a whole.
#[derive(IntoElement)]
pub struct Page {
    from_the_end: bool,
    id: &'static str,
    name: SharedString,
    about: Option<SharedString>,
    width: Rems,
    buttons: Vec<AnyElement>,
    /// Set when it stands over something else, and leads back there.
    keyboard: Option<FocusHandle>,
    sections: Vec<AnyElement>,
}

impl Page {
    /// As wide as is good for reading. `wide` is for lists.
    pub fn new(id: &'static str, name: impl Into<SharedString>) -> Self {
        Self {
            from_the_end: false,
            id,
            name: name.into(),
            about: None,
            width: width::SETTINGS,
            buttons: vec![],
            keyboard: None,
            sections: vec![],
        }
    }

    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }

    pub fn wide(mut self) -> Self {
        self.width = width::LIST;
        self
    }

    /// It stands over something else, and leads back there.
    /// It takes the keyboard, for scrolling and for Escape.
    pub fn closes(mut self, keyboard: &FocusHandle) -> Self {
        self.keyboard = Some(keyboard.clone());
        self
    }

    /// The page starts scrolled to its last section, when somebody asked for that.
    pub fn from_the_end(mut self, yes: bool) -> Self {
        self.from_the_end = yes;
        self
    }

    /// Beside the name, the main one last.
    pub fn button(mut self, button: impl IntoElement) -> Self {
        self.buttons.push(button.into_any_element());
        self
    }
}

impl ParentElement for Page {
    fn extend(&mut self, sections: impl IntoIterator<Item = AnyElement>) {
        self.sections.extend(sections);
    }
}

impl RenderOnce for Page {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let close = icon_button("close-page", IconName::X, "Close")
            .tooltip_with_action("Close", &ClosePage, Some("Page"))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ClosePage), cx));
        let scroll = window
            .use_keyed_state(self.id, cx, |_, _| {
                let scroll = ScrollHandle::new();
                if self.from_the_end {
                    scroll.scroll_to_bottom();
                }
                scroll
            })
            .read(cx)
            .clone();
        div()
            .id(self.id)
            .test_support()
            .track_scroll(&scroll)
            .when_some(self.keyboard.clone(), |page, keyboard| {
                page.track_focus(&keyboard)
                    .key_context("Page")
                    .on_action(move |step: &ScrollList, window, _| step.run(&scroll, window))
            })
            .role(Role::Region)
            .aria_label(self.name.clone())
            .size_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .mx_auto()
                    .w_full()
                    .max_w(self.width)
                    .p(space::XL)
                    .gap(space::XL)
                    .child(
                        h_flex()
                            .items_start()
                            .gap(space::LG)
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(space::XS)
                                    .child(div().w_full().truncate().text_title().child(self.name))
                                    .children(self.about.map(|a| div().text_body().text_color(muted).child(a))),
                            )
                            .child(
                                h_flex()
                                    .flex_none()
                                    .gap(space::SM)
                                    .children(self.buttons)
                                    .when(self.keyboard.is_some(), |row| row.child(close)),
                            ),
                    )
                    .children(self.sections),
            )
    }
}

/// A card with a name above it. What is in it is divided by thin lines.
#[derive(IntoElement)]
pub struct Section {
    name: SharedString,
    about: Option<SharedString>,
    lines: Vec<AnyElement>,
}

impl Section {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            about: None,
            lines: vec![],
        }
    }

    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }
}

impl ParentElement for Section {
    fn extend(&mut self, lines: impl IntoIterator<Item = AnyElement>) {
        self.lines.extend(lines);
    }
}

impl RenderOnce for Section {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let line = theme.border;
        v_flex()
            .id(self.name.clone())
            .test_support()
            .role(Role::Group)
            .aria_label(self.name.clone())
            .w_full()
            .gap(space::MD)
            .child(
                v_flex()
                    .gap(space::XS)
                    .child(div().text_section().child(self.name))
                    .children(
                        self.about
                            .map(|a| div().text_body().text_color(theme.muted_foreground).child(a)),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(line)
                    .bg(theme.group_box)
                    .children(self.lines.into_iter().enumerate().map(|(i, l)| {
                        div()
                            .w_full()
                            .px(space::LG)
                            .py(space::line_pad(space::MD))
                            .when(i > 0, |d| d.border_t_1().border_color(line))
                            .child(l)
                    })),
            )
    }
}

/// One thing that can be set: its name and what it does on the left, the control on the right.
#[derive(IntoElement)]
pub struct Setting {
    name: SharedString,
    about: SharedString,
    control: AnyElement,
}

impl Setting {
    pub fn new(name: impl Into<SharedString>, about: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self {
            name: name.into(),
            about: about.into(),
            control: control.into_any_element(),
        }
    }
}

impl RenderOnce for Setting {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        h_flex()
            .w_full()
            .flex_wrap()
            .justify_between()
            .gap(space::MD)
            .child(
                v_flex()
                    .flex_1()
                    .min_w(width::TEXT * 0.5)
                    .gap(space::XXS)
                    .child(div().text_label().child(self.name))
                    .child(
                        div()
                            .text_body()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.about),
                    ),
            )
            .child(div().flex_none().child(self.control))
    }
}

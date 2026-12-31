//! What the page of a course is made of: its head with the picture, and its lessons as a route.

use crate::ui::cover::cover;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use cloud_core::learn::Cover;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Role, SharedString, TestSupportExt as _, Window, div};

/// The head of a course: its name, a line about it, and its picture.
pub fn head(title: &str, about: &str, picture: Cover, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    h_flex()
        .flex_wrap()
        .w_full()
        .justify_between()
        .gap(space::LG)
        .p(space::XL)
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
        .child(
            v_flex()
                .flex_1()
                .min_w(width::FIELD)
                .gap(space::SM)
                .child(div().text_title().child(title.to_string()))
                .child(
                    div()
                        .text_body()
                        .text_color(theme.muted_foreground)
                        .child(about.to_string()),
                ),
        )
        .child(cover("learn-cover", picture, cx))
}

/// Where somebody stands with a lesson.
#[derive(Clone, Copy, PartialEq)]
pub enum At {
    Done,
    /// The one to go on with.
    Next,
    Later,
    Unwritten,
}

/// One lesson on the route of a course.
#[derive(IntoElement)]
pub struct Stop {
    id: SharedString,
    number: usize,
    title: SharedString,
    note: SharedString,
    at: At,
    button: Option<AnyElement>,
    last: bool,
}

impl Stop {
    pub fn new(id: impl Into<SharedString>, number: usize, title: impl Into<SharedString>, at: At) -> Self {
        Self {
            id: id.into(),
            number,
            title: title.into(),
            note: SharedString::default(),
            at,
            button: None,
            last: false,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = note.into();
        self
    }

    pub fn button(mut self, button: impl IntoElement) -> Self {
        self.button = Some(button.into_any_element());
        self
    }

    /// Nothing comes after it, so the line ends here.
    pub fn last(mut self, last: bool) -> Self {
        self.last = last;
        self
    }
}

impl RenderOnce for Stop {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (line, muted) = (theme.border, theme.muted_foreground);
        let unwritten = self.at == At::Unwritten;
        let spoken = match unwritten {
            true => format!("{}. Not written yet", self.title),
            false => format!("{}. {}", self.title, self.note),
        };
        let mark = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(height::ROW)
            .rounded_full()
            .border_1()
            .border_color(line)
            .text_small()
            .text_color(muted);
        let mark = match self.at {
            At::Done => mark
                .bg(theme.primary)
                .text_color(theme.primary_foreground)
                .child(Icon::new(IconName::Check).small()),
            At::Next => mark
                .border_color(theme.primary)
                .text_color(theme.primary)
                .child(Icon::new(IconName::Play).small()),
            At::Later | At::Unwritten => mark.child(self.number.to_string()),
        };
        let note = match unwritten {
            true => format!("{} · Not written yet", self.note).into(),
            false => self.note,
        };
        h_flex()
            .id(self.id)
            .test_support()
            .role(Role::Group)
            .aria_label(spoken)
            .items_stretch()
            .gap(space::MD)
            .child(
                v_flex()
                    .flex_none()
                    .items_center()
                    .gap(space::XS)
                    .child(mark)
                    .when(!self.last, |rail| {
                        rail.child(div().flex_1().border_l_1().border_dashed().border_color(line))
                    }),
            )
            .child(
                div().flex_1().min_w_0().pb(space::MD).child(
                    h_flex()
                        .gap(space::LG)
                        .px(space::LG)
                        .py(space::MD)
                        .rounded(theme.radius_lg)
                        .border_1()
                        .border_color(line)
                        .when(!unwritten, |card| card.bg(theme.group_box))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(space::XXS)
                                .child(
                                    div()
                                        .text_body()
                                        .when(unwritten, |t| t.text_color(muted))
                                        .child(self.title),
                                )
                                .child(div().text_small().text_color(muted).child(note)),
                        )
                        .children(self.button),
                ),
            )
    }
}

/// What a course leaves somebody able to do.
pub fn outcomes(can: &[String], cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let lines = can.iter().map(|line| {
        h_flex()
            .items_start()
            .gap(space::SM)
            .child(Icon::new(IconName::Check).small().text_color(theme.primary))
            .child(div().flex_1().min_w_0().text_body().child(line.clone()))
    });
    v_flex()
        .id("learn-can")
        .test_support()
        .role(Role::Group)
        .aria_label("After this course you can")
        .flex_none()
        .w(width::FIELD)
        .gap(space::MD)
        .child(div().text_section().child("After this course you can"))
        .children(lines)
}

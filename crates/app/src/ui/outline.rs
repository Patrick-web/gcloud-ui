//! The lists beside a page that is read: a course as a tree of folders, and the parts of the page.

use crate::ui::roles::roles;
use crate::ui::row::RowStates as _;
use crate::ui::tokens::{TextStyle as _, height, space};
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, Rems, Role, SharedString, Stateful, TestSupportExt as _, div, rems};

/// What the node of a lesson says about it.
#[derive(Clone, Copy)]
pub enum Node {
    Done,
    /// Not done yet: its number.
    Number(usize),
}

/// A line that can be spoken, found and chosen, with its name on as many lines as it needs.
fn line(id: impl Into<SharedString>, spoken: impl Into<SharedString>, role: Role) -> ObservedElement<Stateful<Div>> {
    h_flex()
        .id(id.into())
        .test_support()
        .role(role)
        .aria_label(spoken.into())
        .w_full()
        .flex_none()
        .items_start()
        .gap(space::SM)
        .py(space::XS)
        .pl(space::XS)
        .pr(space::SM)
        .text_body()
}

/// Where a mark stands: in the middle of the first line.
fn mark() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(height::MARK)
        .mt(space::XXS)
}

/// A folder: the course, or one of its levels. `end` stands at the right.
pub fn folder(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    spoken: impl Into<SharedString>,
    end: Option<String>,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let quiet = roles(cx).quiet;
    line(id, spoken, Role::Heading)
        .child(mark().text_color(quiet).child(Icon::new(IconName::Folder).small()))
        .child(div().flex_1().min_w_0().text_heading().child(name.into()))
        .children(end.map(|end| div().flex_none().text_small().text_color(quiet).child(end)))
}

/// A lesson in its folder. A finished one is ticked, the open one is filled.
pub fn leaf(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    spoken: impl Into<SharedString>,
    node: Node,
    chosen: bool,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let theme = cx.theme();
    let accent = roles(cx).accent;
    let done = matches!(node, Node::Done);
    let circle = mark()
        .rounded_full()
        .border_1()
        .border_color(if done { accent } else { theme.border })
        .text_small()
        .text_color(if done { accent } else { theme.muted_foreground })
        .when(chosen, |mark| {
            mark.bg(theme.primary)
                .border_color(theme.primary)
                .text_color(theme.primary_foreground)
        });
    let circle = match node {
        Node::Done => circle.child(Icon::new(IconName::Check).xsmall()),
        Node::Number(number) => circle.child(number.to_string()),
    };
    line(id, spoken, Role::ListItem)
        .aria_selected(chosen)
        .text_color(if chosen { accent } else { theme.muted_foreground })
        .row_states(chosen, false, theme.radius, cx)
        .child(circle)
        .child(div().flex_1().min_w_0().child(name.into()))
}

/// What a folder holds, below it and one step in, each tied to it by a line that bends into it.
/// What is in `limbs` starts with a line of its own, a `folder` or a `leaf`.
pub fn branch(head: impl IntoElement, limbs: Vec<AnyElement>, cx: &App) -> Div {
    let (colour, bend) = (cx.theme().border, cx.theme().radius_lg);
    // As far down as the middle of the first line.
    let middle = Rems(space::XS.0 + height::LINE.0 / 2.);
    let last = limbs.len().saturating_sub(1);
    let limbs = limbs.into_iter().enumerate().map(|(at, limb)| {
        div()
            .relative()
            .w_full()
            .pl(space::LG)
            .child(
                div()
                    .absolute()
                    .left(rems(0.))
                    .top(rems(0.))
                    .w(space::LG)
                    .h(middle)
                    .border_l_1()
                    .border_b_1()
                    .rounded_bl(bend)
                    .border_color(colour),
            )
            // The line goes on to the next one.
            .when(at < last, |limbs| {
                limbs.child(
                    div()
                        .absolute()
                        .left(rems(0.))
                        .top(rems(0.))
                        .bottom(rems(0.))
                        .border_l_1()
                        .border_color(colour),
                )
            })
            .child(limb)
    });
    v_flex()
        .w_full()
        .child(head)
        // Under the middle of the mark of the folder.
        .child(v_flex().pl(space::MD).children(limbs))
}

/// One part in the list of the parts of a page.
pub fn part(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    current: bool,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let name: SharedString = name.into();
    let spoken = match current {
        true => format!("{name}, reading now"),
        false => name.to_string(),
    };
    let colour = match current {
        true => roles(cx).accent,
        false => cx.theme().muted_foreground,
    };
    line(id, spoken, Role::ListItem)
        .aria_selected(current)
        .pl(space::MD)
        .rounded(cx.theme().radius)
        .text_color(colour)
        .child(div().flex_1().min_w_0().child(name))
}

/// The line at the left of the list of parts, green beside the one being read.
pub fn lined(part: impl IntoElement, current: bool, cx: &App) -> Div {
    let colour = match current {
        true => roles(cx).accent,
        false => cx.theme().border,
    };
    div().w_full().border_l_1().border_color(colour).child(part)
}

//! "Your turn": a question inside a lesson, its answers to pick from, and what comes of the pick.

use crate::ui::controls::{Fitted as _, line_icon};
use crate::ui::tokens::{TextStyle as _, space};
use cloud_core::learn::{Turn, plain};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Role, TestSupportExt as _, Window, div};
use std::rc::Rc;

/// `number` counts the questions of a lesson from 1, and names its parts for the tests.
pub fn turn(
    number: usize,
    turn: &Turn,
    picked: Option<usize>,
    pick: impl Fn(&usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let pick = Rc::new(pick);
    let choices = turn.choices.iter().enumerate().map(|(i, choice)| {
        let pick = pick.clone();
        let chosen = picked == Some(i);
        Button::new(crate::ui::id(format!("learn-choice-{number}-{}", i + 1)))
            .fitted()
            .outline()
            .label(choice.name.clone())
            .selected(chosen)
            .when(chosen, |b| {
                b.icon(match choice.right {
                    true => IconName::Check,
                    false => IconName::X,
                })
            })
            .on_click(move |_, window, cx| pick(&i, window, cx))
    });
    let verdict = picked.and_then(|i| turn.choices.get(i)).map(|choice| {
        let (word, color, icon) = match choice.right {
            true => ("Right", theme.primary, IconName::Check),
            false => ("Not this one", theme.muted_foreground, IconName::X),
        };
        h_flex()
            .id(crate::ui::id(format!("learn-verdict-{number}")))
            .test_support()
            .role(Role::Status)
            .aria_label(format!("{word}. {}", choice.answer))
            .items_start()
            .gap(space::SM)
            .child(line_icon(Icon::new(icon).text_color(color)))
            .child(div().flex_1().min_w_0().text_body().child(choice.answer.clone()))
    });
    v_flex()
        .id(crate::ui::id(format!("learn-turn-{number}")))
        .test_support()
        .role(Role::Group)
        .aria_label(format!("Your turn. {}", plain(&turn.question)))
        .gap(space::MD)
        .p(space::LG)
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .child(div().text_small().text_color(theme.muted_foreground).child("Your turn"))
        .child(div().text_body().child(plain(&turn.question)))
        .child(v_flex().items_start().gap(space::SM).children(choices))
        .children(verdict)
        .into_any_element()
}

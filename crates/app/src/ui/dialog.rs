//! The inside of every question and form that lies over the page.

use crate::ui::actions::ScrollList;
use crate::ui::controls::Tone;
use crate::ui::tokens::{TextStyle as _, space, width};
use gpui_kit::base::ObservedElement;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Div, Entity, Pixels, Rems, Role, ScrollHandle, SharedString, Stateful, TestSupportExt as _, Window, div,
};
use std::cell::Cell;

pub trait Frame: Sized {
    /// A dialog of ours: one of the widths in `tokens::width`, or what the window has room for, and
    /// Enter does nothing by itself.
    /// The toolkit would close on Enter, also when something is missing or wrong.
    fn framed(self, width: Rems, window: &Window) -> Self;

    /// The same with its name above a line.
    fn titled(self, title: impl Into<SharedString>, width: Rems, window: &Window, cx: &App) -> Self;

    /// The answers, below a line of their own. They stay in sight when what is above them is long.
    fn answers(self, answers: Div, cx: &App) -> Self;
}

impl Frame for Dialog {
    fn framed(self, width: Rems, window: &Window) -> Self {
        let rem = window.rem_size();
        let room = window.viewport_size().width - space::XXL.to_pixels(rem);
        self.on_ok(|_, _, _| false).w(width.to_pixels(rem).min(room))
    }

    fn titled(self, title: impl Into<SharedString>, width: Rems, window: &Window, cx: &App) -> Self {
        let line = cx.theme().border;
        self.title(title.into())
            .framed(width, window)
            .pt(space::MD)
            .pb(Rems::default())
            .px(space::LG)
            .gap_0()
            // Between the title and the body, so that it doesn't scroll away.
            .content(move |c, _, _| {
                c.flex_none()
                    .px(Rems::default())
                    .pt(space::XS)
                    .rounded_none()
                    .border_b_1()
                    .border_color(line)
            })
    }

    fn answers(self, answers: Div, cx: &App) -> Self {
        self.footer(
            div()
                .mx(-space::LG)
                .p(space::LG)
                .border_t_1()
                .border_color(cx.theme().border)
                .child(answers),
        )
    }
}

/// A list that lies over the page, such as the projects. `focus` gives it the keyboard, once it is there.
pub fn layer<V: Render>(
    content: Entity<V>,
    focus: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let first = Cell::new(true);
    crate::state::open_layer(window, cx, move |dialog, window, cx| {
        if first.replace(false) {
            focus(window, cx);
        }
        let content = content.clone();
        dialog
            .close_button(false)
            .p_0()
            .framed(width::LAYER, window)
            .content(move |c, _, _| c.child(content.clone()))
    });
}

/// Everything between the title and the answers.
pub fn body() -> Div {
    v_flex().w_full().pt(space::SM).pb(space::LG).gap(space::LG).text_body()
}

/// The answers over the full width: the way back first, then what goes on. Two are equally wide;
/// three are as wide as their words need, and share what is left.
pub fn buttons(back: impl Into<Option<Button>>, on: impl IntoIterator<Item = Button>) -> Div {
    let all: Vec<Button> = back.into().into_iter().chain(on).collect();
    let several = all.len() > 2;
    let row = h_flex().w_full().flex_wrap().gap(space::SM);
    row.children(all.into_iter().map(|b| match several {
        true => b.flex_auto().into_any_element(),
        // A button with a border would be wider than one without, by itself.
        false => div().flex_1().min_w_0().child(b.w_full()).into_any_element(),
    }))
}

/// Closes without doing anything.
pub fn cancel(id: &'static str) -> Button {
    Button::new(id)
        .label("Cancel")
        .on_click(|_, window, cx| window.close_dialog(cx))
}

/// A name above what is filled in.
pub fn field(name: impl Into<SharedString>, control: impl IntoElement) -> Div {
    v_flex()
        .w_full()
        .gap(space::XS)
        .child(div().text_label().child(name.into()))
        .child(control)
}

/// What the form will do, or what is wrong with it. It changes while one types.
pub fn says(id: &'static str, tone: Tone, text: impl Into<SharedString>, cx: &App) -> ObservedElement<Stateful<Div>> {
    let text: SharedString = text.into();
    div()
        .id(id)
        .test_support()
        .role(match tone {
            Tone::Danger | Tone::Warning => Role::Alert,
            _ => Role::Status,
        })
        .aria_label(text.clone())
        .w_full()
        .text_color(tone.text(cx))
        .child(text)
}

/// Exactly what will run or was made. It scrolls when it is long, so the buttons stay in sight.
/// Then a bar says so, and the keyboard reaches it.
#[derive(IntoElement)]
pub struct Code {
    id: &'static str,
    text: SharedString,
    most: Rems,
    label: Option<&'static str>,
}

pub fn code(id: &'static str, text: impl Into<SharedString>, most: Rems) -> Code {
    let text = text.into();
    Code {
        id,
        text,
        most,
        label: None,
    }
}

impl Code {
    /// Named by this and not by what it holds: for a secret, which a label must never carry.
    pub fn labelled(mut self, label: &'static str) -> Self {
        self.label = Some(label);
        self
    }
}

impl RenderOnce for Code {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kept = window.use_keyed_state(self.id, cx, |_, cx| {
            // After the answers: a question starts on one of those.
            (cx.focus_handle().tab_stop(true).tab_index(1), ScrollHandle::new())
        });
        let (focus, scroll) = kept.read(cx).clone();
        // Known from the last frame.
        let more = scroll.max_offset().y > Pixels::ZERO;
        let (seen, again) = (scroll.clone(), kept.entity_id());
        window.on_next_frame(move |_, cx| {
            if (seen.max_offset().y > Pixels::ZERO) != more {
                cx.notify(again);
            }
        });
        let here = more && focus.is_focused(window);
        let steps = scroll.clone();
        let theme = cx.theme();
        div()
            .relative()
            .w_full()
            .key_context("Code")
            .on_action(move |step: &ScrollList, window, cx| {
                step.run(&steps, window);
                cx.stop_propagation();
            })
            .child(
                div()
                    .id(self.id)
                    .test_support()
                    .role(Role::Code)
                    .map(|d| match self.label {
                        Some(label) => d.aria_label(label).aria_value(self.text.clone()),
                        None => d.aria_label(self.text.clone()),
                    })
                    .when(more, |d| d.track_focus(&focus))
                    .w_full()
                    .max_h(self.most)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .p(space::MD)
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(if here { theme.ring } else { theme.muted })
                    .bg(theme.muted)
                    .text_code(cx)
                    .child(
                        div()
                            .id(crate::ui::id(format!("{}-text", self.id)))
                            .test_support()
                            .child(self.text),
                    ),
            )
            .when(more, |d| {
                d.child(Scrollbar::vertical(&scroll).mode(ScrollbarMode::Always))
            })
    }
}

//! A small question that is answered with a name.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, Window};
use std::rc::Rc;

/// Opens with the old name selected, so that typing replaces it. An empty name is not taken.
pub fn name(
    title: impl Into<SharedString>,
    label: &'static str,
    value: String,
    action: &'static str,
    done: impl Fn(String, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    if window.has_active_dialog(cx) {
        return;
    }
    let title: SharedString = title.into();
    let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
    let done = Rc::new(done);
    let give = {
        let input = input.clone();
        move |window: &mut Window, cx: &mut App| {
            let name = input.read(cx).value().trim().to_string();
            if !name.is_empty() {
                window.close_dialog(cx);
                let done = done.clone();
                window.defer(cx, move |window, cx| done(name, window, cx));
            }
        }
    };
    let on_enter = give.clone();
    let _enter = Rc::new(window.subscribe(&input, cx, move |_, event: &InputEvent, window, cx| {
        if matches!(event, InputEvent::PressEnter { .. }) {
            on_enter(window, cx);
        }
    }));
    let field = input.clone();
    window.open_dialog(cx, move |dialog, window, _| {
        let _keep = _enter.clone();
        let give = give.clone();
        dialog
            .title(title.clone())
            .w(gpui_kit::rems(26.).to_pixels(window.rem_size()))
            .child(
                v_flex()
                    .gap_4()
                    .pt_2()
                    .pb_4()
                    .child(Input::new(&field).aria_label(label))
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("prompt-cancel")
                                    .label("Cancel")
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            )
                            .child(
                                Button::new("prompt-ok")
                                    .primary()
                                    .label(action)
                                    .on_click(move |_, window, cx| give(window, cx)),
                            ),
                    ),
            )
    });
    input.update(cx, |s, cx| {
        s.focus(window, cx);
        let end = s.value().len();
        s.set_selected_range(0..end, cx);
    });
}

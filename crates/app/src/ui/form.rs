//! A small form in a dialog. What it will do is said while it is filled in, and it only goes on when that is right.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, Role, SharedString, Subscription, TestSupportExt as _, Window, div, rems};
use std::rc::Rc;

/// The values of the fields, in order.
type Check = Rc<dyn Fn(&[String], &App) -> Result<String, String>>;

enum Field {
    Text(&'static str, String),
    Choice(&'static str, Vec<String>, usize),
}

#[derive(Clone)]
enum Filled {
    Text(&'static str, Entity<InputState>),
    Choice(&'static str, Rc<Vec<String>>, Entity<usize>),
}

impl Filled {
    fn value(&self, cx: &App) -> String {
        match self {
            Filled::Text(_, input) => input.read(cx).value().trim().to_string(),
            Filled::Choice(_, all, at) => all.get(*at.read(cx)).cloned().unwrap_or_default(),
        }
    }
}

pub struct Form {
    title: SharedString,
    action: &'static str,
    fields: Vec<Field>,
    check: Check,
}

impl Form {
    /// `check` says what will happen with these values, or what is wrong with them.
    pub fn new(
        title: impl Into<SharedString>,
        action: &'static str,
        check: impl Fn(&[String], &App) -> Result<String, String> + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            action,
            fields: vec![],
            check: Rc::new(check),
        }
    }

    pub fn text(mut self, label: &'static str, value: impl Into<String>) -> Self {
        self.fields.push(Field::Text(label, value.into()));
        self
    }

    /// Left out when there is nothing to choose.
    pub fn choice(mut self, label: &'static str, all: Vec<String>, chosen: usize) -> Self {
        self.fields.push(Field::Choice(label, all, chosen));
        self
    }

    pub fn ask(self, done: impl Fn(Vec<String>, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        let fields: Rc<Vec<Filled>> = Rc::new(
            self.fields
                .into_iter()
                .map(|f| match f {
                    Field::Text(label, value) => {
                        Filled::Text(label, cx.new(|cx| InputState::new(window, cx).default_value(value)))
                    }
                    Field::Choice(label, all, at) => Filled::Choice(label, all.into(), cx.new(|_| at)),
                })
                .collect(),
        );
        let read = {
            let fields = fields.clone();
            move |cx: &App| -> Vec<String> { fields.iter().map(|f| f.value(cx)).collect() }
        };
        let done = Rc::new(done);
        let go = {
            let (read, check) = (read.clone(), self.check.clone());
            move |window: &mut Window, cx: &mut App| {
                let values = read(cx);
                if check(&values, cx).is_err() {
                    return;
                }
                window.close_dialog(cx);
                let done = done.clone();
                window.defer(cx, move |window, cx| done(values.clone(), window, cx));
            }
        };
        let texts = || {
            fields.iter().filter_map(|f| match f {
                Filled::Text(_, input) => Some(input.clone()),
                _ => None,
            })
        };
        let events: Vec<Subscription> = texts()
            .map(|input| {
                let go = go.clone();
                window.subscribe(&input, cx, move |_, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => go(window, cx),
                    InputEvent::Change => window.refresh(),
                    _ => {}
                })
            })
            .collect();
        let events = Rc::new(events);
        let first = texts().next();
        let (title, action, check) = (self.title, self.action, self.check);
        window.open_dialog(cx, move |dialog, window, cx| {
            let _keep = events.clone();
            let go = go.clone();
            let result = check(&read(cx), cx);
            let theme = cx.theme();
            let rows = fields.iter().enumerate().map(|(i, f)| {
                let label = match f {
                    Filled::Text(label, _) | Filled::Choice(label, ..) => *label,
                };
                v_flex().gap_1().child(label).child(match f {
                    Filled::Text(_, input) => Input::new(input).aria_label(label).into_any_element(),
                    Filled::Choice(_, all, at) => {
                        let (all, at) = (all.clone(), at.clone());
                        let value = f.value(cx);
                        Button::new(("form-choice", i))
                            .outline()
                            .label(value.clone())
                            .accessibility_label(format!("{label}: {value}"))
                            .dropdown_caret(true)
                            .dropdown_menu(move |menu, _, cx| {
                                let chosen = *at.read(cx);
                                all.iter().enumerate().fold(menu, |menu, (i, name)| {
                                    let at = at.clone();
                                    menu.item(PopupMenuItem::new(name.clone()).checked(i == chosen).on_click(
                                        move |_, window, cx| {
                                            at.update(cx, |a, _| *a = i);
                                            window.refresh();
                                        },
                                    ))
                                })
                            })
                            .into_any_element()
                    }
                })
            });
            let (text, colour) = match &result {
                Ok(text) => (text.clone(), theme.muted_foreground),
                Err(text) => (text.clone(), theme.danger),
            };
            dialog
                .title(title.clone())
                // The kit would close on Enter, also when something is wrong.
                .on_ok(|_, _, _| false)
                .w(rems(32.).to_pixels(window.rem_size()))
                .child(
                    v_flex()
                        .gap_3()
                        .pt_2()
                        .pb_4()
                        .text_sm()
                        .children(rows)
                        .child(
                            div()
                                .id("form-says")
                                .test_support()
                                .role(Role::Status)
                                .aria_label(text.clone())
                                .min_h_10()
                                .text_color(colour)
                                .child(text),
                        )
                        .child(
                            h_flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("form-cancel")
                                        .label("Cancel")
                                        .on_click(|_, window, cx| window.close_dialog(cx)),
                                )
                                .child(
                                    Button::new("form-ok")
                                        .primary()
                                        .label(action)
                                        .disabled(result.is_err())
                                        .on_click(move |_, window, cx| go(window, cx)),
                                ),
                        ),
                )
        });
        if let Some(input) = first {
            input.update(cx, |s, cx| {
                s.focus(window, cx);
                let end = s.value().len();
                s.set_selected_range(0..end, cx);
            });
        }
    }
}

//! A small question that is answered with a name.

use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, Role, SharedString, Task, TestSupportExt as _, Window, div, rems};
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
            // The kit would close on Enter, also with nothing typed.
            .on_ok(|_, _, _| false)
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

type Then = Rc<dyn Fn(&mut Window, &mut App)>;

/// A line of a question that is not known yet when it opens. The work stops when the question closes.
pub struct Later {
    pub line: Entity<SharedString>,
    pub work: Rc<Task<()>>,
}

/// A question before something that cannot be taken back lightly. It starts on Cancel, or on the
/// field where the name has to be typed.
pub struct Confirm {
    title: SharedString,
    text: Vec<SharedString>,
    warning: Option<SharedString>,
    later: Option<Later>,
    code: Option<SharedString>,
    typed: Option<SharedString>,
    action: SharedString,
    cancel: SharedString,
    danger: bool,
    on_action: bool,
    other: Option<(SharedString, Then)>,
    dismissed: Option<Then>,
}

impl Confirm {
    pub fn new(title: impl Into<SharedString>, action: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            text: vec![],
            warning: None,
            later: None,
            code: None,
            typed: None,
            action: action.into(),
            cancel: "Cancel".into(),
            danger: false,
            on_action: false,
            other: None,
            dismissed: None,
        }
    }

    pub fn action(mut self, label: impl Into<SharedString>) -> Self {
        self.action = label.into();
        self
    }

    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text.push(text.into());
        self
    }

    /// What makes this more dangerous than it looks. Stands first.
    pub fn warning(mut self, text: impl Into<SharedString>) -> Self {
        self.warning = Some(text.into());
        self
    }

    /// How much it reaches, right below the warning.
    pub fn later(mut self, later: Later) -> Self {
        self.later = Some(later);
        self
    }

    /// Exactly what will run.
    pub fn code(mut self, code: impl Into<SharedString>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// Only goes on after this was typed.
    pub fn typed(mut self, name: impl Into<SharedString>) -> Self {
        self.typed = Some(name.into());
        self
    }

    pub fn cancel(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel = label.into();
        self
    }

    /// A second way to go on.
    pub fn or(mut self, label: impl Into<SharedString>, done: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.other = Some((label.into(), Rc::new(done)));
        self
    }

    /// What closing the question without an answer means, when it means more than "no".
    pub fn dismissed(mut self, done: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.dismissed = Some(Rc::new(done));
        self
    }

    /// Starts on the action instead of Cancel, where the action is the safer answer.
    pub fn start_on_action(mut self) -> Self {
        self.on_action = true;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn ask(self, done: impl Fn(&mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
        if window.has_active_dialog(cx) {
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx));
        let cancel_focus = cx.focus_handle();
        let done = Rc::new(done);
        let expected = self.typed.clone();
        let go = {
            let input = input.clone();
            move |window: &mut Window, cx: &mut App| {
                if expected
                    .as_ref()
                    .is_some_and(|e| input.read(cx).value().trim() != e.as_ref())
                {
                    return;
                }
                window.close_dialog(cx);
                let done = done.clone();
                window.defer(cx, move |window, cx| done(window, cx));
            }
        };
        let on_enter = go.clone();
        let _input = Rc::new(
            window.subscribe(&input, cx, move |_, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => on_enter(window, cx),
                // The button follows what is typed.
                InputEvent::Change => window.refresh(),
                _ => {}
            }),
        );
        let (field, handle, typed) = (input.clone(), cancel_focus.clone(), self.typed.is_some());
        window.open_dialog(cx, move |dialog, window, cx| {
            let _keep = _input.clone();
            let go = go.clone();
            let rem = window.rem_size();
            let ready = self
                .typed
                .as_ref()
                .is_none_or(|t| field.read(cx).value().trim() == t.as_ref());
            let theme = cx.theme();
            let later = self.later.as_ref().map(|l| {
                let _work = &l.work;
                l.line.read(cx).clone()
            });
            let line = |name: &'static str, text: SharedString| {
                div()
                    .id(name)
                    .test_support()
                    .role(Role::Paragraph)
                    .aria_label(text.clone())
                    .child(text)
            };
            let warned = self.warning.is_some();
            let reach = (warned || later.is_some()).then(|| {
                h_flex()
                    .gap_2()
                    .items_start()
                    .when(warned, |row| {
                        let icon = Icon::new(IconName::TriangleAlert).small().text_color(theme.danger);
                        row.child(div().pt_0p5().child(icon))
                    })
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .children(
                                self.warning
                                    .clone()
                                    .map(|w| line("confirm-warning", w).font_weight(gpui_kit::FontWeight::SEMIBOLD)),
                            )
                            .children(later.map(|l| line("confirm-reach", l))),
                    )
            });
            let lines = self.text.iter().enumerate().map(|(i, t)| {
                div()
                    .id(("confirm-text", i))
                    .test_support()
                    .role(Role::Paragraph)
                    .aria_label(t.clone())
                    .child(t.clone())
            });
            let code = self.code.as_ref().map(|c| {
                div()
                    .id("confirm-code")
                    .test_support()
                    .role(Role::Code)
                    .aria_label(c.clone())
                    .max_h(rems(14.))
                    .overflow_y_scroll()
                    .p_3()
                    .rounded(theme.radius)
                    .bg(theme.muted)
                    .font_family(theme.mono_font_family.clone())
                    .text_xs()
                    .child(c.clone())
            });
            let ask_name = self.typed.as_ref().map(|name| {
                let label = format!("Type {name} to go on");
                v_flex()
                    .gap_1()
                    .child(label.clone())
                    .child(Input::new(&field).aria_label(label))
            });
            // The kit would close on Enter, also when the name is not complete.
            let dialog = dialog.on_ok(|_, _, _| false);
            let dismissed = self.dismissed.clone();
            let on_cancel = dismissed.clone();
            let dialog = dialog.on_cancel(move |_, window, cx| {
                if let Some(done) = on_cancel.clone() {
                    window.defer(cx, move |window, cx| done(window, cx));
                }
                true
            });
            dialog.title(self.title.clone()).w(rems(34.).to_pixels(rem)).child(
                v_flex()
                    .gap_3()
                    .pt_2()
                    .pb_4()
                    .text_sm()
                    .children(reach)
                    .children(lines)
                    .children(code)
                    .children(ask_name)
                    .child(
                        h_flex()
                            .pt_1()
                            .justify_end()
                            .gap_2()
                            // Where closing means something, every answer has a button of its own.
                            .when(dismissed.is_none(), |row| {
                                row.child(
                                    Button::new("confirm-cancel")
                                        .label(self.cancel.clone())
                                        .when(!self.on_action, |b| b.track_focus(&handle))
                                        .on_click(|_, window, cx| window.close_dialog(cx)),
                                )
                            })
                            .children(self.other.clone().map(|(label, done)| {
                                Button::new("confirm-other")
                                    .label(label)
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        let done = done.clone();
                                        window.defer(cx, move |window, cx| done(window, cx));
                                    })
                            }))
                            .child(
                                Button::new("confirm-ok")
                                    .map(|b| if self.danger { b.danger() } else { b.primary() })
                                    .label(self.action.clone())
                                    .disabled(!ready)
                                    .when(self.on_action, |b| b.track_focus(&handle))
                                    .on_click(move |_, window, cx| go(window, cx)),
                            ),
                    ),
            )
        });
        match typed {
            true => input.update(cx, |s, cx| s.focus(window, cx)),
            false => cancel_focus.focus(window, cx),
        }
    }
}

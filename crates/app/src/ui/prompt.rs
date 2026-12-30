//! A small question that is answered with a name.

use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::dialog::{self, Frame as _};
use crate::ui::facts::{Fact, Facts};
use crate::ui::files::{FileLine, Look, Stills, file_grid, file_list, file_picture};
use crate::ui::note::Note;
use crate::ui::roles::roles;
use crate::ui::tokens::width;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, ElementId, Entity, Role, SharedString, Task, TestSupportExt as _, Window, div, rems};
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
    window.open_dialog(cx, move |dialog, window, cx| {
        let _keep = _enter.clone();
        let give = give.clone();
        let answers = dialog::buttons(
            dialog::cancel("prompt-cancel"),
            [Button::new("prompt-ok")
                .primary()
                .label(action)
                .on_click(move |_, window, cx| give(window, cx))],
        );
        dialog
            .titled(title.clone(), width::PROMPT, window, cx)
            .child(dialog::body().child(dialog::field(label, Input::new(&field).in_form().aria_label(label))))
            .answers(answers, cx)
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
    facts: Facts,
    files: Vec<FileLine>,
    /// Of all files, also of those that `files` leaves out.
    count: usize,
    stills: Option<Entity<Stills>>,
    code: Option<SharedString>,
    /// The code is all there is to read, so it gets more room.
    long: bool,
    typed: Option<SharedString>,
    action: SharedString,
    cancel: SharedString,
    danger: bool,
    offer: Option<(SharedString, SharedString, Then)>,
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
            facts: Facts::default(),
            files: vec![],
            count: 0,
            stills: None,
            code: None,
            long: false,
            typed: None,
            action: action.into(),
            cancel: "Cancel".into(),
            danger: false,
            offer: None,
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

    /// What it is about: where, how large, what stands there now.
    pub fn fact(mut self, name: impl Into<SharedString>, fact: impl Into<Fact>) -> Self {
        self.facts = self.facts.fact(name, fact);
        self
    }

    /// The files it is about, `count` with those that are left out. A single one is named in the
    /// title, so only its picture is shown.
    pub fn files(mut self, files: Vec<FileLine>, count: usize) -> Self {
        (self.files, self.count) = (files, count);
        self
    }

    /// What the files look like. They are shown as pictures then, not as a list.
    pub fn stills(mut self, stills: Entity<Stills>) -> Self {
        self.stills = Some(stills);
        self
    }

    /// How much it reaches, the first of the facts.
    pub fn later(mut self, later: Later) -> Self {
        self.later = Some(later);
        self
    }

    /// Exactly what will run.
    pub fn code(mut self, code: impl Into<SharedString>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// Text to read through before going on, shown whole.
    pub fn read(mut self, text: impl Into<SharedString>) -> Self {
        self.long = true;
        self.code(text)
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

    /// Something that makes this safer, which can be done first. The question closes for it.
    pub fn offer(
        mut self,
        hint: impl Into<SharedString>,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.offer = Some((hint.into(), label.into(), Rc::new(run)));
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

            let ready = self
                .typed
                .as_ref()
                .is_none_or(|t| field.read(cx).value().trim() == t.as_ref());

            let facts = match &self.later {
                Some(later) => {
                    let _work = &later.work;
                    self.facts.clone().first("Reaches", Fact::Later(later.line.clone()))
                }
                None => self.facts.clone(),
            };
            let quiet = roles(cx).quiet;
            let stills = self.stills.as_ref().map(|s| s.read(cx)).filter(|s| s.any());
            let (one, all) = (self.files.len() == 1, self.count);
            let picture = match (stills.and_then(|s| s.all().first()), self.files.first()) {
                (Some(look), Some(file)) if one && !matches!(look, Look::Icon) => {
                    Some(file_picture("confirm-picture", file, look, cx))
                }
                _ => None,
            };
            let several = (self.files.len() > 1).then(|| match stills {
                Some(stills) => file_grid("confirm-files", &self.files, all, stills, cx).into_any_element(),
                None => file_list("confirm-files", &self.files, all, cx).into_any_element(),
            });
            let line = |name: ElementId, text: SharedString| {
                div()
                    .id(name)
                    .test_support()
                    .role(Role::Paragraph)
                    .aria_label(text.clone())
                    .text_color(quiet)
                    .child(text)
            };
            let warning = self
                .warning
                .clone()
                .map(|w| Note::new("confirm-warning", Tone::Danger, w));
            let offer = self.offer.clone().map(|(hint, label, run)| {
                let go = Button::new("confirm-offer").fitted().outline().label(label);
                Note::new("confirm-hint", Tone::Warning, hint).button(go.on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    let run = run.clone();
                    window.defer(cx, move |window, cx| run(window, cx));
                }))
            });
            let lines = self
                .text
                .iter()
                .enumerate()
                .map(|(i, t)| line(("confirm-text", i).into(), t.clone()));
            let long = self.long;
            let code = self
                .code
                .clone()
                .map(|c| dialog::code("confirm-code", c, rems(if long { 20. } else { 14. })));
            let ask_name = self.typed.as_ref().map(|name| {
                let label = format!("Type {name} to go on");
                dialog::field(label.clone(), Input::new(&field).in_form().aria_label(label))
            });
            let dialog = dialog.titled(self.title.clone(), width::DIALOG, window, cx);
            let dismissed = self.dismissed.clone();
            let on_cancel = dismissed.clone();
            let dialog = dialog.on_cancel(move |_, window, cx| {
                if let Some(done) = on_cancel.clone() {
                    window.defer(cx, move |window, cx| done(window, cx));
                }
                true
            });
            // Where closing means something, every answer has a button of its own.
            let back = dismissed.is_none().then(|| {
                Button::new("confirm-cancel")
                    .label(self.cancel.clone())
                    .when(!self.on_action, |b| b.track_focus(&handle))
                    .on_click(|_, window, cx| window.close_dialog(cx))
            });
            let other = self.other.clone().map(|(label, done)| {
                Button::new("confirm-other")
                    .label(label)
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        let done = done.clone();
                        window.defer(cx, move |window, cx| done(window, cx));
                    })
            });
            let ok = Button::new("confirm-ok")
                .map(|b| if self.danger { b.danger() } else { b.primary() })
                .label(self.action.clone())
                .disabled(!ready)
                .when(self.on_action, |b| b.track_focus(&handle))
                .on_click(move |_, window, cx| go(window, cx));
            dialog
                .child(
                    dialog::body()
                        .children(warning)
                        .children(offer)
                        .children(picture)
                        .children(lines)
                        .when(!facts.is_empty(), |b| b.child(facts))
                        .children(several)
                        .children(code)
                        .children(ask_name),
                )
                .answers(dialog::buttons(back, other.into_iter().chain([ok])), cx)
        });
        match typed {
            true => input.update(cx, |s, cx| s.focus(window, cx)),
            false => cancel_focus.focus(window, cx),
        }
    }
}

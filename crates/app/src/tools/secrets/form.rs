//! The forms for a new version and a new secret. A value lives only in its form until it is sent: the
//! form is dropped when it closes, and the question after it never says the value.

use crate::shell::questions;
use crate::state::AppState;
use crate::ui::controls::{Fitted as _, Tone};
use crate::ui::dialog::{self, Frame as _};
use crate::ui::disk;
use crate::ui::keys;
use crate::ui::passing;
use crate::ui::prompt::Confirm;
use crate::ui::tokens::width;
use cloud_core::format::bytes;
use cloud_core::secrets::{LARGEST, Value, name_refused};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Copy, Cut, Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, SharedString, Task, Window, div};
use std::io::Read as _;
use std::path::PathBuf;
use std::rc::Rc;

/// What a form hands on once it was agreed to.
pub type SendValue = Rc<dyn Fn(Value, &mut Window, &mut App)>;
pub type SendSecret = Rc<dyn Fn(String, Vec<String>, &mut Window, &mut App)>;

/// What goes into the new version: what was typed, or a file.
struct ValueForm {
    text: Entity<TextareaState>,
    /// The name of the chosen file and what it holds.
    file: Option<(SharedString, Value)>,
    problem: Option<SharedString>,
    reading: Option<Task<()>>,
}

impl ValueForm {
    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = disk::pick(true, false, false, "Use this file", cx);
        self.reading = Some(cx.spawn_in(window, async move |form, cx| {
            let Some(path) = picked.await.and_then(|p| p.into_iter().next()) else {
                return;
            };
            let read = cx.background_spawn(async move { read(path) }).await;
            form.update(cx, |form, cx| {
                match read {
                    Ok(file) => (form.file, form.problem) = (Some(file), None),
                    Err(problem) => form.problem = Some(problem),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// The value to send, or nothing when it can't be sent.
    fn value(&mut self, cx: &mut Context<Self>) -> Option<Value> {
        let value = match &self.file {
            Some((_, value)) => value.clone(),
            None => Value::new(self.text.read(cx).value().as_bytes().to_vec()),
        };
        self.problem = value.refused().map(Into::into);
        cx.notify();
        self.problem.is_none().then_some(value)
    }
}

/// The name and value of a file. No more is read than a secret can hold.
fn read(path: PathBuf) -> Result<(SharedString, Value), SharedString> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut held = vec![];
    std::fs::File::open(&path)
        .and_then(|file| file.take(LARGEST as u64 + 1).read_to_end(&mut held))
        .map_err(|e| SharedString::from(format!("{name} could not be read: {e}")))?;
    let value = Value::new(held);
    match value.refused() {
        Some(problem) => Err(format!("{name}: {problem}").into()),
        None => Ok((name.into(), value)),
    }
}

impl ValueForm {
    /// What is selected is a secret value: it goes where no copy of it is kept.
    ///
    /// The field copies or cuts as always, and this takes over what it put on the clipboard.
    fn taken(&mut self, cx: &mut Context<Self>) {
        let held = |cx: &App| cx.read_from_clipboard().and_then(|c| c.text());
        let before = held(cx);
        let selected = !self.text.read(cx).selected_value().is_empty();
        // Once the field has written: it copies every selection, and tells of only one.
        cx.defer(move |cx| {
            let written = held(cx).filter(|t| !t.is_empty() && (selected || before.as_ref() != Some(t)));
            if let Some(value) = written {
                passing::copy_secret(value, "what you selected", cx);
            }
        });
    }
}

impl Render for ValueForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let source = match &self.file {
            Some((name, value)) => {
                let what = format!("From {name}, {}", bytes(value.bytes().len() as u64));
                let back = Button::new("value-type").fitted().outline().label("Type it instead");
                dialog::body()
                    .child(dialog::says("value-file-name", Tone::Quiet, what, cx))
                    .child(back.on_click(cx.listener(|form, _, _, cx| {
                        form.file = None;
                        cx.notify();
                    })))
            }
            None => {
                let field = Textarea::new(&self.text).aria_label("Value");
                let file = Button::new("value-file").fitted().outline().label("Choose a file…");
                dialog::body()
                    .capture_action(cx.listener(|form, _: &Copy, _, cx| form.taken(cx)))
                    .capture_action(cx.listener(|form, _: &Cut, _, cx| form.taken(cx)))
                    .child(dialog::field("Value", field))
                    .child(file.on_click(cx.listener(|form, _, window, cx| form.choose(window, cx))))
            }
        };
        let problem = self.problem.clone();
        source.children(problem.map(|p| dialog::says("value-problem", Tone::Danger, p, cx)))
    }
}

/// True when a change may be made. A read-only project is asked about first, and then `again` runs.
fn free(project: &str, again: impl Fn(&mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) -> bool {
    !window.has_active_dialog(cx) && questions::may_change(project, again, window, cx)
}

fn production(question: Confirm, project: &str, cx: &App) -> Confirm {
    match AppState::settings(cx).is_production(project) {
        true => question.warning("This is a production project."),
        false => question,
    }
}

/// Asks for a value, then whether to add it to the secret.
pub fn add(project: String, secret: String, send: SendValue, window: &mut Window, cx: &mut App) {
    let again = {
        let (project, secret, send) = (project.clone(), secret.clone(), send.clone());
        move |window: &mut Window, cx: &mut App| add(project.clone(), secret.clone(), send.clone(), window, cx)
    };
    if !free(&project, again, window, cx) {
        return;
    }
    let text = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8));
    let form = cx.new(|cx| {
        // What was said of the old text is not said of the new one.
        cx.subscribe(&text, |form: &mut ValueForm, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                form.problem = None;
                cx.notify();
            }
        })
        .detach();
        ValueForm {
            text: text.clone(),
            file: None,
            problem: None,
            reading: None,
        }
    });
    let title: SharedString = format!("New version of {secret}").into();
    let go = {
        let form = form.clone();
        move |window: &mut Window, cx: &mut App| {
            let Some(value) = form.update(cx, |f, cx| f.value(cx)) else {
                return;
            };
            window.close_dialog(cx);
            let (project, secret, send) = (project.clone(), secret.clone(), send.clone());
            window.defer(cx, move |window, cx| {
                let question = Confirm::new(format!("Add a version to {secret}?"), "Add version")
                    .text("Programs that read “latest” get this value from now on.");
                let send = move |window: &mut Window, cx: &mut App| send(value.clone(), window, cx);
                production(question, &project, cx).ask(send, window, cx);
            });
        }
    };
    let go = Rc::new(go);
    // A plain Return is a new line of the value.
    let on_enter = Rc::new({
        let go = go.clone();
        window.subscribe(&text, cx, move |_, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { secondary: true, .. }) {
                go(window, cx);
            }
        })
    });
    window.open_dialog(cx, move |dialog, window, cx| {
        let _keep = on_enter.clone();
        let go = go.clone();
        let next = Button::new("prompt-ok").primary().label("Continue");
        let next = next.children(keys::shown_on_primary("cmd-enter"));
        let answers = dialog::buttons(
            dialog::cancel("prompt-cancel"),
            [next.on_click(move |_, window, cx| go(window, cx))],
        );
        dialog
            .titled(title.clone(), width::DIALOG, window, cx)
            .child(div().child(form.clone()))
            .answers(answers, cx)
    });
    text.update(cx, |s, cx| s.focus(window, cx));
}

/// `europe-west1, europe-west4` as a list. Empty is where Google chooses.
fn locations(text: &str) -> Vec<String> {
    let all = text.split([',', ' ']).filter(|l| !l.is_empty());
    all.map(str::to_lowercase).collect()
}

struct NameForm {
    name: Entity<InputState>,
    places: Entity<InputState>,
    problem: Option<&'static str>,
}

impl Render for NameForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = Input::new(&self.name).in_form().aria_label("Name");
        let places = Input::new(&self.places).in_form().aria_label("Locations");
        dialog::body()
            .child(dialog::field("Name", name))
            .child(dialog::field("Locations", places))
            .children(self.problem.map(|p| dialog::says("name-problem", Tone::Danger, p, cx)))
    }
}

/// Asks for a name and where to store it, then whether to create the secret.
pub fn create(project: String, send: SendSecret, window: &mut Window, cx: &mut App) {
    let again = {
        let (project, send) = (project.clone(), send.clone());
        move |window: &mut Window, cx: &mut App| create(project.clone(), send.clone(), window, cx)
    };
    if !free(&project, again, window, cx) {
        return;
    }
    let name = cx.new(|cx| InputState::new(window, cx));
    let places = cx.new(|cx| InputState::new(window, cx).placeholder("Empty: Google chooses"));
    let form = cx.new(|cx| {
        cx.subscribe(&name, |form: &mut NameForm, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                form.problem = None;
                cx.notify();
            }
        })
        .detach();
        NameForm {
            name: name.clone(),
            places: places.clone(),
            problem: None,
        }
    });
    let go = {
        let form = form.clone();
        move |window: &mut Window, cx: &mut App| {
            let (name, places) = {
                let form = form.read(cx);
                (form.name.read(cx).value(), form.places.read(cx).value())
            };
            let name = name.trim().to_string();
            if let Some(problem) = name_refused(&name) {
                form.update(cx, |f, cx| {
                    f.problem = Some(problem);
                    cx.notify();
                });
                return;
            }
            let places = locations(&places);
            window.close_dialog(cx);
            let (project, send) = (project.clone(), send.clone());
            window.defer(cx, move |window, cx| {
                let stored = match places.is_empty() {
                    true => "Automatic".to_string(),
                    false => places.join(", "),
                };
                let question = Confirm::new(format!("Create {name}?"), "Create secret")
                    .text("The name and where it is stored cannot be changed later.")
                    .fact("Stored in", stored);
                let send = move |window: &mut Window, cx: &mut App| send(name.clone(), places.clone(), window, cx);
                production(question, &project, cx).ask(send, window, cx);
            });
        }
    };
    let go = Rc::new(go);
    let enter = |field: &Entity<InputState>, window: &mut Window, cx: &mut App| {
        let go = go.clone();
        window.subscribe(field, cx, move |_, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                go(window, cx);
            }
        })
    };
    let on_enter = Rc::new([enter(&name, window, cx), enter(&places, window, cx)]);
    window.open_dialog(cx, move |dialog, window, cx| {
        let _keep = on_enter.clone();
        let go = go.clone();
        let next = Button::new("prompt-ok").primary().label("Continue");
        let answers = dialog::buttons(
            dialog::cancel("prompt-cancel"),
            [next.on_click(move |_, window, cx| go(window, cx))],
        );
        dialog
            .titled("New secret", width::DIALOG, window, cx)
            .child(div().child(form.clone()))
            .answers(answers, cx)
    });
    name.update(cx, |s, cx| s.focus(window, cx));
}

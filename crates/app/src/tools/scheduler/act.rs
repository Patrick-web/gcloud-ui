//! Run, pause and resume: the buttons, the question before each, and what came of it. Every change
//! this tool makes is sent from here.

use super::catalog::Catalog;
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::prompt::Confirm;
use crate::ui::tokens::TextStyle as _;
use crate::ui::{self, notice};
use cloud_core::scheduling::{Job, Queue, State, Task, Verb};
use cloud_core::{CloudError, ErrorKind, denied};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Role, SharedString, TestSupportExt as _, Window, div};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    Job,
    Queue,
    Task,
}

/// One change to one thing.
#[derive(Debug, Clone)]
pub struct Action {
    pub thing: Thing,
    pub verb: Verb,
    pub name: String,
    /// The full name that the API takes.
    pub resource: String,
}

impl Action {
    pub fn new(thing: Thing, verb: Verb, name: &str, resource: &str) -> Self {
        Self {
            thing,
            verb,
            name: name.into(),
            resource: resource.into(),
        }
    }

    pub fn label(&self) -> &'static str {
        match (self.thing, self.verb) {
            (_, Verb::Run) => "Run now",
            (Thing::Queue, Verb::Pause) => "Pause queue",
            (Thing::Queue, Verb::Resume) => "Resume queue",
            (_, Verb::Pause) => "Pause",
            (_, Verb::Resume) => "Resume",
        }
    }

    /// The title of the question, its button, and what will happen.
    fn words(&self) -> (String, &'static str, &'static str) {
        let name = &self.name;
        match (self.thing, self.verb) {
            (Thing::Task, _) => (
                format!("Run {name} now?"),
                "Run task",
                "It sends this task straight away, even if the queue is paused. If it succeeds, the task is gone.",
            ),
            (Thing::Job, Verb::Run) => (
                format!("Run {name} now?"),
                "Run now",
                "It sends the request once, straight away. The schedule does not change.",
            ),
            (Thing::Job, Verb::Pause) => (
                format!("Pause {name}?"),
                "Pause job",
                "No runs until someone resumes it. Runs that are missed are not made up.",
            ),
            (Thing::Job, Verb::Resume) => (
                format!("Resume {name}?"),
                "Resume job",
                "It runs again at its next scheduled time.",
            ),
            (Thing::Queue, Verb::Resume) => (
                format!("Resume the queue {name}?"),
                "Resume queue",
                "The waiting tasks are sent, up to the rate of the queue.",
            ),
            (Thing::Queue, _) => (
                format!("Pause the queue {name}?"),
                "Pause queue",
                "New tasks are still accepted and wait. Nothing is sent until someone resumes it.",
            ),
        }
    }

    /// What was done, as in "Paused nightly".
    fn done(&self) -> &'static str {
        match (self.thing, self.verb) {
            (Thing::Task, Verb::Run) => "Sent",
            (_, Verb::Run) => "Started",
            (_, Verb::Pause) => "Paused",
            (_, Verb::Resume) => "Resumed",
        }
    }

    /// What to say of a failure.
    fn failed(&self, e: &CloudError) -> String {
        let name = &self.name;
        if e.may_have_happened() {
            let done = self.done().to_lowercase();
            return format!(
                "The answer was lost. {name} may or may not have been {done}. Look at it before you try again."
            );
        }
        match &e.kind {
            ErrorKind::NotFound => format!("{name} is gone. It may have run or been deleted."),
            ErrorKind::PermissionDenied {
                permission: Some(p), ..
            } => {
                let role = denied::role(&[p.as_str()]);
                let role = role.map_or_else(String::new, |(id, title)| format!(" {title} ({id}) gives it."));
                format!(
                    "Could not {} {name}. You need the permission {p}.{role}",
                    self.verb.word()
                )
            }
            _ => format!("Could not {} {name}. {}", self.verb.word(), e.explanation()),
        }
    }
}

/// Asks, and sends it on a yes. A read-only project is asked about first.
pub fn ask(action: Action, catalog: Entity<Catalog>, window: &mut Window, cx: &mut App) {
    let project = catalog.read(cx).project().to_string();
    let again = {
        let (action, catalog) = (action.clone(), catalog.clone());
        move |window: &mut Window, cx: &mut App| ask(action.clone(), catalog.clone(), window, cx)
    };
    if !questions::may_change(&project, again, window, cx) {
        return;
    }
    let (title, button, effect) = action.words();
    let mut question = Confirm::new(title, button).text(effect);
    if AppState::settings(cx).is_production(&project) {
        question = question.warning("This is a production project.").typed(project);
    }
    let send = move |window: &mut Window, cx: &mut App| {
        let action = action.clone();
        catalog.update(cx, |c, cx| c.send(action, window, cx));
    };
    question.ask(send, window, cx);
}

impl Catalog {
    /// Sends a change once, says what came of it, and reads again what it may have changed.
    fn send(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if !self.sending.insert(action.resource.clone()) {
            return;
        }
        cx.notify();
        let about: SharedString = action.resource.clone().into();
        let sending = format!("Asking Google to {} {}…", action.verb.word(), action.name);
        notice::working(about.clone(), sending, window, cx);
        let cloud = AppState::cloud(cx);
        let (project, resource, verb, thing) = (
            self.project().to_string(),
            action.resource.clone(),
            action.verb,
            action.thing,
        );
        let call = AppState::cloud(cx).runtime.run(async move {
            match thing {
                Thing::Job => cloud.scheduler.act(&project, &resource, verb).await,
                Thing::Queue | Thing::Task => cloud.tasks.act(&project, &resource, verb).await,
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.sending.remove(&action.resource);
                cx.notify();
                // After a refusal nothing has changed, so nothing is read again.
                let reread = match &result {
                    Ok(()) => {
                        notice::done_about(about, format!("{} {}", action.done(), action.name), window, cx);
                        true
                    }
                    Err(e) if e.may_have_happened() => {
                        notice::important_about(about, action.failed(e), window, cx);
                        true
                    }
                    Err(e) => {
                        notice::failed_about(about, action.failed(e), window, cx);
                        e.kind == ErrorKind::NotFound
                    }
                };
                if reread {
                    this.changed(action.thing, cx);
                }
            })
            .ok();
        })
        .detach();
    }
}

/// What can be done with a job now, each with the id of its button. A job that Google switched off
/// can't be run or paused.
pub fn of_job(job: &Job) -> Vec<(&'static str, Action)> {
    let verbs: &[(&'static str, Verb)] = match job.state {
        State::Paused => &[("job-run", Verb::Run), ("job-resume", Verb::Resume)],
        State::Disabled => &[],
        _ => &[("job-run", Verb::Run), ("job-pause", Verb::Pause)],
    };
    let of = |verb| Action::new(Thing::Job, verb, &job.id, &job.resource);
    verbs.iter().map(|(id, verb)| (*id, of(*verb))).collect()
}

/// Pause or resume, whichever the queue can take now.
pub fn of_queue(queue: &Queue) -> (&'static str, Action) {
    let (id, verb) = match queue.state {
        State::Paused => ("queue-resume", Verb::Resume),
        _ => ("queue-pause", Verb::Pause),
    };
    (id, Action::new(Thing::Queue, verb, &queue.id, &queue.resource))
}

pub fn of_task(task: &Task) -> Action {
    Action::new(Thing::Task, Verb::Run, &task.id, &task.resource)
}

/// The button of one change. Off while the project is read-only or the change is on its way.
pub fn button(id: &'static str, action: Action, catalog: &Entity<Catalog>, cx: &App) -> Button {
    let now = catalog.read(cx);
    let off = !AppState::can_edit(cx, now.project()) || now.sending.contains(&action.resource);
    let catalog = catalog.clone();
    Button::new(id)
        .fitted()
        .label(action.label())
        .disabled(off)
        .when(action.verb == Verb::Run, |b| b.primary())
        .on_click(move |_, window, cx| ask(action.clone(), catalog.clone(), window, cx))
}

/// Why the buttons are off, when the project is read-only.
pub fn why_not(catalog: &Entity<Catalog>, cx: &App) -> Option<impl IntoElement + use<>> {
    if AppState::can_edit(cx, catalog.read(cx).project()) {
        return None;
    }
    let words: SharedString = "Read-only. Switch editing on to run or pause.".into();
    Some(
        div()
            .id("scheduler-read-only")
            .test_support()
            .role(Role::Status)
            .aria_label(words.clone())
            .text_label()
            .text_color(ui::roles::roles(cx).quiet)
            .child(words),
    )
}

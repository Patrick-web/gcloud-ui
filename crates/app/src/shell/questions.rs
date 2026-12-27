//! Questions the shell asks before something becomes less safe. None starts on the answer that makes it so.

use crate::state::AppState;
use crate::ui::prompt::Confirm;
use cloud_core::projects::looks_like_production;
use gpui_kit::{App, Window};
use std::rc::Rc;

/// What was asked for, once editing is on.
type Then = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn switch_editing_on(project: String, name: String, window: &mut Window, cx: &mut App) {
    ask_for_editing(project, name, None, Rc::new(|_, _| {}), window, cx);
}

/// True when the project may be changed. Otherwise asks to switch editing on, and then does `again`.
pub fn may_change(
    project: &str,
    again: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if AppState::can_edit(cx, project) {
        return true;
    }
    ask_for_editing(project.into(), project.into(), None, Rc::new(again), window, cx);
    false
}

/// The same for statements that `again` runs at once. The question shows them, and says so.
pub fn may_run(
    project: &str,
    statements: Vec<String>,
    again: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if AppState::can_edit(cx, project) {
        return true;
    }
    ask_for_editing(
        project.into(),
        project.into(),
        Some(statements),
        Rc::new(again),
        window,
        cx,
    );
    false
}

fn ask_for_editing(
    project: String,
    name: String,
    runs: Option<Vec<String>>,
    then: Then,
    window: &mut Window,
    cx: &mut App,
) {
    let production = AppState::settings(cx).is_production(&project);
    let action = match &runs {
        Some(all) if all.len() > 1 => format!("Switch on and run {} statements", all.len()),
        Some(_) => "Switch on and run".into(),
        None => "Switch editing on".into(),
    };
    let mut question = Confirm::new(format!("Switch editing on for {project}?"), action);
    if production {
        question = question.warning("This is a production project.").danger();
    }
    let then_what = match &runs {
        Some(all) => {
            let these = match all.len() {
                1 => "The statement below runs".to_string(),
                n => format!("These {n} statements run"),
            };
            format!("{these} right after, in a transaction: nothing is saved until you commit.")
        }
        None if production => {
            "Every change still shows what it will do first, and deleting asks you to type the name.".into()
        }
        None => "Every change still shows what it will do first.".into(),
    };
    question = question.text(format!("{then_what} Editing switches off when you quit."));
    if let Some(all) = &runs {
        question = question.code(all.join(";\n\n"));
    }
    if !production && looks_like_production(&name, &project) {
        let (project, then) = (project.clone(), then.clone());
        question = question.offer(
            "This looks like a production project, but it is not marked as one.",
            "Mark as production",
            move |window, cx| {
                mark_as_production(&project, cx);
                // A new question, so that it starts on Cancel again.
                ask_for_editing(project.clone(), name.clone(), runs.clone(), then.clone(), window, cx);
            },
        );
    }
    question.ask(
        move |window, cx| {
            AppState::set_editing(cx, &project, true);
            then(window, cx);
        },
        window,
        cx,
    );
}

/// Editing that was switched on under the weaker question does not carry over.
pub fn mark_as_production(project: &str, cx: &mut App) {
    AppState::set_editing(cx, project, false);
    AppState::edit_settings(cx, |s| s.set_production(project, true));
}

/// `then` comes after the mark is gone.
pub fn remove_production_mark(
    project: String,
    then: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    Confirm::new(format!("Remove the production mark from {project}?"), "Remove the mark")
        .text("The red title bar goes, and deleting no longer asks you to type the name. Editing is switched off.")
        .danger()
        .ask(
            move |window, cx| {
                AppState::set_editing(cx, &project, false);
                AppState::edit_settings(cx, |s| s.set_production(&project, false));
                then(window, cx);
            },
            window,
            cx,
        );
}

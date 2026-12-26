//! Questions the shell asks before something becomes less safe. None starts on the answer that makes it so.

use crate::state::AppState;
use crate::ui::controls::Tone;
use crate::ui::dialog;
use crate::ui::note::Note;
use cloud_core::projects::looks_like_production;
use gpui_kit::component::button::{Button, ButtonVariant};
use gpui_kit::component::dialog::AlertDialog;
use gpui_kit::component::{Sizable as _, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, FocusHandle, Rems, Window, rems};
use std::cell::RefCell;
use std::rc::Rc;

/// Of the statements that will run. More of them scroll.
const SOME_LINES: Rems = rems(9.);

/// Knows whether a question was only just opened. Until one of its buttons has the keyboard, Enter
/// reaches the question as a whole, which the kit takes as yes.
#[derive(Clone, Default)]
pub struct Opening(Rc<RefCell<Option<FocusHandle>>>);

impl Opening {
    /// Call first in `on_ok`: an answer that came before anybody could read the question is none.
    pub fn unread(&self, window: &Window) -> bool {
        self.0.borrow().as_ref().is_none_or(|whole| whole.is_focused(window))
    }
}

/// Opens a question that only a button can answer with yes.
pub fn ask(
    window: &mut Window,
    cx: &mut App,
    build: impl Fn(AlertDialog, &Opening, &mut Window, &mut App) -> AlertDialog + 'static,
) {
    let opening = Opening::default();
    let given = opening.clone();
    window.open_alert_dialog(cx, move |dialog, window, cx| build(dialog, &given, window, cx));
    *opening.0.borrow_mut() = window.focused(cx);
}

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
    ask(window, cx, move |dialog, opening, _, cx| {
        let opening = opening.clone();
        let production = AppState::settings(cx).is_production(&project);
        let suggest = !production && looks_like_production(&name, &project);
        let runs = runs.clone();
        let first = if production {
            "This is a production project. "
        } else {
            ""
        };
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
        let text = format!("{first}{then_what} Editing switches off when you quit.");
        let (target, marked, marked_name) = (project.clone(), project.clone(), name.clone());
        let (then, marked_then) = (then.clone(), then.clone());
        dialog
            .confirm()
            .title(format!("Switch editing on for {project}?"))
            .description(text)
            .ok_text(match &runs {
                Some(all) if all.len() > 1 => format!("Switch on and run {} statements", all.len()),
                Some(_) => "Switch on and run".into(),
                None => "Switch editing on".into(),
            })
            .when(production, |d| d.ok_variant(ButtonVariant::Danger))
            .when_some(runs.clone(), |d, all| {
                d.child(dialog::code("runs-then", all.join(";\n\n"), SOME_LINES))
            })
            .when(suggest, |d| {
                let hint = "This looks like a production project, but it is not marked as one.";
                d.child(
                    Note::new("suggest-production", Tone::Warning, hint).button(
                        // After the answers, or the question would start on it.
                        Button::new("mark-first")
                            .tab_index(1)
                            .small()
                            .outline()
                            .label("Mark as production")
                            .on_click(move |_, window, cx| {
                                mark_as_production(&marked, cx);
                                // A new question, so that it starts on Cancel again.
                                window.close_dialog(cx);
                                let (project, name, runs, then) =
                                    (marked.clone(), marked_name.clone(), runs.clone(), marked_then.clone());
                                window.defer(cx, move |window, cx| {
                                    ask_for_editing(project, name, runs, then, window, cx)
                                });
                            }),
                    ),
                )
            })
            .on_ok(move |_, window, cx| {
                if opening.unread(window) {
                    return false;
                }
                AppState::set_editing(cx, &target, true);
                let then = then.clone();
                window.defer(cx, move |window, cx| then(window, cx));
                true
            })
    });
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
    let then: Then = Rc::new(then);
    ask(window, cx, move |dialog, opening, _, _| {
        let opening = opening.clone();
        let (target, then) = (project.clone(), then.clone());
        dialog
            .confirm()
            .title(format!("Remove the production mark from {project}?"))
            .description(
                "The red title bar goes, and deleting no longer asks you to type the name. Editing is switched off.",
            )
            .ok_text("Remove the mark")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, window, cx| {
                if opening.unread(window) {
                    return false;
                }
                AppState::set_editing(cx, &target, false);
                AppState::edit_settings(cx, |s| s.set_production(&target, false));
                let then = then.clone();
                window.defer(cx, move |window, cx| then(window, cx));
                true
            })
    });
}

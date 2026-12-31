//! Learn: the list of courses, and one lesson a step at a time. It reads nothing from the cloud.

use super::actions::{LearnBack, LearnLeave, LearnNext, LearnReplay};
use crate::state::AppState;
use crate::ui::board::{Board, Bubble};
use crate::ui::controls::{Fitted as _, icon_button};
use crate::ui::facts::Facts;
use crate::ui::page::{Page, Section, Setting};
use crate::ui::story;
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::learn::{GoesOn, Lesson, Script, scripts, speaker_box};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, FocusHandle, Focusable, Rems, Role, SharedString, TestSupportExt as _, Window, div, rems,
};

/// As high as three choices and their answer.
const ANSWER: Rems = rems(5.5);
/// As high as the line of a question, so that the picture does not jump.
const QUESTION: Rems = rems(4.);

pub struct Learn {
    /// The open lesson. Without one, the list of courses.
    lesson: Option<Lesson>,
    /// How often the move on show has been played again.
    played: usize,
    focus: FocusHandle,
    /// Back goes away on the first step, and the keyboard must not go with it.
    back: FocusHandle,
}

/// The board of a step, with its speaker's bubble.
pub fn board(id: &'static str, lesson: &Lesson, played: usize) -> Board {
    let items = lesson.items();
    let lit = items_ids(lesson)
        .into_iter()
        .filter_map(|id| lesson.lit(&id).map(|late| (id, late)))
        .collect();
    let bubble = lesson.now().filter(|m| !m.by.is_empty()).map(|m| Bubble {
        by: m.by.clone(),
        name: match m.called.as_str() {
            "" => speaker_box(&items, &m.by).map_or_else(String::new, |(_, name)| name.to_string()),
            called => called.to_string(),
        },
        say: &m.say,
    });
    Board::new(id, items)
        .lit(lit)
        .says(bubble)
        .turn(format!("{}-{}-{played}", lesson.step(), lesson.beat()))
}

/// The names in the move that can take colour.
fn items_ids(lesson: &Lesson) -> Vec<String> {
    let (lit, late) = match lesson.now() {
        Some(now) => (now.lit.clone(), now.late.clone()),
        None => (lesson.still_lit().to_vec(), vec![]),
    };
    lit.into_iter().chain(late).collect()
}

fn is_drawn_on_a_board(script: &Script) -> bool {
    !script.pieces.is_empty()
}

impl Learn {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            lesson: None,
            played: 0,
            focus: cx.focus_handle(),
            back: cx.focus_handle(),
        }
    }

    fn start(&mut self, script: &'static Script, window: &mut Window, cx: &mut Context<Self>) {
        let step = AppState::settings(cx).lesson_step(&script.id);
        self.lesson = Some(Lesson::new(script, step));
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Changes the lesson, and remembers the step it is on.
    fn change(&mut self, what: impl FnOnce(&mut Lesson), window: &mut Window, cx: &mut Context<Self>) {
        let Some(lesson) = &mut self.lesson else { return };
        what(lesson);
        let (id, step, first) = (
            &lesson.script().id,
            lesson.step(),
            lesson.step() == 0 && lesson.beat() == 0,
        );
        AppState::edit_settings(cx, |s| s.set_lesson_step(id, step));
        // A pressed button keeps the keyboard, unless it is gone on this step.
        if first && self.back.is_focused(window) {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// By the arrows, or by a button that goes away: the keyboard goes to the lesson.
    fn step_from_the_page(&mut self, what: fn(&mut Lesson), window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.change(what, window, cx);
    }

    fn replay(&mut self, cx: &mut Context<Self>) {
        self.played += 1;
        cx.notify();
    }

    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lesson = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn courses(&self, cx: &mut Context<Self>) -> AnyElement {
        let courses = scripts().iter().enumerate().map(|(i, script)| {
            let of = script.steps.len();
            let step = AppState::settings(cx).lesson_step(&script.id);
            let progress = Lesson::progress(step, of);
            let done = step + 1 >= of;
            let word = match step {
                0 => "Start",
                _ if done => "Read again",
                _ => "Go on",
            };
            let open = Button::new(crate::ui::id(format!("learn-lesson-{}", i + 1)))
                .fitted()
                // Once done, reading it again is nothing to push.
                .map(|b| match done {
                    true => b.outline().icon(IconName::CircleCheck),
                    false if i == 0 => b.primary(),
                    // One button of the page stands out.
                    false => b.outline(),
                })
                .label(word)
                .accessibility_label(format!("{}. {progress}", script.title))
                .on_click(cx.listener(move |this, _, window, cx| this.start(script, window, cx)));
            let about = format!("{of} steps, about {} minutes. {progress}", script.minutes);
            Section::new(script.course.as_str())
                .about(script.about.as_str())
                .child(Setting::new(script.title.as_str(), about, open))
        });
        Page::new("learn", "Learn")
            .about("Google Cloud in short lessons. They work offline, and nothing here touches your projects.")
            .closes(&self.focus)
            .children(courses)
            .into_any_element()
    }

    fn choices(lesson: &Lesson, cx: &mut Context<Self>) -> Vec<Button> {
        let choices = lesson.choices().iter().enumerate().map(|(i, choice)| {
            let picked = lesson.picked() == Some(i);
            // A guess that was not right is no fault.
            let guess = lesson.script().steps[lesson.step()].goes_on == GoesOn::Picked;
            Button::new(crate::ui::id(format!("learn-choice-{i}")))
                .fitted()
                .outline()
                .selected(picked)
                .label(choice.name.as_str())
                // Told by a mark too, not by the shade alone.
                .when(picked, |b| {
                    b.icon(match choice.right {
                        true => IconName::CircleCheck,
                        false if guess && is_drawn_on_a_board(lesson.script()) => IconName::Info,
                        false => IconName::CircleSlash,
                    })
                })
                .on_click(cx.listener(move |this, _, window, cx| this.change(|l| l.pick(i), window, cx)))
        });
        choices.collect()
    }

    fn verdict(lesson: &Lesson, cx: &App) -> Option<impl IntoElement + use<>> {
        let choice = lesson.verdict()?;
        let guess = lesson.script().steps[lesson.step()].goes_on == GoesOn::Picked;
        let right = match choice.right {
            false if guess && is_drawn_on_a_board(lesson.script()) => None,
            right => Some(right),
        };
        Some(story::verdict("learn-verdict", right, &choice.answer, cx))
    }

    /// Above the board: what there is to pick and what came of it, or what nobody says.
    fn question(lesson: &Lesson, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let muted = cx.theme().muted_foreground;
        let label = |text: &'static str| div().text_small().text_color(muted).child(text);
        let choices = Self::choices(lesson, cx);
        let note = lesson.now().filter(|m| m.by.is_empty());
        let pick = (!choices.is_empty()).then(|| {
            let row = h_flex().flex_wrap().justify_center().gap(space::SM);
            row.child(label("Your turn")).children(choices)
        });
        v_flex()
            .min_h(QUESTION)
            .items_center()
            .gap(space::SM)
            .children(pick)
            .children(note.map(|m| {
                let said: SharedString = m.say.as_str().into();
                h_flex()
                    .id("learn-say")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(format!("Meanwhile: {said}"))
                    .gap(space::SM)
                    .child(label("Meanwhile"))
                    .child(div().text_body().child(said))
            }))
            .children(Self::verdict(lesson, cx))
    }

    fn moves(&self, lesson: &Lesson, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let back = (lesson.step() > 0 || lesson.beat() > 0).then(|| {
            Button::new("learn-back")
                .track_focus(&self.back)
                .fitted()
                .ghost()
                .label("Back")
                .on_click(cx.listener(|this, _, window, cx| this.change(Lesson::back, window, cx)))
        });
        let ends = lesson.is_last() && lesson.at_end();
        let next = Button::new("learn-next")
            .fitted()
            .primary()
            .label(match (lesson.at_end(), ends) {
                (_, true) => "Done",
                (true, false) => "Next",
                (false, false) => "Continue",
            })
            .disabled(!lesson.can_go_on())
            .on_click(cx.listener(move |this, _, window, cx| match ends {
                true => this.leave(window, cx),
                false => this.change(Lesson::on, window, cx),
            }));
        let again = ends.then(|| {
            Button::new("learn-again")
                .fitted()
                .ghost()
                .label("Start again")
                .on_click(cx.listener(|this, _, window, cx| this.step_from_the_page(Lesson::on, window, cx)))
        });
        let dots =
            (lesson.moves().len() > 1).then(|| story::moves("learn-moves", lesson.beat(), lesson.moves().len(), cx));
        h_flex()
            .justify_between()
            .child(div().flex_1().children(back))
            .children(dots)
            .child(
                h_flex()
                    .flex_1()
                    .justify_end()
                    .gap(space::SM)
                    .children(again)
                    .child(next),
            )
    }

    fn lesson(&self, lesson: &Lesson, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let on_board = is_drawn_on_a_board(lesson.script());
        let all = Button::new("learn-all")
            .fitted()
            .ghost()
            .icon(IconName::ArrowLeft)
            .label("All lessons")
            .on_click(cx.listener(|this, _, window, cx| this.leave(window, cx)));
        let words = |id: &'static str, text: &'static str| {
            div()
                .id(id)
                .test_support()
                .role(Role::Status)
                .aria_label(text)
                .text_center()
                .child(text)
        };
        let replay = (!lesson.moves().is_empty()).then(|| {
            icon_button("learn-replay", IconName::RotateCcw, "Play this again")
                .on_click(cx.listener(|this, _, _, cx| this.replay(cx)))
        });
        let head = v_flex()
            .items_center()
            .gap(space::XS)
            .child(
                h_flex()
                    .gap(space::SM)
                    .child(words("learn-title", lesson.title()).text_title())
                    .children(replay),
            )
            .child(words("learn-about", lesson.about()).text_body().text_color(muted));
        let summary = lesson.summary().map(|table| {
            table.rows.iter().fold(Facts::default(), |facts, (name, fact)| {
                facts.fact(name.as_str(), fact.as_str())
            })
        });
        let body = v_flex().gap(space::LG).map(|body| match on_board {
            true => match summary {
                Some(summary) => body.child(v_flex().w_full().max_w(width::TEXT).mx_auto().child(summary)),
                None => body
                    .child(Self::question(lesson, cx))
                    .child(board("learn-picture", lesson, self.played)),
            },
            false => {
                let answer = lesson.answer().map(|table| {
                    let parts: Vec<_> = table.rows.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                    story::answer("learn-table", &parts, cx)
                });
                let choices = Self::choices(lesson, cx);
                body.children(
                    lesson
                        .scene()
                        .map(|scene| story::Stage::new("learn-picture", &lesson.script().who, scene)),
                )
                // Held open, so that Back and Next stay where they are.
                .child(
                    v_flex()
                        .min_h(ANSWER)
                        .gap(space::LG)
                        .child(h_flex().flex_wrap().justify_center().gap(space::SM).children(choices))
                        .children(Self::verdict(lesson, cx))
                        .children(answer),
                )
            }
        });
        div()
            .id("learn")
            .test_support()
            .role(Role::Region)
            .aria_label(lesson.script().title.as_str())
            .track_focus(&self.focus)
            .key_context("Learn")
            .on_action(cx.listener(|this, _: &LearnNext, window, cx| this.step_from_the_page(Lesson::on, window, cx)))
            .on_action(cx.listener(|this, _: &LearnBack, window, cx| this.step_from_the_page(Lesson::back, window, cx)))
            .on_action(cx.listener(|this, _: &LearnReplay, _, cx| this.replay(cx)))
            .on_action(cx.listener(|this, _: &LearnLeave, window, cx| this.leave(window, cx)))
            .size_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .mx_auto()
                    .w_full()
                    .max_w(if on_board { width::BOARD } else { width::SETTINGS })
                    .p(space::XL)
                    .gap(space::LG)
                    .child(
                        h_flex()
                            .justify_between()
                            .child(all)
                            .child(
                                div()
                                    .text_small()
                                    .text_color(muted)
                                    .child("Arrows: next, back. Tab and Enter: choose. Escape: leave."),
                            )
                            .child(story::dashes(
                                "learn-step",
                                lesson.step(),
                                lesson.script().steps.len(),
                                cx,
                            )),
                    )
                    .child(head)
                    .child(body)
                    .child(self.moves(lesson, cx)),
            )
            .into_any_element()
    }
}

impl Focusable for Learn {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Learn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.lesson.clone() {
            Some(lesson) => self.lesson(&lesson, cx),
            None => self.courses(cx),
        }
    }
}

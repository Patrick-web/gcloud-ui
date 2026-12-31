//! Learn: the courses, and one lesson a step at a time. It reads nothing from the cloud.

use super::actions::{ClosePage, LearnBack, LearnLeave, LearnNext, LearnReplay};
use crate::state::AppState;
use crate::ui::actions::ScrollList;
use crate::ui::board::{Board, Bubble};
use crate::ui::controls::{Fitted as _, icon_button};
use crate::ui::course::{self, At, Stop};
use crate::ui::facts::Facts;
use crate::ui::row::{Row, group_heading};
use crate::ui::story;
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::learn::{Course, GoesOn, Lesson, Planned, Script, courses, scripts, speaker_box};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, FocusHandle, Focusable, Rems, Role, ScrollHandle, SharedString, TestSupportExt as _,
    Window, div, rems,
};

/// As high as three choices and their answer.
const ANSWER: Rems = rems(5.5);
/// As high as the line of a question, so that the picture does not jump.
const QUESTION: Rems = rems(4.);

pub struct Learn {
    /// The open lesson. Without one, the page of a course.
    lesson: Option<Lesson>,
    /// The course on show, by its place in the list.
    course: usize,
    scroll: ScrollHandle,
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

fn is_done(lesson: &Planned, cx: &App) -> bool {
    lesson
        .script()
        .is_some_and(|s| AppState::settings(cx).lesson_step(&s.id) + 1 >= s.steps.len())
}

fn icon_of(course: &Course) -> IconName {
    match course.id.as_str() {
        "iam" => IconName::ShieldCheck,
        "spanner" => IconName::Database,
        "storage" => IconName::Archive,
        "logs" => IconName::FileText,
        "speed" => IconName::Gauge,
        _ => IconName::ChartColumn,
    }
}

fn is_drawn_on_a_board(script: &Script) -> bool {
    !script.pieces.is_empty()
}

impl Learn {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // The course of the lesson that is under way, or the first.
        let under_way = |script: &Script| {
            let step = AppState::settings(cx).lesson_step(&script.id);
            step > 0 && step + 1 < script.steps.len()
        };
        let course = courses()
            .iter()
            .position(|c| c.lessons().filter_map(|l| l.script()).any(under_way));
        Self {
            lesson: None,
            course: course.unwrap_or(0),
            scroll: ScrollHandle::new(),
            played: 0,
            focus: cx.focus_handle(),
            back: cx.focus_handle(),
        }
    }

    /// From search.
    pub fn show(
        &mut self,
        course: usize,
        lesson: Option<&'static Script>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_course(course, cx);
        if let Some(script) = lesson {
            self.start(script, window, cx);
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

    fn open_course(&mut self, at: usize, cx: &mut Context<Self>) {
        self.course = at;
        self.scroll.set_offset(Default::default());
        cx.notify();
    }

    /// The courses, in the list at the side.
    fn side(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ring = cx.theme().ring;
        let mut lines: Vec<AnyElement> = vec![];
        let mut group = "";
        for (i, course) in courses().iter().enumerate() {
            if course.group != group {
                group = &course.group;
                lines.push(group_heading(group, cx).into_any_element());
            }
            let id = crate::ui::id(format!("learn-course-{}", course.id));
            let of = course.lessons().count();
            let (below, spoken) = match of {
                0 => ("Coming soon".to_string(), format!("{}, coming soon", course.name)),
                _ => {
                    let done = course.lessons().filter(|l| is_done(l, cx)).count();
                    let below = format!("{done} of {of} lessons done");
                    (below.clone(), format!("{}, {below}", course.name))
                }
            };
            let row = Row::new(id, course.name.as_str(), spoken)
                .icon(icon_of(course))
                .below(below)
                .chosen(i == self.course)
                .draw(cx);
            lines.push(match of {
                0 => row.into_any_element(),
                _ => row
                    .tab_index(0)
                    // The line that has the keyboard wears a ring.
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .focus_visible(|s| s.border_color(ring))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_course(i, cx)))
                    .into_any_element(),
            });
        }
        v_flex()
            .id("learn-courses")
            .test_support()
            .role(Role::Navigation)
            .aria_label("Courses")
            .flex_none()
            .w(width::FIELD)
            .h_full()
            .overflow_y_scroll()
            .p(space::SM)
            .gap(space::XXS)
            .border_r_1()
            .border_color(cx.theme().border)
            .children(lines)
    }

    /// The lessons of a course, one below the other. `next` is the first that is not done.
    fn route(&self, course: &'static Course, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let next = course.lessons().find(|l| l.script().is_some() && !is_done(l, cx));
        let mut number = 0;
        let mut parts = vec![];
        for part in &course.parts {
            let mut stops = vec![];
            for (i, lesson) in part.lessons.iter().enumerate() {
                number += 1;
                let last = i + 1 == part.lessons.len();
                stops.push(match lesson.script() {
                    Some(script) => {
                        let primary = next.is_some_and(|n| std::ptr::eq(n, lesson));
                        self.written(lesson, script, number, primary, cx).last(last)
                    }
                    None => Stop::new(
                        format!("learn-planned-{number}"),
                        number,
                        lesson.title.as_str(),
                        At::Unwritten,
                    )
                    .note(format!("{} min", lesson.minutes))
                    .last(last),
                });
            }
            parts.push(
                v_flex()
                    .gap(space::MD)
                    .child(div().text_section().child(part.name.as_str()))
                    .child(v_flex().children(stops))
                    .into_any_element(),
            );
        }
        parts
    }

    fn written(
        &self,
        lesson: &Planned,
        script: &'static Script,
        number: usize,
        primary: bool,
        cx: &mut Context<Self>,
    ) -> Stop {
        let of = script.steps.len();
        let step = AppState::settings(cx).lesson_step(&script.id);
        let progress = Lesson::progress(step, of);
        let done = step + 1 >= of;
        let at = match () {
            _ if done => At::Done,
            _ if primary => At::Next,
            _ => At::Later,
        };
        let word = match step {
            0 => "Start",
            _ if done => "Read again",
            _ => "Continue",
        };
        let place = scripts().iter().position(|s| s.id == script.id).unwrap_or(0);
        let open = Button::new(crate::ui::id(format!("learn-lesson-{}", place + 1)))
            .fitted()
            // One button of the page stands out.
            .map(|b| match primary {
                true => b.primary(),
                false => b.outline(),
            })
            .label(word)
            .accessibility_label(format!("{}. {progress}", script.title))
            .on_click(cx.listener(move |this, _, window, cx| this.start(script, window, cx)));
        let note = match step {
            0 => format!("{} min", lesson.minutes),
            _ => format!("{} min · {}", lesson.minutes, progress.to_lowercase()),
        };
        Stop::new(format!("learn-stop-{number}"), number, script.title.as_str(), at)
            .note(note)
            .button(open)
    }

    fn page(&self, cx: &mut Context<Self>) -> AnyElement {
        let course = &courses()[self.course];
        let parts = self.route(course, cx);
        let head = course
            .cover
            .map(|picture| course::head(&course.title, &course.about, picture, cx));
        let scroll = self.scroll.clone();
        let shown = div()
            .id("learn-page")
            .test_support()
            .track_scroll(&self.scroll)
            .track_focus(&self.focus)
            .key_context("Page")
            .on_action(move |step: &ScrollList, window, _| step.run(&scroll, window))
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .role(Role::Region)
            .aria_label(course.title.as_str())
            .child(
                v_flex()
                    .mx_auto()
                    .w_full()
                    .max_w(width::BOARD)
                    .p(space::XL)
                    .gap(space::XL)
                    .child(
                        h_flex()
                            .justify_between()
                            .gap(space::LG)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_small()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Short lessons. They work offline, and nothing here touches your projects."),
                            )
                            .child(
                                icon_button("close-page", IconName::X, "Close")
                                    .tooltip_with_action("Close", &ClosePage, Some("Page"))
                                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ClosePage), cx)),
                            ),
                    )
                    .children(head)
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_start()
                            .gap(space::XL)
                            .child(v_flex().flex_1().min_w(width::PANEL).gap(space::LG).children(parts))
                            .child(course::outcomes(&course.can, cx)),
                    ),
            );
        h_flex()
            .size_full()
            .items_start()
            .child(self.side(cx))
            .child(shown)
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
            None => self.page(cx),
        }
    }
}

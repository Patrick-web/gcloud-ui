//! Learn: the list of courses, and one lesson a step at a time. It reads nothing from the cloud.

use super::actions::{LearnBack, LearnLeave, LearnNext};
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::page::{Page, Section, Setting};
use crate::ui::story;
use crate::ui::tokens::{TextStyle as _, space, width};
use cloud_core::learn::{BUCKET, COURSE, LESSON, Lesson, ROLES, STEPS, VIEWER, WHO};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, FocusHandle, Focusable, Rems, Role, TestSupportExt as _, Window, div, rems};

/// As high as three choices and their answer.
const ANSWER: Rems = rems(5.5);

pub struct Learn {
    /// The open lesson. Without one, the list of courses.
    lesson: Option<Lesson>,
    focus: FocusHandle,
}

impl Learn {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            lesson: None,
            focus: cx.focus_handle(),
        }
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lesson = Some(Lesson::at(AppState::settings(cx).learn_step));
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Changes the lesson, and remembers the step it is on.
    fn change(&mut self, what: impl FnOnce(&mut Lesson), window: &mut Window, cx: &mut Context<Self>) {
        let Some(lesson) = &mut self.lesson else { return };
        what(lesson);
        let step = lesson.step();
        AppState::edit_settings(cx, |s| s.learn_step = step);
        // The button that was pressed may be gone on the next step.
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lesson = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn courses(&self, cx: &mut Context<Self>) -> AnyElement {
        let step = AppState::settings(cx).learn_step;
        let progress = Lesson::progress(step);
        let word = match step {
            0 => "Start",
            n if n + 1 >= STEPS => "Read again",
            _ => "Go on",
        };
        let done = step + 1 >= STEPS;
        let open = Button::new("learn-lesson-1")
            .fitted()
            // Once done, reading it again is nothing to push.
            .map(|b| match done {
                true => b.outline().icon(IconName::CircleCheck),
                false => b.primary(),
            })
            .label(word)
            .accessibility_label(format!("{LESSON}. {progress}"))
            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)));
        Page::new("learn", "Learn")
            .about("Google Cloud in short lessons. They work offline, and nothing here touches your projects.")
            .closes(&self.focus)
            .child(
                Section::new(COURSE)
                    .about("IAM is Identity and Access Management: the rules for who can do what.")
                    .child(Setting::new(
                        LESSON,
                        format!("{STEPS} steps, about 2 minutes. {progress}"),
                        open,
                    )),
            )
            .into_any_element()
    }

    fn choices(lesson: &Lesson, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let choices = lesson.choices().into_iter().enumerate().map(|(i, choice)| {
            Button::new(crate::ui::id(format!("learn-choice-{i}")))
                .fitted()
                .outline()
                .selected(lesson.picked() == Some(i))
                .label(choice.name)
                // Told by a mark too, not by the shade alone.
                .when(lesson.picked() == Some(i), |b| {
                    b.icon(match choice.right {
                        true => IconName::CircleCheck,
                        false => IconName::CircleSlash,
                    })
                })
                .on_click(cx.listener(move |this, _, window, cx| this.change(|l| l.pick(i), window, cx)))
        });
        h_flex().flex_wrap().justify_center().gap(space::SM).children(choices)
    }

    fn moves(lesson: &Lesson, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let back = (lesson.step() > 0).then(|| {
            Button::new("learn-back")
                .fitted()
                .ghost()
                .label("Back")
                .on_click(cx.listener(|this, _, window, cx| this.change(Lesson::back, window, cx)))
        });
        let next = Button::new("learn-next")
            .fitted()
            .primary()
            .label(if lesson.is_last() { "Done" } else { "Next" })
            .disabled(!lesson.can_go_on())
            .on_click(cx.listener(
                |this, _, window, cx| match this.lesson.as_ref().is_some_and(Lesson::is_last) {
                    true => this.leave(window, cx),
                    false => this.change(Lesson::on, window, cx),
                },
            ));
        let again = lesson.is_last().then(|| {
            Button::new("learn-again")
                .fitted()
                .ghost()
                .label("Start again")
                .on_click(cx.listener(|this, _, window, cx| this.change(Lesson::on, window, cx)))
        });
        h_flex()
            .justify_between()
            .child(div().children(back))
            .child(h_flex().gap(space::SM).children(again).child(next))
    }

    fn lesson(&self, lesson: &Lesson, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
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
        let verdict = lesson
            .verdict()
            .map(|c| story::verdict("learn-verdict", c.right, c.answer, cx));
        let table = lesson.is_last().then(|| {
            let parts = [
                ("Who", WHO),
                ("Can do what (role)", ROLES[VIEWER].choice.name),
                ("On which thing", BUCKET),
            ];
            story::answer("learn-table", &parts, cx)
        });
        div()
            .id("learn")
            .test_support()
            .role(Role::Region)
            .aria_label(LESSON)
            .track_focus(&self.focus)
            .key_context("Learn")
            .on_action(cx.listener(|this, _: &LearnNext, window, cx| this.change(Lesson::on, window, cx)))
            .on_action(cx.listener(|this, _: &LearnBack, window, cx| this.change(Lesson::back, window, cx)))
            .on_action(cx.listener(|this, _: &LearnLeave, window, cx| this.leave(window, cx)))
            .size_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .mx_auto()
                    .w_full()
                    .max_w(width::SETTINGS)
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
                            .child(story::dashes("learn-step", lesson.step(), STEPS, cx)),
                    )
                    .child(
                        v_flex()
                            .items_center()
                            .gap(space::XS)
                            .child(words("learn-title", lesson.title()).text_title())
                            .child(words("learn-about", lesson.about()).text_body().text_color(muted)),
                    )
                    .child(story::Stage::new("learn-picture", WHO, lesson.scene()))
                    // Held open, so that Back and Next stay where they are.
                    .child(
                        v_flex()
                            .min_h(ANSWER)
                            .gap(space::LG)
                            .child(Self::choices(lesson, cx))
                            .children(verdict)
                            .children(table),
                    )
                    .child(Self::moves(lesson, cx)),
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

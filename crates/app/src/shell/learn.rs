//! Learn: the courses, and a lesson as one page to scroll. It reads nothing from the cloud.

use super::actions::{ClosePage, LearnLeave};
use crate::state::AppState;
use crate::ui::actions::ScrollList;
use crate::ui::controls::{Fitted as _, icon_button};
use crate::ui::course::{self, At, Stop};
use crate::ui::diagram::diagram;
use crate::ui::row::{Row, group_heading};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::turn;
use cloud_core::learn::{Block, Course, Lesson, Section, courses, drawings};
use gpui_kit::assets::IconName;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::link::Link;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, FocusHandle, Focusable, Role, ScrollHandle, Stateful, TestSupportExt as _, Window,
    div,
};
use std::collections::BTreeMap;

/// The head of a lesson stands before its parts in the page that scrolls.
const BEFORE_PARTS: usize = 1;

struct Reading {
    lesson: &'static Lesson,
    /// The answer picked for each question, by its part and place.
    picked: BTreeMap<(usize, usize), usize>,
    scroll: ScrollHandle,
    /// The part that was gone to from the list, until the page is scrolled again.
    chosen: Option<usize>,
}

impl Reading {
    /// The part being read: the last one that has come well into view.
    fn at(&self) -> usize {
        if let Some(at) = self.chosen {
            return at;
        }
        let parts = self.lesson.sections.len();
        let offset = self.scroll.offset().y;
        let view = self.scroll.bounds();
        let end = self.scroll.max_offset().y;
        if end > Default::default() && offset <= -end {
            return parts - 1;
        }
        let line = view.top() + view.size.height * 0.45;
        let come = |at: &usize| {
            let part = self.scroll.bounds_for_item(at + BEFORE_PARTS);
            part.is_some_and(|p| p.top() + offset <= line)
        };
        (0..parts).rev().find(come).unwrap_or(0)
    }

    /// Its questions have all been answered.
    fn answered(&self, at: usize) -> bool {
        let blocks = self.lesson.sections[at].blocks.iter().enumerate();
        let mut questions = blocks.filter(|(_, b)| matches!(b, Block::Turn(_)));
        questions.all(|(i, _)| self.picked.contains_key(&(at, i)))
    }
}

pub struct Learn {
    /// The open lesson. Without one, the page of a course.
    open: Option<Reading>,
    /// The course on show, by its place in the list.
    course: usize,
    scroll: ScrollHandle,
    focus: FocusHandle,
}

fn reached(lesson: &Lesson, cx: &App) -> usize {
    AppState::settings(cx).learn_read.get(&lesson.id).copied().unwrap_or(0)
}

fn is_done(lesson: &Lesson, cx: &App) -> bool {
    reached(lesson, cx) >= lesson.sections.len()
}

/// A line of a list at the side. The one that has the keyboard wears a ring. `order` says when the
/// Tab key comes to it.
fn listed(row: ObservedElement<Stateful<Div>>, order: isize, cx: &App) -> ObservedElement<Stateful<Div>> {
    let ring = cx.theme().ring;
    row.tab_index(order)
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .focus_visible(move |s| s.border_color(ring))
}

/// The frame of a list at the side of a page.
fn side_list(id: &'static str, name: &'static str) -> ObservedElement<Stateful<Div>> {
    v_flex()
        .id(id)
        .test_support()
        .role(Role::Navigation)
        .aria_label(name)
        .flex_none()
        .h_full()
        .overflow_y_scroll()
        .p(space::SM)
        .gap(space::XXS)
}

/// Keeps the furthest place somebody came to.
fn keep(lesson: &'static Lesson, at: usize, cx: &mut App) {
    if at > reached(lesson, cx) {
        AppState::edit_settings(cx, |s| {
            s.learn_read.insert(lesson.id.clone(), at);
        });
    }
}

fn icon_of(course: &Course) -> IconName {
    match course.id.as_str() {
        "start" => IconName::Globe,
        "iam" => IconName::ShieldCheck,
        "storage" => IconName::Archive,
        "spanner" => IconName::Database,
        "logs" => IconName::FileText,
        "registry" => IconName::Package,
        "scheduler" => IconName::Clock,
        _ => IconName::ChartColumn,
    }
}

impl Learn {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // The course of the lesson that is under way, or the first.
        let under_way = |l: &Lesson| reached(l, cx) > 0 && !is_done(l, cx);
        let course = courses().iter().position(|c| c.lessons().any(under_way));
        Self {
            open: None,
            course: course.unwrap_or(0),
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    /// From search.
    pub fn show(
        &mut self,
        course: usize,
        lesson: Option<&'static Lesson>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_course(course, cx);
        match lesson {
            Some(lesson) => self.start(lesson, window, cx),
            None => self.leave(window, cx),
        }
    }

    fn start(&mut self, lesson: &'static Lesson, window: &mut Window, cx: &mut Context<Self>) {
        let scroll = ScrollHandle::new();
        // A lesson under way opens where it was left, a finished one at its start.
        let at = reached(lesson, cx);
        if at > 0 && at < lesson.sections.len() {
            scroll.scroll_to_top_of_item(at + BEFORE_PARTS);
        }
        self.open = Some(Reading {
            lesson,
            picked: BTreeMap::new(),
            scroll,
            chosen: None,
        });
        // Where the page was left is only known once it has been laid out.
        cx.on_next_frame(window, |_, _, cx| cx.notify());
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(reading) = &self.open {
            keep(reading.lesson, reading.lesson.sections.len(), cx);
        }
        self.leave(window, cx);
    }

    /// Notes the part at the top of the window.
    fn mark(&self, cx: &mut App) {
        if let Some(reading) = &self.open {
            let part = reading.scroll.top_item().saturating_sub(BEFORE_PARTS);
            keep(reading.lesson, part.min(reading.lesson.sections.len() - 1), cx);
        }
    }

    fn pick(&mut self, turn: (usize, usize), choice: usize, cx: &mut Context<Self>) {
        if let Some(reading) = &mut self.open {
            reading.picked.insert(turn, choice);
            cx.notify();
        }
    }

    fn open_course(&mut self, at: usize, cx: &mut Context<Self>) {
        self.course = at;
        self.scroll.set_offset(Default::default());
        cx.notify();
    }

    /// The courses, in the list at the side.
    fn side(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut lines: Vec<AnyElement> = vec![];
        let mut group = "";
        for (i, course) in courses().iter().enumerate() {
            if course.group != group {
                group = &course.group;
                lines.push(group_heading(group, cx).into_any_element());
            }
            let id = crate::ui::id(format!("learn-course-{}", course.id));
            let of = course.lessons().count();
            let done = course.lessons().filter(|l| is_done(l, cx)).count();
            let below = format!("{done} of {of} lessons done");
            let spoken = format!("{}, {below}", course.name);
            let row = Row::new(id, course.name.as_str(), spoken)
                .icon(icon_of(course))
                .below(below)
                .chosen(i == self.course)
                .draw(cx);
            lines.push(
                listed(row, 0, cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_course(i, cx)))
                    .into_any_element(),
            );
        }
        side_list("learn-courses", "Courses")
            .w(width::FIELD)
            .border_r_1()
            .border_color(cx.theme().border)
            .children(lines)
    }

    /// The lessons of a course, one below the other. `next` is the first that is not done.
    fn route(&self, course: &'static Course, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let next = course.lessons().find(|l| !is_done(l, cx));
        let mut number = 0;
        let mut parts = vec![];
        for part in &course.parts {
            let mut stops = vec![];
            for (i, &lesson) in part.lessons.iter().enumerate() {
                number += 1;
                let primary = next.is_some_and(|n| std::ptr::eq(n, lesson));
                let last = i + 1 == part.lessons.len();
                stops.push(self.stop(lesson, number, primary, cx).last(last));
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

    fn stop(&self, lesson: &'static Lesson, number: usize, primary: bool, cx: &mut Context<Self>) -> Stop {
        let at_part = reached(lesson, cx);
        let progress = lesson.progress(at_part);
        let done = is_done(lesson, cx);
        let at = match () {
            _ if done => At::Done,
            _ if primary => At::Next,
            _ => At::Later,
        };
        let word = match at_part {
            0 => "Start",
            _ if done => "Read again",
            _ => "Continue",
        };
        let open = Button::new(crate::ui::id(format!("learn-lesson-{number}")))
            .fitted()
            // One button of the page stands out.
            .map(|b| match primary {
                true => b.primary(),
                false => b.outline(),
            })
            .label(word)
            .accessibility_label(format!("{}. {progress}", lesson.title))
            .on_click(cx.listener(move |this, _, window, cx| this.start(lesson, window, cx)));
        let note = match at_part {
            0 => format!("{} min", lesson.minutes),
            _ => format!("{} min · {}", lesson.minutes, progress.to_lowercase()),
        };
        Stop::new(format!("learn-stop-{number}"), number, lesson.title.as_str(), at)
            .note(note)
            .button(open)
    }

    fn page(&self, cx: &mut Context<Self>) -> AnyElement {
        let course = &courses()[self.course];
        let parts = self.route(course, cx);
        let head = course::head(&course.title, &course.about, course.cover, cx);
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
                    .child(head)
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

    /// The page was scrolled: what is in view says which part is being read.
    fn scrolled(&mut self, cx: &mut Context<Self>) {
        if let Some(reading) = &mut self.open {
            reading.chosen = None;
        }
        self.mark(cx);
        cx.notify();
    }

    fn choose(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(reading) = &mut self.open {
            reading.scroll.scroll_to_top_of_item(at + BEFORE_PARTS);
            reading.chosen = Some(at);
            cx.notify();
        }
    }

    fn back(&self, cx: &mut Context<Self>) -> Button {
        Button::new("learn-all")
            .fitted()
            .ghost()
            .icon(IconName::ArrowLeft)
            .label("All lessons")
            .on_click(cx.listener(|this, _, window, cx| this.leave(window, cx)))
    }

    /// Left of a lesson: the lessons of its course.
    fn outline(&self, reading: &Reading, cx: &mut Context<Self>) -> AnyElement {
        let course = &courses()[self.course];
        let of = course.lessons().count();
        let done = course.lessons().filter(|l| is_done(l, cx)).count();
        let mut lines = vec![];
        let mut number = 0;
        for part in &course.parts {
            lines.push(group_heading(&part.name, cx).into_any_element());
            for &lesson in &part.lessons {
                number += 1;
                let spoken = format!("{}. {}", lesson.title, lesson.progress(reached(lesson, cx)));
                let row = Row::new(
                    crate::ui::id(format!("learn-outline-{number}")),
                    lesson.title.as_str(),
                    spoken,
                )
                .icon(match is_done(lesson, cx) {
                    true => IconName::Check,
                    false => IconName::FileText,
                })
                .chosen(std::ptr::eq(lesson, reading.lesson))
                .draw(cx);
                lines.push(
                    listed(row, 1, cx)
                        .on_click(cx.listener(move |this, _, window, cx| this.start(lesson, window, cx)))
                        .into_any_element(),
                );
            }
        }
        side_list("learn-outline", "Lessons in this course")
            .w(width::PANEL)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(h_flex().child(self.back(cx)))
            .child(
                div()
                    .px(space::SM)
                    .py(space::SM)
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{done} of {of} lessons done")),
            )
            .children(lines)
            .into_any_element()
    }

    /// Right of a lesson: its parts, where the reader is, and what is left to do.
    fn on_page(&self, reading: &Reading, current: usize, cx: &mut Context<Self>) -> AnyElement {
        let lesson = reading.lesson;
        let parts = lesson.sections.len();
        let lines: Vec<AnyElement> = lesson
            .sections
            .iter()
            .enumerate()
            .map(|(at, section)| {
                let name = match section.heading.is_empty() {
                    true => lesson.title.as_str(),
                    false => section.heading.as_str(),
                };
                let spoken = match at == current {
                    true => format!("{name}, reading now"),
                    false => name.to_string(),
                };
                let row = Row::new(crate::ui::id(format!("learn-go-{at}")), name, spoken)
                    .chosen(at == current)
                    .draw(cx);
                listed(row, 1, cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(at, cx)))
                    .into_any_element()
            })
            .collect();
        let questions = |s: &Section| s.blocks.iter().filter(|b| matches!(b, Block::Turn(_))).count();
        let of: usize = lesson.sections.iter().map(questions).sum();
        let minutes = (lesson.minutes as usize * (parts - current)).div_ceil(parts).max(1);
        let muted = cx.theme().muted_foreground;
        let fact = |id: &'static str, name: &str, value: String| {
            h_flex()
                .id(id)
                .test_support()
                .role(Role::Status)
                .aria_label(format!("{name}: {value}"))
                .justify_between()
                .px(space::SM)
                .py(space::XS)
                .text_small()
                .child(div().text_color(muted).child(name.to_string()))
                .child(value)
        };
        side_list("learn-on-page", "On this page")
            .w(width::PANEL)
            .border_l_1()
            .border_color(cx.theme().border)
            .child(group_heading("On this page", cx))
            .children(lines)
            .child(group_heading("This lesson", cx))
            .when(of > 0, |list| {
                list.child(fact(
                    "learn-answered",
                    "Questions answered",
                    format!("{} of {of}", reading.picked.len()),
                ))
            })
            .child(fact("learn-left", "Time left", format!("{minutes} min")))
            .into_any_element()
    }

    /// The whole lesson, one part below the other, between the course and the parts of the page.
    /// Each child of the page is one part, so that the place can be kept and found again.
    fn lesson(&self, reading: &Reading, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let lesson = reading.lesson;
        let muted = cx.theme().muted_foreground;
        // In a narrower window, or with large letters, the sides make way: the right one first.
        let wide = f32::from(window.viewport_size().width) / f32::from(window.rem_size());
        let left = wide >= width::PANEL.0 + width::DIALOG.0;
        let right = wide >= width::PANEL.0 * 2. + width::LAYER.0;
        let current = reading.at();
        let column = || v_flex().w_full().max_w(width::LAYER).mx_auto().px(space::XL);
        let head = column()
            .pt(space::XL)
            .gap(space::SM)
            .when(!left, |head| head.child(h_flex().child(self.back(cx))))
            .child(
                div()
                    .id("learn-title")
                    .test_support()
                    .role(Role::Heading)
                    .aria_label(lesson.title.as_str())
                    .text_title()
                    .child(lesson.title.as_str()),
            )
            .child(div().text_small().text_color(muted).child(lesson.line.as_str()));
        let (mut turns, mut drawn) = (0, 0);
        let mut drawing = drawings(&lesson.id).iter();
        let mut parts = vec![];
        for (at, section) in lesson.sections.iter().enumerate() {
            let revealed = reading.answered(at);
            let mut blocks = vec![];
            for (i, block) in section.blocks.iter().enumerate() {
                blocks.push(match block {
                    Block::Prose(text) => {
                        let id = crate::ui::id(format!("learn-text-{at}-{i}"));
                        div()
                            .id(id.clone())
                            .test_support()
                            .role(Role::Group)
                            .aria_label(cloud_core::learn::plain(text))
                            .text_body()
                            .child(TextView::markdown(id, text.as_str()))
                            .into_any_element()
                    }
                    Block::Diagram(shows) => {
                        drawn += 1;
                        let Some(drawing) = drawing.next() else { continue };
                        let id = crate::ui::id(format!("learn-diagram-{drawn}"));
                        diagram(id, drawing, shows, revealed, cx)
                    }
                    Block::Turn(question) => {
                        turns += 1;
                        turn::turn(
                            turns,
                            question,
                            reading.picked.get(&(at, i)).copied(),
                            cx.listener(move |this, choice: &usize, _, cx| this.pick((at, i), *choice, cx)),
                            cx,
                        )
                    }
                });
            }
            parts.push(
                column()
                    .pt(space::XL)
                    .gap(space::MD)
                    .when(!section.heading.is_empty(), |part| {
                        part.child(div().text_section().child(section.heading.as_str()))
                    })
                    .children(blocks)
                    .into_any_element(),
            );
        }

        let sources = lesson.sources.iter().enumerate().map(|(i, source)| {
            h_flex()
                .flex_wrap()
                .gap(space::SM)
                .text_small()
                .child(
                    Link::new(crate::ui::id(format!("learn-source-{i}")))
                        .href(source.url.clone())
                        .child(source.name.clone()),
                )
                .child(div().text_color(muted).child(source.note.clone()))
        });
        let end = column()
            .py(space::XL)
            .gap(space::MD)
            .child(
                h_flex().child(
                    Button::new("learn-done")
                        .fitted()
                        .primary()
                        .label("Done")
                        .on_click(cx.listener(|this, _, window, cx| this.done(window, cx))),
                ),
            )
            .child(div().text_section().child("Sources"))
            .children(sources);
        let scroll = reading.scroll.clone();
        div()
            .id("learn")
            .test_support()
            .role(Role::Region)
            .aria_label(lesson.title.as_str())
            .track_focus(&self.focus)
            .key_context("Learn")
            .on_action(cx.listener(|this, _: &LearnLeave, window, cx| this.leave(window, cx)))
            .on_action(cx.listener(move |this, step: &ScrollList, window, cx| {
                step.run(&scroll, window);
                this.scrolled(cx);
            }))
            .on_scroll(cx.listener(|this, _, _, cx| this.scrolled(cx)))
            .size_full()
            .flex()
            .when(left, |page| page.child(self.outline(reading, cx)))
            .child(
                div()
                    .id("learn-lesson")
                    .test_support()
                    .track_scroll(&reading.scroll)
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(head)
                    .children(parts)
                    .child(end),
            )
            .when(right, |page| page.child(self.on_page(reading, current, cx)))
            .into_any_element()
    }
}

impl Focusable for Learn {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Learn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.open {
            Some(reading) => self.lesson(reading, window, cx),
            None => self.page(cx),
        }
    }
}

//! Choosing a time: say it in words, take a ready range, or point at the days and set the hours.
//! The calendar is drawn here, because the toolkit's can't be dragged over, can't take a whole month
//! and can't mark the days whose lines may be gone.

use crate::ui::actions::{ClockKey, DayKey};
use crate::ui::controls::{Fitted as _, Tone, icon_button};
use crate::ui::dialog;
use crate::ui::roles::roles;
use crate::ui::tokens::{TextStyle as _, height, space, width};
use cloud_core::format::{Upto, clock as clock_text, plural};
use cloud_core::logging::read::{Clock, Time};
use cloud_core::when::{self, time_of_day};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseButton, Role, SharedString, TestSupportExt as _,
    Window, div,
};
use time::{Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, UtcOffset};

/// What was chosen, or that nothing is to change.
pub enum Chose {
    Time(Time),
    Nothing,
}

const RANGES: [(&str, &str); 6] = [
    ("Today", "today"),
    ("Yesterday", "yesterday"),
    ("This week", "this week"),
    ("Last week", "last week"),
    ("This month", "this month"),
    ("Last month", "last month"),
];
const RECENT: [(&str, i64); 3] = [("Last 15 minutes", 900), ("Last hour", 3600), ("Last 6 hours", 21_600)];
const PARTS: [(&str, u8, u8); 4] = [
    ("Morning", 6, 12),
    ("Afternoon", 12, 18),
    ("Working hours", 9, 17),
    ("Night", 0, 6),
];
/// Google keeps lines this long unless told otherwise.
const KEPT: Duration = Duration::days(30);
const STEP: Duration = Duration::minutes(15);
const NOT_AN_HOUR: &str = "Type a time such as 14:00 or 2pm.";
const HINT: &str = "Type it: \"last friday 2pm to 4pm\"";

pub struct TimeCard {
    chosen: Time,
    clock: Clock,
    /// The first day of the month that is shown.
    month: Date,
    /// The day the keyboard stands on.
    cursor: Date,
    /// The first of two days, while the second is still to be chosen.
    anchor: Option<Date>,
    wrong: Option<&'static str>,
    typed: Entity<InputState>,
    start: Entity<InputState>,
    end: Entity<InputState>,
    days: FocusHandle,
    /// For who shows the card in a layer, to keep Tab inside it.
    pub held: FocusHandle,
}

impl EventEmitter<Chose> for TimeCard {}

impl TimeCard {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let typed = cx.new(|cx| InputState::new(window, cx).placeholder(HINT));
        let [start, end] = [(), ()].map(|_| cx.new(|cx| InputState::new(window, cx)));
        cx.subscribe_in(
            &typed,
            window,
            |this, typed, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let text = typed.read(cx).value().to_string();
                    this.type_in(&text, window, cx);
                }
                InputEvent::PressEnter { .. } => this.show(cx),
                _ => {}
            },
        )
        .detach();
        for (field, is_start) in [(&start, true), (&end, false)] {
            cx.subscribe_in(
                field,
                window,
                move |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.read_clocks(window, cx),
                    InputEvent::PressEnter { .. } | InputEvent::Blur => this.take_clock(is_start, window, cx),
                    _ => {}
                },
            )
            .detach();
        }
        let now = crate::clock::now();
        let today = now.date();
        Self {
            chosen: Time::default(),
            clock: (now, UtcOffset::UTC),
            month: first_of(today),
            cursor: today,
            anchor: None,
            wrong: None,
            typed,
            start,
            end,
            days: cx.focus_handle().tab_stop(true),
            held: cx.focus_handle(),
        }
    }

    /// Starts from the time that is looked at, with the keyboard in the field to type in.
    pub fn begin(&mut self, time: Time, clock: Clock, window: &mut Window, cx: &mut Context<Self>) {
        self.typed.update(cx, |typed, cx| {
            typed.set_value("", window, cx);
            typed.focus(window, cx);
        });
        self.stand_at(time, clock, window, cx);
    }

    /// The same without taking the keyboard.
    pub fn stand_at(&mut self, time: Time, clock: Clock, window: &mut Window, cx: &mut Context<Self>) {
        self.clock = clock;
        self.anchor = None;
        self.take(time, window, cx);
    }

    /// From when to when, in the zone of the reader.
    fn ends(&self) -> (OffsetDateTime, OffsetDateTime) {
        let (from, to) = self.chosen.window(self.clock.0);
        (from.to_offset(self.clock.1), to.to_offset(self.clock.1))
    }

    fn today(&self) -> Date {
        self.clock.0.to_offset(self.clock.1).date()
    }

    fn take(&mut self, time: Time, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen = time;
        self.wrong = None;
        // Words that no longer say what is chosen are taken away.
        let text = self.typed.read(cx).value().to_string();
        if !text.is_empty() && when::read(&text, self.clock) != Ok(time) {
            self.typed.update(cx, |typed, cx| typed.set_value("", window, cx));
        }
        let (from, to) = self.ends();
        self.cursor = from.date();
        self.month = first_of(from.date());
        for (field, at) in [(&self.start, from), (&self.end, to)] {
            let text = clock_text(at, Upto::Minute);
            field.update(cx, |field, cx| field.set_value(text, window, cx));
        }
        cx.notify();
    }

    fn type_in(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.anchor = None;
        if text.trim().is_empty() {
            self.wrong = None;
            return cx.notify();
        }
        match when::read(text, self.clock) {
            Ok(time) => self.take(time, window, cx),
            Err(wrong) => {
                self.wrong = Some(wrong);
                cx.notify();
            }
        }
    }

    /// An end after `from`, and never later than now.
    fn set(&mut self, from: OffsetDateTime, to: OffsetDateTime, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.clock.0;
        if from >= now {
            self.wrong = Some(when::TO_COME);
        } else if from >= to {
            self.wrong = Some(when::WRONG_ORDER);
        } else {
            return self.take(Time::Between(from, to.min(now)), window, cx);
        }
        cx.notify();
    }

    fn at(&self, day: Date, time: time::Time) -> OffsetDateTime {
        PrimitiveDateTime::new(day, time).assume_offset(self.clock.1)
    }

    fn whole_days(&mut self, first: Date, last: Date, window: &mut Window, cx: &mut Context<Self>) {
        let (start, end) = (first.min(last), first.max(last));
        let late = time::Time::from_hms(23, 59, 59).unwrap_or(time::Time::MIDNIGHT);
        let (from, to) = (self.at(start, time::Time::MIDNIGHT), self.at(end, late));
        let month = self.month;
        self.set(from, to, window, cx);
        // Choosing a day of the month before or after doesn't move the calendar under the pointer.
        self.month = month;
        self.cursor = last;
    }

    /// A day was clicked: it is the first of two, or the second.
    fn pick(&mut self, day: Date, window: &mut Window, cx: &mut Context<Self>) {
        if day > self.today() {
            return;
        }
        match self.anchor.take() {
            Some(first) => self.whole_days(first, day, window, cx),
            None => {
                self.whole_days(day, day, window, cx);
                self.anchor = Some(day);
            }
        }
    }

    fn drag_to(&mut self, day: Date, window: &mut Window, cx: &mut Context<Self>) {
        let Some(first) = self.anchor else {
            return;
        };
        if day <= self.today() && day != self.cursor {
            self.whole_days(first, day, window, cx);
        }
    }

    /// After a drag over several days there is nothing more to choose.
    fn let_go(&mut self) {
        if self.anchor.is_some_and(|first| first != self.cursor) {
            self.anchor = None;
        }
    }

    /// What the two fields say is chosen while it is typed, and they are left as they are written.
    fn read_clocks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (from, to) = self.ends();
        let mut ends = [from, to];
        let mut typed = false;
        for (end, field) in ends.iter_mut().zip([&self.start, &self.end]) {
            let text = field.read(cx).value().to_string();
            if text == clock_text(*end, Upto::Minute) {
                continue;
            }
            let Some(time) = time_of_day(&text, true) else {
                self.wrong = Some(NOT_AN_HOUR);
                return cx.notify();
            };
            *end = self.at(end.date(), time);
            typed = true;
        }
        let [from, to] = ends;
        let now = self.clock.0;
        self.wrong = match () {
            _ if !typed => None,
            _ if from >= now => Some(when::TO_COME),
            _ if from >= to => Some(when::WRONG_ORDER),
            _ => {
                self.chosen = Time::Between(from, to.min(now));
                // Words that said something else are taken away.
                self.typed.update(cx, |words, cx| words.set_value("", window, cx));
                None
            }
        };
        cx.notify();
    }

    fn take_clock(&mut self, is_start: bool, window: &mut Window, cx: &mut Context<Self>) {
        let field = if is_start { &self.start } else { &self.end };
        let text = field.read(cx).value().to_string();
        let (from, to) = self.ends();
        let old = if is_start { from } else { to };
        // Unchanged, so that leaving the field never turns "the last hour" into two fixed moments.
        if text == clock_text(old, Upto::Minute) {
            return;
        }
        let Some(time) = time_of_day(&text, true) else {
            self.wrong = Some(NOT_AN_HOUR);
            return cx.notify();
        };
        let at = self.at(old.date(), time);
        match is_start {
            true => self.set(at, to, window, cx),
            false => self.set(from, at, window, cx),
        }
    }

    fn step_clock(&mut self, is_start: bool, by: Duration, window: &mut Window, cx: &mut Context<Self>) {
        let (from, to) = self.ends();
        match is_start {
            true => self.set(from + by, to, window, cx),
            false => self.set(from, to + by, window, cx),
        }
    }

    fn all_day(&self) -> bool {
        let (from, to) = self.ends();
        let ends_late = to.time().hour() == 23 && to.time().minute() == 59;
        from.time() == time::Time::MIDNIGHT && (ends_late || to == self.clock.0)
    }

    fn set_all_day(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (from, to) = self.ends();
        if on {
            return self.whole_days(from.date(), to.date(), window, cx);
        }
        self.set_hours(9, 17, window, cx);
    }

    fn set_hours(&mut self, start: u8, end: u8, window: &mut Window, cx: &mut Context<Self>) {
        let (from, to) = self.ends();
        let at = |day, hour| self.at(day, time::Time::from_hms(hour, 0, 0).unwrap_or(time::Time::MIDNIGHT));
        let (from, to) = (at(from.date(), start), at(to.date(), end));
        self.anchor = None;
        self.set(from, to, window, cx);
    }

    fn move_month(&mut self, by: i8, cx: &mut Context<Self>) {
        let next = match by < 0 {
            true => self.month.previous_day(),
            false => self.month.checked_add(Duration::days(31)),
        };
        if let Some(next) = next.map(first_of).filter(|m| *m <= self.today()) {
            self.month = next;
            self.cursor = next;
            cx.notify();
        }
    }

    fn whole_month(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.month;
        let last = first.replace_day(first.month().length(first.year())).unwrap_or(first);
        self.anchor = None;
        self.whole_days(first, last.min(self.today()), window, cx);
    }

    fn key_on_days(&mut self, key: &DayKey, window: &mut Window, cx: &mut Context<Self>) {
        let by = match key {
            DayKey::Before => -1,
            DayKey::After => 1,
            DayKey::WeekBefore => -7,
            DayKey::WeekAfter => 7,
            DayKey::Pick => return self.pick(self.cursor, window, cx),
        };
        let next = self.cursor.checked_add(Duration::days(by));
        if let Some(next) = next.filter(|d| *d <= self.today()) {
            self.cursor = next;
            self.month = first_of(next);
            cx.notify();
        }
    }

    /// Enter, for a page that takes the key before the fields do: false when the keyboard is elsewhere.
    pub fn entered(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let holds = |field: &Entity<InputState>| field.focus_handle(cx).is_focused(window);
        let (typed, start, end) = (holds(&self.typed), holds(&self.start), holds(&self.end));
        match () {
            _ if typed => self.show(cx),
            _ if start => self.take_clock(true, window, cx),
            _ if end => self.take_clock(false, window, cx),
            _ => return false,
        }
        true
    }

    pub fn show(&mut self, cx: &mut Context<Self>) {
        if self.wrong.is_none() {
            cx.emit(Chose::Time(self.chosen));
        }
    }

    /// `Fri 25 Dec, 14:00 to 16:00`, or what moves with the clock: `Last 2 hours`.
    fn said(&self) -> String {
        if !matches!(self.chosen, Time::Between(..)) {
            return self.chosen.label(self.clock);
        }
        let (from, to) = self.ends();
        let today = self.today();
        let (first, last) = (day_name(from.date(), today), day_name(to.date(), today));
        let one = from.date() == to.date();
        let (from, to) = (clock_text(from, Upto::Minute), clock_text(to, Upto::Minute));
        match (self.all_day(), one) {
            (true, true) => format!("{first}, all day"),
            (true, false) => format!("{first} to {last}, all day"),
            (false, true) => format!("{first}, {from} to {to}"),
            (false, false) => format!("{first} {from} to {last} {to}"),
        }
    }

    fn length(&self) -> String {
        let (from, to) = self.ends();
        if self.all_day() {
            return plural((to.date() - from.date()).whole_days() + 1, "day", "days");
        }
        let minutes = (to - from).whole_minutes();
        match minutes {
            ..60 => plural(minutes, "minute", "minutes"),
            60..2880 if minutes % 60 == 0 => plural(minutes / 60, "hour", "hours"),
            60..2880 => format!("{:.1} hours", minutes as f64 / 60.),
            _ => plural((minutes + 720) / 1440, "day", "days"),
        }
    }

    fn render_ranges(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let row = |id: String, label: &'static str| Button::new(id).fitted().ghost().justify_start().label(label);
        let ranges = RANGES.map(|(label, said)| {
            row(format!("time-range-{said}"), label).on_click(cx.listener(move |this, _, window, cx| {
                this.anchor = None;
                if let Ok(time) = when::read(said, this.clock) {
                    this.take(time, window, cx);
                }
            }))
        });
        let recent = RECENT.map(|(label, seconds)| {
            row(format!("time-recent-{seconds}"), label).on_click(cx.listener(move |this, _, window, cx| {
                this.anchor = None;
                this.take(Time::Last(seconds), window, cx);
            }))
        });
        v_flex()
            .flex_none()
            .w(width::MAP)
            .items_start()
            .p(space::SM)
            .border_r_1()
            .border_color(cx.theme().border)
            .children(ranges)
            .child(div().px(space::SM).pt(space::SM).text_small().child("Recent"))
            .children(recent)
    }

    fn render_day(&self, day: Date, focused: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (from, to) = self.ends();
        let inside = day >= from.date() && day <= to.date();
        let edge = day == from.date() || day == to.date();
        let later = day > self.today();
        let quiet = day.month() != self.month.month() || self.at(day, time::Time::MIDNIGHT) < self.clock.0 - KEPT;
        let pointed = day == self.cursor && focused;
        let theme = cx.theme();
        let (fill, ink) = match () {
            _ if edge => (Some(theme.primary), theme.primary_foreground),
            _ if inside => (Some(roles(cx).accent_soft), theme.foreground),
            _ if quiet || later => (None, roles(cx).quiet),
            _ => (None, theme.foreground),
        };
        let name = format!("time-day-{}-{:02}-{:02}", day.year(), day.month() as u8, day.day());
        h_flex()
            .id(crate::ui::id(name))
            .flex_1()
            .h(height::field())
            .justify_center()
            .border_1()
            .border_color(if pointed {
                theme.ring
            } else {
                gpui_kit::transparent_black()
            })
            .rounded(theme.radius)
            .when_some(fill, |cell, fill| cell.bg(fill))
            .text_color(ink)
            .when(day == self.today(), |cell| cell.underline())
            .when(later, |cell| cell.opacity(0.4))
            .role(Role::Button)
            .aria_label(SharedString::from(day_name(day, self.today())))
            .aria_selected(inside)
            .child(day.day().to_string())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| this.pick(day, window, cx)),
            )
            .on_mouse_move(cx.listener(move |this, event: &gpui_kit::MouseMoveEvent, window, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    this.drag_to(day, window, cx);
                }
            }))
            .test_support()
    }

    fn render_calendar(&self, focused: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let month = self.month;
        let back = month.weekday().number_days_from_monday();
        let first = month.checked_sub(Duration::days(back.into())).unwrap_or(month);
        let weeks: Vec<_> = (0..6)
            .map(|week| {
                let days: Vec<_> = (0..7)
                    .filter_map(|day| first.checked_add(Duration::days(week * 7 + day)))
                    .map(|day| self.render_day(day, focused, cx))
                    .collect();
                h_flex().children(days)
            })
            .collect();
        let names = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
            .map(|name| h_flex().flex_1().justify_center().text_small().child(name));
        let title = SharedString::from(format!("{} {}", month.month(), month.year()));
        let at_last = first_of(self.today()) <= month;
        let head = h_flex()
            .justify_between()
            .child(
                icon_button("time-month-before", IconName::ChevronLeft, "Month before")
                    .on_click(cx.listener(|this, _, _, cx| this.move_month(-1, cx))),
            )
            .child(
                Button::new("time-month")
                    .fitted()
                    .ghost()
                    .label(title)
                    .tooltip("Choose the whole month")
                    .on_click(cx.listener(|this, _, window, cx| this.whole_month(window, cx))),
            )
            .child(
                icon_button("time-month-after", IconName::ChevronRight, "Month after")
                    .disabled(at_last)
                    .on_click(cx.listener(|this, _, _, cx| this.move_month(1, cx))),
            );
        v_flex()
            .flex_1()
            .px(space::MD)
            .py(space::SM)
            .gap(space::XXS)
            .child(head)
            .child(h_flex().children(names))
            .child(
                v_flex()
                    .id("time-days")
                    .test_support()
                    .role(Role::Group)
                    .aria_label("Days")
                    .gap(space::XXS)
                    .track_focus(&self.days)
                    .key_context("TimeDays")
                    .on_action(cx.listener(Self::key_on_days))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.let_go()))
                    .children(weeks),
            )
    }

    fn render_clock(&self, is_start: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (from, to) = self.ends();
        let (id, side, at, field) = match is_start {
            true => ("time-start", "From", from, &self.start),
            false => ("time-end", "To", to, &self.end),
        };
        let name = if is_start { "Start time" } else { "End time" };
        h_flex()
            .gap(space::SM)
            .child(format!("{side} {}", day_name(at.date(), self.today())))
            .child(
                div()
                    .w(width::FACT)
                    .key_context("TimeClock")
                    .on_action(cx.listener(move |this, key: &ClockKey, window, cx| {
                        let by = match key {
                            ClockKey::Later => STEP,
                            ClockKey::Earlier => -STEP,
                        };
                        this.step_clock(is_start, by, window, cx);
                    }))
                    .child(Input::new(field).fitted().aria_label(name).id(id)),
            )
    }

    fn render_foot(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let length = SharedString::from(self.length());
        h_flex()
            .gap(space::SM)
            .p(space::MD)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(dialog::says("time-length", Tone::Quiet, length, cx))
            .child(div().flex_1())
            .child(
                Button::new("time-cancel")
                    .fitted()
                    .outline()
                    .label("Cancel")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Chose::Nothing))),
            )
            .child(
                Button::new("show-time")
                    .fitted()
                    .primary()
                    .label("Show this time")
                    .disabled(self.wrong.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.show(cx))),
            )
    }
}

impl Focusable for TimeCard {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.typed.focus_handle(cx)
    }
}

impl Render for TimeCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let says = match self.wrong {
            Some(wrong) => dialog::says("time-wrong", Tone::Danger, wrong, cx),
            None => dialog::says("time-says", Tone::Quiet, self.said(), cx),
        };
        let (from, _) = self.ends();
        let gone = (from < self.clock.0 - KEPT).then(|| {
            dialog::says(
                "time-old",
                Tone::Warning,
                "Log lines older than about 30 days may be gone.",
                cx,
            )
        });
        let all_day = Checkbox::new("time-all-day")
            .label("All day")
            .checked(self.all_day())
            .on_click(cx.listener(|this, on: &bool, window, cx| this.set_all_day(*on, window, cx)));
        let parts = PARTS.map(|(label, start, end)| {
            Button::new(label)
                .fitted()
                .ghost()
                .label(label)
                .on_click(cx.listener(move |this, _, window, cx| this.set_hours(start, end, window, cx)))
        });
        let border = cx.theme().border;
        v_flex()
            .w(width::LAYER)
            .text_body()
            .child(
                v_flex()
                    .gap(space::SM)
                    .p(space::MD)
                    .border_b_1()
                    .border_color(border)
                    .child(
                        Input::new(&self.typed)
                            .fitted()
                            .aria_label("The time, in words")
                            .id("time-type"),
                    )
                    .child(says),
            )
            .child(
                h_flex()
                    .items_start()
                    .border_b_1()
                    .border_color(border)
                    .child(self.render_ranges(cx))
                    .child(self.render_calendar(self.days.is_focused(window), cx)),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(space::LG)
                    .px(space::MD)
                    .pt(space::MD)
                    .child(self.render_clock(true, cx))
                    .child(self.render_clock(false, cx))
                    .child(all_day),
            )
            .child(h_flex().flex_wrap().px(space::SM).pt(space::XS).children(parts))
            .children(gone.map(|gone| div().px(space::MD).pb(space::SM).child(gone)))
            .child(self.render_foot(cx))
    }
}

fn first_of(day: Date) -> Date {
    day.replace_day(1).unwrap_or(day)
}

/// `Fri 25 Dec`, with the year when it is not this one.
fn day_name(day: Date, today: Date) -> String {
    let weekday = &day.weekday().to_string()[..3];
    let month: Month = day.month();
    let month = &month.to_string()[..3];
    match day.year() == today.year() {
        true => format!("{weekday} {} {month}", day.day()),
        false => format!("{weekday} {} {month} {}", day.day(), day.year()),
    }
}

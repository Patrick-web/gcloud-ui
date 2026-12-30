//! Short messages in the corner. The toolkit keeps the order and the state of its own list to itself,
//! so this is a list of ours: failures in front, a deck from four on, and a way there by keyboard.

use super::deck;
use crate::ui::controls::Tone;
use gpui_kit::component::{ActiveTheme as _, Theme};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, Global, KeyBinding, Pixels, ScrollHandle, SharedString, Task, WeakFocusHandle,
    Window, actions, px,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

actions!(messages, [GoToMessages, CloseMessage, MessageAbove, MessageBelow]);

pub(super) type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// From here on they lie on each other.
pub(super) const MANY: usize = 4;
/// How long one stays that needs no answer.
pub(super) const READ: Duration = Duration::from_secs(5);
/// How long a new one lies on top, also of failures.
const FRESH: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(50);
pub(super) const FADE: Duration = Duration::from_millis(150);

pub(super) struct Message {
    pub(super) id: u64,
    about: Option<SharedString>,
    pub(super) tone: Tone,
    pub(super) text: SharedString,
    pub(super) action: Option<(SharedString, Run)>,
    pub(super) times: usize,
    /// None: it stays until it is closed.
    pub(super) left: Option<Duration>,
    /// Closed, and still fading.
    leaving: Option<Duration>,
    pub(super) card: FocusHandle,
    /// Its first button.
    pub(super) button: FocusHandle,
}

impl Message {
    pub(super) fn gone(&self) -> bool {
        self.leaving.is_some()
    }

    fn weight(&self) -> u8 {
        match self.tone {
            Tone::Danger => 2,
            Tone::Warning => 1,
            _ => 0,
        }
    }

    pub(super) fn spoken(&self) -> SharedString {
        match self.times {
            1 => self.text.clone(),
            n => format!("{}, {n} times", self.text).into(),
        }
    }
}

/// The messages of the window.
pub struct Messages {
    /// As they arrived.
    pub(super) all: Vec<Message>,
    next: u64,
    /// What just arrived, and for how long it still counts as new.
    fresh: Option<(u64, Duration)>,
    /// Opened by a click.
    pub(super) open: bool,
    /// The pointer is over them.
    pub(super) over: bool,
    pub(super) focus: FocusHandle,
    pub(super) more: FocusHandle,
    pub(super) scroll: ScrollHandle,
    pub(super) heights: Rc<RefCell<HashMap<u64, Pixels>>>,
    /// Where the keyboard was before it came here.
    back: Option<WeakFocusHandle>,
    clock: Option<Task<()>>,
}

struct Current(Entity<Messages>);

impl Global for Current {}

impl Messages {
    /// The list that everything below adds to. The shell draws it.
    pub fn install(cx: &mut App) -> Entity<Messages> {
        let messages = cx.new(|cx| Messages {
            all: vec![],
            next: 0,
            fresh: None,
            open: false,
            over: false,
            focus: cx.focus_handle(),
            more: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            heights: Rc::default(),
            back: None,
            clock: None,
        });
        cx.set_global(Current(messages.clone()));
        messages
    }

    pub(super) fn count(&self) -> usize {
        self.all.iter().filter(|m| !m.gone()).count()
    }

    pub(super) fn failures(&self) -> usize {
        self.all.iter().filter(|m| !m.gone() && m.tone == Tone::Danger).count()
    }

    /// Whether each one stands by itself.
    pub(super) fn apart(&self, window: &Window, cx: &App) -> bool {
        self.count() < MANY || self.open || self.over || self.focus.contains_focused(window, cx)
    }

    /// From the back to the front, as places in `all`. The front one is nearest to the corner.
    pub(super) fn order(&self, apart: bool) -> Vec<usize> {
        let fresh = self.fresh.filter(|_| !apart).map(|f| f.0);
        let mut order: Vec<usize> = (0..self.all.len()).collect();
        order.sort_by_key(|&i| (fresh == Some(self.all[i].id), self.all[i].weight(), i));
        order
    }

    fn add(&mut self, new: New, cx: &mut Context<Self>) {
        // Two with a button are never one: each button undoes something else.
        let same = self.all.iter_mut().find(|m| {
            let about = m.about.is_some() && m.about == new.about;
            let plain = m.action.is_none() && new.action.is_none() && m.about == new.about;
            !m.gone() && (about || plain && m.text == new.text && m.tone == new.tone)
        });
        let left = (!new.stays).then_some(READ);
        let id = match same {
            Some(m) => {
                m.times = if m.text == new.text { m.times + 1 } else { 1 };
                (m.tone, m.text, m.action, m.left) = (new.tone, new.text, new.action, left);
                m.id
            }
            None => {
                self.next += 1;
                self.all.push(Message {
                    id: self.next,
                    about: new.about,
                    tone: new.tone,
                    text: new.text,
                    action: new.action,
                    times: 1,
                    left,
                    leaving: None,
                    card: cx.focus_handle(),
                    button: cx.focus_handle(),
                });
                self.next
            }
        };
        self.fresh = Some((id, FRESH));
        cx.notify();
    }

    fn start_clock(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.clock.is_some() {
            return;
        }
        self.clock = Some(cx.spawn_in(window, async move |this, cx| {
            let mut last = cx.background_executor().now();
            loop {
                cx.background_executor().timer(TICK).await;
                let now = cx.background_executor().now();
                let on = this.update_in(cx, |this, window, cx| this.tick(now - last, window, cx));
                last = now;
                if !on.unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    /// Whether there is anything left to wait for.
    fn tick(&mut self, by: Duration, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        if let Some((_, left)) = &mut self.fresh {
            *left = left.saturating_sub(by);
            if left.is_zero() {
                self.fresh = None;
                changed = true;
            }
        }
        // Nobody misses one that went while they were reading, or looking at another app.
        let read = self.over || self.focus.contains_focused(window, cx) || !window.is_window_active();
        for m in &mut self.all {
            match (&mut m.leaving, &mut m.left) {
                (Some(fade), _) => *fade = fade.saturating_sub(by),
                (None, Some(left)) if !read => {
                    *left = left.saturating_sub(by);
                    // The bar of the time left is drawn again.
                    changed = true;
                    if left.is_zero() {
                        m.leaving = Some(FADE);
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        let before = self.all.len();
        self.all.retain(|m| m.leaving != Some(Duration::ZERO));
        changed |= self.all.len() != before;
        if self.count() < MANY {
            self.open = false;
        }
        if self.all.is_empty() {
            self.over = false;
        }
        if changed {
            let left = &self.all;
            self.heights
                .borrow_mut()
                .retain(|id, _| left.iter().any(|m| m.id == *id));
            cx.notify();
        }
        let on = self.fresh.is_some() || self.all.iter().any(|m| m.gone() || m.left.is_some());
        if !on {
            self.clock = None;
        }
        on
    }

    pub(super) fn close(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.all.iter_mut().find(|m| m.id == id && !m.gone()) else {
            return;
        };
        m.leaving = Some(FADE);
        // The keyboard goes on to the next one. It stays where it is when it was elsewhere.
        if m.card.contains_focused(window, cx) {
            match self.front() {
                Some(next) => self.go_to(next, window, cx),
                None => self.leave(window, cx),
            }
        }
        self.start_clock(window, cx);
        cx.notify();
    }

    /// The one nearest to the corner, once they stand apart.
    fn front(&self) -> Option<usize> {
        self.order(true).into_iter().rev().find(|&i| !self.all[i].gone())
    }

    fn go_to(&mut self, message: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.all[message].button.focus(window, cx);
        deck::show(self, message, window);
        cx.notify();
    }

    pub(super) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.back.take().and_then(|b| b.upgrade()) {
            Some(back) => back.focus(window, cx),
            // The shell gives the keyboard to the tool.
            None => window.blur(cx),
        }
        cx.notify();
    }

    /// To the messages, or back to where one was.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus.contains_focused(window, cx) {
            self.leave(window, cx);
        } else if let Some(front) = self.front() {
            self.back = window.focused(cx).map(|f| f.downgrade());
            self.go_to(front, window, cx);
        } else {
            let text = "No messages".into();
            self.add(New::plain(Tone::Warning, text), cx);
            self.start_clock(window, cx);
        }
    }

    /// Up and down go over the button above them, too.
    pub(super) fn step(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut order = self.order(true);
        order.retain(|&i| !self.all[i].gone());
        let holds = |&i: &usize| self.all[i].card.contains_focused(window, cx);
        match (order.iter().position(holds), up) {
            (Some(0), true) if order.len() >= MANY => self.more.focus(window, cx),
            (Some(at), true) if at > 0 => self.go_to(order[at - 1], window, cx),
            (Some(at), false) if at + 1 < order.len() => self.go_to(order[at + 1], window, cx),
            (None, false) if !order.is_empty() => self.go_to(order[0], window, cx),
            _ => {}
        }
    }

    pub(super) fn close_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.all.iter().find(|m| m.card.contains_focused(window, cx)) {
            Some(m) => self.close(m.id, window, cx),
            None => self.leave(window, cx),
        }
    }
}

struct New {
    about: Option<SharedString>,
    tone: Tone,
    text: SharedString,
    action: Option<(SharedString, Run)>,
    stays: bool,
}

impl New {
    fn plain(tone: Tone, text: SharedString) -> Self {
        Self {
            about: None,
            tone,
            text,
            action: None,
            stays: false,
        }
    }

    fn stays(mut self) -> Self {
        self.stays = true;
        self
    }

    fn push(self, window: &mut Window, cx: &mut App) {
        let Some(messages) = cx.try_global::<Current>().map(|c| c.0.clone()) else {
            return;
        };
        messages.update(cx, |messages, cx| {
            messages.add(self, cx);
            messages.start_clock(window, cx);
        });
    }
}

pub fn bind_keys(cx: &mut App) {
    let here = Some("Messages");
    cx.bind_keys([
        crate::ui::keys::bind("alt-t", GoToMessages, None),
        crate::ui::keys::bind("escape", CloseMessage, here),
        crate::ui::keys::bind("up", MessageAbove, here),
        crate::ui::keys::bind("down", MessageBelow, here),
    ]);
}

/// What the message with the keyboard says.
pub fn focused(window: &Window, cx: &App) -> Option<SharedString> {
    let messages = cx.try_global::<Current>()?.0.read(cx);
    let has = |m: &&Message| m.card.contains_focused(window, cx);
    messages.all.iter().find(has).map(|m| m.text.clone())
}

/// Above the bars at the bottom of every window.
pub fn floor(font_size: f32) -> Pixels {
    px(font_size * 5.)
}

/// Messages stay above something as high as this, such as a strip with buttons.
pub fn lift(by: Pixels, cx: &mut App) {
    let floor = floor(cx.theme().font_size.as_f32());
    if (cx.theme().notification.margins.bottom - floor - by).abs() > px(0.5) {
        cx.defer(move |cx| Theme::update(cx, |theme| theme.notification.margins.bottom = floor + by));
    }
}

pub fn done(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    New::plain(Tone::Good, text.into()).push(window, cx);
}

/// Done, with one thing that makes sense next, such as showing the file.
pub fn done_with(
    text: impl Into<SharedString>,
    label: impl Into<SharedString>,
    run: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let mut new = New::plain(Tone::Good, text.into()).stays();
    new.action = Some((label.into(), Rc::new(run)));
    new.push(window, cx);
}

/// How something went that can still be taken back, until `settled` is called for what it is about.
pub fn offer(
    about: SharedString,
    (tone, text): (Tone, String),
    (label, run): (&'static str, impl Fn(&mut Window, &mut App) + 'static),
    window: &mut Window,
    cx: &mut App,
) {
    let mut new = New::plain(tone, text.into()).stays();
    new.about = Some(about);
    new.action = Some((label.into(), Rc::new(run)));
    new.push(window, cx);
}

/// Why the last command did nothing. Goes away by itself.
pub fn warn(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    New::plain(Tone::Warning, text.into()).push(window, cx);
}

/// Something that happened while nobody may have been looking. Stays until it is closed.
pub fn important(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    New::plain(Tone::Warning, text.into()).stays().push(window, cx);
}

/// The same, until `settled` is called for what it is about.
pub fn important_about(about: SharedString, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let mut new = New::plain(Tone::Warning, text.into()).stays();
    new.about = Some(about);
    new.push(window, cx);
}

/// Takes the message away that is no longer true.
pub fn settled(about: SharedString, window: &mut Window, cx: &mut App) {
    let Some(messages) = cx.try_global::<Current>().map(|c| c.0.clone()) else {
        return;
    };
    messages.update(cx, |messages, cx| {
        let it = messages
            .all
            .iter()
            .find(|m| !m.gone() && m.about.as_ref() == Some(&about));
        if let Some(id) = it.map(|m| m.id) {
            messages.close(id, window, cx);
        }
    });
}

/// Something of this is on its way. What is said about it next takes this message's place.
pub fn working(about: SharedString, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    said_about(about, New::plain(Tone::Busy, text.into()).stays(), window, cx);
}

/// `done`, in the place of what was said about this before.
pub fn done_about(about: SharedString, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    said_about(about, New::plain(Tone::Good, text.into()), window, cx);
}

/// `failed`, in the place of what was said about this before.
pub fn failed_about(about: SharedString, text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    said_about(about, New::plain(Tone::Danger, text.into()).stays(), window, cx);
}

fn said_about(about: SharedString, mut new: New, window: &mut Window, cx: &mut App) {
    new.about = Some(about);
    new.push(window, cx);
}

/// Stays until it is closed.
pub fn failed(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    New::plain(Tone::Danger, text.into()).stays().push(window, cx);
}

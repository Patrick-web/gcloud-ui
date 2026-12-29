//! What is known about one thing, in groups, as lines that the keyboard goes through and copies.

use crate::ui;
use crate::ui::actions::{CopyCell, CursorDown, CursorUp, OpenCursor};
use crate::ui::controls::{Tone, icon_button};
use crate::ui::details::{self, Field, Value};
use crate::ui::tokens::{TextStyle as _, space};
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, Point, Role, ScrollHandle, SharedString, TestSupportExt as _,
    Window, div,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FactLine {
    pub name: String,
    pub value: String,
    /// More of it, on pointing and for a screen reader.
    pub exact: Option<String>,
    /// What is copied, when that is not the value.
    pub raw: Option<String>,
    /// What it means, below it.
    pub note: Option<String>,
    /// What the name means, on pointing at it. Without one, the app's own sentence for the name.
    pub help: Option<&'static str>,
    /// Something to look at twice.
    pub tone: Option<Tone>,
    /// The sign of that, when this thing has another one elsewhere than the tone's own.
    pub sign: Option<IconName>,
    /// Written for a machine: a condition or an address.
    pub code: bool,
    /// Where it leads: what the button says, and what is handed on when it is pressed.
    pub way: Option<(&'static str, String)>,
    /// What else can be done with it, in a menu. Copying is then one of them.
    pub menu: Vec<&'static str>,
    /// A text of several lines: it has all the width, below its name.
    pub wide: bool,
}

/// The way of a line was followed.
pub struct Followed(pub String);

/// An entry of the menu of a line was chosen.
pub struct Picked {
    /// Which line, counted through all groups.
    pub fact: usize,
    pub entry: &'static str,
}

/// A title and what stands below it.
pub type FactGroup = (String, Vec<FactLine>);

pub struct FactList {
    groups: Vec<FactGroup>,
    label: &'static str,
    cursor: Option<usize>,
    scroll: ScrollHandle,
    focus: FocusHandle,
    marks: Vec<SharedString>,
}

impl EventEmitter<Followed> for FactList {}
impl EventEmitter<Picked> for FactList {}

impl FactList {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            groups: vec![],
            label: "",
            cursor: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            marks: vec![],
        }
    }

    /// `label` says what this is a list of.
    pub fn show(&mut self, groups: Vec<FactGroup>, label: &'static str, cx: &mut Context<Self>) {
        (self.groups, self.label) = (groups, label);
        let all = self.groups.iter().map(|g| g.1.len()).sum::<usize>();
        self.cursor = self.cursor.filter(|c| *c < all);
        cx.notify();
    }

    /// Words to mark in the values, such as those of the search that found this.
    pub fn mark(&mut self, words: Vec<SharedString>, cx: &mut Context<Self>) {
        if self.marks != words {
            self.marks = words;
            cx.notify();
        }
    }

    /// For another thing: from the top, without losing the keyboard.
    pub fn restart(&mut self) {
        self.cursor = None;
        self.scroll.set_offset(Point::default());
    }

    fn get(&self, index: usize) -> Option<&FactLine> {
        self.groups.iter().flat_map(|g| &g.1).nth(index)
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.groups.iter().map(|g| g.1.len()).sum::<usize>().saturating_sub(1);
        let to = self.cursor.map_or(0, |c| c.saturating_add_signed(by).min(last));
        self.cursor = Some(to);
        // A title stands above each group.
        let (mut before, mut titles) = (0, 0);
        for (_, facts) in &self.groups {
            titles += 1;
            if to < before + facts.len() {
                break;
            }
            before += facts.len();
        }
        self.scroll.scroll_to_item(to + titles);
        cx.notify();
    }

    fn copy(&self, index: usize, window: &mut Window, cx: &mut App) {
        if let Some(f) = self.get(index) {
            let value = f.raw.clone().unwrap_or_else(|| f.value.clone());
            ui::copy_field(f.name.to_string(), &f.name, value, cx);
            ui::notice::done(format!("Copied: {}", f.name), window, cx);
        }
    }

    fn render_fact(&self, index: usize, f: &FactLine, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let at_cursor = self.cursor == Some(index);
        let more = f.exact.iter().map(|e| format!(", {e}"));
        let more = more.chain(f.note.iter().map(|n| format!(". {n}"))).collect::<String>();
        let copy = icon_button(
            ui::id(format!("copy-fact-{index}")),
            IconName::Copy,
            format!("Copy: {}", f.name),
        );
        // What can be done with the line under the cursor is one Tab or Enter away.
        let copy = copy
            .xsmall()
            .tab_stop(at_cursor)
            .on_click(cx.listener(move |this, _, window, cx| this.copy(index, window, cx)));
        let end = match f.menu.is_empty() {
            true => copy.into_any_element(),
            false => {
                let (list, entries) = (cx.weak_entity(), f.menu.clone());
                icon_button(
                    ui::id(format!("fact-menu-{index}")),
                    IconName::Ellipsis,
                    format!("More for: {}", f.name),
                )
                .xsmall()
                .tab_stop(at_cursor)
                .dropdown_menu(move |menu, _, _| {
                    entries.iter().fold(menu, |menu, entry| {
                        let (list, entry) = (list.clone(), *entry);
                        menu.item(PopupMenuItem::new(entry).on_click(move |_, _, cx| {
                            list.update(cx, |_, cx| cx.emit(Picked { fact: index, entry })).ok();
                        }))
                    })
                })
                .into_any_element()
            }
        };
        let value = match f.code {
            true => Value::Code(f.value.clone().into()),
            false => Value::text(f.value.clone()),
        };
        let mut field = Field::new(format!("fact-{index}"), f.name.clone(), value)
            .spoken(format!("{}: {}{more}", f.name, f.value))
            .chosen(at_cursor)
            .stops(at_cursor)
            .keyboard(at_cursor && self.focus.is_focused(window))
            .wide(f.wide)
            .marks(self.marks.clone())
            .end(end);
        if let Some((label, target)) = &f.way {
            let target = target.clone();
            field = field.way(
                icon_button(ui::id(format!("follow-fact-{index}")), IconName::ArrowRight, *label)
                    .xsmall()
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Followed(target.clone())))),
            );
        }
        if let Some(tone) = f.tone {
            field = field.tone(tone);
        }
        if let Some(sign) = &f.sign {
            field = field.sign(*sign);
        }
        if let Some(help) = f.help.or_else(|| cloud_core::explain::of(&f.name)) {
            field = field.help(help);
        }
        if let Some(exact) = &f.exact {
            field = field.tip(exact.clone());
        }
        if let Some(note) = &f.note {
            field = field.note(note.clone());
        }
        field
            .draw(cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.cursor = Some(index);
                this.focus.focus(window, cx);
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Focusable for FactList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for FactList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Wherever the keyboard is, something shows it: a list reached with Tab starts at its top.
        if self.cursor.is_none() && self.focus.is_focused(window) {
            self.cursor = Some(0);
        }
        let mut lines = vec![];
        let mut index = 0;
        for (at, (title, facts)) in self.groups.iter().enumerate() {
            lines.push(details::group(format!("facts-{at}"), title.clone(), cx).into_any_element());
            for f in facts {
                lines.push(self.render_fact(index, f, window, cx));
                index += 1;
            }
        }
        div()
            .size_full()
            .child(
                v_flex()
                    .id("facts")
                    .test_support()
                    .role(Role::List)
                    .aria_label(self.label)
                    .key_context("Facts")
                    .track_focus(&self.focus.clone().tab_stop(true))
                    .track_scroll(&self.scroll)
                    .size_full()
                    .overflow_y_scroll()
                    .pb(space::MD)
                    .text_body()
                    .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
                    .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
                    .on_action(cx.listener(|this, _: &OpenCursor, window, cx| {
                        // Enter on the button of a line presses that button.
                        if !this.focus.is_focused(window) {
                            return cx.propagate();
                        }
                        let fact = this.cursor.and_then(|i| this.get(i));
                        match fact.map(|f| (f.way.clone(), f.menu.is_empty())) {
                            Some((Some((_, target)), _)) => cx.emit(Followed(target)),
                            Some((None, false)) => window.focus_next(cx),
                            _ => cx.propagate(),
                        }
                    }))
                    .on_action(cx.listener(|this, _: &CopyCell, window, cx| {
                        if let Some(i) = this.cursor {
                            this.copy(i, window, cx)
                        }
                    }))
                    .children(lines),
            )
            .vertical_scrollbar(&self.scroll)
    }
}

//! Commands that lists of every tool share.

use super::tokens::height;
use gpui_kit::component::menu::ShowContextMenu;
use gpui_kit::{Action, App, NoAction, Pixels, ScrollHandle, Window, actions, point};

actions!(
    lists,
    [
        CursorUp, CursorDown, OpenCursor, CopyCell, Stop, Find, Export, ShowPanel, RowAbove, RowBelow
    ]
);

/// Scrolls something that is only read, by the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Action)]
#[action(namespace = lists, no_json)]
pub enum ScrollList {
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    Start,
    End,
}

/// The keys of a calendar.
#[derive(Debug, Clone, Copy, PartialEq, Action)]
#[action(namespace = lists, no_json)]
pub enum DayKey {
    Before,
    After,
    WeekBefore,
    WeekAfter,
    Pick,
}

/// A time of day, a step later or earlier.
#[derive(Debug, Clone, Copy, PartialEq, Action)]
#[action(namespace = lists, no_json)]
pub enum ClockKey {
    Later,
    Earlier,
}

impl ScrollList {
    const KEYS: [(&'static str, ScrollList); 6] = [
        ("up", ScrollList::LineUp),
        ("down", ScrollList::LineDown),
        ("pageup", ScrollList::PageUp),
        ("pagedown", ScrollList::PageDown),
        ("home", ScrollList::Start),
        ("end", ScrollList::End),
    ];

    pub fn run(self, scroll: &ScrollHandle, window: &mut Window) {
        let line = height::row().to_pixels(window.rem_size());
        // One line stays in view, to read on from.
        let page = (scroll.bounds().size.height - line).max(line);
        let (now, most) = (-scroll.offset().y, scroll.max_offset().y);
        let to = match self {
            ScrollList::LineUp => now - line,
            ScrollList::LineDown => now + line,
            ScrollList::PageUp => now - page,
            ScrollList::PageDown => now + page,
            ScrollList::Start => Pixels::ZERO,
            ScrollList::End => most,
        };
        scroll.set_offset(point(scroll.offset().x, -to.min(most).max(Pixels::ZERO)));
        window.refresh();
    }
}

pub fn bind_keys(cx: &mut App) {
    // Tab would take the keyboard behind an open menu, and then Escape no longer closes it.
    let menu = Some("PopupMenu");
    cx.bind_keys([
        crate::ui::keys::bind("tab", NoAction, menu),
        crate::ui::keys::bind("shift-tab", NoAction, menu),
    ]);
    let column = Some("Column");
    cx.bind_keys([
        crate::ui::keys::bind("up", CursorUp, column),
        crate::ui::keys::bind("down", CursorDown, column),
        crate::ui::keys::bind("shift-f10", ShowContextMenu, column),
    ]);
    let listing = Some("Listing");
    cx.bind_keys([
        crate::ui::keys::bind("enter", OpenCursor, listing),
        crate::ui::keys::bind("cmd-c", CopyCell, listing),
    ]);
    let facts = Some("Facts");
    cx.bind_keys([
        crate::ui::keys::bind("up", CursorUp, facts),
        crate::ui::keys::bind("down", CursorDown, facts),
        crate::ui::keys::bind("enter", OpenCursor, facts),
        crate::ui::keys::bind("cmd-c", CopyCell, facts),
    ]);
    let days = Some("TimeDays");
    cx.bind_keys(
        [
            ("left", DayKey::Before),
            ("right", DayKey::After),
            ("up", DayKey::WeekBefore),
            ("down", DayKey::WeekAfter),
            ("enter", DayKey::Pick),
            ("space", DayKey::Pick),
        ]
        .map(|(key, step)| crate::ui::keys::bind(key, step, days)),
    );
    let clock = Some("TimeClock > Input");
    cx.bind_keys([
        crate::ui::keys::bind("up", ClockKey::Later, clock),
        crate::ui::keys::bind("down", ClockKey::Earlier, clock),
    ]);
    // A search field on top of the list hears them first.
    for context in ["Page", "Reading", "Shortcuts", "Shortcuts > Input", "Code", "Learn"] {
        cx.bind_keys(ScrollList::KEYS.map(|(key, step)| crate::ui::keys::bind(key, step, Some(context))));
    }
}

//! Every shortcut in one list, with a search. The keyboard scrolls it while one types.

use super::actions::{SHORTCUTS, Shortcut};
use crate::tools::TOOLS;
use crate::ui::actions::ScrollList;
use crate::ui::controls::search_field;
use crate::ui::dialog::{self, Frame as _};
use crate::ui::row::group_name;
use crate::ui::tokens::{TextStyle as _, space, width};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, Keystroke, Role, ScrollHandle, Subscription, TestSupportExt as _, Window, div, point, px,
};
use std::cell::Cell;

/// In rems, when the window is high enough.
const MOST: f32 = 40.;

struct Shortcuts {
    all: Vec<&'static Shortcut>,
    search: Entity<InputState>,
    scroll: ScrollHandle,
    _typed: Subscription,
}

/// Those that work everywhere come first, then the ones of the tool in use.
pub fn open(tool: usize, window: &mut Window, cx: &mut App) {
    let content = cx.new(|cx| Shortcuts::new(tool, window, cx));
    let first = Cell::new(true);
    crate::state::open_layer(window, cx, move |dialog, window, cx| {
        if first.replace(false) {
            let search = content.read(cx).search.clone();
            search.update(cx, |s, cx| s.focus(window, cx));
        }
        dialog
            .titled("Shortcuts", width::DIALOG, window, cx)
            .child(content.clone())
    });
}

impl Shortcuts {
    fn new(tool: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let here = TOOLS.get(tool).into_iter().flat_map(|t| t.shortcuts);
        let others = TOOLS.iter().enumerate().filter(|(i, _)| *i != tool);
        let others = others.flat_map(|(_, t)| t.shortcuts);
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Find a shortcut")
                .clean_on_escape()
        });
        Self {
            all: SHORTCUTS.iter().chain(here).chain(others).collect(),
            _typed: cx.subscribe(&search, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
            }),
            search,
            scroll: ScrollHandle::new(),
        }
    }

    /// Every word stands somewhere in what it does, or in its section.
    fn found(&self, cx: &App) -> Vec<&'static Shortcut> {
        let query = self.search.read(cx).value().to_lowercase();
        let fits = |s: &&&'static Shortcut| {
            let text = format!("{} {}", s.section, s.what).to_lowercase();
            query.split_whitespace().all(|word| text.contains(word))
        };
        self.all.iter().filter(fits).copied().collect()
    }
}

impl Render for Shortcuts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let found = self.found(cx);
        let mut sections: Vec<&'static str> = vec![];
        for s in &found {
            if !sections.contains(&s.section) {
                sections.push(s.section);
            }
        }
        let scroll = self.scroll.clone();
        let lines = |section: &'static str| {
            let all = found.iter().filter(move |s| s.section == section);
            all.map(|s| h_flex().justify_between().child(s.what).children(keys(s.keys)))
        };
        dialog::body()
            .key_context("Shortcuts")
            .on_action(move |step: &ScrollList, window, cx| {
                step.run(&scroll, window);
                cx.stop_propagation();
            })
            .child(search_field(&self.search, "Find a shortcut", cx))
            .child(
                v_flex()
                    .id("shortcuts")
                    .test_support()
                    .role(Role::Group)
                    .aria_label("Shortcuts")
                    .track_scroll(&self.scroll)
                    .max_h(crate::ui::list_height(MOST, true, window))
                    .overflow_y_scroll()
                    .gap(space::LG)
                    .when(sections.is_empty(), |list| {
                        list.child(div().text_body().child("No shortcut matches"))
                    })
                    .children(sections.into_iter().map(|section| {
                        v_flex()
                            .id(crate::ui::id(format!("shortcuts-{section}")))
                            .test_support()
                            .flex_none()
                            .gap(space::SM)
                            .child(group_name(section, cx))
                            .children(lines(section))
                    })),
            )
    }
}

pub(super) fn keys(keys: &'static str) -> Option<Kbd> {
    if keys == "escape" {
        // Its symbol is one that few people know.
        return Some(Kbd::label("esc"));
    }
    Keystroke::parse(crate::ui::keys::native(keys)).ok().map(Kbd::new)
}

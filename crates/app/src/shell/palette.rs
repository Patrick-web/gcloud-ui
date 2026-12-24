//! Cmd+K: everything by name.

use crate::state::PaletteEntry;
use crate::ui::states;
use cloud_core::fuzzy;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Keystroke, Window, div, rems};

/// More rows than this are slower to read than another letter is to type.
const LIMIT: usize = 60;

pub struct Palette {
    command: Entity<CommandState>,
    entries: Vec<(&'static str, PaletteEntry)>,
    query: String,
    rows: Vec<Vec<PaletteEntry>>,
}

impl Palette {
    pub fn new(entries: Vec<(&'static str, PaletteEntry)>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            command: cx.new(|cx| CommandState::new(window, cx)),
            entries,
            query: String::new(),
            rows: vec![],
        }
    }

    pub fn open(this: Entity<Self>, window: &mut Window, cx: &mut gpui_kit::App) {
        let first = std::cell::Cell::new(true);
        crate::state::open_layer(window, cx, move |dialog, window, cx| {
            if first.replace(false) {
                this.read(cx).command.clone().update(cx, |c, cx| c.focus(window, cx));
            }
            let content = this.clone();
            dialog
                .close_button(false)
                .p_0()
                .w(rems(42.5).to_pixels(window.rem_size()))
                .content(move |c, _, _| c.child(content.clone()))
        });
    }

    fn run(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.rows.get(index.section).and_then(|g| g.get(index.row)).cloned() else {
            return;
        };
        window.close_dialog(cx);
        // After the dialog gave the focus back, so the command reaches the view below.
        // The palette itself is gone by then, so the window does the waiting.
        window.defer(cx, move |window, cx| (entry.run)(window, cx));
    }

    /// Groups in the order of their best match.
    fn arrange(&self) -> Vec<(&'static str, Vec<PaletteEntry>)> {
        let best = fuzzy::rank(&self.entries, &self.query, LIMIT, |(group, e)| match *group {
            // Otherwise a search for a project would offer to change it before offering to open it.
            super::view::ACTIONS => e.label.to_string(),
            _ => format!("{} {}", e.label, e.detail),
        });
        let mut groups: Vec<(&'static str, Vec<PaletteEntry>)> = vec![];
        for (group, entry) in best {
            match groups.iter_mut().find(|(g, _)| g == group) {
                Some((_, list)) => list.push(entry.clone()),
                None => groups.push((group, vec![entry.clone()])),
            }
        }
        groups
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = self.arrange();
        self.rows = groups.iter().map(|(_, g)| g.clone()).collect();
        let view = cx.entity().downgrade();
        let on_query = {
            let view = view.clone();
            move |query: &str, _: &mut Window, cx: &mut gpui_kit::App| {
                view.update(cx, |this, cx| {
                    this.query = query.to_string();
                    cx.notify();
                })
                .ok();
            }
        };
        let mut command = Command::new(&self.command)
            .large()
            .bordered(false)
            .filterable(false)
            .placeholder("Find a table, bucket, project or action")
            .aria_label("Find anything")
            .max_h(rems(27.5))
            .empty(|_, _, cx| states::empty("Nothing matches", "Try fewer letters.", cx))
            .on_query(on_query)
            .on_confirm(move |index, window, cx| {
                view.update(cx, |this, cx| this.run(index, window, cx)).ok();
            });
        for (name, entries) in groups {
            command = command.group(CommandGroup::new().label(name).items(entries.into_iter().map(|e| {
                CommandItem::new().label(e.label.clone()).child(move |_, cx| {
                    h_flex()
                        .w_full()
                        .gap_3()
                        .child(Icon::new(e.icon).small().text_color(cx.theme().muted_foreground))
                        .child(div().flex_1().min_w_0().truncate().child(e.label.clone()))
                        .child(
                            div()
                                .max_w_72()
                                .truncate()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(e.detail.clone()),
                        )
                        .children(e.keys.and_then(|k| Keystroke::parse(k).ok()).map(Kbd::new))
                })
            })));
        }
        command
    }
}

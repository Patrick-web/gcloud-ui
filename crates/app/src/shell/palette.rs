//! Cmd+K: everything by name.

use super::commands::ACTIONS;
use super::switcher::projects_note;
use super::view::Shell;
use crate::state::PaletteEntry;
use crate::ui::states;
use cloud_core::fuzzy;
use gpui_kit::component::command::{Command, CommandGroup, CommandItem, CommandState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Keystroke, Rems, Subscription, Window, div, rems};

/// More rows than this are slower to read than another letter is to type.
const LIMIT: usize = 60;

/// As high as wanted, or as the window leaves room for beside the search field, a note and a help
/// line. Otherwise the layer cuts the list, and the selected line with it.
pub fn list_height(wanted: f32, note: bool, window: &Window) -> Rems {
    let window_height = window.viewport_size().height / window.rem_size();
    let beside = 9. + if note { 4. } else { 0. };
    rems(wanted.min(window_height * 0.9 - beside).max(6.))
}

pub struct Palette {
    command: Entity<CommandState>,
    shell: Entity<Shell>,
    query: String,
    rows: Vec<Vec<PaletteEntry>>,
    _shell: Subscription,
}

impl Palette {
    pub fn new(shell: Entity<Shell>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            command: cx.new(|cx| CommandState::new(window, cx)),
            query: String::new(),
            rows: vec![],
            // Projects can arrive while the palette is open.
            _shell: cx.observe(&shell, |_, _, cx| cx.notify()),
            shell,
        }
    }

    pub fn open(this: Entity<Self>, window: &mut Window, cx: &mut App) {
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
    fn arrange(&self, cx: &App) -> Vec<(&'static str, Vec<PaletteEntry>)> {
        let entries = self.shell.read(cx).palette_entries(&self.shell, cx);
        let best = fuzzy::rank(&entries, &self.query, LIMIT, |(group, e)| match *group {
            // Otherwise a search for a project would offer to change it before offering to open it.
            ACTIONS => e.label.to_string(),
            _ => format!("{} {}", e.label, e.detail),
        });
        let mut groups: Vec<(&'static str, Vec<PaletteEntry>)> = vec![];
        for (group, entry) in best {
            match groups.iter_mut().find(|(g, _)| g == group) {
                Some((_, list)) => list.push(entry.clone()),
                None => groups.push((group, vec![entry.clone()])),
            }
        }
        // One Enter must not change the project when the search was for something to open.
        let query = self.query.trim().to_lowercase();
        let named =
            |(_, list): &(&str, Vec<PaletteEntry>)| list.iter().any(|e| e.label.to_lowercase().starts_with(&query));
        if let Some(at) = groups.iter().position(|g| g.0 == ACTIONS)
            && !query.is_empty()
            && !named(&groups[at])
        {
            let actions = groups.remove(at);
            groups.push(actions);
        }
        groups
    }
}

impl Render for Palette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = self.arrange(cx);
        let note = projects_note(&self.shell, cx);
        let incomplete = note.is_some();
        self.rows = groups.iter().map(|(_, g)| g.clone()).collect();
        let view = cx.entity().downgrade();
        let on_query = {
            let view = view.clone();
            move |query: &str, _: &mut Window, cx: &mut App| {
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
            .max_h(list_height(27.5, incomplete, window))
            .empty(move |_, _, cx| match incomplete {
                true => states::empty(
                    "Nothing matches yet",
                    "The projects are not here, so this may be incomplete.",
                    cx,
                ),
                false => states::empty("Nothing matches", "Try fewer letters.", cx),
            })
            .on_query(on_query)
            .on_confirm(move |index, window, cx| {
                view.update(cx, |this, cx| this.run(index, window, cx)).ok();
            });
        for (name, entries) in groups {
            command = command.group(CommandGroup::new().label(name).items(entries.into_iter().map(|e| {
                CommandItem::new().label(described(&e)).child(move |_, cx| {
                    h_flex()
                        .w_full()
                        .gap_3()
                        .child(Icon::new(e.icon).small().text_color(cx.theme().muted_foreground))
                        .child(div().flex_1().min_w_0().truncate().child(e.label.clone()))
                        .when(e.production, |r| r.child(Tag::danger().xsmall().child("PRODUCTION")))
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
        v_flex().w_full().children(note).child(command)
    }
}

fn described(e: &PaletteEntry) -> String {
    let production = if e.production { ", production" } else { "" };
    format!("{} {}{production}", e.label, e.detail).trim_end().to_string()
}

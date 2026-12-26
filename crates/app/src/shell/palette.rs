//! Cmd+K: everything by name.

use super::commands::ACTIONS;
use super::switcher::projects_note;
use super::view::Shell;
use crate::state::PaletteEntry;
use crate::tools::TOOLS;
use crate::ui::controls;
use crate::ui::dialog::Frame as _;
use crate::ui::search_list::SearchList;
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, states};
use cloud_core::fuzzy;
use gpui_kit::component::command::{CommandGroup, CommandItem};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, Keystroke, Role, Subscription, TestSupportExt as _, Window, div};
use std::collections::HashMap;

/// More rows than this are slower to read than another letter is to type.
const LIMIT: usize = 60;

/// The rows of each tool before anything is typed.
const AT_FIRST: usize = 12;

pub struct Palette {
    list: SearchList<PaletteEntry>,
    shell: Entity<Shell>,
    query: String,
    /// The tools were asked to load what they offer.
    fed: bool,
    changes: Vec<Subscription>,
}

impl Palette {
    pub fn new(shell: Entity<Shell>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let changes = vec![cx.observe_in(&shell, window, |this, _, window, cx| {
            this.feed(window, cx);
            cx.notify();
        })];
        let mut this = Self {
            list: SearchList::new(window, cx),
            query: String::new(),
            fed: false,
            changes,
            shell,
        };
        this.feed(window, cx);
        this
    }

    /// Lets the tools load what they offer, as soon as a project is open: while the login is being
    /// checked there is none yet. Projects, databases and tables can arrive while the palette is open.
    fn feed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fed || !self.shell.update(cx, |s, cx| s.open_every_tool(window, cx)) {
            return;
        }
        self.fed = true;
        let view = cx.weak_entity();
        let again = move |cx: &mut App| {
            view.update(cx, |_, cx| cx.notify()).ok();
        };
        self.changes.extend(Shell::feed_palette(&self.shell, again, cx));
    }

    pub fn open(this: Entity<Self>, window: &mut Window, cx: &mut App) {
        let first = std::cell::Cell::new(true);
        crate::state::open_layer(window, cx, move |dialog, window, cx| {
            if first.replace(false) {
                this.update(cx, |this, cx| this.list.focus(window, cx));
            }
            let content = this.clone();
            dialog
                .close_button(false)
                .p_0()
                .framed(width::LAYER, window)
                .content(move |c, _, _| c.child(content.clone()))
        });
    }

    fn run(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.list.at(index) else {
            return;
        };
        window.close_dialog(cx);
        // After the dialog gave the focus back, so the command reaches the view below.
        // The palette itself is gone by then, so the window does the waiting.
        window.defer(cx, move |window, cx| (entry.run)(window, cx));
    }

    /// Groups in the order of their best match.
    fn arrange(&self, cx: &App) -> Vec<(&'static str, Vec<PaletteEntry>)> {
        if let Some((group, entry)) = self.shell.read(cx).palette_address(&self.shell, &self.query) {
            return vec![(group, vec![entry])];
        }
        let mut entries = self.shell.read(cx).palette_entries(&self.shell, cx);
        if self.query.trim().is_empty() {
            // Hundreds of tables would hide everything after them.
            let mut seen = HashMap::new();
            entries.retain(|(group, _)| {
                let n = seen.entry(*group).or_insert(0);
                *n += 1;
                *n <= AT_FIRST || !TOOLS.iter().any(|t| t.name == *group)
            });
        }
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
        let mut notes: Vec<AnyElement> = projects_note(&self.shell, cx).into_iter().collect();
        for (i, gap) in self.shell.read(cx).palette_gaps(cx).into_iter().enumerate() {
            let theme = cx.theme();
            notes.push(
                div()
                    .id(ui::id(format!("palette-gap-{i}")))
                    .test_support()
                    .role(Role::Status)
                    .aria_label(gap.clone())
                    .px(space::MD)
                    .py(space::SM)
                    .text_body()
                    .text_color(theme.muted_foreground)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(gap)
                    .into_any_element(),
            );
        }
        let incomplete = !notes.is_empty();
        let key = |group: &str, e: &PaletteEntry| format!("{group}: {}, {}", e.label, e.detail).into();
        let rows = groups.iter().map(|(group, entries)| {
            let entries = entries.iter().map(|e| (key(group, e), e.clone()));
            entries.collect()
        });
        self.list.set(&self.query, rows.collect(), window, cx);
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
        let words = "Find a table, bucket, project or action";
        let mut command = self
            .list
            .command(words, "Find anything", false, cx)
            .max_h(ui::list_height(27.5, incomplete, window))
            .empty(move |_, _, cx| match incomplete {
                true => states::empty(
                    "Nothing matches yet",
                    "Not everything is here yet, so this may be incomplete.",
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
                        .gap(space::MD)
                        .child(Icon::new(e.icon).small().text_color(cx.theme().muted_foreground))
                        .child(div().flex_1().min_w_0().truncate().child(e.label.clone()))
                        .when(e.production, |r| r.child(controls::production(cx)))
                        .child(
                            div()
                                .max_w(width::FIELD)
                                .truncate()
                                .text_body()
                                .text_color(cx.theme().muted_foreground)
                                .child(e.detail.clone()),
                        )
                        .children(e.keys.and_then(|k| Keystroke::parse(k).ok()).map(Kbd::new))
                })
            })));
        }
        v_flex().w_full().children(notes).child(self.list.frame(command))
    }
}

fn described(e: &PaletteEntry) -> String {
    let production = if e.production { ", production" } else { "" };
    format!("{} {}{production}", e.label, e.detail).trim_end().to_string()
}

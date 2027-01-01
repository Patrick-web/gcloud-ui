//! Cmd+K: everything by name.

use super::commands::{ACTIONS, GO_TO, LEARNING, PROJECTS};
use super::switcher::projects_note;
use super::view::Shell;
use crate::state::{Leads, PaletteEntry, PalettePage};
use crate::tools::TOOLS;
use crate::ui::controls;
use crate::ui::dialog::Frame as _;
use crate::ui::search_list::{SearchList, page_head};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, states};
use cloud_core::fuzzy;
use gpui_kit::assets::IconName;
use gpui_kit::base::actions::Cancel;
use gpui_kit::component::command::{CommandGroup, CommandItem};
use gpui_kit::component::input::Backspace;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Keystroke, Role, SharedString, Subscription, TestSupportExt as _, Window, div,
};
use std::collections::HashMap;

/// More rows than this are slower to read than another letter is to type.
const LIMIT: usize = 100;

/// The rows of the tool on screen before anything is typed.
const AT_FIRST: usize = 12;

/// The rows of each other tool, so that the projects after them keep their place however many
/// tools there are.
const OF_OTHERS: usize = 4;

/// A page with the lines of one kind.
struct Page {
    of: &'static PalettePage,
    /// What was typed on the first page, and the line that led here.
    from: (String, SharedString),
}

fn key(group: &str, e: &PaletteEntry) -> SharedString {
    format!("{group}: {}, {}", e.label, e.detail).into()
}

pub struct Palette {
    list: SearchList<PaletteEntry>,
    shell: Entity<Shell>,
    query: String,
    page: Option<Page>,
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
            page: None,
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
        let run = match entry.leads {
            Leads::Run(run) => run,
            Leads::Page(of) => {
                let from = (std::mem::take(&mut self.query), key(GO_TO, &entry));
                self.page = Some(Page { of, from });
                self.list.turn("", None, window, cx);
                return cx.notify();
            }
        };
        window.close_dialog(cx);
        // After the dialog gave the focus back, so the command reaches the view below.
        // The palette itself is gone by then, so the window does the waiting.
        window.defer(cx, move |window, cx| run(window, cx));
    }

    /// One step back, from a page to where it was opened. False on the first page.
    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.page.take() else {
            return false;
        };
        let (query, line) = page.from;
        self.list.turn(&query, Some(line), window, cx);
        self.query = query;
        cx.notify();
        true
    }

    /// Escape and Backspace leave a page when there is nothing more to clear.
    fn on_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.list.typed(cx).is_empty() && self.back(window, cx) {
            cx.stop_propagation();
        }
    }

    /// The lines of the page, all of them: it is there to look through.
    fn on_page(&self, page: &PalettePage, cx: &App) -> Vec<(&'static str, Vec<PaletteEntry>)> {
        let mut entries = self.shell.read(cx).palette_entries(&self.shell, cx);
        entries.retain(|(_, e)| e.page == Some(page));
        let best = fuzzy::rank(&entries, &self.query, usize::MAX, |(_, e)| {
            format!("{} {}", e.label, e.detail)
        });
        let found: Vec<_> = best.into_iter().map(|(_, e)| e.clone()).collect();
        match found.is_empty() {
            true => vec![],
            false => vec![(page.name, found)],
        }
    }

    /// Groups in the order of their best match.
    fn arrange(&self, cx: &App) -> Vec<(&'static str, Vec<PaletteEntry>)> {
        if let Some(page) = &self.page {
            return self.on_page(page.of, cx);
        }
        if let Some((group, entry)) = self.shell.read(cx).palette_address(&self.shell, &self.query, cx) {
            return vec![(group, vec![entry])];
        }
        let mut entries = self.shell.read(cx).palette_entries(&self.shell, cx);
        let current = TOOLS[self.shell.read(cx).state.tool].name;
        // A tool with pages of its own has them among the ways to a page.
        let pages = entries
            .iter()
            .any(|(group, e)| *group == current && matches!(e.leads, Leads::Page(_)));
        for (group, _) in entries.iter_mut().filter(|(_, e)| matches!(e.leads, Leads::Page(_))) {
            *group = GO_TO;
        }
        // The ways to a page come first, but not before what has to be done, such as signing in.
        let urgent = entries.iter().take_while(|(group, _)| *group == ACTIONS).count();
        // A tool without them doesn't lead with those of another tool.
        entries[urgent..].sort_by_key(|(group, _)| match *group {
            g if g == current && !pages => 0,
            GO_TO => 1,
            _ => 2,
        });
        if self.query.trim().is_empty() {
            // The lessons are found by name: there are too many of them to stand here.
            entries.retain(|(_, e)| !e.label.starts_with(LEARNING));
            // Hundreds of tables would hide everything after them.
            let mut seen = HashMap::new();
            entries.retain(|(group, _)| {
                let n = seen.entry(*group).or_insert(0);
                *n += 1;
                let most = if *group == current { AT_FIRST } else { OF_OTHERS };
                *n <= most || !TOOLS.iter().any(|t| t.name == *group)
            });
        }
        let best = fuzzy::rank(&entries, &self.query, LIMIT, |(group, e)| match *group {
            // Otherwise a search for a project would offer to change it before offering to open it.
            ACTIONS | GO_TO => e.label.to_string(),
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
        // Another tool's "Export" must not be taken for the one of the page on screen.
        let current = TOOLS[self.shell.read(cx).state.tool].name;
        let mine = groups.iter().position(|g| g.0 == current && named(g));
        let theirs = groups.iter().position(|g| TOOLS.iter().any(|t| t.name == g.0));
        if let (Some(mine), Some(theirs)) = (mine, theirs)
            && !query.is_empty()
            && theirs < mine
        {
            let group = groups.remove(mine);
            groups.insert(theirs, group);
        }
        for name in [GO_TO, ACTIONS] {
            if let Some(at) = groups.iter().position(|g| g.0 == name)
                && !query.is_empty()
                && !named(&groups[at])
            {
                let group = groups.remove(at);
                groups.push(group);
            }
        }
        // Several words from inside a command's name mean that command, not a thing with similar letters.
        let inside = format!(" {query}");
        let meant = |e: &PaletteEntry| query.contains(' ') && e.label.to_lowercase().contains(&inside);
        if !groups.iter().any(named)
            && let Some(at) = groups.iter().position(|g| g.0 == ACTIONS && g.1.iter().any(meant))
        {
            let mut actions = groups.remove(at);
            actions.1.sort_by_key(|e| !meant(e));
            groups.insert(0, actions);
        }
        groups
    }
}

impl Palette {
    /// Why something may be missing here.
    fn gaps(&self, cx: &App) -> Vec<String> {
        let shell = self.shell.read(cx);
        // A page misses only what its own tool did not load.
        let of = self.page.as_ref().map(|page| {
            let entries = shell.palette_entries(&self.shell, cx);
            let to = |e: &PaletteEntry| matches!(e.leads, Leads::Page(to) if to == page.of);
            entries.iter().find(|(_, e)| to(e)).map(|(tool, _)| *tool)
        });
        let gaps = shell.palette_gaps(cx).into_iter();
        gaps.filter(|(tool, _)| of.is_none_or(|of| of == Some(*tool)))
            .map(|(_, gap)| gap)
            .collect()
    }
}

impl Render for Palette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = self.arrange(cx);
        let page = self.page.as_ref().map(|p| p.of);
        let mut notes: Vec<AnyElement> = vec![];
        if page.is_none_or(|p| *p == PROJECTS) {
            notes.extend(projects_note(&self.shell, cx));
        }
        for (i, gap) in self.gaps(cx).into_iter().enumerate() {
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
        let (words, name) = match page {
            Some(p) => (p.find, p.find),
            None => ("Find a table, bucket, job, queue, account or action", "Find anything"),
        };
        let nothing_typed = self.query.trim().is_empty();
        // A task's name is one word with a number or a dash in it.
        let query = self.query.trim();
        let tasks = TOOLS[self.shell.read(cx).state.tool].id == crate::tools::scheduler::INFO.id
            && !query.contains(' ')
            && query.contains(|c: char| c.is_ascii_digit() || c == '-' || c == '_');
        let (try_this, not_yet) = match tasks {
            true => (
                "Try fewer letters. Tasks are found once their queue was opened.",
                "Not everything is here yet. Tasks are found once their queue was opened.",
            ),
            false => (
                "Try fewer letters.",
                "Not everything is here yet, so this may be incomplete.",
            ),
        };
        let mut command = self
            .list
            .command(words, name, false, cx)
            .max_h(ui::list_height(27.5, incomplete || page.is_some(), window))
            .empty(move |_, _, cx| match (incomplete, page) {
                (true, _) => states::empty(IconName::SearchX, "Nothing matches yet", not_yet, cx),
                (false, None) => states::empty(IconName::SearchX, "Nothing matches", try_this, cx),
                (false, Some(p)) if nothing_typed => {
                    states::empty(IconName::SearchX, p.none, "Press Backspace to look everywhere.", cx)
                }
                (false, Some(p)) => states::empty(
                    IconName::SearchX,
                    p.no_match,
                    "Try fewer letters, or press Escape twice to look everywhere.",
                    cx,
                ),
            })
            .on_query(on_query)
            .on_confirm(move |index, window, cx| {
                view.update(cx, |this, cx| this.run(index, window, cx)).ok();
            });
        for (name, entries) in groups {
            let group = match page {
                None => CommandGroup::new().label(name),
                // Its name stands above the search.
                Some(_) => CommandGroup::new(),
            };
            command = command.group(group.items(entries.into_iter().map(|e| {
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
                        .children(
                            e.keys
                                .and_then(|k| Keystroke::parse(crate::ui::keys::native(k)).ok())
                                .map(Kbd::new),
                        )
                })
            })));
        }
        let head = page.map(|p| {
            let back = ui::handler(cx, |this: &mut Self, window, cx| {
                this.back(window, cx);
            });
            page_head(p.name, back, cx)
        });
        v_flex()
            .w_full()
            // The ground of the list, so that the heading above it doesn't look like another piece.
            .bg(cx.theme().popover)
            .rounded(cx.theme().radius_lg)
            .capture_action(cx.listener(|this, _: &Cancel, window, cx| this.on_leave(window, cx)))
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| this.on_leave(window, cx)))
            .children(head)
            .children(notes)
            .child(self.list.frame(command))
    }
}

fn described(e: &PaletteEntry) -> String {
    let production = if e.production { ", production" } else { "" };
    format!("{} {}{production}", e.label, e.detail).trim_end().to_string()
}

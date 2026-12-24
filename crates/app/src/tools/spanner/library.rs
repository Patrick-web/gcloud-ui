//! The queries that ran and those that were kept, beside the list of tables.

use super::Common;
use super::actions::*;
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::{self, notice, prompt, states};
use cloud_core::format::{ago, duration_ms, parse_time, short_name};
use cloud_core::settings::{HistoryEntry, SavedQuery};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Role, ScrollStrategy, SharedString, Subscription,
    TestSupportExt as _, UniformListScrollHandle, Window, div, uniform_list,
};
use time::OffsetDateTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shelf {
    History,
    Saved,
}

#[derive(Clone)]
pub enum LibraryEvent {
    Open {
        database: String,
        sql: String,
        saved_as: Option<String>,
    },
    /// Tabs with this query follow its name. `None` when it was deleted.
    Renamed { from: String, to: Option<String> },
}

#[derive(Clone, PartialEq)]
enum Line {
    Ran(HistoryEntry),
    Kept(SavedQuery),
}

impl Line {
    fn sql(&self) -> &str {
        match self {
            Line::Ran(e) => &e.sql,
            Line::Kept(q) => &q.sql,
        }
    }

    fn database(&self) -> &str {
        match self {
            Line::Ran(e) => &e.database,
            Line::Kept(q) => &q.database,
        }
    }

    fn one_line(&self) -> String {
        self.sql().split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// What the buttons of this line call it.
    fn name(&self) -> String {
        match self {
            Line::Ran(_) => self.one_line().chars().take(80).collect(),
            Line::Kept(q) => q.name.clone(),
        }
    }

    fn details(&self) -> String {
        let database = short_name(self.database());
        match self {
            Line::Ran(e) => format!("{} · {database}", e.outcome),
            Line::Kept(_) => format!("{} · {database}", self.one_line()),
        }
    }

    /// Time and duration, which are never cut to make room for the rest.
    fn when(&self) -> Option<String> {
        let Line::Ran(e) = self else { return None };
        let when = parse_time(&e.at).map(|t| ago(t, OffsetDateTime::now_utc()));
        Some(format!("{} · {}", when.unwrap_or_default(), duration_ms(e.elapsed_ms)))
    }

    fn fits(&self, query: &str) -> bool {
        let all = match self {
            Line::Ran(e) => format!("{} {} {}", e.sql, short_name(&e.database), e.outcome),
            Line::Kept(q) => format!("{} {} {}", q.name, q.sql, short_name(&q.database)),
        }
        .to_lowercase();
        query.to_lowercase().split_whitespace().all(|w| all.contains(w))
    }
}

pub struct Library {
    common: Common,
    shelf: Shelf,
    search: Entity<InputState>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    lines: Vec<Line>,
    cursor: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<LibraryEvent> for Library {}

impl Library {
    pub fn new(common: Common, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a query"));
        let subscriptions = vec![
            cx.observe_global::<AppState>(|this: &mut Self, cx| this.arrange(cx)),
            cx.subscribe(&search, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.cursor = None;
                    this.arrange(cx);
                }
            }),
        ];
        Self {
            common,
            shelf: Shelf::History,
            search,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            lines: vec![],
            cursor: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn show(&mut self, shelf: Shelf, window: &mut Window, cx: &mut Context<Self>) {
        if self.shelf != shelf {
            self.shelf = shelf;
            self.cursor = None;
            self.scroll = UniformListScrollHandle::new();
            self.search.update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.arrange(cx);
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.search.update(cx, |s, cx| {
            s.focus(window, cx);
            let all = 0..s.value().len();
            s.set_selected_range(all, cx);
        });
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().to_string();
        let settings = AppState::settings(cx);
        let project = &*self.common.project;
        let mut lines: Vec<Line> = match self.shelf {
            Shelf::History => settings
                .history
                .get(project)
                .into_iter()
                .flatten()
                .cloned()
                .map(Line::Ran)
                .collect(),
            Shelf::Saved => {
                let mut all: Vec<_> = settings.saved_queries.get(project).cloned().unwrap_or_default();
                all.sort_by_key(|q| q.name.to_lowercase());
                all.into_iter().map(Line::Kept).collect()
            }
        };
        lines.retain(|l| l.fits(&query));
        if lines != self.lines {
            let at = self.cursor.and_then(|c| self.lines.get(c)).cloned();
            self.cursor = at.and_then(|a| lines.iter().position(|l| *l == a));
            self.lines = lines;
        }
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.lines.len() as isize - 1;
        if last < 0 {
            return;
        }
        let next = match self.cursor {
            Some(c) => (c as isize + by).clamp(0, last),
            None if by > 0 => 0,
            None => last,
        };
        self.cursor = Some(next as usize);
        self.scroll.scroll_to_item(next as usize, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(line) = self.lines.get(index) else { return };
        cx.emit(LibraryEvent::Open {
            database: line.database().to_string(),
            sql: line.sql().to_string(),
            saved_as: match line {
                Line::Kept(q) => Some(q.name.clone()),
                Line::Ran(_) => None,
            },
        });
    }

    fn edit_saved(&self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Vec<SavedQuery>)) {
        let project = self.common.project.to_string();
        AppState::edit_settings(cx, |s| edit(s.saved_queries.entry(project).or_default()));
    }

    fn delete(&mut self, line: Line, window: &mut Window, cx: &mut Context<Self>) {
        match line {
            Line::Ran(entry) => {
                let project = self.common.project.to_string();
                AppState::edit_settings(cx, |s| {
                    if let Some(list) = s.history.get_mut(&project) {
                        list.retain(|e| *e != entry);
                    }
                });
            }
            Line::Kept(query) => {
                self.edit_saved(cx, |l| l.retain(|q| q.name != query.name));
                cx.emit(LibraryEvent::Renamed {
                    from: query.name.clone(),
                    to: None,
                });
                let view = cx.entity();
                let text = format!("Deleted “{}”", query.name);
                let back = move |_: &mut Window, cx: &mut App| {
                    let query = query.clone();
                    view.update(cx, |this, cx| {
                        this.edit_saved(cx, |l| {
                            if !l.iter().any(|q| q.name == query.name) {
                                l.push(query);
                            }
                        })
                    });
                };
                notice::done_with(text, "Undo", back, window, cx);
            }
        }
    }

    fn rename(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let (view, old) = (cx.entity(), name.clone());
        let done = move |new: String, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                let project = this.common.project.to_string();
                let all = AppState::settings(cx).saved_queries.get(&project);
                if new != old && all.is_some_and(|l| l.iter().any(|q| q.name == new)) {
                    notice::warn(format!("There is already a saved query “{new}”"), window, cx);
                    return;
                }
                this.edit_saved(cx, |l| {
                    if let Some(q) = l.iter_mut().find(|q| q.name == old) {
                        q.name = new.clone();
                    }
                });
                cx.emit(LibraryEvent::Renamed {
                    from: old.clone(),
                    to: Some(new),
                });
            })
        };
        prompt::name("Rename the saved query", "Name", name, "Rename", done, window, cx);
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.common.project.to_string();
        questions::ask(window, cx, move |dialog, opening, _, _| {
            let (project, opening) = (project.clone(), opening.clone());
            dialog
                .confirm()
                .title("Delete the whole history?")
                .description(format!(
                    "Every query that ran in {project} is taken off this list. Saved queries stay."
                ))
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    if opening.unread(window) {
                        return false;
                    }
                    AppState::edit_settings(cx, |s| {
                        s.history.remove(&project);
                    });
                    true
                })
        });
    }

    fn render_line(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let line = self.lines[index].clone();
        let at_cursor = self.cursor == Some(index);
        let has_keyboard = self.focus.contains_focused(window, cx);
        let failed = matches!(&line, Line::Ran(e) if !e.ok);
        let (title, name, details) = (
            match &line {
                Line::Ran(_) => line.one_line(),
                Line::Kept(q) => q.name.clone(),
            },
            line.name(),
            line.details(),
        );
        let when = line.when();
        let is_sql = matches!(line, Line::Ran(_));
        let view = cx.entity();
        let menu_line = line.clone();
        let (renames, deletes) = (name.clone(), line.clone());
        let all: Vec<&str> = [details.as_str()].into_iter().chain(when.as_deref()).collect();
        let spoken = format!("{title}, {}", all.join(" · ").replace(" · ", ", "));
        h_flex()
            .id(SharedString::from(format!("query-{index}")))
            .test_support()
            .role(Role::ListItem)
            .aria_label(spoken)
            .aria_selected(at_cursor)
            .h_12()
            .w_full()
            .px_2()
            .gap_1()
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .rounded(theme.radius)
            .hover(|s| s.bg(theme.list_hover))
            .when(at_cursor, |r| r.bg(theme.list_active))
            .when(at_cursor && has_keyboard, |r| r.border_color(theme.ring))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .map(|t| match is_sql {
                                true => t.text_xs().font_family(theme.mono_font_family.clone()),
                                false => t.text_sm(),
                            })
                            .child(title),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap_1()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .when(failed, |l| {
                                l.child(Icon::new(IconName::CircleX).xsmall().text_color(theme.danger))
                            })
                            .child(div().flex_1().min_w_0().truncate().child(details))
                            .children(when.map(|w| {
                                div()
                                    .id(ui::id(format!("query-when-{index}")))
                                    .test_support()
                                    .role(Role::Label)
                                    .aria_label(w.clone())
                                    .flex_none()
                                    .child(w)
                            })),
                    ),
            )
            .when(!is_sql, |row| {
                row.child(
                    Button::new(("rename-query", index))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Pencil)
                        .accessibility_label(format!("Rename {name}"))
                        .tooltip("Rename")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.rename(renames.clone(), window, cx)
                        })),
                )
            })
            .child(
                Button::new(("delete-query", index))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Trash)
                    .accessibility_label(format!("Delete {name}"))
                    .tooltip("Delete")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.delete(deletes.clone(), window, cx)
                    })),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.cursor = Some(index);
                this.open(index, cx);
            }))
            .context_menu(move |menu, _, _| {
                let (view, line) = (view.clone(), menu_line.clone());
                let sql = line.sql().to_string();
                menu.item(
                    PopupMenuItem::new("Open in a new tab")
                        .icon(IconName::SquareTerminal)
                        .on_click(move |_, _, cx| view.update(cx, |this, cx| this.open(index, cx))),
                )
                .item(
                    PopupMenuItem::new("Copy the SQL")
                        .icon(IconName::Copy)
                        .on_click(move |_, _, cx| ui::copy(sql.clone(), cx)),
                )
            })
    }
}

impl Render for Library {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let settings = AppState::settings(cx);
        let off = self.shelf == Shelf::History && !settings.keep_history;
        let project = &*self.common.project;
        let has_any = match self.shelf {
            Shelf::History => settings.history.get(project).is_some_and(|l| !l.is_empty()),
            Shelf::Saved => settings.saved_queries.get(project).is_some_and(|l| !l.is_empty()),
        };
        let nothing = self.lines.is_empty().then(|| match (self.shelf, has_any) {
            (_, true) => states::empty(
                "No query matches",
                "The search looks in the text, the name and the database.",
                cx,
            ),
            (Shelf::History, _) if off => {
                states::empty("History is switched off", "Settings (Cmd+,) switches it on again.", cx)
            }
            (Shelf::History, _) => states::empty("No queries yet", "Every query you run is listed here.", cx),
            (Shelf::Saved, _) => states::empty("No saved queries", "Cmd+S keeps the query in front.", cx),
        });
        let empty = nothing.is_some();
        let list = uniform_list(
            "queries",
            self.lines.len(),
            cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                range.map(|i| this.render_line(i, window, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full()
        .px_1();
        v_flex()
            .id("library")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &OpenCursor, _, cx| {
                let index = this.cursor.or((!this.lines.is_empty()).then_some(0));
                if let Some(i) = index {
                    this.open(i, cx);
                }
            }))
            .child(
                h_flex()
                    .px_3()
                    .pb_2()
                    .gap_1()
                    .child(
                        div().flex_1().child(
                            Input::new(&self.search)
                                .id("find-query")
                                .small()
                                .cleanable(true)
                                .aria_label("Find a query")
                                .prefix(Icon::new(IconName::Search).small().text_color(muted)),
                        ),
                    )
                    .when(self.shelf == Shelf::History && !empty, |row| {
                        row.child(
                            Button::new("clear-history")
                                .ghost()
                                .small()
                                .icon(IconName::Trash)
                                .accessibility_label("Delete the whole history")
                                .tooltip("Delete the whole history")
                                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx))),
                        )
                    }),
            )
            .when(off && !empty, |v| {
                v.child(
                    div()
                        .px_3()
                        .pb_2()
                        .text_xs()
                        .text_color(muted)
                        .child("History is switched off. These are older."),
                )
            })
            .child(match nothing {
                Some(n) => div().flex_1().min_h_0().child(n).into_any_element(),
                None => div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .child(Scrollbar::vertical(&self.scroll))
                    .into_any_element(),
            })
    }
}

//! The queries of a tool that are kept: those that ran, as a list that takes the place of the side column
//! until one goes back, and the saved ones, as lines of that column.

use crate::state::AppState;
use crate::ui::actions::{CursorDown, CursorUp, OpenCursor};
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{icon_button, search_field};
use crate::ui::prompt::Confirm;
use crate::ui::row::Row;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, notice, prompt, states};
use cloud_core::format::{ago, duration_ms, parse_time, short_name};
use cloud_core::settings::{HistoryEntry, SavedQuery};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Role, ScrollStrategy, SharedString,
    Subscription, TestSupportExt as _, UniformListScrollHandle, Window, div, uniform_list,
};
use time::OffsetDateTime;

/// Whose queries, and what the tool calls the place that one runs in.
#[derive(Clone)]
pub struct Shelf {
    pub tool: &'static str,
    pub project: SharedString,
    pub place: &'static str,
}

#[derive(Clone)]
pub enum QueryEvent {
    /// One that ran, or a saved one.
    Open {
        database: String,
        sql: String,
        saved_as: Option<String>,
    },
    /// Tabs with this query follow its name. `None` when it was deleted.
    Renamed { from: String, to: Option<String> },
    /// Back to the tables.
    Leave,
}

/// On one line, however it was written.
fn one_line(e: &HistoryEntry) -> String {
    e.sql.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Time and duration, which are never cut to make room for the rest.
fn when(e: &HistoryEntry) -> String {
    let when = parse_time(&e.at).map(|t| ago(t, OffsetDateTime::now_utc()));
    format!("{} · {}", when.unwrap_or_default(), duration_ms(e.elapsed_ms))
}

fn fits(e: &HistoryEntry, query: &str) -> bool {
    let all = format!("{} {} {}", e.sql, short_name(&e.database), e.outcome).to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| all.contains(w))
}

pub struct History {
    shelf: Shelf,
    search: Entity<InputState>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    lines: Vec<HistoryEntry>,
    cursor: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<QueryEvent> for History {}

impl History {
    pub fn new(shelf: Shelf, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            shelf,
            search,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            lines: vec![],
            cursor: None,
            _subscriptions: subscriptions,
        }
    }

    /// Escape first clears the search. False when there was nothing to clear.
    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let some = !self.search.read(cx).value().is_empty();
        if some {
            self.search.update(cx, |s, cx| s.set_value("", window, cx));
            self.arrange(cx);
        }
        some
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
        let all = AppState::settings(cx).history(self.shelf.tool, &self.shelf.project);
        let lines: Vec<_> = all.iter().filter(|e| fits(e, &query)).cloned().collect();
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
        cx.emit(QueryEvent::Open {
            database: line.database.clone(),
            sql: line.sql.clone(),
            saved_as: None,
        });
    }

    fn delete(&mut self, entry: &HistoryEntry, cx: &mut Context<Self>) {
        let (tool, project) = (self.shelf.tool, &self.shelf.project);
        AppState::edit_settings(cx, |s| s.forget_query(tool, project, entry));
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (tool, project) = (self.shelf.tool, self.shelf.project.clone());
        Confirm::new("Delete the whole history?", "Delete")
            .text(format!(
                "Every query that ran in {project} is taken off this list. Saved queries stay."
            ))
            .danger()
            .ask(
                move |_, cx| AppState::edit_settings(cx, |s| s.forget_history(tool, &project)),
                window,
                cx,
            );
    }

    fn render_line(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let line = self.lines[index].clone();
        let at_cursor = self.cursor == Some(index);
        let has_keyboard = self.focus.contains_focused(window, cx);
        let (failed, when, sql) = (!line.ok, when(&line), one_line(&line));
        let details = format!("{} · {}", line.outcome, short_name(&line.database));
        let spoken = format!("{sql}, {}", format!("{details} · {when}").replace(" · ", ", "));
        // What the button of this line calls it.
        let name: String = sql.chars().take(80).collect();
        let view = cx.entity();
        let (copied, deletes) = (line.sql.clone(), line);
        let title = div().truncate().text_code(cx).child(sql);
        let below = h_flex()
            .w_full()
            .gap(space::XS)
            .when(failed, |l| {
                l.child(Icon::new(IconName::CircleX).xsmall().text_color(cx.theme().danger))
            })
            .child(div().flex_1().min_w_0().truncate().child(details))
            .child(
                div()
                    .id(ui::id(format!("query-when-{index}")))
                    .test_support()
                    .role(Role::Label)
                    .aria_label(when.clone())
                    .flex_none()
                    .child(when),
            );
        Row::new(format!("query-{index}"), title, spoken)
            .below(below)
            .chosen(at_cursor)
            .keyboard(at_cursor && has_keyboard)
            .button(
                icon_button(("delete-query", index), IconName::Trash, format!("Delete {name}"))
                    .xsmall()
                    .tooltip("Delete")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.delete(&deletes, cx)
                    })),
            )
            .draw(cx)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.cursor = Some(index);
                this.open(index, cx);
            }))
            .context_menu(move |menu, _, _| {
                let (view, sql) = (view.clone(), copied.clone());
                menu.item(
                    PopupMenuItem::new("Open in a new tab")
                        .icon(IconName::SquareTerminal)
                        .on_click(move |_, _, cx| view.update(cx, |this, cx| this.open(index, cx))),
                )
                .item(
                    PopupMenuItem::new("Copy the SQL")
                        .icon(IconName::Copy)
                        .on_click(move |_, _, cx| ui::copy("Query", sql.clone(), cx)),
                )
            })
    }
}

impl Render for History {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let settings = AppState::settings(cx);
        let off = !settings.keep_history;
        let has_any = !settings.history(self.shelf.tool, &self.shelf.project).is_empty();
        let nothing = self.lines.is_empty().then(|| match has_any {
            true => states::empty(
                IconName::SearchX,
                "No query matches",
                &format!("The search looks in the text, the name and the {}.", self.shelf.place),
                cx,
            ),
            false if off => states::empty(
                IconName::ListClock,
                "History is switched off",
                cloud_core::platform::on_mac(
                    "Settings (Cmd+,) switches it on again.",
                    "Settings (Ctrl+,) switches it on again.",
                ),
                cx,
            ),
            false => states::empty(
                IconName::ListClock,
                "No queries yet",
                "Every query you run is listed here.",
                cx,
            ),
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
        .px(space::XS);
        v_flex()
            .id("history")
            .test_support()
            .role(Role::Group)
            .aria_label("Queries that ran")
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
                    .p(space::SM)
                    .gap(space::XS)
                    .child(
                        icon_button("leave-history", IconName::ArrowLeft, "Back to the tables")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(QueryEvent::Leave))),
                    )
                    .child(div().flex_1().text_heading().child("History"))
                    .when(!empty, |row| {
                        row.child(
                            Button::new("clear-history")
                                .ghost()
                                .fitted()
                                .icon(IconName::Trash)
                                .accessibility_label("Delete the whole history")
                                .tooltip("Delete the whole history")
                                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx))),
                        )
                    }),
            )
            .child(
                div()
                    .px(space::MD)
                    .pb(space::SM)
                    .child(search_field(&self.search, "Find a query", cx).id("find-query")),
            )
            .when(off && !empty, |v| {
                v.child(
                    div()
                        .px(space::MD)
                        .pb(space::SM)
                        .text_small()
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

// The saved ones

/// A side column with lines of saved queries in it.
pub trait Listed: Sized + 'static {
    /// A saved query was chosen, renamed or deleted.
    fn asked(&mut self, event: QueryEvent, cx: &mut Context<Self>);
    /// The line that the keyboard goes on from.
    fn set_cursor(&mut self, index: usize);
}

/// Those of this project, by name.
pub fn of(shelf: &Shelf, cx: &App) -> Vec<SavedQuery> {
    let mut all = AppState::settings(cx).saved(shelf.tool, &shelf.project).to_vec();
    all.sort_by_key(|q| q.name.to_lowercase());
    all
}

fn edit(shelf: &Shelf, cx: &mut App, change: impl FnOnce(&mut Vec<SavedQuery>)) {
    AppState::edit_settings(cx, |s| change(s.saved_mut(shelf.tool, &shelf.project)));
}

pub fn open(query: &SavedQuery) -> QueryEvent {
    QueryEvent::Open {
        database: query.database.clone(),
        sql: query.sql.clone(),
        saved_as: Some(query.name.clone()),
    }
}

fn delete<V: Listed>(view: &mut V, shelf: Shelf, query: SavedQuery, window: &mut Window, cx: &mut Context<V>) {
    edit(&shelf, cx, |all| all.retain(|q| q.name != query.name));
    let gone = QueryEvent::Renamed {
        from: query.name.clone(),
        to: None,
    };
    view.asked(gone, cx);
    let text = format!("Deleted “{}”", query.name);
    let back = move |_: &mut Window, cx: &mut App| {
        let query = query.clone();
        edit(&shelf, cx, |all| {
            if !all.iter().any(|q| q.name == query.name) {
                all.push(query);
            }
        });
    };
    notice::done_with(text, "Undo", back, window, cx);
}

fn rename<V: Listed>(shelf: Shelf, old: String, window: &mut Window, cx: &mut Context<V>) {
    let (view, name) = (cx.entity(), old.clone());
    let done = move |new: String, window: &mut Window, cx: &mut App| {
        if new != old && of(&shelf, cx).iter().any(|q| q.name == new) {
            notice::warn(format!("There is already a saved query “{new}”"), window, cx);
            return;
        }
        edit(&shelf, cx, |all| {
            if let Some(q) = all.iter_mut().find(|q| q.name == old) {
                q.name = new.clone();
            }
        });
        let renamed = QueryEvent::Renamed {
            from: old.clone(),
            to: Some(new),
        };
        view.update(cx, |view, cx| view.asked(renamed, cx));
    };
    prompt::name("Rename the saved query", "Name", name, "Rename", done, window, cx);
}

/// How the line stands in the list.
pub struct Place {
    pub index: usize,
    pub chosen: bool,
    pub at_cursor: bool,
    pub keyboard: bool,
}

pub fn line<V: Listed>(shelf: &Shelf, query: SavedQuery, at: Place, cx: &mut Context<V>) -> AnyElement {
    let sql = query.sql.split_whitespace().collect::<Vec<_>>().join(" ");
    let database = short_name(&query.database);
    let (index, name) = (at.index, query.name.clone());
    let to_rename = (shelf.clone(), name.clone());
    let to_delete = (shelf.clone(), query.clone());
    let (opens, copies) = (open(&query), query.sql.clone());
    let from_menu = opens.clone();
    let view = cx.entity();
    Row::new(
        format!("saved-{name}"),
        name.clone(),
        format!("{name}, {sql}, {database}"),
    )
    .role(Role::TreeItem)
    .icon(IconName::Bookmark)
    .chosen(at.chosen)
    .keyboard(at.keyboard)
    .button(
        icon_button(("rename-query", index), IconName::Pencil, format!("Rename {name}"))
            .xsmall()
            .tooltip("Rename")
            .on_click(cx.listener(move |_: &mut V, _, window, cx| {
                cx.stop_propagation();
                let (shelf, name) = to_rename.clone();
                rename(shelf, name, window, cx)
            })),
    )
    .button(
        icon_button(("delete-query", index), IconName::Trash, format!("Delete {name}"))
            .xsmall()
            .tooltip("Delete")
            .on_click(cx.listener(move |view: &mut V, _, window, cx| {
                cx.stop_propagation();
                let (shelf, query) = to_delete.clone();
                delete(view, shelf, query, window, cx)
            })),
    )
    .cursor(at.at_cursor)
    .draw(cx)
    .tooltip(ui::tip(format!("{database}: {sql}")))
    .on_click(cx.listener(move |this, _, _, cx| {
        this.set_cursor(index);
        this.asked(opens.clone(), cx);
    }))
    .context_menu(move |menu, _, _| {
        let (view, opens, sql) = (view.clone(), from_menu.clone(), copies.clone());
        menu.item(
            PopupMenuItem::new("Open in a new tab")
                .icon(IconName::SquareTerminal)
                .on_click(move |_, _, cx| view.update(cx, |view, cx| view.asked(opens.clone(), cx))),
        )
        .item(
            PopupMenuItem::new("Copy the SQL")
                .icon(IconName::Copy)
                .on_click(move |_, _, cx| ui::copy("Query", sql.clone(), cx)),
        )
    })
    .into_any_element()
}

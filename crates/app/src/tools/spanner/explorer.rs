//! The side column: the tables of the open database, the queries, and what is there to manage.

use super::Common;
use super::actions::*;
use super::state::{Group, Listed, Part, Row, rows};
use crate::state::AppState;
use crate::ui::controls::search_field;
use crate::ui::queries::{self, History, QueryEvent};
use crate::ui::tokens::{height, space};
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::console;
use cloud_core::format::{count, short_name};
use cloud_core::spanner::schema::{Schema, TableKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, ScrollStrategy, Subscription,
    TestSupportExt as _, UniformListScrollHandle, Window, div, uniform_list,
};
use std::collections::HashSet;

pub enum ExplorerEvent {
    /// A page of the open database.
    Page(Part),
    /// `keep` opens a tab of its own; `enter` moves the keyboard into it.
    Open {
        table: String,
        keep: bool,
        enter: bool,
    },
    /// A new query on this table.
    Ask(String),
    Query(QueryEvent),
}

/// Where a shortcut leads in the column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Tables,
    Saved,
    History,
}

/// What the tab in front shows, so that the column marks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Front {
    Table(String),
    Saved(String),
    Page(Part),
}

/// More lines than this, and the ones below a message scroll.
const BELOW_A_MESSAGE: usize = 6;

pub struct Explorer {
    common: Common,
    history: Entity<History>,
    /// The history is there in place of the list.
    in_history: bool,
    database: String,
    front: Option<Front>,
    search: Entity<InputState>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    folded: HashSet<Group>,
    rows: Vec<Row>,
    cursor: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ExplorerEvent> for Explorer {}

impl queries::Listed for Explorer {
    fn asked(&mut self, event: QueryEvent, cx: &mut Context<Self>) {
        cx.emit(ExplorerEvent::Query(event));
    }

    fn set_cursor(&mut self, index: usize) {
        self.cursor = Some(index);
    }
}

impl Focusable for Explorer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Explorer {
    pub fn new(common: Common, database: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a table or query"));
        let history = cx.new(|cx| History::new(super::shelf(&common), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(
                &history,
                window,
                |this: &mut Self, _, event: &QueryEvent, window, cx| match event {
                    QueryEvent::Leave => this.show_panel(Panel::Tables, window, cx),
                    event => cx.emit(ExplorerEvent::Query(event.clone())),
                },
            ),
            // Saved queries, and how many ran.
            cx.observe_global::<AppState>(|this: &mut Self, cx| {
                this.arrange(cx);
                cx.notify();
            }),
            cx.observe(&common.catalog, |this: &mut Self, _, cx| {
                this.arrange(cx);
                cx.notify();
            }),
            cx.subscribe(&search, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.arrange(cx);
                    // The first find is one Enter away.
                    let first = this.rows.iter().position(|r| !matches!(r, Row::Group { .. }));
                    let searching = !this.query(cx).trim().is_empty();
                    this.cursor = first.and_then(|f| if searching { this.best(cx) } else { Some(f) });
                    this.show_cursor();
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            common,
            history,
            in_history: false,
            database,
            front: None,
            search,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            folded: HashSet::from([Group::Kind(TableKind::System)]),
            rows: vec![],
            cursor: None,
            _subscriptions: subscriptions,
        };
        this.arrange(cx);
        this
    }

    pub fn set_database(&mut self, database: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.database != database {
            self.database = database.to_string();
            self.cursor = None;
            self.search.update(cx, |s, cx| s.set_value("", window, cx));
            self.scroll = UniformListScrollHandle::new();
            self.arrange(cx);
            cx.notify();
        }
    }

    pub fn set_front(&mut self, front: Option<Front>, cx: &mut Context<Self>) {
        if self.front != front {
            self.front = front;
            cx.notify();
        }
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        match self.in_history {
            true => self.history.update(cx, |h, cx| h.focus_search(window, cx)),
            false => self.search.update(cx, |s, cx| {
                s.focus(window, cx);
                // The next search takes the place of the last one.
                let all = 0..s.value().len();
                s.set_selected_range(all, cx);
            }),
        }
    }

    pub fn show_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.in_history = panel == Panel::History;
        if panel == Panel::Saved {
            self.search.update(cx, |s, cx| s.set_value("", window, cx));
            self.folded.remove(&Group::Queries);
            self.arrange(cx);
            let first = self.rows.iter().position(|r| r.group() == Group::Queries);
            // The line below the name of the group.
            self.cursor = first.map(|g| g + 1);
            self.show_cursor();
        }
        self.focus_search(window, cx);
        cx.notify();
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().to_string()
    }

    fn arrange(&mut self, cx: &App) {
        let at = self.cursor.and_then(|c| self.rows.get(c)).cloned();
        let ran = AppState::settings(cx).history(super::INFO.id, &self.common.project);
        let schema = self.common.catalog.read(cx).ready_schema(&self.database);
        let all = Listed {
            schema: schema.as_deref(),
            saved: &queries::of(&super::shelf(&self.common), cx),
            ran: ran.len(),
        };
        self.rows = rows(all, &self.query(cx), &self.folded);
        self.cursor = at.and_then(|row| self.rows.iter().position(|r| r.is(&row)));
    }

    /// The line that fits a search best: the one whose name is closest to it, not its parent.
    fn best(&self, cx: &App) -> Option<usize> {
        let query = self.query(cx);
        let query = query.trim();
        let fit = |name: &str| {
            let lower = name.to_lowercase();
            let short = lower.rsplit('.').next().unwrap_or(&lower);
            let q = query.to_lowercase();
            match () {
                _ if short == q || lower == q => 0,
                _ if short.starts_with(&q) => 1,
                _ if cloud_core::spanner::schema::fits(name, query) && !lower.contains(&q) => 2,
                _ if lower.contains(&q) => 3,
                _ => 9,
            }
        };
        let tables = self.rows.iter().enumerate();
        tables
            .filter_map(|(i, r)| match r {
                Row::Table { name, .. } => Some((fit(name), i)),
                Row::Saved(q) => Some((fit(&q.name), i)),
                Row::Page(_, name) => Some((fit(name), i)),
                Row::History(_) => Some((fit("History"), i)),
                Row::Group { .. } | Row::NoneSaved => None,
            })
            .min()
            .map(|(_, i)| i)
    }

    /// Where the part begins that stays in sight below the list.
    fn split(&self) -> usize {
        let below = self.rows.iter().position(|r| r.group() == Group::Manage);
        below.unwrap_or(self.rows.len())
    }

    fn show_cursor(&self) {
        // What stands below the list is always in sight.
        if let Some(c) = self.cursor.filter(|c| *c < self.split()) {
            self.scroll.scroll_to_item(c, ScrollStrategy::Nearest);
        }
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.rows.len() as isize - 1;
        if last < 0 {
            return;
        }
        let next = match self.cursor {
            Some(c) => (c as isize + by).clamp(0, last),
            None if by > 0 => 0,
            None => last,
        };
        self.cursor = Some(next as usize);
        self.show_cursor();
        cx.notify();
    }

    fn fold(&mut self, group: Group, folded: Option<bool>, cx: &mut Context<Self>) {
        let is = self.folded.contains(&group);
        if folded.unwrap_or(!is) {
            self.folded.insert(group);
        } else {
            self.folded.remove(&group);
        }
        self.arrange(cx);
        cx.notify();
    }

    fn at_cursor(&mut self, keep: bool, enter: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.cursor.and_then(|c| self.rows.get(c)).cloned() {
            Some(Row::Table { name, .. }) => cx.emit(ExplorerEvent::Open {
                table: name,
                keep,
                enter,
            }),
            Some(Row::Group { group, .. }) => self.fold(group, None, cx),
            Some(Row::Saved(query)) => cx.emit(ExplorerEvent::Query(queries::open(&query))),
            Some(Row::History(_)) => self.show_panel(Panel::History, window, cx),
            Some(Row::Page(part, _)) => cx.emit(ExplorerEvent::Page(part)),
            Some(Row::NoneSaved) | None => {}
        }
    }

    fn fold_at_cursor(&mut self, folded: bool, cx: &mut Context<Self>) {
        let Some(group) = self.cursor.and_then(|c| self.rows.get(c)).map(Row::group) else {
            return;
        };
        self.fold(group, Some(folded), cx);
        if folded {
            self.cursor = self.rows.iter().position(|r| r.group() == group);
            self.show_cursor();
        }
    }

    fn render_row(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let row = self.rows[index].clone();
        let has_keyboard = self.focus.contains_focused(window, cx);
        let at_cursor = self.cursor == Some(index);
        let keyboard = at_cursor && has_keyboard;
        match row {
            Row::Group { group, count: n, open } => {
                let label = group.label();
                let name = ui::row::group_name(label, cx);
                let spoken = match n {
                    Some(n) => format!("{label}, {n}"),
                    None => label.to_string(),
                };
                let mut row = ui::row::Row::new(format!("group-{label}"), name, spoken)
                    .role(Role::TreeItem)
                    .open(open)
                    .keyboard(keyboard);
                if let Some(n) = n {
                    row = row.end(count(n as i128));
                }
                row.cursor(at_cursor)
                    .draw(cx)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cursor = Some(index);
                        this.fold(group, None, cx);
                    }))
                    .into_any_element()
            }
            Row::Saved(query) => {
                let at = queries::Place {
                    index,
                    chosen: self.front == Some(Front::Saved(query.name.clone())),
                    at_cursor,
                    keyboard,
                };
                queries::line(&super::shelf(&self.common), query, at, cx)
            }
            Row::NoneSaved => {
                let text = cloud_core::platform::on_mac("Cmd+S keeps a query here", "Ctrl+S keeps a query here");
                let name = div().text_color(cx.theme().muted_foreground).child(text);
                ui::row::Row::new("none-saved", name, format!("No saved queries. {text}"))
                    .role(Role::TreeItem)
                    .icon(IconName::Bookmark)
                    .keyboard(keyboard)
                    .cursor(at_cursor)
                    .draw(cx)
                    .into_any_element()
            }
            Row::History(n) => ui::row::Row::new("history-row", "History", format!("History, {n}"))
                .role(Role::TreeItem)
                .icon(IconName::ListClock)
                .end(count(n as i128))
                .keyboard(keyboard)
                .cursor(at_cursor)
                .draw(cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.cursor = Some(index);
                    this.show_panel(Panel::History, window, cx);
                }))
                .into_any_element(),
            Row::Page(part, name) => {
                ui::row::Row::new(format!("manage-{name}"), name, page_title(part, &self.database))
                    .role(Role::TreeItem)
                    .icon(page_icon(part))
                    .chosen(self.front == Some(Front::Page(part)))
                    .keyboard(keyboard)
                    .cursor(at_cursor)
                    .draw(cx)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cursor = Some(index);
                        cx.emit(ExplorerEvent::Page(part));
                    }))
                    .into_any_element()
            }
            Row::Table { name, kind, depth } => {
                let parent = self
                    .common
                    .catalog
                    .read(cx)
                    .ready_schema(&self.database)
                    .and_then(|s| s.table(&name).and_then(|t| t.parent.clone()));
                let label = match parent {
                    Some(p) => format!("{name}, inside {p}"),
                    None => name.clone(),
                };
                let shown = self.front == Some(Front::Table(name.clone()));
                let icon = match kind {
                    TableKind::Table => IconName::Table2,
                    TableKind::View => IconName::Eye,
                    TableKind::System => IconName::Cog,
                };
                let (open, menu_name) = (name.clone(), name.clone());
                let view = cx.entity();
                let common = self.common.clone();
                let database = self.database.clone();
                let title = div()
                    .id(ui::id(format!("table-name-{name}")))
                    .test_support()
                    .truncate()
                    .child(name.clone());
                ui::row::Row::new(format!("table-{name}"), title, label)
                    .role(Role::TreeItem)
                    .icon(icon)
                    .depth(depth)
                    .chosen(shown)
                    .keyboard(keyboard)
                    .cursor(at_cursor)
                    .draw(cx)
                    .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                        this.cursor = Some(index);
                        this.focus.focus(window, cx);
                        let keep = e.click_count() > 1;
                        cx.emit(ExplorerEvent::Open {
                            table: open.clone(),
                            keep,
                            enter: keep,
                        });
                    }))
                    .context_menu(move |menu, _, _| {
                        let url = common.console(&database, Some(&menu_name));
                        let send = |event: fn(String) -> ExplorerEvent| {
                            let (view, name) = (view.clone(), menu_name.clone());
                            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                                view.update(cx, |_, cx| cx.emit(event(name.clone())))
                            }
                        };
                        let copied = menu_name.clone();
                        menu.item(
                            PopupMenuItem::new("Open and keep")
                                .icon(IconName::Table2)
                                .on_click(send(|table| ExplorerEvent::Open {
                                    table,
                                    keep: true,
                                    enter: true,
                                })),
                        )
                        .item(
                            PopupMenuItem::new("New query on this table")
                                .icon(IconName::SquareTerminal)
                                .on_click(send(ExplorerEvent::Ask)),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new("Copy the name")
                                .icon(IconName::Copy)
                                .on_click(move |_, _, cx| ui::copy("Name", copied.clone(), cx)),
                        )
                        .item(
                            PopupMenuItem::new("Open in the web console")
                                .icon(IconName::ExternalLink)
                                .on_click(move |_, _, cx| cx.open_url(&url)),
                        )
                    })
                    .into_any_element()
            }
        }
    }

    /// What to say in place of the tables. `None` when they are there.
    fn message(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let retry = self.retry(cx);
        let catalog = self.common.catalog.read(cx);
        let load = catalog.schema(&self.database);
        match load.map(|l| &l.value) {
            None | Some(Remote::Idle) => return Some(states::cancelled(retry, cx).into_any_element()),
            Some(Remote::Loading) => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.common.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                return Some(states::loading("Loading tables", stop, window, cx).into_any_element());
            }
            Some(Remote::Failed(e, None)) => {
                return Some(states::error("schema-error", e, retry, cx).into_any_element());
            }
            _ => {}
        }
        let mine = |s: &Schema| s.tables.iter().any(|t| t.kind != TableKind::System);
        let empty = load.and_then(|l| l.get()).is_some_and(|s| !mine(s));
        let (title, text) = match self.query(cx).trim().is_empty() {
            false if self.rows.is_empty() => (
                "No table or query matches",
                "Any part of a name finds it, or its initials.",
            ),
            true if empty => (
                "No tables yet",
                cloud_core::platform::on_mac(
                    "Create one with a CREATE TABLE statement in a new query (Cmd+T).",
                    "Create one with a CREATE TABLE statement in a new query (Ctrl+T).",
                ),
            ),
            _ => return None,
        };
        Some(states::empty(IconName::Database, title, text, cx).into_any_element())
    }

    fn retry(&self, cx: &mut Context<Self>) -> ui::Handler {
        ui::handler(cx, |this: &mut Self, _, cx| {
            let database = this.database.clone();
            this.common.catalog.update(cx, |c, cx| c.load_schema(&database, cx));
        })
    }

    /// Old tables say how old they are.
    fn stale(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let retry = self.retry(cx);
        let load = self.common.catalog.read(cx).schema(&self.database)?;
        load.get()?;
        states::stale_bar("schema-stale", load.value.error()?, load.at, retry, cx)
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let message = self.message(window, cx);
        let split = self.split();
        let below: Vec<_> = (split..self.rows.len())
            .map(|i| self.render_row(i, window, cx))
            .collect();
        let list = uniform_list(
            "tables",
            split,
            cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                range.map(|i| this.render_row(i, window, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full()
        .px(space::XS);
        let list = div()
            .relative()
            .min_h_0()
            .map(|list| match message.is_some() {
                true => list
                    .flex_none()
                    .h(height::side_row() * split.min(BELOW_A_MESSAGE) as f32),
                false => list.flex_1(),
            })
            .child(list)
            .child(Scrollbar::vertical(&self.scroll));
        v_flex()
            .size_full()
            .child(
                div()
                    .px(space::MD)
                    .py(space::SM)
                    .child(search_field(&self.search, "Find a table or query", cx)),
            )
            .children(self.stale(cx))
            .children(message.map(|m| div().flex_1().min_h_0().child(m)))
            .child(list)
            .when(!below.is_empty(), |column| {
                column.child(
                    v_flex()
                        .flex_none()
                        .p(space::XS)
                        .border_t_1()
                        .border_color(cx.theme().sidebar_border)
                        .children(below),
                )
            })
    }
}

/// With what it is a page of, for the palette and for a screen reader.
pub fn page_title(part: Part, database: &str) -> String {
    let what = match part {
        Part::Picture => "Schema of",
        Part::Backups => "Backups of",
        Part::Operations => "Operations on",
        _ => "DDL of",
    };
    format!("{what} {}", short_name(database))
}

pub fn page_icon(part: Part) -> IconName {
    match part {
        Part::Picture => IconName::Workflow,
        Part::Backups => IconName::Archive,
        Part::Operations => IconName::Hourglass,
        _ => IconName::Database,
    }
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.in_history {
            true => self.history.clone().into_any_element(),
            false => self.render_list(window, cx).into_any_element(),
        };
        v_flex()
            .id("explorer")
            .key_context("Explorer")
            .track_focus(&self.focus)
            .test_support()
            .role(Role::Tree)
            .aria_label("Tables and queries")
            .size_full()
            .bg(cx.theme().sidebar)
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| {
                // First the search, then the history, then what is running.
                if this.in_history {
                    if !this.history.update(cx, |h, cx| h.clear_search(window, cx)) {
                        this.show_panel(Panel::Tables, window, cx);
                    }
                } else if this.search.read(cx).value().is_empty() {
                    cx.propagate();
                } else {
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    this.arrange(cx);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &OpenCursor, window, cx| this.at_cursor(true, true, window, cx)))
            .on_action(cx.listener(|this, _: &LookAtCursor, window, cx| this.at_cursor(false, false, window, cx)))
            .on_action(cx.listener(|this, _: &FoldCursor, _, cx| this.fold_at_cursor(true, cx)))
            .on_action(cx.listener(|this, _: &UnfoldCursor, _, cx| this.fold_at_cursor(false, cx)))
            .child(content)
    }
}

impl Common {
    /// The page of the web console for a database or one of its tables.
    pub fn console(&self, database: &str, table: Option<&str>) -> String {
        let instance = short_name(super::catalog::instance_of(database));
        console::spanner(&self.project, Some(instance), Some(short_name(database)), table)
    }
}

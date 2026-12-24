//! The tables of the open database: search, walk, open.

use super::Common;
use super::actions::*;
use super::catalog::instance_of;
use super::library::{Library, LibraryEvent, Shelf};
use super::picker::database_title;
use super::state::{Doc, Part, Row, rows};
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::console;
use cloud_core::format::{count, short_name};
use cloud_core::spanner::schema::TableKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, ScrollStrategy, SharedString,
    Subscription, TestSupportExt as _, UniformListScrollHandle, Window, div, uniform_list,
};
use std::collections::HashSet;

pub enum ExplorerEvent {
    PickDatabase,
    Page(Doc, Part),
    /// `keep` opens a tab of its own; `enter` moves the keyboard into it.
    Open {
        table: String,
        keep: bool,
        enter: bool,
    },
    Query(String),
    Library(LibraryEvent),
}

/// What the panel lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Tables,
    Queries(Shelf),
}

const PANELS: [(Panel, &str); 3] = [
    (Panel::Tables, "Tables"),
    (Panel::Queries(Shelf::History), "History"),
    (Panel::Queries(Shelf::Saved), "Saved"),
];

pub struct Explorer {
    common: Common,
    panel: Panel,
    library: Entity<Library>,
    database: String,
    /// The table of the tab in front.
    shown: Option<String>,
    search: Entity<InputState>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    folded: HashSet<TableKind>,
    rows: Vec<Row>,
    cursor: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ExplorerEvent> for Explorer {}

impl Focusable for Explorer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Explorer {
    pub fn new(common: Common, database: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a table"));
        let library = cx.new(|cx| Library::new(common.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe(&library, |_: &mut Self, _, event: &LibraryEvent, cx| {
                cx.emit(ExplorerEvent::Library(event.clone()));
            }),
            cx.observe(&common.catalog, |this: &mut Self, _, cx| {
                this.arrange(cx);
                cx.notify();
            }),
            cx.subscribe(&search, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.arrange(cx);
                    // The first find is one Enter away.
                    let first = this.rows.iter().position(|r| matches!(r, Row::Table { .. }));
                    let searching = !this.query(cx).trim().is_empty();
                    this.cursor = first.and_then(|f| if searching { this.best(cx) } else { Some(f) });
                    this.show_cursor();
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            common,
            panel: Panel::Tables,
            library,
            database,
            shown: None,
            search,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            folded: HashSet::from([TableKind::System]),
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

    pub fn set_shown(&mut self, table: Option<String>, cx: &mut Context<Self>) {
        if self.shown != table {
            self.shown = table;
            cx.notify();
        }
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        match self.panel {
            Panel::Tables => self.search.update(cx, |s, cx| s.focus(window, cx)),
            Panel::Queries(_) => self.library.update(cx, |l, cx| l.focus_search(window, cx)),
        }
    }

    pub fn show_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.panel = panel;
        if let Panel::Queries(shelf) = panel {
            self.library.update(cx, |l, cx| l.show(shelf, window, cx));
        }
        self.focus_search(window, cx);
        cx.notify();
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().to_string()
    }

    fn arrange(&mut self, cx: &App) {
        let at = self.cursor.and_then(|c| self.rows.get(c)).cloned();
        self.rows = match self.common.catalog.read(cx).ready_schema(&self.database) {
            Some(schema) => rows(&schema, &self.query(cx), &self.folded),
            None => vec![],
        };
        self.cursor = at.and_then(|row| self.rows.iter().position(|r| same(r, &row)));
    }

    /// The table that fits a search best: the one whose name is closest to it, not its parent.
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
                Row::Group { .. } => None,
            })
            .min()
            .map(|(_, i)| i)
    }

    fn show_cursor(&self) {
        if let Some(c) = self.cursor {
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

    fn fold(&mut self, kind: TableKind, folded: Option<bool>, cx: &mut Context<Self>) {
        let is = self.folded.contains(&kind);
        if folded.unwrap_or(!is) {
            self.folded.insert(kind);
        } else {
            self.folded.remove(&kind);
        }
        self.arrange(cx);
        cx.notify();
    }

    fn at_cursor(&mut self, keep: bool, enter: bool, cx: &mut Context<Self>) {
        match self.cursor.and_then(|c| self.rows.get(c)).cloned() {
            Some(Row::Table { name, .. }) => cx.emit(ExplorerEvent::Open {
                table: name,
                keep,
                enter,
            }),
            Some(Row::Group { kind, .. }) => self.fold(kind, None, cx),
            None => {}
        }
    }

    fn fold_at_cursor(&mut self, folded: bool, cx: &mut Context<Self>) {
        let kind = match self.cursor.and_then(|c| self.rows.get(c)) {
            Some(Row::Group { kind, .. } | Row::Table { kind, .. }) => *kind,
            None => return,
        };
        self.fold(kind, Some(folded), cx);
        if folded {
            self.cursor = self
                .rows
                .iter()
                .position(|r| matches!(r, Row::Group { kind: k, .. } if *k == kind));
            self.show_cursor();
        }
    }

    fn render_row(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = cx.theme();
        let row = self.rows[index].clone();
        let has_keyboard = self.focus.contains_focused(window, cx);
        let at_cursor = self.cursor == Some(index);
        let line = |id: SharedString| {
            h_flex()
                .id(id)
                .test_support()
                .role(Role::TreeItem)
                .aria_selected(at_cursor)
                .h_7()
                .w_full()
                .text_sm()
                .pl_2()
                .pr_3()
                .gap_1p5()
                .border_1()
                .border_color(gpui_kit::transparent_black())
                .rounded(theme.radius)
                .hover(|s| s.bg(theme.list_hover))
                .when(at_cursor && has_keyboard, |r| r.border_color(theme.ring))
        };
        match row {
            Row::Group { kind, count: n, open } => line(ui::id(format!("group-{}", kind.label())))
                .aria_label(format!("{}, {n}", kind.label()))
                .aria_expanded(open)
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(
                    Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .xsmall(),
                )
                .child(div().flex_1().child(kind.label()))
                .child(div().font_features(ui::tabular()).child(count(n as i128)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.cursor = Some(index);
                    this.fold(kind, None, cx);
                }))
                .into_any_element(),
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
                let shown = self.shown.as_ref() == Some(&name);
                let icon = match kind {
                    TableKind::Table => IconName::Table2,
                    TableKind::View => IconName::Eye,
                    TableKind::System => IconName::Cog,
                };
                let (open, menu_name) = (name.clone(), name.clone());
                let view = cx.entity();
                let common = self.common.clone();
                let database = self.database.clone();
                line(ui::id(format!("table-{name}")))
                    .aria_label(label)
                    .pl(gpui_kit::rems(0.5 + 1.1 * depth.min(6) as f32))
                    .when(shown, |r| r.bg(theme.list_active))
                    .child(Icon::new(icon).small().text_color(theme.muted_foreground))
                    .child(
                        div()
                            .id(ui::id(format!("table-name-{name}")))
                            .test_support()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(name),
                    )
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
                                .on_click(send(ExplorerEvent::Query)),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new("Copy the name")
                                .icon(IconName::Copy)
                                .on_click(move |_, _, cx| ui::copy(copied.clone(), cx)),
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

    /// The pages of the database and its instance.
    fn render_more(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let database = Doc::Database {
            database: self.database.clone(),
        };
        let instance = instance_of(&self.database).to_string();
        let title = self.common.catalog.read(cx).instance_title(&instance);
        let (name, url) = (
            short_name(&self.database).to_string(),
            self.common.console(&self.database, None),
        );
        let instance = Doc::Instance { instance };
        let view = cx.entity();
        Button::new("database-more")
            .ghost()
            .small()
            .icon(IconName::Ellipsis)
            .accessibility_label("DDL, backups and operations")
            .tooltip("DDL, backups and operations")
            .dropdown_menu(move |menu, _, _| {
                let to = |doc: &Doc, part| {
                    let (view, doc) = (view.clone(), doc.clone());
                    move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                        view.update(cx, |_, cx| cx.emit(ExplorerEvent::Page(doc.clone(), part)))
                    }
                };
                let url = url.clone();
                menu.item(
                    PopupMenuItem::new(format!("DDL of {name}"))
                        .icon(IconName::Database)
                        .on_click(to(&database, Part::Ddl)),
                )
                .item(
                    PopupMenuItem::new(format!("Backups of {name}"))
                        .icon(IconName::Archive)
                        .on_click(to(&database, Part::Backups)),
                )
                .item(
                    PopupMenuItem::new(format!("Operations on {name}"))
                        .icon(IconName::Hourglass)
                        .on_click(to(&database, Part::Operations)),
                )
                .separator()
                .item(
                    PopupMenuItem::new(format!("Instance {title}"))
                        .icon(IconName::Server)
                        .on_click(to(&instance, Part::Databases)),
                )
                .separator()
                .item(
                    PopupMenuItem::new("Open in the web console")
                        .icon(IconName::ExternalLink)
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                )
            })
    }

    fn render_tables(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let database = self.database.clone();
        let retry = ui::handler(cx, move |this: &mut Self, _, cx| {
            let database = this.database.clone();
            this.common.catalog.update(cx, |c, cx| c.load_schema(&database, cx));
        });
        let catalog = self.common.catalog.read(cx);
        let Some(load) = catalog.schema(&database) else {
            return states::cancelled(retry, cx).into_any_element();
        };
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.common.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                return states::loading("Loading tables", 10, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("schema-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let stale = load.value.error().cloned().zip(Some(load.at));
        let stale = stale.and_then(|(e, at)| states::stale_bar("schema-stale", &e, at, retry, cx));
        let empty = load
            .get()
            .is_some_and(|s| !s.tables.iter().any(|t| t.kind != TableKind::System));
        let searching = !self.query(cx).trim().is_empty();
        let nothing = match (searching, empty) {
            (true, _) if self.rows.is_empty() => Some(states::empty(
                "No table matches",
                "Any part of a name finds it, or its initials.",
                cx,
            )),
            (false, true) => {
                let text = "Create one with a CREATE TABLE statement in a new query (Cmd+T).";
                Some(states::empty("No tables yet", text, cx))
            }
            _ => None,
        };
        let list = uniform_list(
            "tables",
            self.rows.len(),
            cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                range.map(|i| this.render_row(i, window, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full()
        .px_1();
        v_flex()
            .size_full()
            .children(stale)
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
            .into_any_element()
    }
}

/// The same thing, also when a count changed.
fn same(a: &Row, b: &Row) -> bool {
    match (a, b) {
        (Row::Group { kind: a, .. }, Row::Group { kind: b, .. }) => a == b,
        (Row::Table { name: a, .. }, Row::Table { name: b, .. }) => a == b,
        _ => false,
    }
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = database_title(self.common.catalog.read(cx), &self.database);
        let instance = self
            .common
            .catalog
            .read(cx)
            .instance_title(super::catalog::instance_of(&self.database));
        let muted = cx.theme().muted_foreground;
        let tables = self.render_tables(window, cx);
        v_flex()
            .id("explorer")
            .key_context("Explorer")
            .track_focus(&self.focus)
            .test_support()
            .role(Role::Tree)
            .aria_label("Tables")
            .size_full()
            .bg(cx.theme().sidebar)
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| {
                // First the search, then what is running.
                if this.search.read(cx).value().is_empty() {
                    cx.propagate();
                } else {
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    this.arrange(cx);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &OpenCursor, _, cx| this.at_cursor(true, true, cx)))
            .on_action(cx.listener(|this, _: &LookAtCursor, _, cx| this.at_cursor(false, false, cx)))
            .on_action(cx.listener(|this, _: &FoldCursor, _, cx| this.fold_at_cursor(true, cx)))
            .on_action(cx.listener(|this, _: &UnfoldCursor, _, cx| this.fold_at_cursor(false, cx)))
            .child(
                h_flex()
                    .p_2()
                    .pb_1()
                    .gap_1()
                    .child(
                        Button::new("database")
                            .ghost()
                            .flex_1()
                            .min_w_0()
                            .h_12()
                            .px_2()
                            .accessibility_label(title)
                            .tooltip_with_action("Choose a database", &PickDatabase, Some("Spanner"))
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_2()
                                    .child(Icon::new(IconName::Database).small().text_color(muted))
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .items_start()
                                            .child(
                                                div()
                                                    .w_full()
                                                    .truncate()
                                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                    .child(short_name(&self.database).to_string()),
                                            )
                                            .child(
                                                div().w_full().truncate().text_xs().text_color(muted).child(instance),
                                            ),
                                    )
                                    .child(Icon::new(IconName::ChevronsUpDown).small().text_color(muted)),
                            )
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ExplorerEvent::PickDatabase))),
                    )
                    .child(self.render_more(cx)),
            )
            .child(
                div().px_3().pb_2().child(
                    TabBar::new("panels")
                        .segmented()
                        .small()
                        .selected_index(PANELS.iter().position(|p| p.0 == self.panel).unwrap_or(0))
                        .children(PANELS.map(|(_, name)| Tab::new().flex_1().label(name).aria_label(name)))
                        .on_click(cx.listener(|this, i: &usize, window, cx| this.show_panel(PANELS[*i].0, window, cx))),
                ),
            )
            .map(|panel| match self.panel {
                Panel::Tables => panel
                    .child(
                        div().px_3().pb_2().child(
                            Input::new(&self.search)
                                .small()
                                .cleanable(true)
                                .aria_label("Find a table")
                                .prefix(Icon::new(IconName::Search).small().text_color(muted)),
                        ),
                    )
                    .child(div().flex_1().min_h_0().child(tables)),
                Panel::Queries(_) => panel.child(div().flex_1().min_h_0().child(self.library.clone())),
            })
    }
}

impl Common {
    /// The page of the web console for a database or one of its tables.
    pub fn console(&self, database: &str, table: Option<&str>) -> String {
        let instance = short_name(super::catalog::instance_of(database));
        console::spanner(&self.project, Some(instance), Some(short_name(database)), table)
    }
}

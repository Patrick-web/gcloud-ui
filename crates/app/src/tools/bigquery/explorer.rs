//! The side column: datasets, their tables and views, and the saved queries.

use super::Common;
use super::actions::{CursorDown, CursorUp, FoldCursor, OpenCursor, Stop, UnfoldCursor};
use super::query_doc::shelf;
use super::state::icon;
use crate::state::AppState;
use crate::ui::controls::{Fitted as _, search_field};
use crate::ui::queries::{self, Listed, QueryEvent};
use crate::ui::row::{self, Row};
use crate::ui::tokens::{TextStyle as _, height, space};
use crate::ui::{self, states};
use cloud_core::bigquery::TableRef;
use cloud_core::format::plural;
use cloud_core::settings::SavedQuery;
use cloud_core::{CloudError, ErrorKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, ScrollStrategy,
    SharedString, Subscription, TestSupportExt as _, UniformListScrollHandle, Window, div, uniform_list,
};
use std::collections::HashSet;

pub enum ExplorerEvent {
    Open { table: TableRef, keep: bool },
    Query(QueryEvent),
}

#[derive(Clone)]
enum Line {
    Dataset {
        id: String,
        location: String,
        open: bool,
    },
    Table(TableRef),
    Loading(String),
    /// What went wrong, then the button that tries again.
    Problem(String, CloudError),
    Retry(String),
    Nothing(String),
    More(String, usize),
    SavedHeading,
    Saved(SavedQuery),
}

impl Line {
    /// Whether the cursor can stand on it.
    fn stops(&self) -> bool {
        matches!(self, Line::Dataset { .. } | Line::Table(_) | Line::Saved(_))
    }
}

pub struct Explorer {
    common: Common,
    /// The datasets that are open.
    open: HashSet<String>,
    /// The table or saved query of the tab in front.
    front: Option<(String, String)>,
    saved_front: Option<String>,
    search: Entity<InputState>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    rows: Vec<Line>,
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
    pub fn new(common: Common, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a dataset or table"));
        let subscriptions = vec![
            cx.subscribe_in(&search, window, |this: &mut Self, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.cursor = None;
                    this.arrange(cx);
                    cx.notify();
                }
            }),
            // Saved queries are kept with the settings.
            cx.observe_global::<AppState>(|this: &mut Self, cx| {
                this.arrange(cx);
                cx.notify();
            }),
            cx.observe(&common.catalog, |this, _, cx| {
                this.arrange(cx);
                cx.notify();
            }),
        ];
        let mut this = Self {
            common,
            open: HashSet::new(),
            front: None,
            saved_front: None,
            search,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            rows: vec![],
            cursor: None,
            _subscriptions: subscriptions,
        };
        this.arrange(cx);
        this
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.search.update(cx, |s, cx| s.focus(window, cx));
    }

    /// Opens a dataset and reads its tables.
    pub fn reveal(&mut self, dataset: &str, cx: &mut Context<Self>) {
        self.open.insert(dataset.to_string());
        self.common.catalog.update(cx, |c, cx| c.need_tables(dataset, cx));
        self.arrange(cx);
        cx.notify();
    }

    pub fn set_front(&mut self, table: Option<(String, String)>, saved: Option<String>, cx: &mut Context<Self>) {
        self.front = table;
        self.saved_front = saved;
        cx.notify();
    }

    /// The datasets whose tables are shown or were shown.
    pub fn listed(&self) -> impl Iterator<Item = &String> {
        self.open.iter()
    }

    /// Lays out the lines anew.
    fn arrange(&mut self, cx: &App) {
        let query = self.search.read(cx).value().to_lowercase();
        let catalog = self.common.catalog.read(cx);
        let mut rows = vec![];
        for dataset in catalog.datasets.get().into_iter().flatten() {
            let id = &dataset.id;
            let open = self.open.contains(id);
            let listing = catalog.listings.get(id);
            let named = query.is_empty() || id.to_lowercase().contains(&query);
            let tables: Vec<&TableRef> = listing
                .into_iter()
                .flat_map(|l| &l.tables)
                .filter(|t| named || t.id.to_lowercase().contains(&query))
                .collect();
            let more = listing.is_some_and(|l| l.next.is_some());
            if !named && tables.is_empty() && !(open && more) {
                continue;
            }
            // A search shows what it found, also in a dataset that is closed.
            let shown = open || (!named && !tables.is_empty());
            rows.push(Line::Dataset {
                id: id.clone(),
                location: dataset.location.clone(),
                open: shown,
            });
            if !shown {
                continue;
            }
            rows.extend(tables.iter().map(|t| Line::Table((*t).clone())));
            let Some(listing) = listing else {
                rows.push(Line::Loading(id.clone()));
                continue;
            };
            if let Some(error) = listing.load.value.error() {
                rows.push(Line::Problem(id.clone(), error.clone()));
                rows.push(Line::Retry(id.clone()));
            } else if listing.load.value.is_busy() {
                rows.push(Line::Loading(id.clone()));
            } else if listing.load.get().is_some() && listing.tables.is_empty() && !more {
                rows.push(Line::Nothing(id.clone()));
            } else if more {
                rows.push(Line::More(id.clone(), listing.tables.len()));
            }
        }
        let saved = queries::of(&shelf(&self.common.project), cx);
        let saved: Vec<SavedQuery> = saved
            .into_iter()
            .filter(|q| query.is_empty() || q.name.to_lowercase().contains(&query))
            .collect();
        if !saved.is_empty() {
            rows.push(Line::SavedHeading);
            rows.extend(saved.into_iter().map(Line::Saved));
        }
        self.rows = rows;
        self.cursor = self.cursor.filter(|c| *c < self.rows.len());
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.rows.len() as isize - 1;
        let mut at = self.cursor.map_or(if by > 0 { -1 } else { last + 1 }, |c| c as isize);
        loop {
            at += by;
            if at < 0 || at > last {
                return;
            }
            if self.rows[at as usize].stops() {
                break;
            }
        }
        self.cursor = Some(at as usize);
        self.scroll.scroll_to_item(at as usize, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn toggle(&mut self, dataset: &str, cx: &mut Context<Self>) {
        if self.open.remove(dataset) {
            self.arrange(cx);
            cx.notify();
        } else {
            self.reveal(dataset, cx);
        }
    }

    fn open_cursor(&mut self, cx: &mut Context<Self>) {
        // With nothing under the cursor, the first line that is found is taken.
        let at = self.cursor.or_else(|| {
            let found = |l: &Line| matches!(l, Line::Table(_));
            self.rows
                .iter()
                .position(found)
                .or_else(|| self.rows.iter().position(Line::stops))
        });
        match at.and_then(|i| self.rows.get(i)).cloned() {
            Some(Line::Dataset { id, .. }) => self.toggle(&id, cx),
            Some(Line::Table(table)) => cx.emit(ExplorerEvent::Open { table, keep: true }),
            Some(Line::Saved(query)) => self.asked(queries::open(&query), cx),
            _ => {}
        }
    }

    fn fold_at_cursor(&mut self, fold: bool, cx: &mut Context<Self>) {
        if let Some(Line::Dataset { id, open, .. }) = self.cursor.and_then(|i| self.rows.get(i)).cloned()
            && open == fold
        {
            self.toggle(&id, cx);
        }
    }

    fn retry(&mut self, dataset: &str, cx: &mut Context<Self>) {
        self.common.catalog.update(cx, |c, cx| c.reload_tables(dataset, cx));
    }

    /// A line of words, as tall as the others.
    fn words(&self, id: String, text: impl Into<SharedString>, tip: Option<String>, cx: &App) -> AnyElement {
        let text: SharedString = text.into();
        h_flex()
            .h(height::side_row())
            .w_full()
            .pl(space::XXL)
            .pr(space::SM)
            .child(
                div()
                    .id(ui::id(id))
                    .test_support()
                    .role(Role::Label)
                    .aria_label(text.clone())
                    .min_w_0()
                    .truncate()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(text)
                    .when_some(tip, |line, tip| line.tooltip(ui::tip(tip))),
            )
            .into_any_element()
    }

    fn render_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(line) = self.rows.get(index).cloned() else {
            return div().into_any_element();
        };
        let at_cursor = self.cursor == Some(index);
        // The ring is on the one line the arrow keys are at.
        let keyboard = at_cursor && self.focus.contains_focused(window, cx);
        match line {
            Line::Dataset { id, location, open } => Row::new(
                format!("dataset-{id}"),
                id.clone(),
                format!("Dataset {id} in {location}"),
            )
            .role(Role::TreeItem)
            .icon(IconName::Database)
            .open(open)
            .cursor(at_cursor)
            .keyboard(keyboard)
            .end(location)
            .draw(cx)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = Some(index);
                this.toggle(&id, cx);
            }))
            .into_any_element(),
            Line::Table(table) => {
                let name = format!("{}.{}", table.dataset, table.id);
                let chosen = self.front.as_ref() == Some(&(table.dataset.clone(), table.id.clone()));
                Row::new(
                    format!("table-{name}"),
                    table.id.clone(),
                    format!("{} {}", table.kind.word(), table.id),
                )
                .role(Role::TreeItem)
                .icon(icon(table.kind))
                .depth(1)
                .chosen(chosen)
                .cursor(at_cursor)
                .keyboard(keyboard)
                .draw(cx)
                .tooltip(ui::tip(name))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.cursor = Some(index);
                    cx.emit(ExplorerEvent::Open {
                        table: table.clone(),
                        keep: event.click_count() > 1,
                    });
                }))
                .into_any_element()
            }
            Line::Loading(id) => self.words(format!("loading-{id}"), "Loading tables…", None, cx),
            Line::Nothing(id) => self.words(format!("none-{id}"), "No tables", None, cx),
            Line::Problem(id, error) => {
                let short = match &error.kind {
                    ErrorKind::PermissionDenied {
                        permission: Some(p), ..
                    } => format!("Needs {p}"),
                    _ => error.title(),
                };
                self.words(format!("problem-{id}"), short, Some(error.explanation()), cx)
            }
            Line::Retry(id) => h_flex()
                .h(height::side_row())
                .pl(space::XXL)
                .child(
                    Button::new(ui::id(format!("retry-{id}")))
                        .fitted()
                        .ghost()
                        .icon(IconName::RefreshCw)
                        .label("Try again")
                        .accessibility_label(format!("Try again to list the tables of {id}"))
                        .on_click(cx.listener(move |this, _, _, cx| this.retry(&id, cx))),
                )
                .into_any_element(),
            Line::More(id, count) => {
                let read = plural(count as i128, "table loaded", "tables loaded");
                h_flex()
                    .h(height::side_row())
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.words(format!("count-{id}"), read, None, cx)),
                    )
                    .child(
                        Button::new(ui::id(format!("load-more-{id}")))
                            .fitted()
                            .ghost()
                            .label("Load more")
                            .accessibility_label(format!("Load more tables of {id}"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.common.catalog.update(cx, |c, cx| c.more_tables(&id, cx));
                            })),
                    )
                    .into_any_element()
            }
            Line::SavedHeading => h_flex()
                .h(height::side_row())
                .px(space::SM)
                .child(row::group_name("Saved queries", cx))
                .into_any_element(),
            Line::Saved(query) => {
                let at = queries::Place {
                    index,
                    chosen: self.saved_front.as_ref() == Some(&query.name),
                    at_cursor,
                    keyboard,
                };
                queries::line(&shelf(&self.common.project), query, at, cx)
            }
        }
    }

    /// What is said in place of the list.
    fn message(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let catalog = self.common.catalog.read(cx);
        if !self.rows.is_empty() {
            return None;
        }
        let value = &catalog.datasets.value;
        let error = value.error().cloned();
        let (busy, known) = (value.is_busy(), value.value().is_some());
        let none = catalog.datasets.get().is_some_and(Vec::is_empty);
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.common.catalog.update(cx, |c, cx| c.load_datasets(cx));
        });
        Some(match error {
            Some(error) if !known => states::error("datasets-error", &error, retry, cx).into_any_element(),
            _ if busy && !known => {
                let cancel = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.common.catalog.update(cx, |c, cx| {
                        c.cancel();
                        cx.notify();
                    });
                });
                states::loading("Loading datasets", cancel, window, cx).into_any_element()
            }
            _ if none => states::empty(
                IconName::Database,
                "No datasets",
                "This project has no BigQuery datasets that you can see.",
                cx,
            )
            .into_any_element(),
            _ if !known => states::cancelled(retry, cx).into_any_element(),
            _ => states::empty(
                IconName::SearchX,
                "No matches",
                "Nothing that was read has this name.",
                cx,
            )
            .into_any_element(),
        })
    }
}

impl Listed for Explorer {
    fn asked(&mut self, event: QueryEvent, cx: &mut Context<Self>) {
        self.arrange(cx);
        cx.emit(ExplorerEvent::Query(event));
        cx.notify();
    }

    fn set_cursor(&mut self, index: usize) {
        self.cursor = Some(index);
    }
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let message = self.message(window, cx);
        let stale = self.common.catalog.read(cx).datasets.value.error().and_then(|e| {
            let at = self.common.catalog.read(cx).datasets.at;
            let retry = ui::handler(cx, |this: &mut Self, _, cx| {
                this.common.catalog.update(cx, |c, cx| c.load_datasets(cx));
            });
            self.common.catalog.read(cx).datasets.get()?;
            states::stale_bar("datasets-stale", e, at, retry, cx)
        });
        let list = uniform_list(
            "tables",
            self.rows.len(),
            cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                range.map(|i| this.render_row(i, window, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full()
        .px(space::XS);
        v_flex()
            .id("explorer")
            .key_context("Explorer")
            .track_focus(&self.focus)
            .test_support()
            .role(Role::Tree)
            .aria_label("Datasets and queries")
            .size_full()
            .bg(cx.theme().sidebar)
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &OpenCursor, _, cx| this.open_cursor(cx)))
            .on_action(cx.listener(|this, _: &FoldCursor, _, cx| this.fold_at_cursor(true, cx)))
            .on_action(cx.listener(|this, _: &UnfoldCursor, _, cx| this.fold_at_cursor(false, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| {
                if this.search.read(cx).value().is_empty() {
                    cx.propagate();
                } else {
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    this.arrange(cx);
                    cx.notify();
                }
            }))
            .child(
                div()
                    .px(space::MD)
                    .py(space::SM)
                    .child(search_field(&self.search, "Find a dataset or table", cx)),
            )
            .children(stale)
            .map(|column| match message {
                Some(message) => column.child(div().flex_1().min_h_0().child(message)),
                None => column.child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(list)
                        .child(Scrollbar::vertical(&self.scroll)),
                ),
            })
    }
}

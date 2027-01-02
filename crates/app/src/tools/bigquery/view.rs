//! The whole tool: the explorer at the side and the tabs of tables and queries.

use super::actions::{CloseTab, Find, NewQuery, NextTab, PreviousTab, ReopenTab, ShowHistory, ToggleExplorer};
use super::explorer::{Explorer, ExplorerEvent};
use super::history::{self, History, HistoryEvent, View};
use super::query_doc::QueryDoc;
use super::state::{Doc, Memory, Tab};
use super::table_doc::TableDoc;
use super::{Common, DocEvent};
use crate::state::{Leads, PaletteEntry};
use crate::tools::PathPart;
use crate::ui::controls::Fitted as _;
use crate::ui::desk::Width;
use crate::ui::doc_tabs::{self, Strip, StripState, StripTab, Tabbed};
use crate::ui::header::Header;
use crate::ui::queries::QueryEvent;
use crate::ui::split::{Span, Split};
use crate::ui::{self, prompt, states};
use cloud_core::bigquery::TableRef;
use cloud_core::console;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use std::collections::HashMap;
use std::rc::Rc;

enum Page {
    Table(Entity<TableDoc>),
    Query(Entity<QueryDoc>),
}

impl Page {
    fn view(&self) -> gpui_kit::AnyView {
        match self {
            Page::Table(doc) => doc.clone().into(),
            Page::Query(doc) => doc.clone().into(),
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        match self {
            Page::Table(doc) => doc.focus_handle(cx).focus(window, cx),
            Page::Query(doc) => doc.update(cx, |d, cx| d.focus(window, cx)),
        }
    }
}

pub struct BigQueryView {
    pub(super) common: Common,
    memory: Memory,
    focus: FocusHandle,
    explorer: Entity<Explorer>,
    pages: HashMap<u64, (Page, Subscription)>,
    split: Split,
    strip: StripState,
    shown: View,
    /// Read when it is first looked at.
    history: Option<(Entity<History>, Subscription)>,
    _subscriptions: Vec<Subscription>,
}

impl BigQueryView {
    pub fn new(common: Common, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let memory = Memory::read(&common.project, cx);
        let explorer = cx.new(|cx| Explorer::new(common.clone(), window, cx));
        let subscriptions = vec![
            cx.subscribe_in(
                &explorer,
                window,
                |this, _, event: &ExplorerEvent, window, cx| match event {
                    ExplorerEvent::Open { table, keep } => this.open_table(table, *keep, window, cx),
                    ExplorerEvent::Query(event) => this.on_query(event.clone(), window, cx),
                },
            ),
            // The path shows where the tab in front is.
            cx.observe(&common.catalog, |_, _, cx| cx.notify()),
        ];
        let view = cx.weak_entity();
        let split = Split::left("panes", cx).keep(move |width, cx| {
            view.update(cx, |this, cx| {
                this.memory.explorer_width = width;
                this.save(cx);
            })
            .ok();
        });
        let mut this = Self {
            common,
            memory,
            focus: cx.focus_handle(),
            explorer,
            pages: HashMap::new(),
            split,
            strip: StripState::default(),
            shown: View::Data,
            history: None,
            _subscriptions: subscriptions,
        };
        if let Some(Doc::Table { dataset, .. }) = this.memory.tabs.active().map(|t| t.doc.clone()) {
            this.explorer.update(cx, |e, cx| e.reveal(&dataset, cx));
        }
        this.settle(window, cx);
        this
    }

    fn save(&self, cx: &mut Context<Self>) {
        self.memory.keep(&self.common.project, cx);
    }

    fn make_page(&mut self, tab: &Tab, window: &mut Window, cx: &mut Context<Self>) -> (Page, Subscription) {
        let (id, common) = (tab.id, self.common.clone());
        if let Some(table) = tab.doc.table_ref(&self.common.project) {
            let part = tab.part;
            let page = cx.new(|cx| TableDoc::new(common, table, part, window, cx));
            let heard = cx.subscribe(&page, move |this, _, _: &DocEvent, cx| this.changed(id, cx));
            return (Page::Table(page), heard);
        }
        let (location, sql) = match &tab.doc {
            Doc::Query { location, sql } => (location.clone(), sql.clone()),
            Doc::Table { .. } => Default::default(),
        };
        let (known, saved_as) = (tab.params.clone(), tab.saved_as.clone());
        let page = cx.new(|cx| QueryDoc::new(common, location, sql, known, saved_as, window, cx));
        let heard = cx.subscribe(&page, move |this, _, _: &DocEvent, cx| this.changed(id, cx));
        (Page::Query(page), heard)
    }

    /// Takes up what the page of a tab says about itself.
    fn changed(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some((page, _)) = self.pages.get(&id) else { return };
        match page {
            Page::Table(doc) => {
                let part = doc.read(cx).part();
                if let Some(tab) = self.memory.tabs.get_mut(id) {
                    tab.part = part;
                    // What is worked with is not replaced by the next table.
                    tab.keep = true;
                }
            }
            Page::Query(doc) => {
                let doc = doc.read(cx);
                let (location, sql, params) = doc.kept(cx);
                let saved_as = doc.saved_as().map(str::to_string);
                if let Some(tab) = self.memory.tabs.get_mut(id) {
                    tab.doc = Doc::Query { location, sql };
                    tab.params = params;
                    tab.saved_as = saved_as.clone();
                }
                if let Some(name) = saved_as {
                    self.memory.tabs.rename(id, &name);
                }
                self.mark_front(cx);
            }
        }
        self.save(cx);
        cx.notify();
    }

    /// Makes the page of the tab in front, drops those of closed tabs, and remembers it all.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = &self.memory.tabs;
        self.pages.retain(|id, _| tabs.get(*id).is_some());
        if let Some(tab) = tabs.active().cloned() {
            if !self.pages.contains_key(&tab.id) {
                let page = self.make_page(&tab, window, cx);
                self.pages.insert(tab.id, page);
            }
            self.strip.scroll.scroll_to_item(self.memory.tabs.active_index());
        }
        self.mark_front(cx);
        self.save(cx);
        cx.notify();
    }

    /// The explorer marks what the tab in front shows.
    fn mark_front(&self, cx: &mut Context<Self>) {
        let tab = self.memory.tabs.active();
        let table = tab.and_then(|t| match &t.doc {
            Doc::Table { dataset, table, .. } => Some((dataset.clone(), table.clone())),
            Doc::Query { .. } => None,
        });
        let saved = tab.and_then(|t| t.saved_as.clone());
        self.explorer.update(cx, |e, cx| e.set_front(table, saved, cx));
    }

    fn open_table(&mut self, table: &TableRef, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let doc = Doc::Table {
            dataset: table.dataset.clone(),
            table: table.id.clone(),
            kind: table.kind,
        };
        self.memory.tabs.open(doc, table.id.clone(), keep);
        self.shown = View::Data;
        self.settle(window, cx);
    }

    fn on_query(&mut self, event: QueryEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            QueryEvent::Open {
                database,
                sql,
                saved_as,
            } => {
                let found = self
                    .memory
                    .tabs
                    .list()
                    .iter()
                    .position(|t| saved_as.is_some() && t.saved_as == saved_as);
                match found {
                    Some(index) => self.memory.tabs.activate(index),
                    None => {
                        let doc = Doc::Query {
                            location: database,
                            sql,
                        };
                        let name = match &saved_as {
                            Some(name) => name.clone(),
                            None => self.memory.tabs.query_name(),
                        };
                        let id = self.memory.tabs.open_new(doc, name);
                        if let Some(tab) = self.memory.tabs.get_mut(id) {
                            tab.saved_as = saved_as;
                        }
                    }
                }
                self.shown = View::Data;
                self.settle(window, cx);
                self.focus_inside(window, cx);
            }
            QueryEvent::Renamed { from, to } => {
                let ids: Vec<u64> = self
                    .memory
                    .tabs
                    .list()
                    .iter()
                    .filter(|t| t.saved_as.as_ref() == Some(&from))
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    if let Some(tab) = self.memory.tabs.get_mut(id) {
                        tab.saved_as = to.clone();
                    }
                    if let Some(name) = &to {
                        self.memory.tabs.rename(id, name);
                    }
                    if let Some((Page::Query(doc), _)) = self.pages.get(&id) {
                        doc.update(cx, |d, _| d.renamed(to.clone()));
                    }
                }
                self.settle(window, cx);
            }
            QueryEvent::Leave => {}
        }
    }

    pub fn show(&mut self, shown: View, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = shown;
        if shown == View::History && self.history.is_none() {
            self.history = Some(self.make_history(window, cx));
        }
        cx.notify();
        self.focus_inside(window, cx);
    }

    fn make_history(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (Entity<History>, Subscription) {
        let view = cx.weak_entity();
        let (read, project) = (self.memory.job_width, self.common.project.clone());
        let width = Width {
            id: "bigquery-job-panes",
            read: Box::new(move |cx| Memory::read(&project, cx).job_width.or(read)),
            keep: Box::new(move |width, cx| {
                view.update(cx, |this, cx| {
                    this.memory.job_width = Some(width);
                    this.save(cx);
                })
                .ok();
            }),
        };
        let project = self.common.project.clone();
        let history = cx.new(|cx| History::new(project, width, window, cx));
        let heard = cx.subscribe_in(
            &history,
            window,
            |this, _, event: &HistoryEvent, window, cx| match event {
                HistoryEvent::Data => this.show(View::Data, window, cx),
                HistoryEvent::Open { location, sql } => this.on_query(
                    QueryEvent::Open {
                        database: location.clone(),
                        sql: sql.clone(),
                        saved_as: None,
                    },
                    window,
                    cx,
                ),
            },
        );
        (history, heard)
    }

    pub fn new_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.memory.tabs.query_name();
        let doc = Doc::Query {
            location: String::new(),
            sql: String::new(),
        };
        self.memory.tabs.open_new(doc, name);
        self.shown = View::Data;
        self.settle(window, cx);
        self.focus_inside(window, cx);
    }

    fn close(&mut self, ids: Vec<u64>, window: &mut Window, cx: &mut Context<Self>) {
        for id in ids {
            self.memory.tabs.close(id);
        }
        self.settle(window, cx);
        self.focus_inside(window, cx);
    }

    fn reopen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.memory.tabs.reopen().is_some() {
            self.settle(window, cx);
            self.focus_inside(window, cx);
        }
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.tabs.activate(index);
        self.settle(window, cx);
        self.focus_inside(window, cx);
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.tabs.step(by);
        self.settle(window, cx);
        self.focus_inside(window, cx);
    }

    /// Where the work is: the tab in front, or else the explorer.
    pub fn focus_inside(&self, window: &mut Window, cx: &mut App) {
        if self.shown == View::History
            && let Some((history, _)) = &self.history
        {
            return history.focus_handle(cx).focus(window, cx);
        }
        let page = self.memory.tabs.active().and_then(|t| self.pages.get(&t.id));
        match page {
            Some((page, _)) => page.focus(window, cx),
            None if self.memory.explorer => self.explorer.update(cx, |e, cx| e.focus_search(window, cx)),
            None => self.focus.focus(window, cx),
        }
    }

    pub fn show_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = View::Data;
        cx.notify();
        if !self.memory.explorer {
            self.toggle_explorer(window, cx);
        }
        self.explorer.update(cx, |e, cx| e.focus_search(window, cx));
    }

    /// The explorer with this dataset open.
    fn open_dataset(&mut self, dataset: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show_explorer(window, cx);
        self.explorer.update(cx, |e, cx| e.reveal(dataset, cx));
    }

    fn toggle_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let inside = self.explorer.focus_handle(cx).contains_focused(window, cx);
        self.memory.explorer = !self.memory.explorer;
        if !self.memory.explorer && inside {
            self.focus_inside(window, cx);
        }
        self.save(cx);
        cx.notify();
    }

    pub fn refresh(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.shown == View::History
            && let Some((history, _)) = &self.history
        {
            return history.update(cx, |h, cx| h.reload(cx));
        }
        let listed: Vec<String> = self.explorer.read(cx).listed().cloned().collect();
        self.common.catalog.update(cx, |c, cx| {
            c.load_datasets(cx);
            listed.iter().for_each(|d| c.reload_tables(d, cx));
        });
        if let Some((Page::Table(doc), _)) = self.memory.tabs.active().and_then(|t| self.pages.get(&t.id)) {
            doc.update(cx, |d, cx| d.refresh(cx));
        }
    }

    pub fn busy(&self, cx: &App) -> bool {
        let reading = match self.memory.tabs.active().and_then(|t| self.pages.get(&t.id)) {
            Some((Page::Table(doc), _)) => doc.read(cx).busy(),
            Some((Page::Query(doc), _)) => doc.read(cx).runs.busy(),
            _ => false,
        };
        let history = self.history.as_ref().is_some_and(|(h, _)| h.read(cx).busy());
        reading || history || self.common.catalog.read(cx).busy()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        // With the history in front, the query of a tab behind it is left alone.
        if self.shown == View::History
            && let Some((history, _)) = &self.history
        {
            history.update(cx, |h, cx| _ = crate::ui::desk::Page::cancel(h, cx));
            return;
        }
        self.common.catalog.update(cx, |c, cx| {
            c.cancel();
            cx.notify();
        });
        for (page, _) in self.pages.values() {
            if let Page::Table(doc) = page {
                doc.update(cx, |d, cx| d.cancel(cx));
            }
        }
        // A query in another tab keeps running: only what is in front is stopped.
        if let Some((Page::Query(doc), _)) = self.memory.tabs.active().and_then(|t| self.pages.get(&t.id)) {
            doc.update(cx, |d, cx| d.stop(cx));
        }
    }

    /// The tab on screen.
    pub fn place(&self) -> Option<String> {
        let tab = self.memory.tabs.active()?;
        match tab.doc {
            Doc::Table { .. } => serde_json::to_string(&tab.doc).ok(),
            Doc::Query { .. } => None,
        }
    }

    pub fn return_to(&mut self, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(doc) = serde_json::from_str::<Doc>(place)
            && let Some(table) = doc.table_ref(&self.common.project)
        {
            self.open_table(&table, false, window, cx);
        }
    }

    fn render_strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tabs = &self.memory.tabs;
        let shown = tabs.list().iter().map(|t| {
            let dataset = match &t.doc {
                Doc::Table { dataset, .. } => Some(dataset.clone()),
                Doc::Query { .. } => None,
            };
            let twin = tabs.list().iter().any(|o| o.id != t.id && o.name == t.name);
            StripTab {
                id: t.id,
                name: t.name.clone(),
                spoken: match &dataset {
                    Some(dataset) => format!("{} in {dataset}", t.name),
                    None => format!("{}, query", t.name),
                },
                icon: t.doc.icon(),
                preview: !t.keep,
                unsaved: false,
                place: dataset.filter(|_| twin),
            }
        });
        let strip = Strip {
            state: &self.strip,
            tabs: shown.collect(),
            active: tabs.active_index(),
            can_reopen: tabs.can_reopen(),
            close: Box::new(CloseTab),
            reopen: Box::new(ReopenTab),
            new: Box::new(NewQuery),
            context: "BigQuery",
            preview_tip: "The next table takes its place. Double-click a table to keep it.",
        };
        doc_tabs::strip(strip, cx)
    }

    fn render_start(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        states::empty(
            IconName::MousePointerClick,
            "Nothing open",
            "Click a table to look at it, or write a query.",
            cx,
        )
        .child(
            Button::new("start-query")
                .fitted()
                .icon(IconName::SquareTerminal)
                .label("New query")
                .tooltip_with_action("New query", &NewQuery, Some("BigQuery"))
                .on_click(cx.listener(|this, _, window, cx| this.new_query(window, cx))),
        )
    }
}

impl Focusable for BigQueryView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Tabbed for BigQueryView {
    fn activate_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(index, window, cx);
    }

    fn close_tabs(&mut self, ids: Vec<u64>, window: &mut Window, cx: &mut Context<Self>) {
        self.close(ids, window, cx);
    }

    fn move_tab(&mut self, from: usize, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.tabs.move_tab(from, to);
        self.settle(window, cx);
    }

    fn rename_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.memory.tabs.get(id) else { return };
        let (name, view) = (tab.name.clone(), cx.entity());
        let done = move |name: String, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                this.memory.tabs.rename(id, &name);
                this.settle(window, cx);
                this.focus_inside(window, cx);
            })
        };
        prompt::name("Rename the tab", "Name", name, "Rename", done, window, cx);
    }

    fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reopen(window, cx);
    }

    fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_query(window, cx);
    }
}

impl Render for BigQueryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = v_flex()
            .id("bigquery")
            .key_context("BigQuery")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &NewQuery, window, cx| this.new_query(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(id) = this.memory.tabs.active().map(|t| t.id) {
                    this.close(vec![id], window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ReopenTab, window, cx| this.reopen(window, cx)))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.step(1, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousTab, window, cx| this.step(-1, window, cx)))
            .on_action(cx.listener(|this, _: &Find, window, cx| this.show_explorer(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleExplorer, window, cx| this.toggle_explorer(window, cx)))
            .on_action(cx.listener(|this, _: &ShowHistory, window, cx| this.show(View::History, window, cx)));
        if self.shown == View::History
            && let Some((history, _)) = &self.history
        {
            return root.child(history.clone()).into_any_element();
        }
        let view = cx.weak_entity();
        let tabs = history::switch(View::Data, move |shown, window, cx| {
            view.update(cx, |this, cx| this.show(shown, window, cx)).ok();
        });
        let page = self
            .memory
            .tabs
            .active()
            .and_then(|t| self.pages.get(&t.id))
            .map(|(p, _)| p.view());
        let work = v_flex()
            .size_full()
            .min_w_0()
            .when(!self.memory.tabs.list().is_empty(), |col| {
                col.child(self.render_strip(cx))
            })
            .child(div().flex_1().min_h_0().map(|area| match page {
                Some(page) => area.child(page),
                None => area.child(self.render_start(cx)),
            }));
        let root = root.child(Header::new("bigquery-bar").tabs(tabs));
        if !self.memory.explorer {
            return root.child(div().flex_1().min_h_0().child(work)).into_any_element();
        }
        let span = Span {
            first: self.memory.explorer_width,
            range: 14.0..32.,
            // The list leaves most of a small window to the work.
            share: 0.36,
            rest: 7.,
        };
        let both = self.split.show(span, self.explorer.clone(), work, window, cx);
        root.child(div().flex_1().min_h_0().child(both)).into_any_element()
    }
}

/// Dataset and table of the tab in front.
pub fn path(view: &Entity<BigQueryView>, cx: &App) -> Vec<PathPart> {
    let now = view.read(cx);
    if now.shown == View::History {
        return vec![];
    }
    let Some(Doc::Table { dataset, table, kind }) = now.memory.tabs.active().map(|t| t.doc.clone()) else {
        return vec![];
    };
    let (to_dataset, to_table) = (view.downgrade(), view.downgrade());
    let (name, table_ref) = (
        dataset.clone(),
        TableRef {
            project: now.common.project.clone(),
            dataset: dataset.clone(),
            id: table.clone(),
            kind,
        },
    );
    vec![
        PathPart {
            id: "path-dataset",
            spoken: format!("Dataset {dataset}").into(),
            name: dataset.into(),
            icon: IconName::Database,
            mark: None,
            open: Rc::new(move |window, cx| {
                to_dataset
                    .update(cx, |v, cx| {
                        v.explorer.update(cx, |e, cx| e.reveal(&name, cx));
                        v.show_explorer(window, cx);
                    })
                    .ok();
            }),
            switch: None,
        },
        PathPart {
            id: "path-table",
            spoken: format!("{} {table}", kind.word()).into(),
            name: table.into(),
            icon: super::state::icon(kind),
            mark: None,
            open: Rc::new(move |window, cx| {
                to_table
                    .update(cx, |v, cx| v.open_table(&table_ref, false, window, cx))
                    .ok();
            }),
            switch: None,
        },
    ]
}

/// The tables that were read, to go to from anywhere.
pub fn palette(view: &Entity<BigQueryView>, cx: &App) -> Vec<PaletteEntry> {
    let catalog = view.read(cx).common.catalog.read(cx);
    let tables = catalog.listings.values().flat_map(|l| &l.tables);
    let datasets = catalog.datasets.get().into_iter().flatten().map(|dataset| {
        let (view, id) = (view.downgrade(), dataset.id.clone());
        PaletteEntry {
            label: ui::id(dataset.id.clone()),
            detail: "BigQuery dataset".into(),
            icon: IconName::Database,
            production: false,
            keys: None,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| {
                view.update(cx, |v, cx| v.open_dataset(&id, window, cx)).ok();
            })),
        }
    });
    let tables = tables.map(|table| {
        let (view, found) = (view.downgrade(), table.clone());
        PaletteEntry {
            label: ui::id(format!("{}.{}", table.dataset, table.id)),
            detail: format!("BigQuery {}", table.kind.word().to_lowercase()).into(),
            icon: super::state::icon(table.kind),
            production: false,
            keys: None,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| {
                view.update(cx, |v, cx| v.open_table(&found, true, window, cx)).ok();
            })),
        }
    });
    datasets.chain(tables).collect()
}

pub fn console_url(view: &Entity<BigQueryView>, cx: &App) -> String {
    let now = view.read(cx);
    let project = &now.common.project;
    if now.shown == View::History {
        return match now
            .history
            .as_ref()
            .and_then(|(history, _)| history.read(cx).open_job())
        {
            Some(job) => console::bigquery_job(project, job.location.as_deref(), &job.id),
            None => console::bigquery(project, None, None),
        };
    }
    match now.memory.tabs.active().map(|t| &t.doc) {
        Some(Doc::Table { dataset, table, .. }) => console::bigquery(project, Some(dataset), Some(table)),
        _ => console::bigquery(project, None, None),
    }
}

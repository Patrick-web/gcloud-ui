//! The whole tool for one project: the table list on the left, the tabs on the right.

use super::actions::*;
use super::catalog::Catalog;
use super::catalog::instance_of;
use super::explorer::{Explorer, ExplorerEvent, Front, Panel};
use super::picker::{Offers, Picked, Picker};
use super::place_doc::{PlaceDoc, page_of};
use super::query_doc::QueryDoc;
use super::state::{Doc, Look, Memory, Part, Tab as DocTab};
use super::table_doc::{Shown, TableDoc};
use super::{Common, DocEvent};
use crate::state::{AppState, PaletteAction};
use crate::tools::{PathPart, Switch, Switching};
use crate::ui::controls::Fitted as _;
use crate::ui::prompt::{self, Confirm};
use crate::ui::queries::QueryEvent;
use crate::ui::split::{Span, Split};
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{self, notice, states};
use cloud_core::console;
use cloud_core::format::short_name;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyView, App, Context, Entity, FocusHandle, Focusable, Pixels, Role, ScrollHandle, Subscription,
    TestSupportExt as _, Window, canvas, div,
};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// A longer name of a tab is cut.
const TAB: Pixels = gpui_kit::px(260.);

const ID: &str = "spanner";

/// An open tab's own screen.
pub(super) enum Page {
    Table(Entity<TableDoc>),
    Query(Entity<QueryDoc>),
    Place(Entity<PlaceDoc>),
}

impl Page {
    fn view(&self) -> AnyView {
        match self {
            Page::Table(d) => d.clone().into(),
            Page::Query(d) => d.clone().into(),
            Page::Place(d) => d.clone().into(),
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        let handle = match self {
            Page::Table(d) => d.focus_handle(cx),
            Page::Query(d) => d.focus_handle(cx),
            Page::Place(d) => d.focus_handle(cx),
        };
        handle.focus(window, cx);
    }
}

pub struct SpannerView {
    pub(super) common: Common,
    pub(super) memory: Memory,
    focus: FocusHandle,
    explorer: Option<Entity<Explorer>>,
    /// Shown in place of everything while no database is chosen.
    picker: Option<Entity<Picker>>,
    /// Made when a tab is first looked at, then kept.
    pages: HashMap<u64, (Page, Subscription)>,
    split: Split,
    strip: ScrollHandle,
    /// How wide the strip and its open tab were, to notice when one of them changes.
    strip_widths: Rc<Cell<(Pixels, Pixels)>>,
    _subscriptions: Vec<Subscription>,
}

impl SpannerView {
    pub fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let memory: Memory = AppState::settings(cx)
            .tool_state(&project, ID)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let common = Common {
            project: project.as_str().into(),
            catalog: cx.new(|cx| {
                let files = memory.prefs.descriptors.iter();
                let files = files.map(|(d, f)| (d.clone(), f.into())).collect();
                Catalog::new(&project, files, cx)
            }),
            prefs: cx.new(|_| memory.prefs.clone()),
        };
        let subscriptions = vec![
            cx.observe(&common.catalog, |_, catalog, cx| {
                if catalog.read(cx).misses_databases() {
                    catalog.update(cx, |c, cx| c.need_databases(cx));
                }
                cx.notify();
            }),
            cx.observe(&common.prefs, |this, prefs, cx| {
                this.memory.prefs = prefs.read(cx).clone();
                this.save(cx);
            }),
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
            explorer: None,
            picker: None,
            pages: HashMap::new(),
            split,
            strip: ScrollHandle::new(),
            strip_widths: Rc::default(),
            _subscriptions: subscriptions,
        };
        match this.memory.database.clone() {
            Some(database) => this.show_database(&database, window, cx),
            None => this.show_picker(window, cx),
        }
        this.settle(window, cx);
        this
    }

    fn save(&self, cx: &mut Context<Self>) {
        let state = serde_json::to_value(&self.memory).unwrap_or_default();
        let project = self.common.project.clone();
        AppState::edit_settings(cx, |s| s.set_tool_state(&project, ID, state));
    }

    // The database

    fn new_picker(&self, offers: Offers, window: &mut Window, cx: &mut Context<Self>) -> Entity<Picker> {
        let (project, catalog) = (self.common.project.to_string(), self.common.catalog.clone());
        let current = match offers {
            Offers::Instances(_) => self.instance(),
            _ => self.memory.database.clone(),
        };
        let back = offers.back().cloned();
        let view = cx.weak_entity();
        let done = move |picked, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| this.on_picked(picked, window, cx)).ok();
            if let Some(back) = &back {
                back.focus(window, cx);
            }
        };
        cx.new(|cx| Picker::new(project, catalog, current, &offers, done, window, cx))
    }

    pub(super) fn on_picked(&mut self, picked: Picked, window: &mut Window, cx: &mut Context<Self>) {
        match picked {
            Picked::Database(name) => {
                self.show_database(&name, window, cx);
                self.save(cx);
                if let Some(e) = &self.explorer {
                    e.update(cx, |e, cx| e.focus_search(window, cx));
                }
            }
            Picked::Instance(instance) => {
                self.picker = None;
                self.open_page(Doc::Instance { instance }, window, cx);
            }
        }
    }

    fn show_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = Some(self.new_picker(Offers::Page, window, cx));
    }

    /// All databases of the project, in the work area. The open tabs stay as they are behind it.
    pub fn all_databases(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_picker(window, cx);
        self.focus_inside(window, cx);
        cx.notify();
    }

    /// The one on screen: of the page in front, or else of the open database.
    fn instance(&self) -> Option<String> {
        match self.memory.tabs.active().map(|t| &t.doc) {
            Some(Doc::Instance { instance }) => Some(instance.clone()),
            _ => Some(instance_of(self.memory.database.as_ref()?).to_string()),
        }
    }

    /// The tab on screen.
    pub fn place(&self) -> Option<String> {
        let tab = self.memory.tabs.active()?;
        serde_json::to_string(&tab.doc).ok()
    }

    pub fn return_to(&mut self, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(doc) = serde_json::from_str::<Doc>(place) {
            self.open_page(doc, window, cx);
        }
    }

    /// The instance and the database. A page about another instance has no database.
    pub fn path(this: &Entity<Self>, cx: &App) -> Vec<PathPart> {
        let view = this.read(cx);
        let Some(instance) = view.instance().filter(|_| view.picker.is_none()) else {
            return vec![];
        };
        let title = view.common.catalog.read(cx).instance_title(&instance);
        let to = |doc: Doc| -> PaletteAction {
            let view = this.downgrade();
            Rc::new(move |window, cx| {
                view.update(cx, |v, cx| v.open_page(doc.clone(), window, cx)).ok();
            })
        };
        let choose = |offers: fn(FocusHandle) -> Offers| -> Switching {
            let view = this.downgrade();
            Rc::new(move |back, window, cx| {
                view.update(cx, |v, cx| {
                    Picker::open(v.new_picker(offers(back), window, cx), window, cx);
                })
                .ok();
            })
        };
        let database = view.memory.database.clone().filter(|d| instance_of(d) == instance);
        let mut path = vec![PathPart {
            id: "path-instance",
            spoken: format!("Instance {title}").into(),
            name: title.clone().into(),
            icon: IconName::Server,
            mark: None,
            open: to(Doc::Instance { instance }),
            switch: Some(Switch {
                id: "switch-instance",
                spoken: "Switch instance",
                open: choose(Offers::Instances),
            }),
        }];
        path.extend(database.map(|database| {
            let name = short_name(&database).to_string();
            PathPart {
                id: "path-database",
                spoken: format!("Database {name} in {title}").into(),
                name: name.into(),
                icon: IconName::Database,
                mark: None,
                open: to(Doc::Database { database }),
                switch: Some(Switch {
                    id: "switch-database",
                    spoken: "Switch database",
                    open: choose(|back| Offers::Databases(Some(back))),
                }),
            }
        }));
        path
    }

    pub(super) fn pick_database(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.memory.database.is_some() {
            let picker = self.new_picker(Offers::Databases(None), window, cx);
            Picker::open(picker, window, cx);
        }
    }

    fn show_database(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = None;
        self.memory.database = Some(name.to_string());
        self.common.catalog.update(cx, |c, cx| c.need_schema(name, cx));
        match &self.explorer {
            Some(e) => e.update(cx, |e, cx| e.set_database(name, window, cx)),
            None => {
                let (common, name) = (self.common.clone(), name.to_string());
                let explorer = cx.new(|cx| Explorer::new(common, name, window, cx));
                cx.subscribe_in(&explorer, window, Self::on_explorer).detach();
                self.explorer = Some(explorer);
            }
        }
        cx.notify();
    }

    fn on_explorer(
        &mut self,
        _: &Entity<Explorer>,
        event: &ExplorerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(database) = self.memory.database.clone() else {
            return;
        };
        match event {
            ExplorerEvent::Query(event) => self.on_query(event, window, cx),
            ExplorerEvent::Page(part) => self.open_place(Doc::Database { database }, *part, window, cx),
            ExplorerEvent::Open { table, keep, enter } => {
                let doc = Doc::Table {
                    database,
                    table: table.clone(),
                };
                self.memory.tabs.open(doc, table.clone(), *keep);
                self.settle(window, cx);
                if *enter {
                    self.focus_page(window, cx);
                }
            }
            ExplorerEvent::Ask(table) => {
                let sql = format!(
                    "SELECT *\nFROM {}\nLIMIT 100",
                    cloud_core::spanner::sql::quote_name(table)
                );
                self.open_query(database, sql, window, cx);
            }
        }
    }

    pub(super) fn on_query(&mut self, event: &QueryEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            QueryEvent::Open {
                database,
                sql,
                saved_as,
            } => {
                let tabs = &mut self.memory.tabs;
                let open = saved_as
                    .as_ref()
                    .and_then(|n| tabs.list().iter().position(|t| t.saved_as.as_ref() == Some(n)));
                match open {
                    Some(i) => tabs.activate(i),
                    None => {
                        let id = tabs.open_query(database.clone(), sql.clone(), saved_as.clone());
                        if let Some(t) = tabs.get_mut(id) {
                            t.saved_as = saved_as.clone();
                        }
                    }
                }
                self.settle(window, cx);
                self.focus_page(window, cx);
            }
            // The column goes back by itself.
            QueryEvent::Leave => {}
            QueryEvent::Renamed { from, to } => {
                for id in self.memory.tabs.list().iter().map(|t| t.id).collect::<Vec<_>>() {
                    let Some(tab) = self.memory.tabs.get_mut(id) else {
                        continue;
                    };
                    if tab.saved_as.as_ref() != Some(from) {
                        continue;
                    }
                    tab.saved_as = to.clone();
                    if let Some(name) = to {
                        tab.name = name.clone();
                    }
                    if let Some((Page::Query(doc), _)) = self.pages.get(&id) {
                        doc.update(cx, |d, _| d.set_saved_as(to.clone()));
                    }
                }
                self.save(cx);
                cx.notify();
            }
        }
    }

    // Tabs

    /// Makes the page of the tab in front, drops those of closed tabs, and remembers it all.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = &self.memory.tabs;
        self.pages.retain(|id, _| tabs.get(*id).is_some());
        if let Some(tab) = tabs.active().cloned() {
            self.picker = None;
            if !self.pages.contains_key(&tab.id) {
                let page = self.make_page(&tab, window, cx);
                self.pages.insert(tab.id, page);
            }
            if let Some(database) = tab.doc.database()
                && self.memory.database.as_deref() != Some(database)
            {
                self.show_database(database, window, cx);
            }
            self.strip.scroll_to_item(self.memory.tabs.active_index());
        } else if self.memory.database.is_none() && self.picker.is_none() {
            self.show_picker(window, cx);
        }
        self.mark_front(cx);
        self.save(cx);
        cx.notify();
    }

    /// The side column marks what the tab in front shows.
    fn mark_front(&self, cx: &mut Context<Self>) {
        let front = self.memory.tabs.active().and_then(|t| match &t.doc {
            Doc::Table { table, .. } => Some(Front::Table(table.clone())),
            Doc::Query { .. } => t.saved_as.clone().map(Front::Saved),
            Doc::Database { .. } => Some(Front::Page(match t.part {
                Part::Main => Part::Ddl,
                part => part,
            })),
            Doc::Instance { .. } => None,
        });
        if let Some(e) = &self.explorer {
            e.update(cx, |e, cx| e.set_front(front, cx));
        }
    }

    fn make_page(&mut self, tab: &DocTab, window: &mut Window, cx: &mut Context<Self>) -> (Page, Subscription) {
        let common = self.common.clone();
        let id = tab.id;
        let shown = Shown {
            filters: tab.filters.clone(),
            sort: tab.sort.clone(),
            look: tab.look,
        };
        match tab.doc.clone() {
            Doc::Query { database, sql } => {
                let (params, saved_as) = (tab.params.clone(), tab.saved_as.clone());
                let doc = cx.new(|cx| QueryDoc::new(common, database, sql, params, saved_as, window, cx));
                let events = cx.subscribe_in(&doc, window, move |this, _, e: &DocEvent, window, cx| {
                    this.on_page(id, e, window, cx)
                });
                (Page::Query(doc), events)
            }
            Doc::Table { database, table } => {
                let doc = cx.new(|cx| TableDoc::new(common, database, table, shown, window, cx));
                let events = cx.subscribe_in(&doc, window, move |this, _, e: &DocEvent, window, cx| {
                    this.on_page(id, e, window, cx)
                });
                (Page::Table(doc), events)
            }
            doc @ (Doc::Database { .. } | Doc::Instance { .. }) => {
                let (instance, database) = page_of(&doc).unwrap_or_default();
                let part = tab.part;
                let doc = cx.new(|cx| PlaceDoc::new(common, instance, database, part, window, cx));
                let events = cx.subscribe_in(&doc, window, move |this, _, e: &DocEvent, window, cx| {
                    this.on_page(id, e, window, cx)
                });
                (Page::Place(doc), events)
            }
        }
    }

    fn on_page(&mut self, id: u64, event: &DocEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            DocEvent::Keep => {
                if let Some(t) = self.memory.tabs.get_mut(id) {
                    t.keep = true;
                }
                self.save(cx);
                cx.notify();
            }
            DocEvent::Changed => {
                if let (Some((Page::Query(doc), _)), Some(tab)) = (self.pages.get(&id), self.memory.tabs.get_mut(id)) {
                    let doc = doc.read(cx);
                    tab.doc = Doc::Query {
                        database: doc.database().to_string(),
                        sql: doc.sql(cx),
                    };
                    tab.params = doc.params(cx);
                }
                if let (Some((Page::Table(doc), _)), Some(tab)) = (self.pages.get(&id), self.memory.tabs.get_mut(id)) {
                    let doc = doc.read(cx);
                    tab.filters = doc.filters().to_vec();
                    tab.sort = doc.sort().cloned();
                    tab.look = doc.look();
                }
                if let (Some((Page::Place(doc), _)), Some(tab)) = (self.pages.get(&id), self.memory.tabs.get_mut(id)) {
                    tab.part = doc.read(cx).part();
                }
                self.mark_front(cx);
                self.save(cx);
                cx.notify();
            }
            DocEvent::Open(doc) => self.open_page(doc.clone(), window, cx),
            DocEvent::Place { doc, part } => self.open_place(doc.clone(), *part, window, cx),
            DocEvent::Beside { doc, filters } => {
                let name = match doc {
                    Doc::Table { table, .. } => table.clone(),
                    _ => String::new(),
                };
                self.memory.tabs.open_beside(doc.clone(), name, filters.clone());
                self.settle(window, cx);
                self.focus_page(window, cx);
            }
            DocEvent::Written(database) => {
                // The rows on the other tabs are old now.
                for (page, _) in self.pages.values() {
                    if let Page::Table(doc) = page
                        && doc.read(cx).database() == database
                    {
                        doc.clone().update(cx, |d, cx| d.reload(cx));
                    }
                }
            }
            DocEvent::Saved(name) => {
                if let Some(t) = self.memory.tabs.get_mut(id) {
                    t.saved_as = Some(name.clone());
                    t.name = name.clone();
                }
                self.mark_front(cx);
                self.save(cx);
                cx.notify();
            }
            DocEvent::Query { database, sql } => self.open_query(database.clone(), sql.clone(), window, cx),
        }
    }

    pub(super) fn open_page(&mut self, doc: Doc, window: &mut Window, cx: &mut Context<Self>) {
        let name = match &doc {
            Doc::Table { table, .. } => table.clone(),
            Doc::Database { database } => short_name(database).to_string(),
            Doc::Instance { instance } => self.common.catalog.read(cx).instance_title(instance),
            Doc::Query { .. } => "Query".into(),
        };
        self.memory.tabs.open(doc, name, true);
        self.settle(window, cx);
        self.focus_page(window, cx);
    }

    pub(super) fn open_place(&mut self, doc: Doc, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.open_page(doc, window, cx);
        if let Some(Page::Place(page)) = self.page() {
            page.clone().update(cx, |p, cx| match p.part() == part {
                true => p.reload(cx),
                false => p.show(part, window, cx),
            });
        }
    }

    fn open_query(&mut self, database: String, sql: String, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.tabs.open_query(database, sql, None);
        self.settle(window, cx);
        self.focus_page(window, cx);
    }

    pub(super) fn new_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(database) = self.memory.database.clone() {
            self.open_query(database, String::new(), window, cx);
        }
    }

    pub(super) fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.tabs.activate(index);
        self.settle(window, cx);
        self.focus_page(window, cx);
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.tabs.step(by);
        self.settle(window, cx);
        self.focus_page(window, cx);
    }

    pub(super) fn close(&mut self, ids: Vec<u64>, window: &mut Window, cx: &mut Context<Self>) {
        let docs = ids.iter().filter_map(|id| match self.pages.get(id) {
            Some((Page::Query(doc), _)) => Some((id, doc.read(cx))),
            _ => None,
        });
        let open: Vec<(String, bool)> = docs
            .filter_map(|(id, doc)| {
                let name = &self.memory.tabs.get(*id)?.name;
                Some((format!("{name}: {}", doc.unsaved(cx)?), doc.is_saving(cx)))
            })
            .collect();
        if open.is_empty() {
            self.close_now(ids, window, cx);
            return;
        }
        if open.iter().any(|(_, saving)| *saving) {
            notice::warn("A transaction is being saved. This takes a moment.", window, cx);
            return;
        }
        let view = cx.entity();
        let mut ask = Confirm::new("Roll back and close?", "Roll back and close")
            .cancel("Keep it open")
            .danger();
        let lines: Vec<String> = open.into_iter().map(|(line, _)| line).collect();
        ask = ask.fact("Not saved", lines.join("\n"));
        ask.text("Closing undoes these changes.").ask(
            move |window, cx| view.update(cx, |this, cx| this.close_now(ids.clone(), window, cx)),
            window,
            cx,
        );
    }

    fn close_now(&mut self, ids: Vec<u64>, window: &mut Window, cx: &mut Context<Self>) {
        for id in ids {
            self.memory.tabs.close(id);
        }
        self.settle(window, cx);
        self.focus_inside(window, cx);
    }

    pub(super) fn reopen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.memory.tabs.reopen().is_some() {
            self.settle(window, cx);
            self.focus_page(window, cx);
        }
    }

    pub(super) fn rename(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.memory.tabs.get(id) else { return };
        let (name, view) = (tab.name.clone(), cx.entity());
        let done = move |name: String, window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                this.memory.tabs.rename(id, &name);
                this.settle(window, cx);
                this.focus_page(window, cx);
            })
        };
        prompt::name("Rename the tab", "Name", name, "Rename", done, window, cx);
    }

    // The keyboard

    /// Another database was chosen, and now somebody works in a tab of the old one: the path and the
    /// table list go back to where that tab is.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let database = self.memory.tabs.active().and_then(|t| t.doc.database());
        if let Some(database) = database.map(str::to_string)
            && self.memory.database.as_ref() != Some(&database)
        {
            self.show_database(&database, window, cx);
            self.save(cx);
        }
    }

    fn focus_page(&self, window: &mut Window, cx: &mut App) {
        if let Some((page, _)) = self.memory.tabs.active().and_then(|t| self.pages.get(&t.id)) {
            page.focus(window, cx);
        }
    }

    /// Where the work is: the tab in front, the table list, or the choice of a database.
    pub fn focus_inside(&self, window: &mut Window, cx: &mut App) {
        if self.memory.tabs.active().is_some() && self.picker.is_none() {
            self.focus_page(window, cx);
        } else if let Some(picker) = &self.picker {
            picker.update(cx, |p, cx| p.focus(window, cx));
        } else if let (Some(e), true) = (&self.explorer, self.memory.explorer) {
            e.update(cx, |e, cx| e.focus_search(window, cx));
        } else {
            self.focus.focus(window, cx);
        }
    }

    /// From the table list to the rows, and from the rows of a table back. A query does it itself.
    fn swap_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.explorer.clone().filter(|_| self.memory.explorer);
        let in_list = list
            .as_ref()
            .is_some_and(|e| e.focus_handle(cx).contains_focused(window, cx));
        if in_list {
            self.follow(window, cx);
        }
        match (in_list, self.page()) {
            (true, Some(Page::Table(doc))) => doc.clone().update(cx, |d, cx| d.enter(window, cx)),
            (true, Some(Page::Query(doc))) => doc.clone().update(cx, |d, cx| d.enter_rows(window, cx)),
            (true, _) => self.focus_page(window, cx),
            (false, _) => {
                if let Some(e) = list {
                    e.update(cx, |e, cx| e.focus_search(window, cx));
                }
            }
        }
    }

    fn look(&mut self, look: Look, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Page::Table(doc)) = self.page() {
            doc.clone().update(cx, |d, cx| d.show(look, window, cx));
        }
        if let Some(Page::Place(doc)) = self.page() {
            doc.clone().update(cx, |d, cx| d.show_at(look as usize, window, cx));
        }
    }

    pub(super) fn show_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        if !self.memory.explorer {
            self.toggle_explorer(window, cx);
        }
        if let Some(e) = &self.explorer {
            e.update(cx, |e, cx| e.show_panel(panel, window, cx));
        }
    }

    pub(super) fn toggle_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.memory.explorer = !self.memory.explorer;
        let inside = self
            .explorer
            .as_ref()
            .is_some_and(|e| e.focus_handle(cx).contains_focused(window, cx));
        if !self.memory.explorer && inside {
            self.focus_inside(window, cx);
        }
        self.save(cx);
        cx.notify();
    }

    // For the shell

    pub(super) fn page(&self) -> Option<&Page> {
        let tab = self.memory.tabs.active()?;
        self.pages.get(&tab.id).map(|(p, _)| p)
    }

    /// Reads again what is looked at: the rows of the table in front, and the lists.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Page::Table(doc)) = self.page() {
            doc.clone().update(cx, |d, cx| d.refresh(cx));
        }
        if let Some(Page::Place(doc)) = self.page() {
            doc.clone().update(cx, |d, cx| d.reload(cx));
        }
        for (_, doc) in self.queries() {
            doc.read(cx).session.clone().update(cx, |s, cx| s.release_owed(cx));
        }
        if let Some(Page::Query(doc)) = self.page() {
            doc.clone().update(cx, |d, cx| d.resume(window, cx));
        }
        let database = self.memory.database.clone();
        self.common.catalog.update(cx, |c, cx| {
            c.load_instances(cx);
            match &database {
                Some(d) => c.load_schema(d, cx),
                None => c.reload_databases(cx),
            }
        });
    }

    pub fn busy(&self, cx: &App) -> bool {
        let page = match self.page() {
            Some(Page::Table(doc)) => doc.read(cx).is_busy(),
            Some(Page::Place(doc)) => doc.read(cx).is_busy(),
            // A query shows its own time and Stop.
            Some(Page::Query(_)) | None => false,
        };
        page || self.common.catalog.read(cx).is_busy()
    }

    pub fn has_data(&self, cx: &App) -> bool {
        let catalog = self.common.catalog.read(cx);
        let schema = self.memory.database.as_ref().and_then(|d| catalog.ready_schema(d));
        catalog.instances.get().is_some() || schema.is_some()
    }

    pub fn cancel(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        match self.page() {
            Some(Page::Table(doc)) => doc.clone().update(cx, |d, cx| d.cancel(cx)),
            Some(Page::Query(doc)) => doc.clone().update(cx, |d, cx| d.cancel(cx)),
            Some(Page::Place(doc)) => doc.clone().update(cx, |d, cx| d.cancel(cx)),
            None => {}
        }
        self.common.catalog.update(cx, |c, cx| c.cancel(cx));
    }

    fn queries(&self) -> impl Iterator<Item = (u64, &Entity<QueryDoc>)> {
        self.pages.iter().filter_map(|(id, (page, _))| match page {
            Page::Query(doc) => Some((*id, doc)),
            _ => None,
        })
    }

    pub fn unsaved(&self, cx: &App) -> Vec<String> {
        let open = self.queries().filter_map(|(id, doc)| {
            let name = &self.memory.tabs.get(id)?.name;
            let changes = doc.read(cx).unsaved(cx)?;
            Some(format!("{name} in {}: {changes}", self.common.project))
        });
        open.collect()
    }

    pub fn unsaved_for(&self, cx: &App) -> Option<Duration> {
        let now = cx.background_executor().now();
        let open = self.queries().filter_map(|(_, doc)| {
            let doc = doc.read(cx);
            doc.unsaved(cx)?;
            Some(doc.session.read(cx).open.as_ref()?.age(now))
        });
        open.max()
    }

    pub fn abandon(&mut self, cx: &mut Context<Self>) {
        for (_, doc) in self.queries() {
            doc.clone().update(cx, |d, cx| d.abandon(cx));
        }
    }

    fn active_place(&self) -> Option<(String, Option<String>)> {
        page_of(&self.memory.tabs.active()?.doc)
    }

    pub fn console_url(&self, cx: &App) -> String {
        let project = &self.common.project;
        if let Some(Page::Place(doc)) = self.page()
            && let (Part::Backups, Some((instance, _))) = (doc.read(cx).part(), self.active_place())
        {
            return console::spanner_backups(project, short_name(&instance));
        }
        match self.memory.tabs.active().map(|t| &t.doc) {
            Some(Doc::Table { database, table }) => self.common.console(database, Some(table)),
            Some(Doc::Instance { instance }) => console::spanner(project, Some(short_name(instance)), None, None),
            Some(Doc::Query { database, .. } | Doc::Database { database }) => self.common.console(database, None),
            None => match &self.memory.database {
                Some(d) => self.common.console(d, None),
                None => console::spanner(project, None, None, None),
            },
        }
    }

    // Drawing

    fn render_strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        let tabs = &self.memory.tabs;
        let many = tabs.list().len() > 1;
        let twin = |t: &DocTab| {
            let mut others = tabs.list().iter().filter(|o| o.id != t.id && o.name == t.name);
            let elsewhere = |d| Some(d) != self.memory.database.as_deref();
            t.doc.database().is_some_and(elsewhere) || others.any(|o| o.doc.database() != t.doc.database())
        };
        let children = tabs.list().iter().map(|t| {
            let place = match &t.doc {
                Doc::Instance { instance } => short_name(instance).to_string(),
                other => short_name(other.database().unwrap_or_default()).to_string(),
            };
            let icon = t.doc.icon();
            let id = t.id;
            let unsaved = match self.pages.get(&id) {
                Some((Page::Query(doc), _)) => doc.read(cx).unsaved(cx).is_some(),
                _ => false,
            };
            let icon = if unsaved { IconName::LockOpen } else { icon };
            Tab::new()
                .label(t.name.clone())
                .aria_label(match unsaved {
                    true => format!("{} in {place}, not saved yet", t.name),
                    false => format!("{} in {place}", t.name),
                })
                .prefix(div().pl(space::SM).child(gpui_kit::component::Icon::new(icon).xsmall()))
                .suffix(
                    h_flex()
                        .pr(space::XS)
                        .gap(space::XS)
                        .when(unsaved, |s| {
                            s.child(
                                div()
                                    .id(ui::id(format!("tab-unsaved-{id}")))
                                    .test_support()
                                    .role(Role::Label)
                                    .aria_label("not saved")
                                    .text_small()
                                    .text_color(cx.theme().warning)
                                    .child("not saved"),
                            )
                        })
                        .when(!t.keep, |s| {
                            // The font has no italics, so a word says it.
                            s.child(
                                div()
                                    .id(ui::id(format!("tab-preview-{id}")))
                                    .test_support()
                                    .role(Role::Label)
                                    .aria_label("preview")
                                    .text_small()
                                    .tooltip(|window, cx| {
                                        Tooltip::new("The next table takes its place. Double-click a table to keep it.")
                                            .build(window, cx)
                                    })
                                    .child("preview"),
                            )
                        })
                        .when(twin(t), |s| {
                            let text = format!("· {place}");
                            s.child(
                                div()
                                    .id(ui::id(format!("tab-place-{id}")))
                                    .test_support()
                                    .role(Role::Label)
                                    .aria_label(text.clone())
                                    .text_small()
                                    .child(text),
                            )
                        })
                        .child(
                            Button::new(("close-tab", id))
                                .ghost()
                                .xsmall()
                                .icon(IconName::X)
                                .accessibility_label(format!("Close {}", t.name))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.close(vec![id], window, cx)
                                })),
                        ),
                )
        });
        let (menu_view, order_view) = (view.clone(), view.clone());
        let ids: Vec<u64> = tabs.list().iter().map(|t| t.id).collect();
        let can_reopen = tabs.can_reopen();
        let keep_in_sight = self.keep_in_sight(cx);
        div()
            .id("doc-tabs")
            .test_support()
            .w_full()
            .relative()
            .child(
                TabBar::new("documents")
                    .folder()
                    .menu(many)
                    .max_width(TAB)
                    .track_scroll(&self.strip)
                    .selected_index(tabs.active_index())
                    .children(children.collect::<Vec<_>>())
                    .on_click(move |i, window, cx| view.update(cx, |this, cx| this.activate(*i, window, cx)))
                    .on_reorder(move |from, to, window, cx| {
                        order_view.update(cx, |this, cx| {
                            this.memory.tabs.move_tab(from, to);
                            this.settle(window, cx);
                        })
                    })
                    .context_menu(move |i, menu, _, _| {
                        let Some(id) = ids.get(i).copied() else { return menu };
                        let run = |act: fn(&mut Self, u64, &mut Window, &mut Context<Self>)| {
                            let view = menu_view.clone();
                            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                                view.update(cx, |this, cx| act(this, id, window, cx))
                            }
                        };
                        let last = i + 1 == ids.len();
                        menu.item(PopupMenuItem::new("Rename…").on_click(run(Self::rename)))
                            .separator()
                            .item(
                                PopupMenuItem::new("Close")
                                    .action(Box::new(CloseTab))
                                    .on_click(run(|t, id, w, cx| t.close(vec![id], w, cx))),
                            )
                            .item(
                                PopupMenuItem::new("Close the others")
                                    .disabled(ids.len() < 2)
                                    .on_click(run(|t, id, w, cx| {
                                        let ids = t.memory.tabs.others(id);
                                        t.close(ids, w, cx);
                                    })),
                            )
                            .item(
                                PopupMenuItem::new("Close those to the right")
                                    .disabled(last)
                                    .on_click(run(|t, id, w, cx| {
                                        let ids = t.memory.tabs.right_of(id);
                                        t.close(ids, w, cx);
                                    })),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new("Open the closed tab again")
                                    .action(Box::new(ReopenTab))
                                    .disabled(!can_reopen)
                                    .on_click(run(|t, _, w, cx| t.reopen(w, cx))),
                            )
                    })
                    .suffix(
                        div().px(space::XS).child(
                            Button::new("new-query")
                                .ghost()
                                .fitted()
                                .icon(IconName::Plus)
                                .accessibility_label("New query")
                                .tooltip_with_action("New query", &NewQuery, Some("Spanner"))
                                .on_click(cx.listener(|this, _, window, cx| this.new_query(window, cx))),
                        ),
                    ),
            )
            .child(keep_in_sight)
    }

    /// Draws nothing. A smaller window, or a tab that gets wider, would else push the open tab out of view.
    /// It stands behind the strip, so that it sees the widths of this very frame.
    fn keep_in_sight(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (strip, seen) = (self.strip.clone(), self.strip_widths.clone());
        let (open, view) = (self.memory.tabs.active_index(), cx.entity_id());
        canvas(
            move |_, window, _| {
                let tab = strip.bounds_for_item(open).map(|b| b.size.width).unwrap_or_default();
                let now = (strip.bounds().size.width, tab);
                if seen.replace(now) != now {
                    strip.scroll_to_item(open);
                    window.on_next_frame(move |_, cx| cx.notify(view));
                }
            },
            |_, _, _, _| (),
        )
        .absolute()
        .size_0()
    }

    fn render_start(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        states::empty(
            IconName::MousePointerClick,
            "Nothing open",
            "Click a table to look at its rows, or write a query.",
            cx,
        )
        .child(
            Button::new("start-query")
                .fitted()
                .icon(IconName::SquareTerminal)
                .label("New query")
                .tooltip_with_action("New query", &NewQuery, Some("Spanner"))
                .on_click(cx.listener(|this, _, window, cx| this.new_query(window, cx))),
        )
    }
}

impl Focusable for SpannerView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SpannerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = v_flex()
            .id("spanner")
            .key_context("Spanner")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &PickDatabase, window, cx| this.pick_database(window, cx)))
            .on_action(cx.listener(|this, _: &NewQuery, window, cx| this.new_query(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(id) = this.memory.tabs.active().map(|t| t.id) {
                    this.close(vec![id], window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ReopenTab, window, cx| this.reopen(window, cx)))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.step(1, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousTab, window, cx| this.step(-1, window, cx)))
            .on_action(cx.listener(|this, _: &SwapPane, window, cx| this.swap_pane(window, cx)))
            .on_action(cx.listener(|this, _: &Find, window, cx| this.show_panel(Panel::Tables, window, cx)))
            .on_action(cx.listener(|this, _: &ShowHistory, window, cx| this.show_panel(Panel::History, window, cx)))
            .on_action(cx.listener(|this, _: &ShowSaved, window, cx| this.show_panel(Panel::Saved, window, cx)))
            .on_action(cx.listener(|this, _: &AddFilter, window, cx| {
                if let Some(Page::Table(doc)) = this.page() {
                    doc.clone().update(cx, |d, cx| d.find(window, cx));
                }
                if let Some(Page::Place(doc)) = this.page() {
                    doc.clone().update(cx, |d, cx| d.find(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &LookAtData, window, cx| this.look(Look::Data, window, cx)))
            .on_action(cx.listener(|this, _: &LookAtSchema, window, cx| this.look(Look::Schema, window, cx)))
            .on_action(cx.listener(|this, _: &LookAtDdl, window, cx| this.look(Look::Ddl, window, cx)))
            .on_action(cx.listener(|this, _: &ToggleExplorer, window, cx| this.toggle_explorer(window, cx)));
        if let Some(picker) = &self.picker {
            return root
                .items_center()
                .pt(space::XXL)
                .gap(space::LG)
                .child(div().text_title().child("Choose a database"))
                .child(
                    div()
                        .w_full()
                        .max_w(width::LAYER)
                        .px(space::LG)
                        .flex_1()
                        .min_h_0()
                        .child(picker.clone()),
                );
        }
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
            .child(
                div()
                    .id("work")
                    .flex_1()
                    .min_h_0()
                    .capture_any_mouse_down(cx.listener(|this, _, window, cx| this.follow(window, cx)))
                    .map(|area| match page {
                        Some(page) => area.child(page),
                        None => area.child(self.render_start(cx)),
                    }),
            );
        let Some(explorer) = self.explorer.clone().filter(|_| self.memory.explorer) else {
            return root.child(work);
        };
        let span = Span {
            first: self.memory.explorer_width,
            range: 14.0..32.,
            // The list leaves most of a small window to the work.
            share: 0.36,
            rest: 7.,
        };
        root.child(self.split.show(span, explorer, work, window, cx))
    }
}

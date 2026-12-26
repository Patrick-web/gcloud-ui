//! What Cmd+K offers of this tool: its tabs, commands, databases, saved queries and tables.

use super::actions::*;
use super::explorer::{Panel, page_icon, page_title};
use super::picker::Picked;
use super::saved;
use super::state::{Doc, MANAGE};
use super::view::{Page, SpannerView};
use crate::state::{AppState, Leads, PaletteEntry, PalettePage};
use cloud_core::Remote;
use cloud_core::format::short_name;
use cloud_core::spanner::schema::TableKind;
use gpui_kit::assets::IconName;
use gpui_kit::{Action, App, Context, Entity, Focusable as _, SharedString, Window};
use std::rc::Rc;

const TABLES: PalettePage = PalettePage {
    name: "Tables",
    find: "Find a table",
    no_match: "No table matches",
    none: "No tables",
};

const DATABASES: PalettePage = PalettePage {
    name: "Databases",
    find: "Find a database",
    no_match: "No database matches",
    none: "No databases",
};

/// The offers of one view.
struct Offers<'a> {
    view: &'a Entity<SpannerView>,
    list: Vec<PaletteEntry>,
}

impl Offers<'_> {
    fn add(
        &mut self,
        label: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        icon: IconName,
        keys: Option<&'static str>,
        run: impl Fn(&mut SpannerView, &mut Window, &mut Context<SpannerView>) + 'static,
    ) -> &mut PaletteEntry {
        let view = self.view.clone();
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: detail.into(),
            icon,
            production: false,
            keys,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| view.update(cx, |v, cx| run(v, window, cx)))),
        });
        self.list.last_mut().expect("just added")
    }

    /// A line that opens a page of the palette.
    fn page(
        &mut self,
        label: &'static str,
        detail: String,
        icon: IconName,
        keys: Option<&'static str>,
        to: &'static PalettePage,
    ) {
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: detail.into(),
            icon,
            production: false,
            keys,
            page: None,
            leads: Leads::Page(to),
        });
    }

    /// A command of the tab in front, sent to it as its shortcut would.
    fn send(&mut self, label: &'static str, icon: IconName, keys: Option<&'static str>, action: impl Action + Clone) {
        self.add(label, "", icon, keys, move |v, window, cx| {
            let handle = match v.page() {
                Some(Page::Table(d)) => d.focus_handle(cx),
                Some(Page::Query(d)) => d.focus_handle(cx),
                Some(Page::Place(d)) => d.focus_handle(cx),
                None => return,
            };
            handle.focus(window, cx);
            let action = action.clone();
            // The view is in use until this returns.
            window.defer(cx, move |window, cx| handle.dispatch_action(&action, window, cx));
        });
    }
}

impl SpannerView {
    pub fn palette(&self, view: &Entity<Self>, cx: &App) -> Vec<PaletteEntry> {
        let mut out = Offers { view, list: vec![] };
        if let Some(d) = &self.memory.database {
            let place = format!("In {}", short_name(d));
            out.page("Open a table…", place, IconName::Table2, None, &TABLES);
        }
        out.page(
            "Choose a database…",
            String::new(),
            IconName::Database,
            Some("cmd-o"),
            &DATABASES,
        );
        self.offer_tabs(&mut out);
        self.offer_commands(&mut out, cx);
        self.offer_databases(&mut out, cx);
        self.offer_saved(&mut out, cx);
        self.offer_tables(&mut out, cx);
        out.list
    }

    fn offer_tabs(&self, out: &mut Offers) {
        for (i, t) in self.memory.tabs.list().iter().enumerate() {
            let icon = t.doc.icon();
            let place = match &t.doc {
                Doc::Instance { .. } => "Open tab".to_string(),
                doc => format!("Open tab in {}", short_name(doc.database().unwrap_or_default())),
            };
            out.add(t.name.clone(), place, icon, None, move |v, window, cx| {
                v.activate(i, window, cx)
            });
        }
    }

    fn offer_commands(&self, out: &mut Offers, cx: &App) {
        if let Some(database) = &self.memory.database {
            let name = short_name(database);
            out.add(
                "New query",
                format!("In {name}"),
                IconName::Plus,
                Some("cmd-t"),
                |v, window, cx| v.new_query(window, cx),
            );
            match self.page() {
                Some(Page::Query(doc)) => {
                    out.send("Run the statement", IconName::Play, Some("cmd-enter"), Run);
                    out.send(
                        "Run every statement",
                        IconName::ListVideo,
                        Some("cmd-shift-enter"),
                        RunAll,
                    );
                    out.send(
                        "Show the plan without running",
                        IconName::Workflow,
                        Some("alt-cmd-enter"),
                        Explain,
                    );
                    out.send(
                        "Go from the SQL to its rows, and back",
                        IconName::ArrowUpDown,
                        Some("cmd-j"),
                        SwapPane,
                    );
                    out.send("Save the query…", IconName::Save, Some("cmd-s"), Save);
                    out.send("Format the SQL", IconName::WandSparkles, Some("cmd-shift-f"), FormatSql);
                    if doc.read(cx).unsaved(cx).is_some() {
                        out.send(
                            "Commit the transaction",
                            IconName::Check,
                            Some("ctrl-cmd-enter"),
                            Commit,
                        );
                        out.send(
                            "Roll the transaction back",
                            IconName::Undo2,
                            Some("ctrl-cmd-backspace"),
                            RollBack,
                        );
                    }
                }
                Some(Page::Table(doc)) => {
                    out.send("Rows of this table", IconName::Table2, Some("alt-cmd-1"), LookAtData);
                    out.send(
                        "Schema of this table",
                        IconName::Columns3,
                        Some("alt-cmd-2"),
                        LookAtSchema,
                    );
                    out.send("DDL of this table", IconName::FileCode, Some("alt-cmd-3"), LookAtDdl);
                    out.send("Add a filter", IconName::ListFilter, Some("alt-cmd-f"), AddFilter);
                    let sheet = doc.downgrade();
                    out.add("Export…", "", IconName::Download, None, move |_, window, cx| {
                        sheet.update(cx, |d, cx| d.export(window, cx)).ok();
                    });
                    for column in doc.read(cx).sortable(cx) {
                        let sheet = doc.downgrade();
                        let label = format!("Sort by {column}");
                        out.add(label, "", IconName::ArrowUpDown, None, move |_, window, cx| {
                            sheet.update(cx, |d, cx| d.sort_by(&column, window, cx)).ok();
                        });
                    }
                }
                Some(Page::Place(doc)) => {
                    for (id, label, row) in doc.read(cx).offers(cx) {
                        let place = doc.downgrade();
                        out.add(label, "", IconName::Archive, None, move |_, window, cx| {
                            place.update(cx, |d, cx| d.act(id, row.clone(), window, cx)).ok();
                        });
                    }
                }
                None => {}
            }
            if let Some(tab) = self.memory.tabs.active() {
                let id = tab.id;
                out.add(
                    "Rename the tab…",
                    tab.name.clone(),
                    IconName::Pencil,
                    None,
                    move |v, window, cx| v.rename(id, window, cx),
                );
                out.add(
                    "Close the tab",
                    tab.name.clone(),
                    IconName::X,
                    Some("cmd-w"),
                    move |v, window, cx| v.close(vec![id], window, cx),
                );
            }
            if self.memory.tabs.can_reopen() {
                out.add(
                    "Open the closed tab again",
                    "",
                    IconName::Undo2,
                    Some("cmd-shift-t"),
                    |v, window, cx| v.reopen(window, cx),
                );
            }
            for (label, panel, icon, keys) in [
                ("Find a table", Panel::Tables, IconName::Search, "cmd-f"),
                ("Queries that ran", Panel::History, IconName::ListClock, "cmd-y"),
                ("Saved queries", Panel::Saved, IconName::Bookmark, "alt-cmd-s"),
            ] {
                out.add(label, "", icon, Some(keys), move |v, window, cx| {
                    v.show_panel(panel, window, cx)
                });
            }
            out.add(
                match self.memory.explorer {
                    true => "Hide the table list",
                    false => "Show the table list",
                },
                "",
                IconName::PanelLeft,
                Some("cmd-b"),
                |v, window, cx| v.toggle_explorer(window, cx),
            );
        }
    }

    fn offer_databases(&self, out: &mut Offers, cx: &App) {
        let catalog = self.common.catalog.read(cx);
        if let Some(database) = &self.memory.database {
            for (part, _) in MANAGE {
                let doc = Doc::Database {
                    database: database.clone(),
                };
                out.add(
                    page_title(part, database),
                    "",
                    page_icon(part),
                    None,
                    move |v, window, cx| v.open_place(doc.clone(), part, window, cx),
                );
            }
        }
        for i in catalog.instances.get().into_iter().flatten() {
            let title = catalog.instance_title(&i.name);
            for d in catalog.databases(&i.name).and_then(|d| d.get()).into_iter().flatten() {
                let name = d.name.clone();
                if d.is_postgres() {
                    let url = self.common.console(&name, None);
                    out.add(
                        short_name(&name).to_string(),
                        format!("PostgreSQL database in {title}, opens in the browser"),
                        IconName::ExternalLink,
                        None,
                        move |_, _, cx| cx.open_url(&url),
                    )
                    .page = Some(&DATABASES);
                    continue;
                }
                out.add(
                    short_name(&d.name).to_string(),
                    format!("Database in {title}"),
                    IconName::Database,
                    None,
                    move |v, window, cx| v.on_picked(Picked::Database(name.clone()), window, cx),
                )
                .page = Some(&DATABASES);
            }
            let instance = i.name.clone();
            out.add(
                title,
                "Spanner instance",
                IconName::Server,
                None,
                move |v, window, cx| v.on_picked(Picked::Instance(instance.clone()), window, cx),
            );
        }
    }

    fn offer_saved(&self, out: &mut Offers, cx: &App) {
        let settings = AppState::settings(cx);
        let project: &str = &self.common.project;
        for q in settings.saved_queries.get(project).into_iter().flatten() {
            let open = saved::open(q);
            out.add(
                q.name.clone(),
                format!("Saved query on {}", short_name(&q.database)),
                IconName::Bookmark,
                None,
                move |v, window, cx| v.on_query(&open, window, cx),
            );
        }
    }

    /// The tables of every database looked at since the start, the current one first.
    fn offer_tables(&self, out: &mut Offers, cx: &App) {
        let catalog = self.common.catalog.read(cx);
        let mut known = catalog.known_schemas();
        known.sort_by_key(|(d, _)| (Some(d) != self.memory.database.as_ref(), d.clone()));
        for (database, schema) in known {
            let place = short_name(&database).to_string();
            for t in &schema.tables {
                let (what, icon) = match t.kind {
                    TableKind::Table => ("Table", IconName::Table2),
                    TableKind::View => ("View", IconName::Eye),
                    TableKind::System => ("System table", IconName::Table2),
                };
                let doc = Doc::Table {
                    database: database.clone(),
                    table: t.name.clone(),
                };
                out.add(
                    t.name.clone(),
                    format!("{what} in {place}"),
                    icon,
                    None,
                    move |v, window, cx| v.open_page(doc.clone(), window, cx),
                )
                .page = Some(&TABLES);
            }
        }
    }

    /// The palette is open: it needs the databases of every instance.
    pub fn want_all(&mut self, cx: &mut Context<Self>) {
        self.common.catalog.update(cx, |c, cx| c.want_databases(cx));
    }

    /// Why the palette may miss something.
    pub fn palette_gap(&self, cx: &App) -> Option<String> {
        let catalog = self.common.catalog.read(cx);
        let mut waits = catalog.instances.value.value().is_none();
        let mut failed = matches!(catalog.instances.value, Remote::Failed(_, None));
        for i in catalog.instances.get().into_iter().flatten() {
            match catalog.databases(&i.name).map(|d| &d.value) {
                Some(Remote::Failed(_, None)) => failed = true,
                Some(v) if v.value().is_some() => {}
                _ => waits = true,
            }
        }
        if let Some(d) = &self.memory.database {
            match catalog.schema(d).map(|s| &s.value) {
                Some(Remote::Failed(_, None)) => failed = true,
                Some(v) if v.value().is_some() => {}
                _ => waits = true,
            }
        }
        match (failed, waits) {
            (true, _) => Some("Some Spanner databases or tables did not load, so they are missing here.".into()),
            (_, true) => Some("Spanner databases and tables are still loading.".into()),
            _ => None,
        }
    }
}

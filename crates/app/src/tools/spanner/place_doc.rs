//! The page of a database or an instance: what is in it, its backups, and the long work on it.

use super::catalog::{api, instance_of};
use super::ddl_view::DdlView;
use super::grid::zone;
use super::long_work::{self, backup_row, database_row, is_making, operation_row, what};
use super::picture_view::{PictureEvent, PictureView};
use super::state::{Doc, Part};
use super::{Common, DocEvent};
use crate::load::{self, Load};
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::cards;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{search_field, tight_views, views};
use crate::ui::form::Form;
use crate::ui::listing::{Item, Listing, ListingEvent, Row, heads};
use crate::ui::prompt::Confirm;
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::{Handler, handler, notice, states};
use cloud_core::format::{date_time, plural, short_name};
use cloud_core::spanner::admin::{backup_id_problem, database_id_problem, expiry};
use cloud_core::spanner::schema::TableKind;
use cloud_core::spanner::value::Type;
use cloud_core::{CloudError, Remote};
use cloud_gcp::spanner::{Backup, Database, Operation, OperationKind};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, Subscription, Task,
    TestSupportExt as _, Window, div,
};
use std::future::Future;
use std::time::Duration;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// How often long work is looked at while it runs and somebody watches.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

pub struct PlaceDoc {
    common: Common,
    instance: String,
    /// `None` on the page of the instance.
    database: Option<String>,
    part: Part,
    search: Entity<InputState>,
    ddl: Entity<DdlView>,
    picture: Entity<PictureView>,
    databases: Entity<Listing>,
    types: Entity<Listing>,
    backups: Entity<Listing>,
    operations: Entity<Listing>,
    backup_list: Load<Vec<Backup>>,
    operation_list: Load<Vec<Operation>>,
    /// A request that changes something is on its way.
    asking: Option<Task<()>>,
    again: Option<Task<()>>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocEvent> for PlaceDoc {}

impl PlaceDoc {
    pub fn new(
        common: Common,
        instance: String,
        database: Option<String>,
        part: Part,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut listing = |name, columns: &[&'static str]| {
            let heads = heads(columns);
            cx.new(|cx| Listing::new(name, heads, window, cx))
        };
        let databases = listing("Databases", &long_work::DATABASE);
        let types = listing("Types", &["Type", "Used by"]);
        // On the page of a database that column would say the same on every line.
        let known = long_work::BACKUP.len() - usize::from(database.is_some());
        let backups = listing("Backups", &long_work::BACKUP[..known]);
        let operations = listing("Operations", &long_work::OPERATION);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
        let ddl = cx.new(|cx| DdlView::new(&common, database.as_deref().unwrap_or_default(), "DDL", window, cx));
        let picture = cx.new(PictureView::new);
        let subscriptions = vec![
            cx.subscribe(&picture, |this, _, event: &PictureEvent, cx| {
                let PictureEvent::Open(table) = event;
                let Some(database) = this.database.clone() else { return };
                let table = table.clone();
                cx.emit(DocEvent::Open(Doc::Table { database, table }));
            }),
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.fill(cx);
                }
            }),
            cx.observe_in(&common.catalog, window, |this, _, window, cx| {
                this.fill_ddl(window, cx);
                this.fill(cx);
            }),
            cx.observe(&common.prefs, |this, _, cx| this.fill(cx)),
            cx.subscribe_in(&databases, window, Self::on_listing),
            cx.subscribe_in(&types, window, Self::on_listing),
            cx.subscribe_in(&backups, window, Self::on_listing),
            cx.subscribe_in(&operations, window, Self::on_listing),
        ];
        let part = match (&database, part) {
            (Some(_), Part::Main) => Part::Ddl,
            (None, Part::Main | Part::Ddl | Part::Picture | Part::Types) => Part::Databases,
            (Some(_), Part::Databases) => Part::Ddl,
            (_, part) => part,
        };
        let mut this = Self {
            common,
            instance,
            database,
            part,
            search,
            ddl,
            picture,
            databases,
            types,
            backups,
            operations,
            backup_list: Load::default(),
            operation_list: Load::default(),
            asking: None,
            again: None,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.common.catalog.update(cx, |c, cx| {
            if let Some(d) = &this.database {
                c.need_schema(d, cx);
            }
            c.need_databases_of(&this.instance, cx);
        });
        this.fill_ddl(window, cx);
        this.fill(cx);
        this.need(cx);
        this
    }

    fn parts(&self) -> &'static [(Part, &'static str)] {
        match self.database {
            Some(_) => &[
                (Part::Ddl, "DDL"),
                (Part::Picture, "Schema"),
                (Part::Types, "Protobuf types"),
                (Part::Backups, "Backups"),
                (Part::Operations, "Operations"),
            ],
            None => &[
                (Part::Databases, "Databases"),
                (Part::Backups, "Backups"),
                (Part::Operations, "Operations"),
            ],
        }
    }

    pub fn part(&self) -> Part {
        self.part
    }

    pub fn show(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        if self.part == part || !self.parts().iter().any(|p| p.0 == part) {
            return;
        }
        self.part = part;
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.need(cx);
        self.fill(cx);
        self.focus_handle(cx).focus(window, cx);
        cx.emit(DocEvent::Changed);
        cx.notify();
    }

    pub fn show_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((part, _)) = self.parts().get(index) {
            self.show(*part, window, cx);
        }
    }

    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.part {
            Part::Ddl => self.ddl.update(cx, |d, cx| d.find(window, cx)),
            Part::Picture => self.picture.update(cx, |p, cx| p.find(window, cx)),
            _ => self.search.update(cx, |s, cx| s.focus(window, cx)),
        }
    }

    // Loading

    fn need(&mut self, cx: &mut Context<Self>) {
        if self.part == Part::Backups && self.backup_list.value.is_idle() {
            self.load_backups(cx);
        }
        if self.part == Part::Operations && self.operation_list.value.is_idle() {
            self.load_operations(cx);
        }
    }

    /// Once the answer has its place.
    fn fill_after(&self, cx: &mut Context<Self>) {
        let view = cx.entity();
        cx.defer(move |cx| view.update(cx, |this, cx| this.fill(cx)));
    }

    fn load_backups(&mut self, cx: &mut Context<Self>) {
        let (api, instance) = (api(cx), self.instance.clone());
        load::start_with(
            self,
            cx,
            |v| &mut v.backup_list,
            async move { api.backups(&instance).await },
            |this, list, cx| {
                this.fill_after(cx);
                list
            },
        );
    }

    fn load_operations(&mut self, cx: &mut Context<Self>) {
        let (api, instance) = (api(cx), self.instance.clone());
        load::start_with(
            self,
            cx,
            |v| &mut v.operation_list,
            async move { api.operations(&instance).await },
            |this, list, cx| {
                // A restore that ended made a database.
                let running = |o: &&Operation| !o.done && o.kind == OperationKind::Restore;
                let before = this.operation_list.get().into_iter().flatten().filter(running).count();
                if list.iter().filter(running).count() < before {
                    let instance = this.instance.clone();
                    this.common.catalog.update(cx, |c, cx| c.load_databases(&instance, cx));
                }
                this.fill_after(cx);
                list
            },
        );
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let instance = self.instance.clone();
        match self.part {
            Part::Backups => self.load_backups(cx),
            Part::Operations => self.load_operations(cx),
            _ => self.common.catalog.update(cx, |c, cx| c.load_databases(&instance, cx)),
        }
    }

    pub fn is_busy(&self) -> bool {
        self.asking.is_some() || self.backup_list.value.is_busy() || self.operation_list.value.is_busy()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.backup_list.cancel();
        self.operation_list.cancel();
        cx.notify();
    }

    /// Something in the list in front is not finished.
    fn is_moving(&self) -> bool {
        match self.part {
            Part::Backups => self.backup_list.get().into_iter().flatten().any(is_making),
            Part::Operations => self.operation_list.get().into_iter().flatten().any(|o| !o.done),
            _ => false,
        }
    }

    /// Looks again after a while when something runs. Drawing the page asks for the next look, so a page
    /// that nobody sees stops after one.
    fn watch(&mut self, cx: &mut Context<Self>) {
        if self.again.is_some() || !self.is_moving() {
            return;
        }
        self.again = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOOK_AGAIN).await;
            this.update(cx, |this, cx| {
                this.again = None;
                if this.is_moving() && !this.is_busy() {
                    this.reload(cx);
                }
            })
            .ok();
        }));
    }

    // Filling

    fn fill_ddl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(database) = &self.database else { return };
        let described = self.common.catalog.read(cx).described(database);
        if let Some(d) = described.and_then(|d| d.get().cloned()) {
            self.ddl.update(cx, |v, cx| v.set(&d.statements, window, cx));
        }
        let schema = self.common.catalog.read(cx).schema(database);
        if let Some(s) = schema.and_then(|s| s.get().cloned()) {
            self.picture.update(cx, |v, cx| v.set(s, cx));
        }
    }

    fn mine(&self, database: &str) -> bool {
        self.database.as_deref().is_none_or(|d| d == database)
    }

    fn fill(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().trim().to_string();
        let (now, zone) = (OffsetDateTime::now_utc(), zone(&self.common, cx).0);
        let fit = |rows: Vec<Row>| rows.into_iter().filter(|r| r.matches(&query)).collect::<Vec<_>>();
        let known = long_work::BACKUP.len() - usize::from(self.database.is_some());
        let backups = self.backups_here().map(|b| {
            let mut row = backup_row(b, now, zone);
            row.items.truncate(known);
            row
        });
        let backups = backups.collect();
        let operations = self.operations_here().map(|o| operation_row(o, now, zone)).collect();
        let catalog = self.common.catalog.read(cx);
        let databases = catalog.databases(&self.instance).and_then(|d| d.get());
        let databases = databases.into_iter().flatten().map(|d| database_row(d, now, zone));
        let databases = databases.collect();
        let types = self.type_rows(cx);
        for (listing, rows) in [
            (&self.backups, backups),
            (&self.operations, operations),
            (&self.databases, databases),
            (&self.types, types),
        ] {
            let rows = fit(rows);
            listing.update(cx, |l, cx| l.set_rows(rows, cx));
        }
        cx.notify();
    }

    fn backups_here(&self) -> impl Iterator<Item = &Backup> {
        let all = self.backup_list.get().into_iter().flatten();
        all.filter(|b| self.mine(&b.database))
    }

    fn operations_here(&self) -> impl Iterator<Item = &Operation> {
        let all = self.operation_list.get().into_iter().flatten();
        all.filter(|o| self.mine(&o.database))
    }

    fn type_rows(&self, cx: &App) -> Vec<Row> {
        let Some(database) = &self.database else { return vec![] };
        let catalog = self.common.catalog.read(cx);
        let Some(described) = catalog.described(database).and_then(|d| d.get()) else {
            return vec![];
        };
        let schema = catalog.ready_schema(database);
        fn names(t: &Type) -> Option<&str> {
            match t {
                Type::Proto(n) | Type::Enum(n) => Some(n),
                Type::Array(t) => names(t),
                _ => None,
            }
        }
        let used = |name: &str| -> String {
            let tables = schema
                .iter()
                .flat_map(|s| &s.tables)
                .filter(|t| t.kind == TableKind::Table);
            let columns = tables.flat_map(|t| t.columns.iter().map(move |c| (t, c)));
            let mine = columns.filter(|(_, c)| names(&c.kind) == Some(name));
            let all: Vec<String> = mine.map(|(t, c)| format!("{}.{}", t.name, c.name)).collect();
            all.join(", ")
        };
        let all = described.types.names();
        all.into_iter()
            .map(|n| Row {
                items: vec![Item::code(n.clone()), Item::text(used(&n))],
                id: n,
                acts: vec![],
            })
            .collect()
    }

    // Doing

    /// True when the project may be changed. Otherwise asks to switch editing on, and then does `again`.
    fn may_change(
        &self,
        again: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let view = cx.weak_entity();
        let again = move |window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| again(this, window, cx)).ok();
        };
        questions::may_change(&self.common.project, again, window, cx)
    }

    /// Sends one request that changes something. It is never repeated by itself.
    fn send<T: Send + 'static>(
        &mut self,
        work: impl Future<Output = Result<T, CloudError>> + Send + 'static,
        failed: String,
        then: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.asking.is_some() {
            notice::warn("Wait until the request before it is answered", window, cx);
            return;
        }
        let call = AppState::cloud(cx).runtime.run(work);
        self.asking = Some(cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.asking = None;
                match result {
                    Ok(answer) => then(this, answer, window, cx),
                    Err(e) => {
                        let detail = e.extra_detail().map(|d| format!(". {d}")).unwrap_or_default();
                        notice::failed(format!("{failed}: {}{detail}", e.title()), window, cx);
                        // The answer may have been lost after the work was done.
                        this.reload(cx);
                    }
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn on_listing(
        &mut self,
        listing: &Entity<Listing>,
        event: &ListingEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ListingEvent::Open { row } if *listing == self.databases => {
                let catalog = self.common.catalog.read(cx);
                let all = catalog.databases(&self.instance).and_then(|d| d.get());
                let postgres = all.into_iter().flatten().any(|d| &d.name == row && d.is_postgres());
                match postgres {
                    true => cx.open_url(&self.common.console(row, None)),
                    false => cx.emit(DocEvent::Open(Doc::Database { database: row.clone() })),
                }
            }
            ListingEvent::Act { row, act } => match *act {
                "back-up" => self.ask_backup(Some(row.clone()), window, cx),
                "restore" => self.ask_restore(row.clone(), window, cx),
                "delete" => self.ask_delete(row, window, cx),
                "cancel" => self.ask_cancel(row, window, cx),
                _ => {}
            },
            _ => {}
        }
    }

    fn known_databases(&self, cx: &App) -> Vec<Database> {
        let catalog = self.common.catalog.read(cx);
        let all = catalog.databases(&self.instance).and_then(|d| d.get()).cloned();
        all.unwrap_or_default()
    }

    fn ask_backup(&mut self, database: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let again = database.clone();
        if !self.may_change(move |this, w, cx| this.ask_backup(again.clone(), w, cx), window, cx) {
            return;
        }
        let mut names: Vec<String> = match (&self.database, &database) {
            (Some(d), _) | (None, Some(d)) => vec![d.clone()],
            _ => self.known_databases(cx).into_iter().map(|d| d.name).collect(),
        };
        names.dedup();
        if names.is_empty() {
            notice::warn("The databases of this instance are not loaded yet", window, cx);
            return;
        }
        let title = match &names[..] {
            [one] => format!("Back up {}", short_name(one)),
            _ => "Back up a database".to_string(),
        };
        let zone = zone(&self.common, cx).0;
        let taken: Vec<String> = self
            .backup_list
            .get()
            .into_iter()
            .flatten()
            .map(|b| b.name.clone())
            .collect();
        let instance = self.instance.clone();
        let check = move |values: &[String], _: &App| {
            let [name, days, database] = values else {
                return Err(String::new());
            };
            if let Some(problem) = backup_id_problem(name) {
                return Err(problem);
            }
            if taken.contains(&format!("{instance}/backups/{name}")) {
                return Err(format!("There is a backup {name} already"));
            }
            let until = expiry(days, OffsetDateTime::now_utc())?;
            let until = date_time(&until.format(&Rfc3339).unwrap_or_default(), zone);
            Ok(format!("The backup of {database} is deleted by itself on {until}."))
        };
        let today = OffsetDateTime::now_utc().to_offset(zone).date();
        let suggested = match &names[..] {
            [one] => format!("{}-{today}", short_name(one)),
            _ => format!("backup-{today}"),
        };
        let shown: Vec<String> = names.iter().map(|n| short_name(n).to_string()).collect();
        let view = cx.entity();
        let done = move |values: Vec<String>, window: &mut Window, cx: &mut App| {
            let Some(database) = names.iter().find(|n| short_name(n) == values[2]).cloned() else {
                return;
            };
            let Ok(until) = expiry(&values[1], OffsetDateTime::now_utc()) else {
                return;
            };
            let until = until.replace_nanosecond(0).unwrap_or(until);
            let (id, until) = (values[0].clone(), until.format(&Rfc3339).unwrap_or_default());
            view.update(cx, |this, cx| {
                let api = api(cx);
                let name = id.clone();
                this.send(
                    async move { api.create_backup(&database, &id, &until).await },
                    format!("{name} was not made"),
                    move |this, _, window, cx| {
                        notice::done(format!("The backup {name} is being made"), window, cx);
                        this.show(Part::Backups, window, cx);
                        this.load_backups(cx);
                    },
                    window,
                    cx,
                );
            });
        };
        Form::new(title, "Back up", check)
            .fact("Data", "As it is now")
            .text("Name", suggested)
            .text("Keep for how many days", "30")
            .choice("Database", shown, 0)
            .ask(done, window, cx);
    }

    fn ask_restore(&mut self, backup: String, window: &mut Window, cx: &mut Context<Self>) {
        let again = backup.clone();
        if !self.may_change(move |this, w, cx| this.ask_restore(again.clone(), w, cx), window, cx) {
            return;
        }
        let list = self.backup_list.get().into_iter().flatten();
        let Some(b) = list.into_iter().find(|b| b.name == backup).cloned() else {
            return;
        };
        let zone = zone(&self.common, cx).0;
        let taken: Vec<String> = self.known_databases(cx).into_iter().map(|d| d.name).collect();
        let place = self.common.catalog.read(cx).instance_title(&self.instance);
        let (instance, data) = (self.instance.clone(), date_time(&b.version_time, zone));
        let short = short_name(&backup).to_string();
        let check = {
            let instance = instance.clone();
            move |values: &[String], _: &App| {
                let name = &values[0];
                if let Some(problem) = database_id_problem(name) {
                    return Err(problem);
                }
                if taken.contains(&format!("{instance}/databases/{name}")) {
                    return Err(format!(
                        "There is a database {name} already. A restore always makes a new one"
                    ));
                }
                Ok(format!("Makes the new database {name}. No other database changes."))
            }
        };
        let mut suggested = format!("{}-restored", short_name(&b.database));
        if database_id_problem(&suggested).is_some() {
            suggested = "restored".into();
        }
        let view = cx.entity();
        let done = move |values: Vec<String>, window: &mut Window, cx: &mut App| {
            let (name, backup, instance) = (values[0].clone(), backup.clone(), instance.clone());
            view.update(cx, |this, cx| {
                let api = api(cx);
                let id = name.clone();
                this.send(
                    async move { api.restore(&backup, &instance, &id).await },
                    format!("{name} was not made"),
                    move |this, _, window, cx| {
                        notice::done(format!("{name} is being made from the backup"), window, cx);
                        // On the page of one database the restore of another would be filtered away.
                        match this.database {
                            Some(_) => cx.emit(DocEvent::Place {
                                doc: Doc::Instance {
                                    instance: this.instance.clone(),
                                },
                                part: Part::Operations,
                            }),
                            None => {
                                this.show(Part::Operations, window, cx);
                                this.load_operations(cx);
                            }
                        }
                    },
                    window,
                    cx,
                );
            });
        };
        Form::new(format!("Restore {short}"), "Restore", check)
            .fact("In", place)
            .fact("Data", format!("As it was on {data}"))
            .text("Name of the new database", suggested)
            .ask(done, window, cx);
    }

    fn ask_delete(&mut self, backup: &str, window: &mut Window, cx: &mut Context<Self>) {
        let again = backup.to_string();
        if !self.may_change(move |this, w, cx| this.ask_delete(&again, w, cx), window, cx) {
            return;
        }
        let Some(b) = self
            .backup_list
            .get()
            .into_iter()
            .flatten()
            .find(|b| b.name == backup)
            .cloned()
        else {
            return;
        };
        let short = short_name(backup).to_string();
        if let Some(why) = long_work::in_use(&b) {
            notice::warn(format!("{short} can't be deleted now. {why}"), window, cx);
            return;
        }
        let production = AppState::settings(cx).is_production(&self.common.project);
        let made = date_time(&b.create_time, zone(&self.common, cx).0);
        let ask = Confirm::new(format!("Delete the backup {short}?"), "Delete the backup")
            .warning("The backup is gone for good. This cannot be undone.")
            .fact("Made of", format!("{}, {made}", short_name(&b.database)))
            .fact("Stays", "The database itself")
            .danger();
        let ask = if production { ask.typed(short.clone()) } else { ask };
        let view = cx.entity();
        let done = move |window: &mut Window, cx: &mut App| {
            let (name, short) = (b.name.clone(), short.clone());
            view.update(cx, |this, cx| {
                let api = api(cx);
                this.send(
                    async move { api.delete_backup(&name).await },
                    format!("{short} was not deleted"),
                    move |this, (), window, cx| {
                        notice::done(format!("Deleted the backup {short}"), window, cx);
                        this.load_backups(cx);
                    },
                    window,
                    cx,
                );
            });
        };
        ask.ask(done, window, cx);
    }

    fn ask_cancel(&mut self, operation: &str, window: &mut Window, cx: &mut Context<Self>) {
        let again = operation.to_string();
        if !self.may_change(move |this, w, cx| this.ask_cancel(&again, w, cx), window, cx) {
            return;
        }
        let Some(o) = self
            .operation_list
            .get()
            .into_iter()
            .flatten()
            .find(|o| o.name == operation)
            .cloned()
        else {
            return;
        };
        let title = format!(
            "Cancel this {} of {}?",
            what(o.kind).to_lowercase(),
            short_name(&o.target)
        );
        let mut ask = Confirm::new(title, "Cancel the work")
            .text(long_work::after_cancel(o.kind))
            .cancel("Let it run")
            .danger();
        if !o.statements.is_empty() {
            ask = ask.code(o.statements.join(";\n"));
        }
        let view = cx.entity();
        let done = move |window: &mut Window, cx: &mut App| {
            let name = o.name.clone();
            view.update(cx, |this, cx| {
                let api = api(cx);
                this.send(
                    async move { api.cancel_operation(&name).await },
                    "It was not cancelled".into(),
                    |this, (), window, cx| {
                        notice::done("Asked Spanner to stop it", window, cx);
                        this.load_operations(cx);
                    },
                    window,
                    cx,
                );
            });
        };
        ask.ask(done, window, cx);
    }

    // Drawing

    /// The things that are true of the place as a whole.
    fn render_facts(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let catalog = self.common.catalog.read(cx);
        let zone = zone(&self.common, cx).0;
        let title = catalog.instance_title(&self.instance);
        let mut facts: Vec<String> = vec![];
        let (name, link) = match &self.database {
            Some(database) => {
                let all = catalog.databases(&self.instance).and_then(|d| d.get());
                if let Some(d) = all.into_iter().flatten().find(|d| &d.name == database) {
                    if !d.create_time.is_empty() {
                        facts.push(format!("Made {}", date_time(&d.create_time, zone)));
                    }
                    if !d.version_retention_period.is_empty() {
                        let kept = long_work::retention(&d.version_retention_period);
                        facts.push(format!("Old versions kept for {kept}"));
                    }
                    facts.push(match d.enable_drop_protection {
                        true => "Protected from being dropped".into(),
                        false => "Can be dropped".into(),
                    });
                }
                (short_name(database).to_string(), Some(title))
            }
            None => {
                let all = catalog.instances.get().into_iter().flatten();
                if let Some(i) = all.into_iter().find(|i| i.name == self.instance) {
                    facts.push(short_name(&i.config).to_string());
                    facts.push(match i.processing_units % 1000 {
                        0 if i.processing_units > 0 => plural(i.processing_units / 1000, "node", "nodes"),
                        _ => format!("{} processing units", i.processing_units),
                    });
                    facts.push(match i.state.as_str() {
                        "CREATING" => "Being made".into(),
                        _ => "Ready".into(),
                    });
                }
                (title, None)
            }
        };
        let muted = cx.theme().muted_foreground;
        let text = facts.join(" · ");
        h_flex()
            .id("place")
            .test_support()
            .role(Role::Group)
            .aria_label(format!("{name}. {text}"))
            .px(space::MD)
            .pt(space::MD)
            .gap_x(space::MD)
            .flex_wrap()
            .items_center()
            .child(div().text_section().child(name))
            .children(link.map(|title| {
                Button::new("go-instance")
                    .link()
                    .fitted()
                    .p_0()
                    .label(title)
                    .accessibility_label("Open the instance")
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.emit(DocEvent::Open(Doc::Instance {
                            instance: this.instance.clone(),
                        }))
                    }))
            }))
            .child(div().max_w_full().text_body().text_color(muted).child(text))
    }

    /// The first-visit explanation of the part that is shown.
    fn note(&self, cx: &App) -> Option<AnyElement> {
        let parts = self.parts();
        let name = parts
            .iter()
            .find(|(part, _)| *part == self.part)
            .map_or("", |(_, name)| name);
        cards::strip("parts", name, cx)
    }

    fn render_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tight = window.viewport_size().width / window.rem_size() < 56.;
        let parts = self.parts().iter().map(|(part, name)| {
            let short = if tight && *part == Part::Types { "Types" } else { name };
            (*part, (short.to_string(), name.to_string()))
        });
        let show = cx.listener(|this, part: &Part, window, cx| this.show(*part, window, cx));
        let pages = match tight {
            true => tight_views("parts", parts, self.part, show),
            false => views("parts", parts, self.part, show),
        };
        h_flex()
            .px(space::MD)
            .py(space::SM)
            .gap(space::SM)
            .flex_wrap()
            .child(pages)
            .child(div().flex_1())
            .when(!matches!(self.part, Part::Ddl | Part::Picture), |bar| {
                bar.child(div().w(width::FIELD).child(search_field(&self.search, "Find", cx)))
            })
            .children(self.render_acts(cx))
    }

    /// What can be done here, and with the selected line. They keep their place when nothing is selected.
    fn render_acts(&self, cx: &mut Context<Self>) -> Vec<Button> {
        let chosen = self.listing().read(cx).selected_acts(cx);
        let row = chosen.as_ref().map(|c| c.0.clone());
        let can = |id: &str| chosen.iter().flat_map(|c| &c.1).any(|a| a.id == id);
        let button = |id: &'static str, label: &'static str, icon| {
            Button::new(crate::ui::id(format!("act-{id}")))
                .fitted()
                .outline()
                .icon(icon)
                .label(label)
        };
        let back_up = {
            let row = row.clone().filter(|_| self.part == Part::Databases);
            button("back-up", "Back up…", IconName::Archive)
                .loading(self.asking.is_some())
                .on_click(cx.listener(move |this, _, window, cx| this.ask_backup(row.clone(), window, cx)))
        };
        let with_row = |id: &'static str, label, icon, hint: &'static str, cx: &mut Context<Self>| {
            let (row, can) = (row.clone(), can(id));
            button(id, label, icon)
                .disabled(!can || self.asking.is_some())
                .when(!can, |b| b.tooltip(hint))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let Some(row) = row.clone() else { return };
                    let listing = this.listing().clone();
                    this.on_listing(&listing, &ListingEvent::Act { row, act: id }, window, cx);
                }))
        };
        match self.part {
            Part::Databases => vec![back_up],
            Part::Backups => vec![
                back_up,
                with_row(
                    "restore",
                    "Restore…",
                    IconName::ArchiveRestore,
                    "Select a backup that is ready",
                    cx,
                ),
                with_row(
                    "delete",
                    "Delete…",
                    IconName::Trash,
                    "Select a backup that is ready",
                    cx,
                ),
            ],
            Part::Operations => vec![with_row(
                "cancel",
                "Cancel…",
                IconName::CircleX,
                "Select work that is still running",
                cx,
            )],
            _ => vec![],
        }
    }

    /// What can be done now, for Cmd+K: the action, its name and the line it is about.
    pub fn offers(&self, cx: &App) -> Vec<(&'static str, String, Option<String>)> {
        if self.asking.is_some() {
            return vec![];
        }
        let mut out = vec![];
        if matches!(self.part, Part::Databases | Part::Backups) {
            out.push(("back-up", "Back up…".to_string(), None));
        }
        if let Some((row, acts)) = self.listing().read(cx).selected_acts(cx) {
            let name = short_name(&row).to_string();
            for a in acts {
                let verb = match a.id {
                    "restore" => "Restore",
                    "delete" => "Delete",
                    "cancel" => "Cancel",
                    _ => continue,
                };
                out.push((a.id, format!("{verb} {name}…"), Some(row.clone())));
            }
        }
        out
    }

    pub fn act(&mut self, id: &'static str, row: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        match row {
            Some(row) => {
                let listing = self.listing().clone();
                self.on_listing(&listing, &ListingEvent::Act { row, act: id }, window, cx);
            }
            None => self.ask_backup(None, window, cx),
        }
    }

    fn listing(&self) -> &Entity<Listing> {
        match self.part {
            Part::Types => &self.types,
            Part::Backups => &self.backups,
            Part::Operations => &self.operations,
            _ => &self.databases,
        }
    }

    fn render_list(&self, list: Listed, retry: Handler, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Listed { value, at, all, words } = list;
        let (loading, nothing, why) = words;
        let listing = self.listing();
        match &value {
            Remote::Idle => states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                    this.common.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                states::loading(loading, 6, stop, window, cx).into_any_element()
            }
            Remote::Failed(e, None) => states::error("place-error", e, retry, cx).into_any_element(),
            _ if all == 0 => states::empty(&nothing, why, cx).into_any_element(),
            _ if listing.read(cx).len(cx) == 0 => states::empty("Nothing fits the search", "Try fewer letters.", cx)
                .child(
                    Button::new("clear-search")
                        .fitted()
                        .label("Clear the search")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.search.update(cx, |s, cx| s.set_value("", window, cx));
                            this.fill(cx);
                        })),
                )
                .into_any_element(),
            value => {
                let bar = value
                    .error()
                    .and_then(|e| states::stale_bar("place-stale", e, at, retry, cx));
                v_flex()
                    .size_full()
                    .children(bar)
                    .child(div().flex_1().min_h_0().px(space::XS).child(listing.clone()))
                    .into_any_element()
            }
        }
    }

    fn render_body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let here = match &self.database {
            Some(d) => format!("for {}", short_name(d)),
            None => "in this instance".to_string(),
        };
        let retry = handler(cx, |this: &mut Self, _, cx| this.reload(cx));
        match self.part {
            Part::Backups => self.render_list(
                Listed {
                    value: self.backup_list.value.hollow(),
                    at: self.backup_list.at,
                    all: self.backups_here().count(),
                    words: (
                        "Loading the backups",
                        format!("No backups {here}"),
                        "A backup keeps a copy of a whole database for up to a year.",
                    ),
                },
                retry,
                window,
                cx,
            ),
            Part::Operations => self.render_list(
                Listed {
                    value: self.operation_list.value.hollow(),
                    at: self.operation_list.at,
                    all: self.operations_here().count(),
                    words: (
                        "Loading the operations",
                        format!("No operations {here}"),
                        "Schema changes, backups and restores are listed here for about a week.",
                    ),
                },
                retry,
                window,
                cx,
            ),
            Part::Databases => {
                let catalog = self.common.catalog.clone();
                let catalog = catalog.read(cx);
                let load = catalog.databases(&self.instance);
                let (at, all) = load.map_or((OffsetDateTime::now_utc(), 0), |l| (l.at, l.get().map_or(0, Vec::len)));
                let value: Remote<()> = match load.map(|l| &l.value) {
                    None => Remote::Loading,
                    Some(v) => v.hollow(),
                };
                let words = (
                    "Loading the databases",
                    "No databases in this instance".to_string(),
                    "They are created in the web console.",
                );
                self.render_list(Listed { value, at, all, words }, retry, window, cx)
            }
            Part::Picture => {
                let database = self.database.clone().unwrap_or_default();
                let load = self.common.catalog.read(cx).schema(&database);
                let at = load.map_or(OffsetDateTime::now_utc(), |l| l.at);
                let value: Remote<()> = load.map_or(Remote::Loading, |l| l.value.hollow());
                let retry = handler(cx, move |this: &mut Self, _, cx| {
                    this.common.catalog.update(cx, |c, cx| c.load_schema(&database, cx));
                });
                if value.value().is_some() && !self.picture.read(cx).is_empty() {
                    let bar = value
                        .error()
                        .and_then(|e| states::stale_bar("place-stale", e, at, retry, cx));
                    return v_flex()
                        .size_full()
                        .children(bar)
                        .child(div().flex_1().min_h_0().child(self.picture.clone()))
                        .into_any_element();
                }
                let words = (
                    "Loading the schema",
                    "This database has no tables".to_string(),
                    "Its tables are drawn here once a CREATE TABLE has run.",
                );
                self.render_list(
                    Listed {
                        value,
                        at,
                        all: 0,
                        words,
                    },
                    retry,
                    window,
                    cx,
                )
            }
            Part::Main | Part::Ddl | Part::Types => {
                let database = self.database.clone().unwrap_or_default();
                let catalog = self.common.catalog.read(cx);
                let load = catalog.described(&database);
                let at = load.map_or(OffsetDateTime::now_utc(), |l| l.at);
                let types = load.and_then(|l| l.get()).map_or(0, |d| d.types.names().len());
                let value: Remote<()> = match load.map(|l| &l.value) {
                    None => Remote::Loading,
                    Some(v) => v.hollow(),
                };
                let retry = handler(cx, move |this: &mut Self, _, cx| {
                    this.common.catalog.update(cx, |c, cx| c.load_schema(&database, cx));
                });
                if self.part == Part::Ddl && value.value().is_some() && !self.ddl.read(cx).is_empty() {
                    let bar = value
                        .error()
                        .and_then(|e| states::stale_bar("place-stale", e, at, retry, cx));
                    return v_flex()
                        .size_full()
                        .children(bar)
                        .child(div().flex_1().min_h_0().child(self.ddl.clone()))
                        .into_any_element();
                }
                let words = match self.part {
                    Part::Types => (
                        "Loading the types",
                        "No protobuf types".to_string(),
                        "A database that stores protobuf messages keeps their types with it.",
                    ),
                    _ => (
                        "Loading the DDL",
                        "This database is empty".to_string(),
                        "Its tables are written here once a CREATE TABLE has run.",
                    ),
                };
                let all = if self.part == Part::Types { types } else { 0 };
                self.render_list(Listed { value, at, all, words }, retry, window, cx)
            }
        }
    }
}

impl Focusable for PlaceDoc {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.part {
            Part::Ddl if !self.ddl.read(cx).is_empty() => self.ddl.focus_handle(cx),
            Part::Picture if !self.picture.read(cx).is_empty() => self.picture.focus_handle(cx),
            Part::Ddl | Part::Picture => self.focus.clone(),
            _ if self.listing().read(cx).len(cx) > 0 => self.listing().focus_handle(cx),
            _ => self.focus.clone(),
        }
    }
}

impl Render for PlaceDoc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch(cx);
        // The keyboard follows from the empty page to its lines, and back when they go.
        let wanted = self.focus_handle(cx);
        if self.focus.is_focused(window) && wanted != self.focus {
            wanted.focus(window, cx);
        }
        v_flex()
            .key_context("PlaceDoc")
            .track_focus(&self.focus)
            .size_full()
            .child(self.render_facts(cx))
            .child(self.render_bar(window, cx))
            .children(self.note(cx))
            .child(div().flex_1().min_h_0().child(self.render_body(window, cx)))
    }
}

/// What a list has to say in every state.
struct Listed {
    value: Remote<()>,
    at: OffsetDateTime,
    /// Before the search.
    all: usize,
    /// While loading, when there is nothing, and what would be there.
    words: (&'static str, String, &'static str),
}

/// The instance of a page.
pub fn page_of(doc: &Doc) -> Option<(String, Option<String>)> {
    match doc {
        Doc::Database { database } => Some((instance_of(database).to_string(), Some(database.clone()))),
        Doc::Instance { instance } => Some((instance.clone(), None)),
        _ => None,
    }
}

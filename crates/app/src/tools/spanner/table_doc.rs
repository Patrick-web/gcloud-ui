//! One table: its rows, how they are filtered and sorted, and the statement that reads them.

use super::actions::{AddFilter, Stop};
use super::catalog::{Described, api};
use super::ddl_view::DdlView;
use super::export::{self, Exporter, Rows};
use super::filters::{ColumnPicker, FilterEditor, FilterEvent, label};
use super::grid::{Grid, GridEvent, Source, zone};
use super::read_as;
use super::schema_view::SchemaView;
use super::state::{Doc, Look};
use super::{Common, DocEvent};
use crate::load::{self, Load};
use crate::ui::controls::views;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::toolbar::{Selection, Toolbar};
use crate::ui::{self, handler, states};
use cloud_core::format::{count, duration_ms, plural};
use cloud_core::spanner::export::Format;
use cloud_core::spanner::filter::{Bound, Filter, condition, ops_for};
use cloud_core::spanner::page::{self, Sort, View};
use cloud_core::spanner::schema::{Table, ddl_of};
use cloud_core::{CloudError, ErrorKind, Remote};
use cloud_gcp::spanner::{Answer, Query, read_all};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Rems, Role, Subscription,
    TestSupportExt as _, Window, div, rems,
};
use std::sync::Arc;
use std::time::Instant;

/// A filter that is on. As high as a small button.
const CHIP: Rems = rems(1.5);

const LOOKS: [(Look, &str); 3] = [(Look::Data, "Data"), (Look::Schema, "Schema"), (Look::Ddl, "DDL")];
const PAGE_SIZES: [usize; 4] = [50, 100, 500, 1000];

/// How a table was looked at when its tab was last open.
#[derive(Default)]
pub struct Shown {
    pub filters: Vec<Filter>,
    pub sort: Option<Sort>,
    pub look: Look,
}

pub struct TableDoc {
    common: Common,
    database: String,
    name: String,
    /// From the schema, once that is there.
    table: Option<Arc<Table>>,
    filters: Vec<Filter>,
    sort: Option<Sort>,
    grid: Entity<Grid>,
    described: Option<Arc<Described>>,
    exporter: Entity<Exporter>,
    /// The filter that is being filled in, and which one it replaces.
    editor: Option<(Option<usize>, Entity<FilterEditor>, Subscription)>,
    picker: Entity<ColumnPicker>,
    picking: bool,
    /// The first page, with how long it took. Its rows are in the grid.
    first: Load<u64>,
    next: Load<()>,
    total: Load<i64>,
    focus: FocusHandle,
    look: Look,
    schema: Entity<SchemaView>,
    ddl: Entity<DdlView>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocEvent> for TableDoc {}

impl TableDoc {
    pub fn new(
        common: Common,
        database: String,
        name: String,
        shown: Shown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let remembered = Some(format!("{database}#{name}"));
        let grid = cx.new(|cx| Grid::new(common.clone(), remembered, true, window, cx));
        let page_size = common.prefs.read(cx).page_size;
        let exporter = cx.new(|_| Exporter::default());
        let schema = cx.new(|cx| SchemaView::new(common.clone(), database.clone(), name.clone(), window, cx));
        let ddl = cx.new(|cx| DdlView::new(&common, &database, "DDL", window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&grid, window, Self::on_grid),
            cx.observe(&grid, |_, _, cx| cx.notify()),
            cx.observe(&exporter, |_, _, cx| cx.notify()),
            cx.observe_in(&common.catalog, window, |this, _, window, cx| {
                this.on_schema(window, cx)
            }),
            cx.subscribe(&schema, |_, _, e: &DocEvent, cx| {
                if let DocEvent::Open(doc) = e {
                    cx.emit(DocEvent::Open(doc.clone()));
                }
            }),
            cx.observe(&common.prefs, {
                let mut old = page_size;
                move |this: &mut Self, prefs, cx| {
                    let new = prefs.read(cx).page_size;
                    if std::mem::replace(&mut old, new) != new && this.table.is_some() {
                        this.reload(cx);
                    }
                    cx.notify();
                }
            }),
        ];
        let picker = cx.new(|cx| ColumnPicker::new(grid.clone(), window, cx));
        let mut this = Self {
            described: None,
            exporter,
            editor: None,
            picker,
            picking: false,
            common,
            database,
            name,
            table: None,
            filters: shown.filters,
            sort: shown.sort,
            grid,
            first: Load::default(),
            next: Load::default(),
            total: Load::default(),
            focus: cx.focus_handle(),
            look: shown.look,
            schema,
            ddl,
            _subscriptions: subscriptions,
        };
        this.common
            .catalog
            .update(cx, |c, cx| c.need_schema(&this.database, cx));
        this.on_schema(window, cx);
        this
    }

    pub fn database(&self) -> &str {
        &self.database
    }

    pub fn filters(&self) -> &[Filter] {
        &self.filters
    }

    pub fn sort(&self) -> Option<&Sort> {
        self.sort.as_ref()
    }

    pub fn is_busy(&self) -> bool {
        self.first.value.is_busy() || self.next.value.is_busy() || self.total.value.is_busy()
    }

    pub fn look(&self) -> Look {
        self.look
    }

    pub fn show(&mut self, look: Look, window: &mut Window, cx: &mut Context<Self>) {
        if self.look == look {
            return;
        }
        self.look = look;
        if look == Look::Data && self.first.value.is_idle() {
            self.reload(cx);
        }
        self.focus_handle(cx).focus(window, cx);
        cx.emit(DocEvent::Keep);
        cx.emit(DocEvent::Changed);
        cx.notify();
    }

    /// Narrows what is looked at.
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.look {
            Look::Data => self.edit_filter(None, None, window, cx),
            Look::Schema => self.schema.update(cx, |s, cx| s.find(window, cx)),
            Look::Ddl => self.ddl.update(cx, |d, cx| d.find(window, cx)),
        }
    }

    fn on_schema(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let catalog = self.common.catalog.read(cx);
        let described = catalog.described(&self.database).and_then(|d| d.get().cloned());
        let schema = catalog.ready_schema(&self.database);
        if let Some(d) = described
            && self.described.as_ref().is_none_or(|old| !Arc::ptr_eq(old, &d))
        {
            self.grid.update(cx, |g, cx| g.set_types(d.types.clone(), cx));
            let mine = ddl_of(&d.statements, &self.name);
            self.ddl.update(cx, |v, cx| v.set(&mine, window, cx));
            self.described = Some(d);
        }
        if let Some(schema) = schema {
            let found = schema.table(&self.name).cloned().map(Arc::new);
            if found.is_some() && found != self.table {
                let first = self.table.is_none();
                self.table = found.clone();
                let source = found.map(|table| Source { schema, table });
                self.grid.update(cx, |g, cx| g.set_source(source, cx));
                if self.look == Look::Data && (first || self.first.value.is_idle()) {
                    self.reload(cx);
                }
            } else if found.is_none() {
                self.table = None;
            }
        }
        cx.notify();
    }

    fn view(&self, cx: &App) -> View {
        View {
            filters: self.filters.clone(),
            sort: self.sort.clone(),
            columns: vec![],
            page_size: self.common.prefs.read(cx).page_size,
        }
    }

    /// The statement as it is shown and opened: the first page, with its values written out.
    fn statement(&self, cx: &App) -> Option<Bound> {
        page::query(self.table.as_ref()?, &self.view(cx), None).ok()
    }

    /// Reads the same again, as far as the place that is looked at.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        /// So many rows are read again whatever the place is.
        const FEW: usize = 2000;
        let grid = self.grid.read(cx);
        let held = grid.len(cx);
        let page = self.common.prefs.read(cx).page_size;
        let rows = held.min(FEW.max(grid.reach(cx) + page));
        self.read_first(rows.max(page), cx);
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let page = self.common.prefs.read(cx).page_size;
        self.read_first(page, cx);
    }

    fn read_first(&mut self, rows: usize, cx: &mut Context<Self>) {
        let Some(table) = self.table.clone() else { return };
        self.next.cancel();
        self.next.value = Remote::Idle;
        self.total.cancel();
        self.total.value = Remote::Idle;
        let mut view = self.view(cx);
        view.page_size = rows;
        let Ok(bound) = page::query(&table, &view, None) else {
            cx.notify();
            return;
        };
        let sort = self.sort.clone();
        self.grid.update(cx, |g, cx| g.set_sort(sort, cx));
        let work = self.read(bound, cx);
        load::start_with(
            self,
            cx,
            |v| &mut v.first,
            work,
            move |this, (answer, ms), cx| {
                let more = answer.rows.len() >= view.page_size;
                this.grid
                    .update(cx, |g, cx| g.show(answer.fields, answer.rows, more, cx));
                ms
            },
        );
    }

    fn read(&self, bound: Bound, cx: &App) -> impl Future<Output = Result<(Answer, u64), CloudError>> + Send + 'static {
        let (api, database) = (api(cx), self.database.clone());
        let query = Query {
            sql: bound.sql,
            params: bound.params,
            ..Default::default()
        };
        async move {
            let started = Instant::now();
            let answer = read_all(&*api, &database, query, usize::MAX).await?;
            Ok((answer, started.elapsed().as_millis() as u64))
        }
    }

    /// The page after the last row.
    fn more(&mut self, cx: &mut Context<Self>) {
        let Some(table) = self.table.clone() else { return };
        if self.first.value.is_busy() || self.next.value.is_busy() || self.next.value.error().is_some() {
            return;
        }
        let held = self.grid.read(cx).len(cx);
        let mut view = self.view(cx);
        let page = view.page_size;
        let continues = page::can_continue(&table);
        let last = self.grid.read(cx).cells(cx).rows.last().cloned();
        if !continues {
            // A view has no key to go on from, so it is read again, further.
            view.page_size = held + page;
        }
        let Ok(bound) = page::query(&table, &view, last.as_deref().filter(|_| continues)) else {
            return;
        };
        let work = self.read(bound, cx);
        load::start_with(
            self,
            cx,
            |v| &mut v.next,
            work,
            move |this, (answer, _), cx| {
                let full = answer.rows.len() >= view.page_size;
                this.grid.update(cx, |g, cx| match continues {
                    true => g.add(answer.rows, full, cx),
                    false => g.show(answer.fields, answer.rows, full, cx),
                });
            },
        );
    }

    fn count_all(&mut self, cx: &mut Context<Self>) {
        let Some(table) = self.table.clone() else { return };
        let Ok(bound) = page::count(&table, &self.view(cx)) else {
            return;
        };
        let work = self.read(bound, cx);
        let work = async move {
            let (answer, _) = work.await?;
            let n = answer.rows.first().and_then(|r| r.first()?.as_str()?.parse().ok());
            n.ok_or_else(|| CloudError::new(ErrorKind::Unexpected, "the count was not a number"))
        };
        load::start(self, cx, |v| &mut v.total, work);
    }

    /// Something about the look changed: read again, and keep this tab.
    fn read_anew(&mut self, cx: &mut Context<Self>) {
        cx.emit(DocEvent::Keep);
        cx.emit(DocEvent::Changed);
        self.reload(cx);
    }

    fn edit_filter(&mut self, at: Option<usize>, start: Option<Filter>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(table) = self.table.clone() else { return };
        let types = self.grid.read(cx).cells(cx).types.clone();
        let known = start.is_some();
        let editor = cx.new(|cx| FilterEditor::new(table, types, start, window, cx));
        let events = cx.subscribe_in(&editor, window, move |this, _, e: &FilterEvent, window, cx| {
            this.editor = None;
            this.focus_handle(cx).focus(window, cx);
            if let FilterEvent::Apply(f) = e {
                match at {
                    Some(i) if i < this.filters.len() => this.filters[i] = f.clone(),
                    _ => this.filters.push(f.clone()),
                }
                this.read_anew(cx);
            }
            cx.notify();
        });
        editor.update(cx, |e, cx| match known {
            true => e.focus_value(window, cx),
            false => e.start(window, cx),
        });
        self.editor = Some((at, editor, events));
        cx.notify();
    }

    fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.filters.clear();
        self.read_anew(cx);
    }

    fn on_grid(&mut self, _: &Entity<Grid>, event: &GridEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            GridEvent::Sort(sort) => {
                self.sort = sort.clone();
                self.read_anew(cx);
            }
            GridEvent::More => self.more(cx),
            GridEvent::Filter(f) => {
                if !self.filters.contains(f) {
                    self.filters.push(f.clone());
                    self.read_anew(cx);
                }
            }
            GridEvent::EditFilter { column } => {
                let kind = self.table.as_ref().and_then(|t| Some(t.column(column)?.kind.clone()));
                let Some(kind) = kind else { return };
                let start = Filter {
                    column: column.clone(),
                    path: vec![],
                    op: ops_for(&kind, kind.is_nested())[0],
                    value: String::new(),
                    on: true,
                };
                self.edit_filter(None, Some(start), window, cx);
            }
            GridEvent::ReadAs(column) => read_as::ask(&self.common, &self.database, column, &self.grid, window, cx),
            GridEvent::Query(sql) => cx.emit(DocEvent::Query {
                database: self.database.clone(),
                sql: sql.clone(),
            }),
            GridEvent::OpenRow { table, filters } => cx.emit(DocEvent::Beside {
                doc: Doc::Table {
                    database: self.database.clone(),
                    table: table.clone(),
                },
                filters: filters.clone(),
            }),
        }
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.first.cancel();
        self.next.cancel();
        self.total.cancel();
        cx.notify();
    }

    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
            self.cancel(cx);
        } else if !self.grid.update(cx, |g, cx| g.close_panel(window, cx)) {
            cx.propagate();
        }
    }

    /// The columns that this table can be ordered by.
    pub fn sortable(&self, cx: &App) -> Vec<String> {
        self.grid.read(cx).cells(cx).sortable()
    }

    /// The other way round when it is in this order already.
    pub fn sort_by(&mut self, column: &str, _: &mut Window, cx: &mut Context<Self>) {
        let turn = self.sort.as_ref().is_some_and(|s| s.column == column && !s.descending);
        let sort = Sort {
            column: column.to_string(),
            descending: turn,
        };
        self.sort = Some(sort);
        self.read_anew(cx);
    }

    pub(super) fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(table) = self.table.clone() else { return };
        let every = page::every(&table, &self.view(cx)).ok().map(|b| Query {
            sql: b.sql,
            params: b.params,
            ..Default::default()
        });
        let grid = self.grid.read(cx);
        let cells = grid.cells(cx);
        let filtered = self.filters.iter().any(|f| f.on);
        let rows = Rows {
            title: self.name.clone(),
            name: self.name.clone(),
            database: self.database.clone(),
            fields: cells.fields.clone(),
            loaded: cells.rows.clone(),
            every: every.filter(|_| cells.more),
            every_label: match filtered {
                true => format!("Every row of {} that fits the filters", self.name),
                false => format!("Every row of {}", self.name),
            },
            types: cells.types.clone(),
        };
        export::ask(&self.exporter, rows, window, cx);
    }

    fn export_rows(&self, chosen: &[usize], window: &mut Window, cx: &mut Context<Self>) {
        let cells = self.grid.read(cx).cells(cx);
        let rows = Rows {
            title: format!("{} of {}", plural(chosen.len() as i128, "row", "rows"), self.name),
            name: self.name.clone(),
            database: self.database.clone(),
            fields: cells.fields.clone(),
            loaded: chosen.iter().filter_map(|r| cells.rows.get(*r)).cloned().collect(),
            every: None,
            every_label: String::new(),
            types: cells.types.clone(),
        };
        export::ask(&self.exporter, rows, window, cx);
    }

    /// Several selected rows, and what can be done with them.
    fn selection(&self, cx: &mut Context<Self>) -> Option<Selection> {
        let rows = self.grid.read(cx).several(cx)?;
        let clear = handler(cx, |this: &mut Self, window, cx| {
            this.grid.update(cx, |g, cx| g.let_go(window, cx))
        });
        let (grid, copies) = (self.grid.clone(), rows.clone());
        let copy = Button::new("copy-rows")
            .small()
            .outline()
            .icon(IconName::Copy)
            .label("Copy")
            .dropdown_menu(move |menu, _, _| {
                let formats = [Format::Text].into_iter().chain(Format::ALL);
                formats.fold(menu, |menu, format| {
                    let (grid, rows) = (grid.clone(), copies.clone());
                    menu.item(PopupMenuItem::new(format!("Copy as {}", format.label())).on_click(
                        move |_, window, cx| {
                            let rows = rows.clone();
                            grid.update(cx, |g, cx| g.copy_rows(rows, format, window, cx))
                        },
                    ))
                })
            });
        let words = format!("{} selected", plural(rows.len() as i128, "row", "rows"));
        let export = Button::new("export-rows")
            .small()
            .outline()
            .icon(IconName::Download)
            .label("Export…")
            .disabled(self.exporter.read(cx).is_busy())
            .on_click(cx.listener(move |this, _, window, cx| this.export_rows(&rows, window, cx)));
        Some(
            Selection::new(words, clear)
                .actions([copy.into_any_element()])
                .actions([export]),
        )
    }

    fn open_as_query(&mut self, cx: &mut Context<Self>) {
        if let Some(b) = self.statement(cx) {
            cx.emit(DocEvent::Query {
                database: self.database.clone(),
                sql: b.written_out(),
            });
        }
    }

    // Drawing

    /// The statement on one line. Many columns are cut short, so that the filters stay in view.
    fn short(line: &str) -> String {
        let Some((columns, rest)) = line.strip_prefix("SELECT ").and_then(|l| l.split_once(" FROM ")) else {
            return line.to_string();
        };
        let all: Vec<&str> = columns.split(", ").collect();
        match all.len() {
            0..=4 => line.to_string(),
            n => format!("SELECT {}, {} more… FROM {rest}", all[..3].join(", "), n - 3),
        }
    }

    fn render_sql(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let text = self.statement(cx)?.written_out();
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (short, whole) = (Self::short(&line), text.clone());
        let theme = cx.theme();
        Some(
            h_flex()
                .px(space::MD)
                .py(space::XS)
                .gap(space::XS)
                .bg(theme.muted)
                .child(
                    div()
                        .id("shown-sql")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(line.clone())
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_code(cx)
                        .text_color(theme.muted_foreground)
                        .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
                        .child(short),
                )
                .child(
                    Button::new("copy-sql")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Copy)
                        .accessibility_label("Copy the statement")
                        .tooltip("Copy the statement")
                        .on_click(move |_, _, cx| ui::copy(text.clone(), cx)),
                )
                .child(
                    Button::new("open-as-query")
                        .ghost()
                        .xsmall()
                        .icon(IconName::SquareTerminal)
                        .accessibility_label("Open as a new query")
                        .tooltip("Open as a new query")
                        .on_click(cx.listener(|this, _, _, cx| this.open_as_query(cx))),
                ),
        )
    }

    fn render_filter(&self, i: usize, f: &Filter, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let text = label(f);
        // One that no longer fits, for example because its column is gone.
        let wrong = self
            .table
            .as_ref()
            .filter(|_| f.on)
            .and_then(|t| condition(t, f, &mut Bound::default()).err());
        let (theme, filter) = (cx.theme(), f.clone());
        h_flex()
            .id(ui::id(format!("filter-chip-{i}")))
            .test_support()
            .role(Role::Group)
            .aria_label(match &wrong {
                Some(w) => format!("{text}. {w}"),
                None => text.clone(),
            })
            .h(CHIP)
            .max_w_full()
            .min_w_0()
            .pl(space::SM)
            .gap(space::XS)
            .rounded(theme.radius)
            .border_1()
            .border_color(if wrong.is_some() { theme.danger } else { theme.border })
            .child(
                Checkbox::new(ui::id(format!("filter-on-{i}")))
                    .checked(f.on)
                    .accessibility_label(format!("Use {text}"))
                    .on_click(cx.listener(move |this, on, _, cx| {
                        this.filters[i].on = *on;
                        this.read_anew(cx);
                    })),
            )
            .child(
                Button::new(ui::id(format!("filter-{i}")))
                    .ghost()
                    .xsmall()
                    .label(cloud_core::format::shorten_middle(&text, 60))
                    .accessibility_label(format!("Change {text}"))
                    .when(!f.on, |b| b.text_color(theme.muted_foreground))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_filter(Some(i), Some(filter.clone()), window, cx)
                    })),
            )
            .child(
                Button::new(ui::id(format!("filter-remove-{i}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::X)
                    .accessibility_label(format!("Remove {text}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filters.remove(i);
                        this.read_anew(cx);
                    })),
            )
    }

    fn render_looks(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        views(
            "looks",
            LOOKS,
            self.look,
            cx.listener(|this, look: &Look, window, cx| this.show(*look, window, cx)),
        )
    }

    /// The statements that made this table, once they are read.
    fn render_ddl(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let database = self.database.clone();
        let again = handler(cx, move |this: &mut Self, _, cx| {
            this.common.catalog.update(cx, |c, cx| c.load_schema(&database, cx));
        });
        let load = self.common.catalog.read(cx).described(&self.database);
        let at = load.map(|l| l.at);
        match load.map(|l| &l.value) {
            Some(Remote::Failed(e, None)) => states::error("ddl-error", e, again, cx).into_any_element(),
            Some(Remote::Idle) => states::cancelled(again, cx).into_any_element(),
            None | Some(Remote::Loading) => {
                let stop = handler(cx, |this: &mut Self, _, cx| {
                    this.common.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                states::loading("Loading the DDL", 10, stop, window, cx).into_any_element()
            }
            Some(_) if self.ddl.read(cx).is_empty() => states::empty(
                &format!("{} has no DDL", self.name),
                "Tables that Spanner makes itself are not part of the database's statements.",
                cx,
            )
            .into_any_element(),
            Some(value) => {
                let bar = value
                    .error()
                    .zip(at)
                    .and_then(|(e, at)| states::stale_bar("ddl-stale", e, at, again));
                v_flex()
                    .size_full()
                    .children(bar)
                    .child(div().flex_1().min_h_0().child(self.ddl.clone()))
                    .into_any_element()
            }
        }
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let hidden = self.grid.read(cx).choices(cx).iter().filter(|c| !c.1).count();
        let (picker, view) = (self.picker.clone(), cx.entity());
        let chips: Vec<_> = self
            .filters
            .iter()
            .enumerate()
            .map(|(i, f)| self.render_filter(i, f, cx))
            .collect();
        let many = chips.len() > 1;
        let mut bar = Toolbar::new("table-toolbar")
            .selection(self.selection(cx))
            .left(self.render_looks(cx))
            .left(
                Button::new("add-filter")
                    .small()
                    .outline()
                    .icon(IconName::ListFilter)
                    .label("Filter")
                    .tooltip_with_action("Add a filter", &AddFilter, Some("Spanner"))
                    .on_click(cx.listener(|this, _, window, cx| this.edit_filter(None, None, window, cx))),
            );
        bar = chips.into_iter().fold(bar, Toolbar::left);
        if !self.filters.is_empty() {
            bar = bar.left(
                Button::new("clear-filters")
                    .small()
                    .ghost()
                    .label(if many { "Clear all" } else { "Clear" })
                    .accessibility_label("Clear the filters")
                    .on_click(cx.listener(|this, _, _, cx| this.clear_filters(cx))),
            );
        }
        if let Some(s) = &self.sort {
            let way = if s.descending { "descending" } else { "ascending" };
            bar = bar.left(
                Button::new("sort-chip")
                    .small()
                    .outline()
                    .icon(if s.descending {
                        IconName::ArrowDown
                    } else {
                        IconName::ArrowUp
                    })
                    .label(s.column.clone())
                    .accessibility_label(format!("Sorted by {}, {way}. Stop sorting", s.column))
                    .tooltip("Stop sorting")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sort = None;
                        this.read_anew(cx);
                    })),
            );
        }
        bar.right(
            Popover::new("columns-popover")
                .anchor(gpui_kit::Anchor::TopRight)
                .open(self.picking)
                .on_open_change(move |open, window, cx| {
                    let open = *open;
                    view.update(cx, |this, cx| {
                        this.picking = open;
                        if open {
                            let picker = this.picker.clone();
                            window.defer(cx, move |window, cx| picker.update(cx, |p, cx| p.opened(window, cx)));
                        }
                        cx.notify();
                    })
                })
                .trigger(
                    Button::new("columns")
                        .small()
                        .outline()
                        .icon(IconName::Columns3)
                        .label(match hidden {
                            0 => "Columns".to_string(),
                            n => format!("Columns, {n} hidden"),
                        }),
                )
                .content(move |_, _, _| picker.clone()),
        )
        .right(
            Button::new("export")
                .small()
                .outline()
                .icon(IconName::Download)
                .label("Export")
                .disabled(self.table.is_none() || self.exporter.read(cx).is_busy())
                .on_click(cx.listener(|this, _, window, cx| this.export(window, cx))),
        )
    }

    fn render_footer(&self, narrow: bool, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let held = self.grid.read(cx).len(cx);
        let more = self.grid.read(cx).cells(cx).more;
        let rows = plural(held as i128, "row", "rows");
        let mut status = match (&self.first.value, more) {
            (Remote::Loading, _) => "Loading".to_string(),
            (Remote::Failed(_, None) | Remote::Idle, _) => "Not loaded".to_string(),
            (_, true) => format!("{rows} loaded, more below"),
            _ => format!("{rows}, all loaded"),
        };
        if let Some(ms) = self.first.get() {
            let at = ui::clock(self.first.at, zone(&self.common, cx).0);
            status = format!("{status} · {} · read {at}", duration_ms(*ms));
        }
        // The whole of it is still read out, and is there when the window is wider.
        let seen = match narrow {
            true => status.split(" · ").next().unwrap_or_default().to_string(),
            false => status.clone(),
        };
        let theme = cx.theme();
        let total = match &self.total.value {
            Remote::Ready(n) | Remote::Refreshing(n) => Some(format!("{} in total", count(*n))),
            Remote::Failed(e, _) => Some(format!("Not counted: {}", e.title())),
            _ => None,
        };
        let page_size = self.common.prefs.read(cx).page_size;
        let utc = self.common.prefs.read(cx).utc;
        let prefs = self.common.prefs.clone();
        h_flex()
            .flex_wrap()
            .px(space::MD)
            .py(space::XS)
            .gap(space::SM)
            .text_body()
            .text_color(theme.muted_foreground)
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("grid-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(status.clone())
                    .flex_none()
                    .max_w_full()
                    .truncate()
                    .font_features(ui::tabular())
                    .child(seen),
            )
            .children(self.next.value.error().map(|e| {
                let retry = handler(cx, |this: &mut Self, _, cx| {
                    this.next.value = Remote::Idle;
                    this.more(cx);
                });
                h_flex()
                    .id("next-error")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(format!("The next rows did not load. {}", e.title()))
                    .gap(space::SM)
                    .text_color(theme.danger)
                    .child(format!("The next rows did not load: {}", e.title()))
                    .children(states::remedy_button("next-error-action", e, &retry))
            }))
            .children(total.map(|t| {
                div()
                    .id("total")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(t.clone())
                    .child(t)
            }))
            .child(self.exporter.clone())
            .child(div().flex_1())
            .child(match self.total.value.is_busy() {
                true => Button::new("stop-count")
                    .ghost()
                    .xsmall()
                    .icon(IconName::CircleX)
                    .label("Stop counting")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.total.cancel();
                        cx.notify();
                    })),
                false => Button::new("count")
                    .ghost()
                    .xsmall()
                    .label("Count all rows")
                    .disabled(self.table.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.count_all(cx))),
            })
            .child(
                Button::new("page-size")
                    .ghost()
                    .xsmall()
                    .label(format!("{page_size} at a time"))
                    .dropdown_caret(true)
                    .dropdown_menu(move |menu, _, _| {
                        PAGE_SIZES.iter().fold(menu, |menu, size| {
                            let (prefs, size) = (prefs.clone(), *size);
                            menu.item(
                                PopupMenuItem::new(format!("{size} at a time"))
                                    .checked(size == page_size)
                                    .on_click(move |_, _, cx| {
                                        prefs.update(cx, |p, cx| {
                                            p.page_size = size;
                                            cx.notify();
                                        })
                                    }),
                            )
                        })
                    }),
            )
            .child(zone_button(&self.common, utc, window))
    }

    fn render_rows(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = handler(cx, |this: &mut Self, _, cx| this.reload(cx));
        let schema = self.common.catalog.read(cx).schema(&self.database);
        if self.table.is_none() {
            let database = self.database.clone();
            let again = handler(cx, move |this: &mut Self, _, cx| {
                this.common.catalog.update(cx, |c, cx| c.load_schema(&database, cx));
            });
            return match schema.map(|s| &s.value) {
                Some(Remote::Failed(e, None)) => states::error("schema-error", e, again, cx).into_any_element(),
                Some(Remote::Idle) => states::cancelled(again, cx).into_any_element(),
                Some(Remote::Ready(_) | Remote::Failed(_, Some(_))) => states::empty(
                    &format!("There is no table {} here", self.name),
                    "It may have been dropped or renamed. Refresh the table list to look again.",
                    cx,
                )
                .into_any_element(),
                _ => {
                    let stop = handler(cx, |this: &mut Self, _, cx| {
                        this.common.catalog.update(cx, |c, cx| c.cancel(cx));
                    });
                    states::loading("Loading the table", 10, stop, window, cx).into_any_element()
                }
            };
        }
        let held = self.grid.read(cx).len(cx);
        match &self.first.value {
            Remote::Idle => states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = handler(cx, |this: &mut Self, _, cx| this.cancel(cx));
                states::loading("Loading rows", 10, stop, window, cx).into_any_element()
            }
            Remote::Failed(e, None) => states::error("rows-error", e, retry, cx).into_any_element(),
            _ if held == 0 && self.filters.iter().any(|f| f.on) => {
                states::empty("No rows fit the filters", "The table may have others.", cx)
                    .child(
                        Button::new("show-all")
                            .small()
                            .label("Clear the filters")
                            .on_click(cx.listener(|this, _, _, cx| this.clear_filters(cx))),
                    )
                    .into_any_element()
            }
            _ if held == 0 => states::empty(
                &format!("No rows in {}", self.name),
                "Rows that are added later appear after a refresh.",
                cx,
            )
            .into_any_element(),
            value => {
                let bar = value
                    .error()
                    .and_then(|e| states::stale_bar("rows-stale", e, self.first.at, retry));
                v_flex()
                    .size_full()
                    .children(bar)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            // Old rows stay readable, but look old.
                            .map(|place| states::dimmed(place, value.is_busy()))
                            .child(self.grid.clone()),
                    )
                    .into_any_element()
            }
        }
    }
}

/// Local time or UTC, for every time that is shown.
/// Shorter where large text meets a small window.
pub fn zone_button(common: &Common, utc: bool, window: &Window) -> Button {
    let tight = window.viewport_size().width / window.rem_size() < 56.;
    let prefs = common.prefs.clone();
    let (label, other) = match utc {
        true => ("UTC", "Show times in local time"),
        false => ("Local time", "Show times in UTC"),
    };
    Button::new("zone")
        .ghost()
        .xsmall()
        .icon(IconName::Clock)
        .label(if tight && !utc { "Local" } else { label })
        .accessibility_label(label)
        .tooltip(other)
        .on_click(move |_, _, cx| {
            prefs.update(cx, |p, cx| {
                p.utc = !p.utc;
                cx.notify();
            })
        })
}

impl Focusable for TableDoc {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.look {
            Look::Schema if self.table.is_some() => return self.schema.focus_handle(cx),
            Look::Ddl if !self.ddl.read(cx).is_empty() => return self.ddl.focus_handle(cx),
            _ => {}
        }
        match self.first.get().is_some() && self.grid.read(cx).len(cx) > 0 {
            true => self.grid.focus_handle(cx),
            false => self.focus.clone(),
        }
    }
}

impl Render for TableDoc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width / window.rem_size() < 76.;
        // The keyboard follows from the empty page to its rows, and back when they go.
        let wanted = self.focus_handle(cx);
        let grid = self.grid.focus_handle(cx);
        let stranded = grid.is_focused(window) && wanted == self.focus;
        if stranded || self.focus.is_focused(window) && wanted != self.focus {
            wanted.focus(window, cx);
        }
        let page = v_flex()
            .key_context("TableDoc")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &Stop, window, cx| this.stop(window, cx)));
        if self.look != Look::Data {
            let body = match (self.look, &self.table) {
                (Look::Ddl, _) => self.render_ddl(window, cx),
                // The same words as for rows while the table is not known.
                (_, None) => self.render_rows(window, cx),
                _ => self.schema.clone().into_any_element(),
            };
            return page
                .child(Toolbar::new("table-toolbar").left(self.render_looks(cx)))
                .child(div().flex_1().min_h_0().child(body));
        }
        page.child(self.render_toolbar(cx))
            .children(
                self.editor
                    .as_ref()
                    .map(|(_, e, _)| div().px(space::MD).pb(space::SM).child(e.clone())),
            )
            .children(self.render_sql(cx))
            .child(div().flex_1().min_h_0().child(self.render_rows(window, cx)))
            .child(self.render_footer(narrow, window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_columns_do_not_push_the_filters_out_of_view() {
        let short = "SELECT Id, Name FROM Orders WHERE Id = 'a, b' LIMIT 100";
        assert_eq!(TableDoc::short(short), short);
        assert_eq!(
            TableDoc::short("SELECT A, B, C, D, E, F FROM Orders WHERE A = 1"),
            "SELECT A, B, C, 3 more… FROM Orders WHERE A = 1"
        );
    }
}

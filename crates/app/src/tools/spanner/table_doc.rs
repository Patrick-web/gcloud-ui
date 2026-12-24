//! One table: its rows, how they are filtered and sorted, and the statement that reads them.

use super::actions::Stop;
use super::catalog::api;
use super::grid::{Grid, GridEvent, Source, zone};
use super::state::Doc;
use super::{Common, DocEvent};
use crate::load::{self, Load};
use crate::ui::{self, handler, states};
use cloud_core::Remote;
use cloud_core::format::{count, duration_ms, plural};
use cloud_core::spanner::filter::{Bound, Filter};
use cloud_core::spanner::page::{self, Sort, View};
use cloud_core::spanner::schema::Table;
use cloud_gcp::spanner::{Answer, Query, read_all};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _,
    Window, div,
};
use std::sync::Arc;
use std::time::Instant;

const PAGE_SIZES: [usize; 4] = [50, 100, 500, 1000];

pub struct TableDoc {
    common: Common,
    database: String,
    name: String,
    /// From the schema, once that is there.
    table: Option<Arc<Table>>,
    filters: Vec<Filter>,
    sort: Option<Sort>,
    grid: Entity<Grid>,
    /// The first page, with how long it took. Its rows are in the grid.
    first: Load<u64>,
    next: Load<()>,
    total: Load<i64>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocEvent> for TableDoc {}

impl TableDoc {
    pub fn new(
        common: Common,
        database: String,
        name: String,
        filters: Vec<Filter>,
        sort: Option<Sort>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let remembered = Some(format!("{database}#{name}"));
        let grid = cx.new(|cx| Grid::new(common.clone(), remembered, true, window, cx));
        let page_size = common.prefs.read(cx).page_size;
        let subscriptions = vec![
            cx.subscribe_in(&grid, window, Self::on_grid),
            cx.observe_in(&common.catalog, window, |this, _, _, cx| this.on_schema(cx)),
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
        let mut this = Self {
            common,
            database,
            name,
            table: None,
            filters,
            sort,
            grid,
            first: Load::default(),
            next: Load::default(),
            total: Load::default(),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.common
            .catalog
            .update(cx, |c, cx| c.need_schema(&this.database, cx));
        this.on_schema(cx);
        this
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

    pub fn has_data(&self) -> bool {
        self.first.get().is_some()
    }

    fn on_schema(&mut self, cx: &mut Context<Self>) {
        let catalog = self.common.catalog.read(cx);
        let types = catalog
            .described(&self.database)
            .and_then(|d| d.get())
            .map(|d| d.types.clone())
            .unwrap_or_default();
        let known = !self.grid.read(cx).cells(cx).types.is_empty();
        let schema = catalog.ready_schema(&self.database);
        if !types.is_empty() && !known {
            self.grid.update(cx, |g, cx| g.set_types(types, cx));
        }
        if let Some(schema) = schema {
            let found = schema.table(&self.name).cloned().map(Arc::new);
            if found.is_some() && found != self.table {
                let first = self.table.is_none();
                self.table = found.clone();
                let source = found.map(|table| Source { schema, table });
                self.grid.update(cx, |g, cx| g.set_source(source, cx));
                if first || self.first.value.is_idle() {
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

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(table) = self.table.clone() else { return };
        self.next.cancel();
        self.next.value = Remote::Idle;
        self.total.cancel();
        self.total.value = Remote::Idle;
        let view = self.view(cx);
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

    fn read(
        &self,
        bound: Bound,
        cx: &App,
    ) -> impl Future<Output = Result<(Answer, u64), cloud_core::CloudError>> + Send + 'static {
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
            Ok(n.unwrap_or_default())
        };
        load::start(self, cx, |v| &mut v.total, work);
    }

    /// Something about the look changed: read again, and keep this tab.
    fn look(&mut self, cx: &mut Context<Self>) {
        cx.emit(DocEvent::Keep);
        cx.emit(DocEvent::Changed);
        self.reload(cx);
    }

    fn on_grid(&mut self, _: &Entity<Grid>, event: &GridEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            GridEvent::Sort(sort) => {
                self.sort = sort.clone();
                self.look(cx);
            }
            GridEvent::More => self.more(cx),
            GridEvent::Filter(f) => {
                if !self.filters.contains(f) {
                    self.filters.push(f.clone());
                    self.look(cx);
                }
            }
            GridEvent::EditFilter { .. } | GridEvent::ReadAs(_) => {}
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

    fn open_as_query(&mut self, cx: &mut Context<Self>) {
        if let Some(b) = self.statement(cx) {
            cx.emit(DocEvent::Query {
                database: self.database.clone(),
                sql: b.written_out(),
            });
        }
    }

    // Drawing

    fn render_sql(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let text = self.statement(cx)?.written_out();
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let theme = cx.theme();
        Some(
            h_flex()
                .px_3()
                .py_1()
                .gap_1()
                .bg(theme.muted.opacity(0.4))
                .child(
                    div()
                        .id("shown-sql")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(line.clone())
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(theme.mono_font_family.clone())
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(line),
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

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .px_3()
            .py_2()
            .gap_2()
            .flex_wrap()
            .children(self.sort.as_ref().map(|s| {
                let way = if s.descending { "descending" } else { "ascending" };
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
                        this.look(cx);
                    }))
            }))
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let held = self.grid.read(cx).len(cx);
        let more = self.grid.read(cx).cells(cx).more;
        let rows = plural(held as i128, "row", "rows");
        let mut status = match (&self.first.value, more) {
            (Remote::Loading, _) => "Loading".to_string(),
            (_, true) => format!("{rows} loaded, more below"),
            _ => format!("{rows}, all loaded"),
        };
        if let Some(ms) = self.first.get() {
            let at = ui::clock(self.first.at, zone(&self.common, cx).0);
            status = format!("{status} · {} · read {at}", duration_ms(*ms));
        }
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
            .px_3()
            .py_1()
            .gap_2()
            .text_sm()
            .text_color(theme.muted_foreground)
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("grid-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(status.clone())
                    .min_w_0()
                    .truncate()
                    .font_features(ui::tabular())
                    .child(status),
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
                    .gap_2()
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
            .child(div().flex_1())
            .child(match self.total.value.is_busy() {
                true => Button::new("stop-count")
                    .ghost()
                    .xsmall()
                    .loading(true)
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
            .child(zone_button(&self.common, utc))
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
            _ if held == 0 => states::empty(
                &format!("No rows in {}", self.name),
                "Rows that are added later appear after a refresh.",
                cx,
            )
            .into_any_element(),
            value => {
                let bar = value
                    .error()
                    .and_then(|e| states::stale_bar("rows-stale", e, self.first.at, retry, cx));
                v_flex()
                    .size_full()
                    .children(bar)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            // Old rows stay readable, but look old.
                            .when(value.is_busy(), |g| g.opacity(0.55))
                            .child(self.grid.clone()),
                    )
                    .into_any_element()
            }
        }
    }
}

/// Local time or UTC, for every time that is shown.
pub fn zone_button(common: &Common, utc: bool) -> Button {
    let prefs = common.prefs.clone();
    let (label, other) = match utc {
        true => ("UTC", "Show times in local time"),
        false => ("Local time", "Show times in UTC"),
    };
    Button::new("zone")
        .ghost()
        .xsmall()
        .icon(IconName::Clock)
        .label(label)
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
        match self.first.get().is_some() && self.grid.read(cx).len(cx) > 0 {
            true => self.grid.focus_handle(cx),
            false => self.focus.clone(),
        }
    }
}

impl Render for TableDoc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The keyboard follows from the empty page to its rows, and back when they go.
        let wanted = self.focus_handle(cx);
        if self.focus.is_focused(window) && wanted != self.focus {
            wanted.focus(window, cx);
        }
        v_flex()
            .key_context("TableDoc")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &Stop, window, cx| this.stop(window, cx)))
            .child(self.render_toolbar(cx))
            .children(self.render_sql(cx))
            .child(div().flex_1().min_h_0().child(self.render_rows(window, cx)))
            .child(self.render_footer(cx))
    }
}

//! The page of a table or view: its schema, what is known about it, and its first rows.

use super::Common;
use super::DocEvent;
use super::data::Rows;
use super::state::{Part, icon};
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::{self, Fitted as _};
use crate::ui::details;
use crate::ui::facts::Facts;
use crate::ui::grid::{Grid, GridEvent};
use crate::ui::note::Note;
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, states};
use cloud_core::bigquery::{Field, Mode, Table, TableRef, quoted_name};
use cloud_core::format::{bytes, count, date_time};
use cloud_gcp::RowPage;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, SharedString, Subscription, TestSupportExt as _,
    Window, div,
};
use std::collections::HashSet;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// How far the preview has been read.
#[derive(Default)]
struct Read {
    next: Option<String>,
    total: Option<u64>,
}

pub struct TableDoc {
    common: Common,
    name: TableRef,
    part: Part,
    /// Records that are closed, by path.
    folded: HashSet<String>,
    grid: Entity<Grid<Rows>>,
    preview: Load<Read>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocEvent> for TableDoc {}

impl Focusable for TableDoc {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TableDoc {
    pub fn new(common: Common, name: TableRef, part: Part, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rows = Rows {
            table: name.clone(),
            fields: vec![],
        };
        let grid = cx.new(|cx| Grid::with(rows, true, window, cx));
        common.catalog.update(cx, |c, cx| c.need_table(&name, cx));
        let subscriptions = vec![
            cx.observe(&common.catalog, |this, _, cx| {
                this.show_part(cx);
                cx.notify();
            }),
            cx.subscribe(&grid, |_, grid, event: &GridEvent<()>, cx| {
                if let GridEvent::Sort(sort) = event {
                    grid.update(cx, |g, cx| g.sort_held(sort.clone(), cx));
                }
            }),
        ];
        let mut this = Self {
            common,
            name,
            part,
            folded: HashSet::new(),
            grid,
            preview: Load::default(),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.show_part(cx);
        this
    }

    pub fn part(&self) -> Part {
        self.part
    }

    fn table<'a>(&self, cx: &'a App) -> Option<&'a Table> {
        let catalog = self.common.catalog.read(cx);
        catalog.table(&self.name.dataset, &self.name.id)?.get()
    }

    fn look(&mut self, part: Part, cx: &mut Context<Self>) {
        self.part = part;
        self.show_part(cx);
        cx.emit(DocEvent::Changed);
        cx.notify();
    }

    /// Reads the first rows when they are looked at for the first time.
    fn show_part(&mut self, cx: &mut Context<Self>) {
        let previews = self.table(cx).is_some_and(|t| t.name.kind.has_preview());
        if self.part == Part::Preview && previews && self.preview.value.is_idle() {
            self.read(None, cx);
        }
    }

    fn read(&mut self, page: Option<String>, cx: &mut Context<Self>) {
        let Some(table) = self.table(cx).cloned() else { return };
        let api = AppState::cloud(cx).bigquery.clone();
        let (fields, first) = (table.fields.clone(), page.is_none());
        load::start_with(
            self,
            cx,
            |t: &mut Self| &mut t.preview,
            async move { api.preview(&table, page.as_deref()).await },
            move |this, found: RowPage, cx| {
                this.grid.update(cx, |g, cx| match first {
                    true => g.show(fields, found.rows, false, cx),
                    false => g.add(found.rows, false, cx),
                });
                Read {
                    next: found.next,
                    total: found.total,
                }
            },
        );
    }

    fn read_more(&mut self, cx: &mut Context<Self>) {
        let next = self.preview.get().and_then(|r| r.next.clone());
        if next.is_some() && !self.preview.value.is_busy() {
            self.read(next, cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let name = self.name.clone();
        self.common.catalog.update(cx, |c, cx| c.load_table(&name, cx));
        if !self.preview.value.is_idle() {
            self.read(None, cx);
        }
    }

    pub fn busy(&self) -> bool {
        self.preview.value.is_busy()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.preview.cancel();
        cx.notify();
    }

    fn retry(&self, cx: &Context<Self>) -> ui::Handler {
        ui::handler(cx, |this: &mut Self, _, cx| this.refresh(cx))
    }

    fn render_head(&self) -> impl IntoElement + use<> {
        let spoken = format!("{}.{}", self.name.dataset, self.name.id);
        let full = quoted_name(&self.name);
        details::Head::new("table-name", spoken)
            .icon(icon(self.name.kind))
            .button(
                Button::new("copy-table-name")
                    .fitted()
                    .ghost()
                    .icon(IconName::Copy)
                    .label("Copy name")
                    .tooltip(format!("Copy {full}"))
                    .on_click(move |_, _, cx| ui::copy("Table name", full.clone(), cx)),
            )
    }

    fn render_schema(&self, table: &Table, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut lines = vec![];
        for field in &table.fields {
            self.field_lines(field, "", 0, &mut lines, cx);
        }
        if lines.is_empty() {
            return states::empty(IconName::Columns3, "No columns", "This table has no schema.", cx).into_any_element();
        }
        v_flex()
            .id("schema")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .children(lines)
            .into_any_element()
    }

    fn field_lines(
        &self,
        field: &Field,
        parent: &str,
        depth: usize,
        lines: &mut Vec<gpui_kit::AnyElement>,
        cx: &mut Context<Self>,
    ) {
        let path = match parent {
            "" => field.name.clone(),
            parent => format!("{parent}.{}", field.name),
        };
        let open = field.is_record().then(|| !self.folded.contains(&path));
        let mut spoken = format!("{}, {}, {}", field.name, field.kind, field.mode.word());
        if !field.description.is_empty() {
            spoken = format!("{spoken}, {}", field.description);
        }
        let mode = match field.mode {
            Mode::Nullable => String::new(),
            mode => format!(" · {}", mode.word()),
        };
        let mut line = details::Field::new(
            format!("field-{path}"),
            field.name.clone(),
            details::Value::Text(field.description.clone().into()),
        )
        .kind(format!("{}{mode}", field.kind))
        .spoken(spoken)
        .depth(depth);
        if let Some(open) = open {
            line = line.open(open);
        }
        let toggled = path.clone();
        lines.push(
            line.draw(cx)
                .when(open.is_some(), |line| {
                    line.on_click(cx.listener(move |this, _, _, cx| {
                        if !this.folded.remove(&toggled) {
                            this.folded.insert(toggled.clone());
                        }
                        cx.notify();
                    }))
                })
                .into_any_element(),
        );
        if open == Some(true) {
            for inner in &field.fields {
                self.field_lines(inner, &path, depth + 1, lines, cx);
            }
        }
    }

    fn render_details(&self, table: &Table, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let time = |ms: i64| {
            let at = OffsetDateTime::from_unix_timestamp(ms.div_euclid(1000)).ok()?;
            Some(date_time(&at.format(&Rfc3339).ok()?, ui::local_offset()))
        };
        let mut facts = Facts::default()
            .explained(cloud_core::explain::bigquery)
            .fact("Type", table.name.kind.word());
        if let Some(rows) = table.rows {
            facts = facts.fact("Rows", count(rows));
        }
        if let Some(size) = table.bytes {
            facts = facts.fact("Size", bytes(size));
        }
        facts = facts.fact("Location", table.location.clone());
        if table.name.kind.has_preview() {
            let partitioning = table.partitioning.clone().unwrap_or_else(|| "Not partitioned".into());
            let clustering = match table.clustering.is_empty() {
                true => "Not clustered".into(),
                false => table.clustering.join(", "),
            };
            facts = facts.fact("Partitioning", partitioning).fact("Clustering", clustering);
        }
        let expires = table.expires.and_then(time).unwrap_or_else(|| "Never".into());
        facts = facts.fact("Expires", expires);
        if let Some(created) = table.created.and_then(time) {
            facts = facts.fact("Created", created);
        }
        if let Some(changed) = table.modified.and_then(time) {
            facts = facts.fact("Changed", changed);
        }
        if !table.description.is_empty() {
            facts = facts.fact("Description", table.description.clone());
        }
        let sql = table.view.clone();
        v_flex()
            .id("details")
            .size_full()
            .overflow_y_scroll()
            .child(div().px(space::MD).py(space::SM).child(facts))
            .children(sql.map(|sql| {
                let copied = sql.clone();
                v_flex()
                    .px(space::MD)
                    .py(space::SM)
                    .gap(space::SM)
                    .child(
                        h_flex()
                            .child(div().flex_1().text_heading().child("SQL of the view"))
                            .child(
                                Button::new("copy-view-sql")
                                    .fitted()
                                    .ghost()
                                    .icon(IconName::Copy)
                                    .label("Copy SQL")
                                    .on_click(move |_, _, cx| ui::copy("SQL", copied.clone(), cx)),
                            ),
                    )
                    .child(
                        div()
                            .id("view-sql")
                            .test_support()
                            .role(Role::Label)
                            .aria_label(SharedString::from(sql.clone()))
                            .text_code(cx)
                            .child(sql),
                    )
            }))
    }

    fn render_preview(&self, table: &Table, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if !table.name.kind.has_preview() {
            let text = match table.view {
                Some(_) => "A view stores no rows. Reading them takes a query.",
                None => "Its rows can only be read with a query.",
            };
            return div()
                .id("no-preview")
                .test_support()
                .size_full()
                .child(states::empty(IconName::EyeOff, "No preview", text, cx))
                .into_any_element();
        }
        let retry = self.retry(cx);
        let Some(read) = self.preview.get() else {
            return match self.preview.value.error() {
                Some(error) => states::error("preview-error", error, retry, cx).into_any_element(),
                None if self.preview.value.is_busy() => {
                    let cancel = ui::handler(cx, |this: &mut Self, _, cx| this.cancel(cx));
                    states::loading("Reading rows", cancel, window, cx).into_any_element()
                }
                None => states::cancelled(retry, cx).into_any_element(),
            };
        };
        let shown = count(self.grid.read(cx).len(cx) as u64);
        let said = match read.total {
            Some(total) => format!("No query ran. {shown} of {} rows.", count(total)),
            None => format!("No query ran. {shown} rows."),
        };
        let stale = self
            .preview
            .value
            .error()
            .and_then(|e| states::stale_bar("preview-stale", e, self.preview.at, retry, cx));
        let busy = self.preview.value.is_busy();
        v_flex()
            .size_full()
            .children(stale)
            .child(
                h_flex()
                    .px(space::MD)
                    .py(space::SM)
                    .gap(space::SM)
                    .child(
                        div()
                            .id("preview-count")
                            .test_support()
                            .role(Role::Label)
                            .aria_label(SharedString::from(said.clone()))
                            .flex_1()
                            .text_body()
                            .text_color(cx.theme().muted_foreground)
                            .child(said),
                    )
                    .when(read.next.is_some(), |bar| {
                        bar.child(
                            Button::new("read-more")
                                .fitted()
                                .label("Read more rows")
                                .loading(busy)
                                .on_click(cx.listener(|this, _, _, cx| this.read_more(cx))),
                        )
                    }),
            )
            .child(div().flex_1().min_h_0().child(match self.grid.read(cx).len(cx) {
                0 => states::empty(IconName::Table, "No rows", "The table is empty.", cx).into_any_element(),
                _ => self.grid.clone().into_any_element(),
            }))
            .into_any_element()
    }

    fn render_body(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let catalog = self.common.catalog.read(cx);
        let load = catalog.table(&self.name.dataset, &self.name.id);
        let table = load.and_then(|l| l.get()).cloned();
        let error = load.and_then(|l| l.value.error()).cloned();
        let loaded = load.map(|l| l.at);
        let busy = load.is_some_and(|l| l.value.is_busy());
        let retry = self.retry(cx);
        let Some(table) = table else {
            return match error {
                Some(error) => states::error("table-error", &error, retry, cx).into_any_element(),
                None if busy => {
                    let cancel = ui::handler(cx, |this: &mut Self, _, cx| {
                        this.common.catalog.update(cx, |c, cx| {
                            c.cancel();
                            cx.notify();
                        });
                    });
                    states::loading("Loading the table", cancel, window, cx).into_any_element()
                }
                None => states::cancelled(retry, cx).into_any_element(),
            };
        };
        let stale: Option<Note> = error
            .zip(loaded)
            .and_then(|(e, at)| states::stale_bar("table-stale", &e, at, retry, cx));
        let part = match self.part {
            Part::Schema => self.render_schema(&table, cx).into_any_element(),
            Part::Details => self.render_details(&table, cx).into_any_element(),
            Part::Preview => self.render_preview(&table, window, cx),
        };
        v_flex()
            .size_full()
            .children(stale)
            .child(div().flex_1().min_h_0().child(part))
            .into_any_element()
    }
}

impl Render for TableDoc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = [
            (Part::Schema, "Schema"),
            (Part::Details, "Details"),
            (Part::Preview, "Preview"),
        ];
        let views = controls::views(
            "table-parts",
            parts,
            self.part,
            cx.listener(|this, part: &Part, _, cx| this.look(*part, cx)),
        );
        v_flex()
            .id("table")
            .track_focus(&self.focus)
            .size_full()
            .child(self.render_head())
            .child(views)
            .child(div().flex_1().min_h_0().child(self.render_body(window, cx)))
    }
}

//! Rows of a table or of a query: the cells, their menus, and what can be copied from them.

use super::Common;
use super::actions::{CopyCell, CopyRowJson, FirstRow, LastRow, PickCell, SelectRow, ToggleRow};
pub use super::data::{Source, TableData};
use super::row_panel::{PanelEvent, RowPanel};
use super::state::Columns;
use crate::ui::controls::Tick;
use crate::ui::roles::roles;
use crate::ui::split::{Span, Split};
use crate::ui::table::table;
use crate::ui::text::{CODE, TEXT, measure};
use crate::ui::tokens::{TextStyle as _, space};
use crate::ui::{self, notice};
use cloud_core::cells::{Format, Shown, Sort};
use cloud_core::format::plural;
use cloud_core::spanner::cell::Field;
use cloud_core::spanner::filter::{Filter, Op, ops_for};
use cloud_core::spanner::page::key_condition;
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::sql::{quote_name, quote_part};
use cloud_core::spanner::value::{Type, Zone, literal, plain};
use gpui_kit::assets::IconName;
use gpui_kit::base::SelectionKey;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem, ShowContextMenu};
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableEvent, TableState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, ClickEvent, Context, DismissEvent, Div, Edges, Entity, EventEmitter, FocusHandle, Focusable,
    Modifiers, Pixels, Point, SharedString, Stateful, Subscription, TestSupportExt as _, Window, canvas, div, px, rems,
};
use serde_json::Value;
use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::rc::Rc;

/// What the grid asks of the tab around it.
#[derive(Debug, Clone)]
pub enum GridEvent {
    Sort(Option<Sort>),
    /// The end of the held rows is near.
    More,
    /// Only rows that fit.
    Filter(Filter),
    /// Fill in a filter on this place.
    EditFilter {
        column: String,
    },
    Query(String),
    /// The row a foreign key points at.
    OpenRow {
        table: String,
        filters: Vec<Filter>,
    },
    /// Read the bytes of a column as a protobuf type.
    ReadAs(String),
}

/// What a menu asks of the grid.
#[derive(Clone)]
enum Ask {
    Out(GridEvent),
    Hide(String),
    /// From and to, among the shown columns.
    Move(usize, usize),
    Copy(CopyAs),
    Panel(usize),
}

#[derive(Clone)]
enum CopyAs {
    Text(String),
    /// The value of the column named first.
    Value(String, String),
    Rows(Vec<usize>, Format),
}

type OnAsk = Rc<dyn Fn(Ask, &mut Window, &mut App)>;

/// What a grid needs to know about a column to draw it.
pub struct Head<'a> {
    pub name: &'a str,
    /// Right-aligned, with digits of one width.
    pub number: bool,
    /// Drawn like code.
    pub code: bool,
    pub orderable: bool,
    /// Part of what tells one row from another. Rows often have none.
    pub key: bool,
}

/// How a row is known again when the rows are read anew or put in another order.
pub enum Identity {
    /// Only by when it arrived.
    Arrival,
    /// By all its values.
    Values,
    /// By the values in these places.
    Key(Vec<usize>),
}

/// What a grid asks of the rows it shows: how each column's values are shown, compared and copied.
pub trait Data {
    fn columns(&self) -> usize;
    fn column(&self, place: usize) -> Option<Head<'_>>;
    fn identity(&self) -> Identity;
    fn show(&self, place: usize, value: &Value) -> Shown;
    /// The exact text, for copying. Never asked of a NULL.
    fn text(&self, place: usize, value: &Value) -> String;
    fn compare(&self, place: usize, a: &Value, b: &Value) -> Ordering;
    /// Rows as a file or the clipboard gets them, with the columns in the places of `shown`.
    fn written(&self, rows: &[&[Value]], shown: &[usize], format: Format) -> String;
}

pub struct Cells {
    pub data: TableData,
    pub rows: Vec<Vec<Value>>,
    /// The places of the columns, in the order shown.
    shown: Vec<usize>,
    pub sort: Option<Sort>,
    sortable: bool,
    /// Sorted here, not by the server.
    sort_held: bool,
    /// In which place each row arrived, to undo that.
    arrived: Vec<usize>,
    /// Which row each one is, wherever it stands: the selection follows this.
    ids: Vec<u64>,
    pub more: bool,
    /// Widths in rems: what the user chose, else what fits the first rows.
    chosen: HashMap<String, f32>,
    fitting: Vec<f32>,
    rem: Pixels,
    /// Kept in step with the table, which cannot be asked while it draws.
    selected_cell: Option<(usize, usize)>,
    selected_rows: Vec<usize>,
    /// Where the selected cell was drawn, for a menu opened with the keyboard.
    selected_at: Rc<Cell<Bounds<Pixels>>>,
    ask: OnAsk,
}

/// The row panel, until somebody makes it wider.
const PANEL: f32 = 24.;
const MIN_WIDTH: f32 = 4.;
const MAX_WIDTH: f32 = 24.;
/// The row numbers come first.
const NUMBER: usize = 0;
/// The pointer is somewhere on the row.
const ROW: &str = "grid-row";

impl Cells {
    fn field(&self, col: usize) -> Option<(usize, Head<'_>)> {
        let place = *self.shown.get(col.checked_sub(1)?)?;
        Some((place, self.data.column(place)?))
    }

    fn value(&self, row: usize, col: usize) -> Option<(usize, Head<'_>, &Value)> {
        let (place, f) = self.field(col)?;
        Some((place, f, self.rows.get(row)?.get(place)?))
    }

    fn names(&self) -> Vec<String> {
        let places = 0..self.data.columns();
        places
            .filter_map(|p| self.data.column(p))
            .map(|c| c.name.to_string())
            .collect()
    }

    fn name_of(&self, place: usize) -> String {
        self.data.column(place).map_or_else(String::new, |c| c.name.to_string())
    }

    fn place_of(&self, name: &str) -> Option<usize> {
        (0..self.data.columns()).find(|p| self.data.column(*p).is_some_and(|c| c.name == name))
    }

    /// Rows with a key are known by it, others by all their values or by when they arrived. Names
    /// the rows that have no name yet.
    fn name_rows(&mut self) {
        let key = match self.data.identity() {
            Identity::Arrival => {
                let start = self.ids.len();
                self.ids.extend(self.arrived[start..].iter().map(|n| *n as u64));
                return;
            }
            Identity::Values => None,
            Identity::Key(places) => Some(places),
        };
        let mut times: HashMap<u64, u64> = HashMap::new();
        if key.is_none() {
            self.ids.clear();
        }
        let start = self.ids.len();
        for row in &self.rows[start..] {
            let mut hash = DefaultHasher::new();
            match &key {
                Some(key) => key.iter().for_each(|i| row[*i].hash(&mut hash)),
                None => row.hash(&mut hash),
            }
            let id = hash.finish();
            // Rows that are the same in every value are told apart by their order.
            let before = times.entry(id).or_default();
            self.ids.push(id.wrapping_add(*before));
            *before += 1;
        }
    }

    fn order_held(&mut self) {
        self.sort_held = true;
        let by = self.sort.as_ref();
        let by = by.and_then(|s| Some((self.place_of(&s.column)?, s.descending)));
        let mut all: Vec<(usize, Vec<Value>)> = std::mem::take(&mut self.arrived)
            .into_iter()
            .zip(std::mem::take(&mut self.rows))
            .collect();
        match by {
            None => all.sort_by_key(|r| r.0),
            Some((place, descending)) => all.sort_by(|(i, a), (j, b)| {
                let (x, y) = (&a[place], &b[place]);
                let order = self.data.compare(place, x, y);
                // Nothing stays at the end, whichever way it goes.
                let flip = descending && !x.is_null() && !y.is_null();
                (if flip { order.reverse() } else { order }).then(i.cmp(j))
            }),
        }
        (self.arrived, self.rows) = all.into_iter().unzip();
        self.ids = self.arrived.iter().map(|n| *n as u64).collect();
    }

    /// Wide enough for the name and the first rows, measured in the font they are drawn in.
    fn fit(&mut self, cx: &App) {
        let theme = cx.theme();
        let mut plain = measure(&theme.font_family, TEXT, cx);
        let mut code = measure(&theme.mono_font_family, CODE, cx);
        let columns = (0..self.data.columns()).filter_map(|p| self.data.column(p));
        self.fitting = columns
            .enumerate()
            .map(|(i, f)| {
                // Beside the name: the space around it, the mark for sorting and the one for a key.
                let shown = if f.name.is_empty() { "no name" } else { f.name };
                let name = plain(shown) + 2.75 + if f.key { 1.1 } else { 0. };
                let widest = self
                    .rows
                    .iter()
                    .take(40)
                    .filter_map(|r| r.get(i))
                    .map(|v| {
                        let shown = self.data.show(i, v);
                        1.25 + if f.code {
                            code(shown.text())
                        } else if f.number {
                            // Digits are drawn with one width, that of the widest.
                            let zeros = |c: char| if c.is_ascii_digit() { '0' } else { c };
                            plain(&shown.text().chars().map(zeros).collect::<String>()) * 1.04
                        } else {
                            plain(shown.text())
                        }
                    })
                    .fold(name, f32::max);
                widest.clamp(MIN_WIDTH, MAX_WIDTH.max(name))
            })
            .collect();
    }

    fn sorted(&self, name: &str) -> ColumnSort {
        match &self.sort {
            Some(s) if s.column == name && s.descending => ColumnSort::Descending,
            Some(s) if s.column == name => ColumnSort::Ascending,
            _ => ColumnSort::Default,
        }
    }

    fn can_sort(&self, f: &Head) -> bool {
        self.sortable && f.orderable
    }

    /// Ascending, then descending, then as the key says.
    fn next_sort(&self, name: &str) -> Option<Sort> {
        let sort = |descending| {
            Some(Sort {
                column: name.to_string(),
                descending,
            })
        };
        match self.sorted(name) {
            ColumnSort::Default => sort(false),
            ColumnSort::Ascending => sort(true),
            ColumnSort::Descending => None,
        }
    }

    fn item(&self, label: impl Into<SharedString>, icon: IconName, ask: Ask) -> PopupMenuItem {
        let on = self.ask.clone();
        PopupMenuItem::new(label)
            .icon(icon)
            .on_click(move |_, window, cx| on(ask.clone(), window, cx))
    }

    fn header_items(&self, place: usize, menu: PopupMenu) -> PopupMenu {
        self.header_parts(place)
            .into_iter()
            .fold(menu, |menu, part| match part {
                None => menu.separator(),
                Some((label, icon, ask)) => menu.item(self.item(label, icon, ask)),
            })
    }

    /// The rows a copy is about: the selected ones when this is one of them.
    fn rows_for(&self, row: usize, selected: &[usize]) -> Vec<usize> {
        if selected.contains(&row) {
            selected.to_vec()
        } else {
            vec![row]
        }
    }

    fn cell_items(
        &self,
        row: usize,
        col: Option<usize>,
        selected: &[usize],
        menu: PopupMenu,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let mut menu = menu;
        let cell = col.and_then(|c| {
            let (place, _, v) = self.value(row, c)?;
            Some((place, self.data.fields.get(place)?, v))
        });
        if let Some((place, f, v)) = cell {
            if let Some(s) = &self.data.source {
                let filter = |op, value: String| {
                    Ask::Out(GridEvent::Filter(Filter {
                        column: f.name.clone(),
                        path: vec![],
                        op,
                        value,
                        on: true,
                    }))
                };
                let comparable = ops_for(&f.kind, false).contains(&Op::Is);
                if v.is_null() {
                    menu = menu
                        .item(self.item(
                            "Only rows with NULL here",
                            IconName::ListFilter,
                            filter(Op::Null, String::new()),
                        ))
                        .item(self.item(
                            "Hide rows with NULL here",
                            IconName::ListX,
                            filter(Op::NotNull, String::new()),
                        ));
                } else if comparable {
                    menu = menu
                        .item(self.item(
                            "Only rows with this value",
                            IconName::ListFilter,
                            filter(Op::Is, plain(&f.kind, v)),
                        ))
                        .item(self.item(
                            "Hide rows with this value",
                            IconName::ListX,
                            filter(Op::IsNot, plain(&f.kind, v)),
                        ));
                }
                if let Some((table, filters)) = self.points_at(row, &f.name) {
                    menu = menu.item(self.item(
                        format!("Open the row in {table}"),
                        IconName::Link,
                        Ask::Out(GridEvent::OpenRow { table, filters }),
                    ));
                }
                let wanted = match v {
                    Value::Null => Some(format!("{} IS NULL", quote_part(&f.name))),
                    v if comparable => Some(format!("{} = {}", quote_part(&f.name), literal(&f.kind, v))),
                    _ => self.key_of(row),
                };
                if let Some(w) = wanted {
                    let sql = format!("SELECT *\nFROM {}\nWHERE {w}\nLIMIT 100", quote_name(&s.table.name));
                    menu = menu.item(self.item(
                        "Query from here in a new tab",
                        IconName::SquareTerminal,
                        Ask::Out(GridEvent::Query(sql)),
                    ));
                }
                menu = menu.separator();
            }
            menu = menu
                .item(
                    self.item(
                        "Copy the value",
                        IconName::Copy,
                        Ask::Copy(CopyAs::Value(f.name.clone(), self.text_of(place, v))),
                    )
                    .action(Box::new(CopyCell)),
                )
                .item(self.item(
                    "Copy the value as SQL",
                    IconName::Copy,
                    Ask::Copy(CopyAs::Value(f.name.clone(), literal(&f.kind, v))),
                ));
            let (view, on) = (self.header_parts(place), self.ask.clone());
            menu = menu.submenu(format!("Column {}", f.name), window, cx, move |m, _, _| {
                view.iter().fold(m, |m, line| match line {
                    None => m.separator(),
                    Some((label, icon, ask)) => {
                        let (on, ask) = (on.clone(), ask.clone());
                        m.item(
                            PopupMenuItem::new(label.clone())
                                .icon(*icon)
                                .on_click(move |_, w, cx| on(ask.clone(), w, cx)),
                        )
                    }
                })
            });
        }
        self.row_items(row, col, selected, menu)
    }

    fn row_items(&self, row: usize, col: Option<usize>, selected: &[usize], menu: PopupMenu) -> PopupMenu {
        let rows = self.rows_for(row, selected);
        let mut menu = menu;
        let what = match rows.len() {
            1 => "row".to_string(),
            n => format!("{n} rows"),
        };
        menu = menu.separator().item(
            self.item("Show every value of the row", IconName::PanelRight, Ask::Panel(row))
                .action(Box::new(ToggleRow)),
        );
        for (label, format) in [
            ("text", Format::Text),
            ("JSON", Format::Json),
            ("CSV", Format::Csv),
            ("INSERT", Format::Insert),
        ] {
            let item = self.item(
                format!("Copy the {what} as {label}"),
                IconName::Copy,
                Ask::Copy(CopyAs::Rows(rows.clone(), format)),
            );
            menu = menu.item(item.when(format == Format::Json, |i| i.action(Box::new(CopyRowJson))));
        }
        if let Some(statements) = self.row_statements(row, col) {
            menu = menu.separator();
            for (label, icon, sql) in statements {
                menu = menu.item(self.item(label, icon, Ask::Out(GridEvent::Query(sql))));
            }
        }
        menu
    }

    pub fn sortable(&self) -> Vec<String> {
        let shown = self.shown.iter().filter_map(|p| self.data.column(*p));
        shown.filter(|f| self.can_sort(f)).map(|f| f.name.to_string()).collect()
    }

    /// The commands of a column, with None for a line between them. The menu of a cell has them
    /// too, because the keyboard cannot reach a header.
    fn header_parts(&self, place: usize) -> Vec<Option<(SharedString, IconName, Ask)>> {
        let (Some(f), Some(head)) = (self.data.fields.get(place), self.data.column(place)) else {
            return vec![];
        };
        let name = f.name.clone();
        let out = |label: &'static str, icon, event| Some((label.into(), icon, Ask::Out(event)));
        let mut parts = vec![];
        if self.can_sort(&head) {
            let sorted = self.sorted(&name);
            let sort = |descending| {
                GridEvent::Sort(Some(Sort {
                    column: name.clone(),
                    descending,
                }))
            };
            if sorted != ColumnSort::Ascending {
                parts.push(out("Sort ascending", IconName::ArrowUp, sort(false)));
            }
            if sorted != ColumnSort::Descending {
                parts.push(out("Sort descending", IconName::ArrowDown, sort(true)));
            }
            if sorted != ColumnSort::Default {
                parts.push(out("Stop sorting", IconName::X, GridEvent::Sort(None)));
            }
            parts.push(None);
        }
        if let Some(s) = &self.data.source {
            let edit = GridEvent::EditFilter { column: name.clone() };
            parts.push(out("Filter on this column…", IconName::ListFilter, edit));
            let quoted = quote_part(&name);
            // Values that cannot be compared are counted as their text.
            let by = match &f.kind {
                Type::Json | Type::Array(_) | Type::Struct(_) => format!("TO_JSON_STRING({quoted})"),
                _ => quoted.clone(),
            };
            if !matches!(f.kind, Type::Proto(_)) {
                let sql = format!(
                    "SELECT {by} AS {quoted}, COUNT(*) AS n\nFROM {}\nGROUP BY 1\nORDER BY n DESC\nLIMIT 100",
                    quote_name(&s.table.name)
                );
                parts.push(out(
                    "Count the distinct values in a new tab",
                    IconName::ChartColumn,
                    GridEvent::Query(sql),
                ));
            }
        }
        if matches!(f.kind, Type::Bytes | Type::Proto(_)) {
            let read = GridEvent::ReadAs(name.clone());
            parts.push(out("Read as a protobuf type…", IconName::Braces, read));
        }
        parts.push(None);
        let at = self.shown.iter().position(|p| *p == place).unwrap_or(0);
        if at > 0 {
            parts.push(Some(("Move left".into(), IconName::ArrowLeft, Ask::Move(at, at - 1))));
        }
        if at + 1 < self.shown.len() {
            parts.push(Some(("Move right".into(), IconName::ArrowRight, Ask::Move(at, at + 1))));
        }
        let copy = Ask::Copy(CopyAs::Text(name.clone()));
        parts.push(Some(("Copy the name".into(), IconName::Copy, copy)));
        if self.shown.len() > 1 {
            parts.push(Some(("Hide this column".into(), IconName::EyeOff, Ask::Hide(name))));
        }
        parts
    }

    fn key_of(&self, row: usize) -> Option<String> {
        key_condition(&self.data.source.as_ref()?.table, &self.names(), self.rows.get(row)?)
    }

    /// The row as statements that change it. They only fill a query tab.
    /// An UPDATE sets only the column that was pointed at, so that it writes over nothing else.
    fn row_statements(&self, row: usize, col: Option<usize>) -> Option<Vec<(SharedString, IconName, String)>> {
        let table = &self.data.source.as_ref()?.table;
        let (key, values) = (self.key_of(row)?, self.rows.get(row)?);
        let name = quote_name(&table.name);
        let writable = |f: &Field| table.column(&f.name).is_some_and(|c| c.generated.is_none());
        let settable = |f: &Field| writable(f) && !table.key.iter().any(|k| k.column == f.name);
        let pointed = col.and_then(|c| self.data.fields.get(self.field(c)?.0));
        let one = pointed.filter(|f| settable(f)).map(|f| f.name.clone());
        let sets: Vec<String> = self
            .data
            .fields
            .iter()
            .zip(values)
            .filter(|(f, _)| match &one {
                Some(name) => f.name == *name,
                None => settable(f),
            })
            .map(|(f, v)| format!("{} = {}", quote_part(&f.name), literal(&f.kind, v)))
            .collect();
        let (columns, row): (Vec<_>, Vec<_>) = self
            .data
            .fields
            .iter()
            .zip(values)
            .filter(|(f, _)| writable(f))
            .map(|(f, v)| ((f.name.clone(), f.kind.clone()), v.clone()))
            .unzip();
        let mut out = vec![];
        if !sets.is_empty() {
            let sql = format!("UPDATE {name}\nSET {}\nWHERE {key}", sets.join(",\n    "));
            let label = match &one {
                Some(name) => format!("Write an UPDATE of {name} in this row"),
                None => "Write an UPDATE of this row".into(),
            };
            out.push((label.into(), IconName::Pencil, sql));
        }
        let insert = cloud_core::spanner::export::insert(&table.name, &columns, &row);
        out.push(("Write an INSERT like this row".into(), IconName::CopyPlus, insert));
        let delete = format!("DELETE FROM {name}\nWHERE {key}");
        out.push(("Write a DELETE of this row".into(), IconName::Trash, delete));
        Some(out)
    }

    /// The row a foreign key of this column points at.
    pub fn points_at(&self, row: usize, column: &str) -> Option<(String, Vec<Filter>)> {
        let s = self.data.source.as_ref()?;
        let key = s.schema.points_to(&s.table.name, column)?;
        let values = self.rows.get(row)?;
        let mut filters = vec![];
        for (from, to) in key.columns.iter().zip(&key.to_columns) {
            let place = self.place_of(from)?;
            let v = values.get(place).filter(|v| !v.is_null())?;
            filters.push(Filter {
                column: to.clone(),
                path: vec![],
                op: Op::Is,
                value: plain(&self.data.fields[place].kind, v),
                on: true,
            });
        }
        Some((key.to.clone(), filters))
    }

    /// A copied NULL is empty, as in a spreadsheet; "as SQL" and "as JSON" tell it apart.
    fn text_of(&self, place: usize, v: &Value) -> String {
        match v {
            Value::Null => String::new(),
            v => self.data.text(place, v),
        }
    }

    /// A column whose values are not to be kept, if the rows have one.
    fn secret_column(&self) -> String {
        let secret = |n: &String| cloud_core::copies::is_secret_name(n);
        self.names().into_iter().find(secret).unwrap_or_default()
    }

    pub fn written(&self, rows: &[usize], format: Format) -> String {
        let rows: Vec<&[Value]> = rows
            .iter()
            .filter_map(|r| self.rows.get(*r).map(Vec::as_slice))
            .collect();
        self.data.written(&rows, &self.shown, format)
    }
}

impl Cells {
    /// Of the widest row number.
    fn digits(&self) -> usize {
        self.rows.len().max(100).to_string().len()
    }

    /// The key stays in view while the rest scrolls, when it comes first and leaves room.
    fn is_pinned(&self, col: usize) -> bool {
        const MOST: f32 = 24.;
        let mut width = 0.;
        (1..=col).all(|c| {
            let Some((place, f)) = self.field(c) else { return false };
            width += self.width_of(place, f.name);
            width <= MOST && f.key
        })
    }

    fn width_of(&self, place: usize, name: &str) -> f32 {
        let fitting = self.fitting.get(place).copied().unwrap_or(10.);
        self.chosen.get(name).copied().unwrap_or(fitting)
    }
}

impl Cells {
    /// Selects the row. With Shift everything up to it, and with Command one more or one less.
    fn render_number(&self, row: usize, cx: &mut Context<TableState<Self>>) -> impl IntoElement + use<> {
        let selected = self.selected_rows.contains(&row);
        let table = cx.entity();
        let number = div()
            .text_small()
            .font_features(ui::tabular())
            .text_color(cx.theme().muted_foreground)
            .child((row + 1).to_string());
        div()
            .id(("row-number", row))
            .test_support()
            .aria_label(format!("Row {}", row + 1))
            .size_full()
            .child(
                Tick::new(row, format!("Select row {}", row + 1), number)
                    .group(ROW)
                    .selected(selected, self.selected_rows.len() > 1)
                    .on_click(move |window, cx| {
                        let mut keys = window.modifiers();
                        keys.platform = !keys.shift;
                        table.update(cx, |t, cx| pick(t, row, keys, cx))
                    }),
            )
            .on_click(cx.listener(move |t, e: &ClickEvent, _, cx| {
                cx.stop_propagation();
                pick(t, row, e.modifiers(), cx)
            }))
    }
}

fn pick(t: &mut TableState<Cells>, row: usize, keys: Modifiers, cx: &mut Context<TableState<Cells>>) {
    let old = t.selected_rows(cx);
    let from = t.selected_cell().map(|c| c.0).or(old.first().copied());
    let rows: Vec<usize> = match from {
        Some(from) if keys.shift && row >= from => (from..=row).collect(),
        Some(from) if keys.shift => (row..=from).rev().collect(),
        _ if keys.platform && old.contains(&row) => old.into_iter().filter(|r| *r != row).collect(),
        _ if keys.platform => old.into_iter().chain([row]).collect(),
        _ => vec![row],
    };
    t.set_selected_rows(rows, cx);
}

impl TableDelegate for Cells {
    fn render_tr(&mut self, row: usize, _: &mut Window, _: &mut Context<TableState<Self>>) -> Stateful<Div> {
        div().id(("row", row)).group(ROW)
    }

    fn columns_count(&self, _: &App) -> usize {
        self.shown.len() + 1
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col: usize, _: &App) -> Column {
        let flat = Edges::all(px(0.));
        let Some((place, f)) = self.field(col) else {
            let digits = self.digits() as f32;
            return Column::new("row-number", "Row")
                .width(self.rem * (digits * 0.55 + 1.))
                .paddings(flat)
                .fixed_left()
                .resizable(false)
                .movable(false)
                .selectable(false);
        };
        let width = self.width_of(place, f.name);
        Column::new(f.name.to_string(), f.name.to_string())
            .width(self.rem * width)
            .min_width(self.rem * MIN_WIDTH)
            .paddings(flat)
            .when(f.number, Column::text_right)
            .when(self.is_pinned(col), Column::fixed_left)
            .map(|c| match self.can_sort(&f) {
                true => c.sort(self.sorted(f.name)),
                false => c,
            })
    }

    fn perform_sort(&mut self, col: usize, _: ColumnSort, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        if let Some((_, f)) = self.field(col) {
            let next = self.next_sort(f.name);
            (self.ask.clone())(Ask::Out(GridEvent::Sort(next)), window, cx);
        }
    }

    fn fit_column(&mut self, col: usize, _: &mut Window, _: &mut Context<TableState<Self>>) -> Option<Pixels> {
        let (place, _) = self.field(col)?;
        Some(self.rem * self.fitting.get(place).copied()?)
    }

    fn render_th(&mut self, col: usize, _: &mut Window, cx: &mut Context<TableState<Self>>) -> impl IntoElement {
        let theme = cx.theme();
        let Some((place, f)) = self.field(col) else {
            return div().id("header-row-number").into_any_element();
        };
        let name = f.name.to_string();
        let (is_key, number) = (f.key, f.number);
        let sorts = self.can_sort(&f);
        let (ask, next) = (self.ask.clone(), self.next_sort(&name));
        let grid = cx.entity().downgrade();
        h_flex()
            .id(ui::id(format!("header-{name}")))
            .test_support()
            .size_full()
            .min_w_0()
            .px(space::SM)
            .gap(space::XS)
            .when(number, |h| h.justify_end())
            .when(is_key, |h| {
                h.child(
                    Icon::new(IconName::KeyRound)
                        .xsmall()
                        .text_color(theme.muted_foreground),
                )
            })
            .child(match name.is_empty() {
                // Such as COUNT(*) without AS.
                true => div().text_color(theme.muted_foreground).child("no name"),
                false => div().min_w_0().truncate().child(name),
            })
            .when(sorts, |h| {
                h.cursor_pointer()
                    .on_click(move |_, window, cx| ask(Ask::Out(GridEvent::Sort(next.clone())), window, cx))
            })
            .context_menu(move |menu, _, cx| match grid.upgrade() {
                Some(g) => g.read(cx).delegate().header_items(place, menu),
                None => menu,
            })
            .into_any_element()
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        if col == NUMBER {
            return self.render_number(row, cx).into_any_element();
        }
        let base = h_flex().size_full().min_w_0().px(space::SM);
        let Some((place, f, v)) = self.value(row, col) else {
            return base.into_any_element();
        };
        let (number, code) = (f.number, f.code);
        let selected = self.selected_cell == Some((row, col));
        let at = self.selected_at.clone();
        let shown = self.data.show(place, v);
        base.when(number, |c| c.justify_end().font_features(ui::tabular()))
            .when(selected, |c| {
                c.child(canvas(move |b, _, _| at.set(b), |_, _, _, _| {}).absolute().size_full())
            })
            .child(div().min_w_0().truncate().map(|c| {
                match shown {
                    Shown::Null | Shown::Empty => c
                        .italic()
                        .text_small()
                        .text_color(roles(cx).quiet)
                        .child(shown.text().to_string()),
                    Shown::Text(t) => c.when(code, |c| c.text_code(cx)).child(t),
                }
            }))
            .into_any_element()
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        let (place, _, v) = self.value(row, col)?;
        Some(match self.data.show(place, v) {
            Shown::Null => "NULL".into(),
            Shown::Empty => "empty text".into(),
            Shown::Text(t) if t == "NULL" => "the text NULL".into(),
            Shown::Text(t) => t.into(),
        })
    }

    fn cell_text(&self, row: usize, col: usize, _: &App) -> String {
        self.value(row, col)
            .map(|(place, _, v)| self.text_of(place, v))
            .unwrap_or_default()
    }

    fn move_column(&mut self, from: usize, to: usize, _: &mut Window, _: &mut Context<TableState<Self>>) {
        if from > 0 && to > 0 && from <= self.shown.len() && to <= self.shown.len() {
            let place = self.shown.remove(from - 1);
            self.shown.insert(to - 1, place);
        }
    }

    fn context_menu(
        &mut self,
        row: usize,
        menu: PopupMenu,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        // Opened with the keyboard while whole rows are selected. Cells have a menu of their own.
        let _ = (window, cx);
        self.row_items(row, None, &self.selected_rows, menu)
    }

    fn row_key(&self, row: usize, _: &App) -> Option<SelectionKey> {
        self.ids.get(row).map(|id| (*id).into())
    }

    fn has_more(&self, _: &App) -> bool {
        self.more
    }

    fn load_more_threshold(&self) -> usize {
        40
    }

    fn load_more(&mut self, window: &mut Window, cx: &mut Context<TableState<Self>>) {
        (self.ask.clone())(Ask::Out(GridEvent::More), window, cx);
    }

    fn render_empty(&mut self, _: &mut Window, _: &mut Context<TableState<Self>>) -> impl IntoElement {
        // The tab around the grid says why there is nothing.
        div()
    }
}

struct Menu {
    view: Entity<PopupMenu>,
    at: Point<Pixels>,
    _closed: Subscription,
}

pub struct Grid {
    common: Common,
    /// Under which name the choice of columns is remembered. Results of a query are not.
    remembered: Option<String>,
    columns: Columns,
    table: Entity<TableState<Cells>>,
    panel: Entity<RowPanel>,
    panel_open: bool,
    split: Split,
    menu: Option<Menu>,
    rem: Pixels,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<GridEvent> for Grid {}

impl Grid {
    pub fn new(
        common: Common,
        remembered: Option<String>,
        sortable: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = cx.weak_entity();
        // Asked from inside the table, which is busy then.
        let ask: OnAsk = Rc::new(move |what, window, cx| {
            let view = view.clone();
            window.defer(cx, move |window, cx| {
                view.update(cx, |this, cx| this.on_ask(what, window, cx)).ok();
            });
        });
        let columns = remembered
            .as_ref()
            .and_then(|k| common.prefs.read(cx).columns.get(k).cloned())
            .unwrap_or_default();
        let cells = Cells {
            data: TableData::new(zone(&common, cx)),
            rows: vec![],
            shown: vec![],
            sort: None,
            sortable,
            sort_held: false,
            arrived: vec![],
            ids: vec![],
            more: false,
            chosen: HashMap::new(),
            fitting: vec![],
            rem: window.rem_size(),
            selected_cell: None,
            selected_rows: vec![],
            selected_at: Rc::default(),
            ask,
        };
        let table = cx.new(|cx| {
            TableState::new(cells, window, cx)
                .cell_selectable(true)
                .row_header(false)
                .multiple(true)
                .col_selectable(false)
                .loop_selection(false)
        });
        let panel = cx.new(|cx| RowPanel::new(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&table, window, Self::on_table),
            cx.subscribe_in(&panel, window, Self::on_panel),
            cx.observe(&table, |_: &mut Self, table, cx| {
                let t = table.read(cx);
                let (cell, rows) = (t.selected_cell(), t.selected_rows(cx));
                let d = t.delegate();
                if d.selected_cell != cell || d.selected_rows != rows {
                    table.update(cx, |t, _| {
                        t.delegate_mut().selected_cell = cell;
                        t.delegate_mut().selected_rows = rows;
                    });
                    // The toolbar around the rows says how many are selected.
                    cx.notify();
                }
            }),
            cx.observe(&common.prefs, |this, prefs, cx| {
                let zone = zone(&this.common, cx);
                let columns = this
                    .remembered
                    .as_ref()
                    .and_then(|k| prefs.read(cx).columns.get(k).cloned());
                let columns = columns.unwrap_or_else(|| match this.remembered {
                    Some(_) => Columns::default(),
                    None => this.columns.clone(),
                });
                if columns != this.columns || zone != this.table.read(cx).delegate().data.zone {
                    this.columns = columns;
                    this.table.update(cx, |t, _| t.delegate_mut().data.zone = zone);
                    this.arrange(cx);
                }
            }),
        ];
        Self {
            rem: window.rem_size(),
            common,
            remembered,
            columns,
            table,
            panel,
            panel_open: false,
            split: Split::right("grid-panes", cx),
            menu: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn cells<'a>(&self, cx: &'a App) -> &'a Cells {
        self.table.read(cx).delegate()
    }

    pub fn columns(&self) -> &Columns {
        &self.columns
    }

    pub fn len(&self, cx: &App) -> usize {
        self.cells(cx).rows.len()
    }

    pub fn set_source(&mut self, source: Option<Source>, cx: &mut Context<Self>) {
        self.table.update(cx, |t, _| t.delegate_mut().data.source = source);
    }

    pub fn set_types(&mut self, types: Types, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            t.delegate_mut().data.types = types;
            t.delegate_mut().fit(cx);
        });
        self.arrange(cx);
    }

    pub fn set_sort(&mut self, sort: Option<Sort>, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            t.delegate_mut().sort = sort;
            t.refresh(cx);
        });
    }

    /// Takes the place of what was there. The selection stays when the row is still there.
    pub fn show(&mut self, fields: Vec<(String, Type)>, rows: Vec<Vec<Value>>, more: bool, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            let cell = t.selected_cell();
            let d = t.delegate_mut();
            let same = d.data.set_fields(fields);
            let at = cell.and_then(|(row, col)| Some((*d.ids.get(row)?, col)));
            d.arrived = (0..rows.len()).collect();
            d.rows = rows;
            d.more = more;
            d.ids.clear();
            d.name_rows();
            if !same || d.fitting.is_empty() {
                d.fit(cx);
            }
            t.refresh(cx);
            follow(t, at, cx);
            // The same rows may stand in other places now, and who shows them has to hear that.
            cx.notify();
        });
        self.arrange(cx);
    }

    pub fn add(&mut self, rows: Vec<Vec<Value>>, more: bool, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            let d = t.delegate_mut();
            let (first, digits) = (d.rows.is_empty(), d.digits());
            let start = d.arrived.len();
            d.arrived.extend(start..start + rows.len());
            d.rows.extend(rows);
            d.name_rows();
            d.more = more;
            if !more && d.sort_held {
                d.order_held();
            }
            if first {
                d.fit(cx);
            }
            if first || digits != t.delegate().digits() {
                t.refresh(cx);
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Other rows come, or in another order: from the top, and nothing is selected.
    pub fn start_over(&mut self, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            t.clear_selection(cx);
            t.scroll_to_row(0, cx);
        });
    }

    /// Orders the rows that are held, for results that cannot be read again in another order.
    pub fn sort_held(&mut self, sort: Option<Sort>, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| {
            let cell = t.selected_cell();
            let d = t.delegate_mut();
            let at = cell.and_then(|(row, col)| Some((*d.ids.get(row)?, col)));
            d.sort = sort;
            d.order_held();
            t.refresh(cx);
            follow(t, at, cx);
            t.scroll_to_row(0, cx);
        });
        self.update_panel(cx);
        cx.notify();
    }

    /// Applies the user's choice of columns, and the types they are read as.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        let (columns, rem) = (self.columns.clone(), self.rem);
        self.table.update(cx, |t, cx| {
            let d = t.delegate_mut();
            d.data.read_as(&columns.read_as);
            let names = d.names();
            // By place, because a query can give two columns the same name.
            let mut left: Vec<Option<&String>> = names.iter().map(Some).collect();
            d.shown = columns
                .shown(&names)
                .iter()
                .filter_map(|c| {
                    let place = left.iter().position(|n| *n == Some(c))?;
                    left[place] = None;
                    Some(place)
                })
                .collect();
            d.chosen = columns.widths.iter().map(|(k, v)| (k.clone(), *v)).collect();
            d.rem = rem;
            t.refresh(cx);
        });
        self.update_panel(cx);
        cx.notify();
    }

    /// Changes how the columns are shown, and remembers it for a table.
    pub fn edit_columns(&mut self, edit: impl FnOnce(&mut Columns), cx: &mut Context<Self>) {
        let mut columns = self.columns.clone();
        edit(&mut columns);
        if columns == self.columns {
            return;
        }
        self.columns = columns.clone();
        self.arrange(cx);
        if let Some(key) = self.remembered.clone() {
            self.common.prefs.update(cx, |p, cx| {
                if columns.is_default() {
                    p.columns.remove(&key);
                } else {
                    p.columns.insert(key, columns);
                }
                cx.notify();
            });
        }
    }

    /// The row that is looked at: that of the selected cell, or the last selected one.
    fn current(&self, cx: &App) -> Option<usize> {
        let t = self.table.read(cx);
        t.selected_cell().map(|c| c.0).or(t.selected_row())
    }

    fn update_panel(&mut self, cx: &mut Context<Self>) {
        if !self.panel_open {
            return;
        }
        let row = self.current(cx);
        let cells = self.table.read(cx).delegate();
        let values = row.and_then(|r| cells.rows.get(r).cloned());
        let content = match (row, values) {
            (Some(row), Some(values)) => Some(super::row_panel::Content {
                row,
                links: cells
                    .data
                    .fields
                    .iter()
                    .map(|f| cells.points_at(row, &f.name).map(|p| p.0))
                    .collect(),
                fields: cells.data.fields.clone(),
                values,
                types: cells.data.types.clone(),
                zone: cells.data.zone,
                filters: cells.data.source.is_some(),
            }),
            _ => None,
        };
        self.panel.update(cx, |p, cx| p.show(content, cx));
    }

    fn on_table(
        &mut self,
        _: &Entity<TableState<Cells>>,
        event: &TableEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TableEvent::SelectCell(..) | TableEvent::SelectRow(_) | TableEvent::ClearSelection => self.update_panel(cx),
            TableEvent::DoubleClickedCell(..) => self.open_panel(window, cx),
            TableEvent::RightClickedCell(row, col) => {
                let at = window.mouse_position();
                let (row, col) = (*row, *col);
                let selected = self.table.read(cx).selected_rows(cx);
                let inside = selected.len() > 1 && selected.contains(&row);
                if col != NUMBER && !inside {
                    self.table.update(cx, |t, cx| t.set_selected_cell(row, col, cx));
                }
                self.open_menu(row, (col != NUMBER).then_some(col), at, window, cx);
            }
            TableEvent::ColumnWidthsChanged(widths) => {
                let cells = self.cells(cx);
                let changed: Vec<(String, f32)> = widths
                    .iter()
                    .enumerate()
                    .filter_map(|(i, w)| {
                        let (_, f) = cells.field(i)?;
                        let (rems, old) = (*w / cells.rem, cells.column(i, cx).width / cells.rem);
                        ((rems - old).abs() > 0.05).then(|| (f.name.to_string(), rems))
                    })
                    .collect();
                self.edit_columns(|c| c.widths.extend(changed), cx);
            }
            TableEvent::MoveColumn(..) => self.keep_order(cx),
            _ => {}
        }
    }

    /// Remembers the order that the columns have now, the hidden ones last.
    fn keep_order(&mut self, cx: &mut Context<Self>) {
        let order = self.choices(cx).into_iter().map(|c| c.0).collect();
        self.edit_columns(|c| c.order = order, cx);
    }

    fn on_panel(&mut self, _: &Entity<RowPanel>, event: &PanelEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            PanelEvent::Close => {
                self.panel_open = false;
                self.focus_handle(cx).focus(window, cx);
                cx.notify();
            }
            PanelEvent::Step(by) => {
                if let Some(row) = self.current(cx) {
                    self.go_to(row.saturating_add_signed(*by), cx);
                }
            }
            PanelEvent::Filter(f) => cx.emit(GridEvent::Filter(f.clone())),
            PanelEvent::Open(column) => {
                if let Some((table, filters)) = self.current(cx).and_then(|r| self.cells(cx).points_at(r, column)) {
                    cx.emit(GridEvent::OpenRow { table, filters });
                }
            }
        }
    }

    fn on_ask(&mut self, what: Ask, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            Ask::Out(e) => cx.emit(e),
            Ask::Hide(name) => self.edit_columns(|c| c.hidden.push(name), cx),
            Ask::Move(from, to) => {
                self.table.update(cx, |t, _| {
                    let shown = &mut t.delegate_mut().shown;
                    let place = shown.remove(from);
                    shown.insert(to, place);
                });
                self.keep_order(cx);
            }
            Ask::Copy(CopyAs::Text(t)) => ui::copy("Value", t, cx),
            Ask::Copy(CopyAs::Value(column, t)) => ui::copy_field("Value", &column, t, cx),
            Ask::Copy(CopyAs::Rows(rows, format)) => {
                let n = rows.len();
                let (column, text) = (self.cells(cx).secret_column(), self.cells(cx).written(&rows, format));
                ui::copy_field("Rows", &column, text, cx);
                let text = format!("Copied {} as {}", plural(n as i128, "row", "rows"), format.label());
                notice::done(text, window, cx);
            }
            Ask::Panel(row) => {
                self.table.update(cx, |t, cx| {
                    let col = t.selected_cell().map_or(1, |c| c.1);
                    t.set_selected_cell(row, col, cx)
                });
                self.open_panel(window, cx);
            }
        }
    }

    fn open_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panel_open = true;
        self.update_panel(cx);
        let place = self
            .table
            .read(cx)
            .selected_cell()
            .and_then(|(_, col)| Some(self.cells(cx).field(col)?.0));
        if let Some(place) = place {
            self.panel.update(cx, |p, cx| p.reveal(place, cx));
        }
        if let Some((_, col)) = self.table.read(cx).selected_cell() {
            // Once the grid has its new, smaller width.
            let table = self.table.downgrade();
            window.on_next_frame(move |_, cx| {
                table.update(cx, |t, cx| t.scroll_to_col(col, cx)).ok();
            });
        }
        cx.notify();
    }

    /// True when there was something to close.
    pub fn close_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.panel_open {
            return false;
        }
        self.panel_open = false;
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
        true
    }

    fn toggle_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_panel(window, cx) {
            return;
        }
        if self.current(cx).is_none() && self.len(cx) > 0 {
            self.table.update(cx, |t, cx| t.set_selected_cell(0, 1, cx));
        }
        self.open_panel(window, cx);
    }

    fn open_menu(
        &mut self,
        row: usize,
        col: Option<usize>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = self.table.read(cx).selected_rows(cx);
        let focus = self.focus_handle(cx);
        let back = focus.clone();
        let view = self.table.update(cx, |t, cx| {
            let cells = t.delegate();
            PopupMenu::build(window, cx, |menu, window, cx| {
                cells.cell_items(row, col, &selected, menu.action_context(back), window, cx)
            })
        });
        let closed = cx.subscribe_in(&view, window, move |this, _, _: &DismissEvent, window, cx| {
            this.menu = None;
            focus.focus(window, cx);
            cx.notify();
        });
        view.focus_handle(cx).focus(window, cx);
        self.menu = Some(Menu {
            view,
            at,
            _closed: closed,
        });
        cx.notify();
    }

    fn keyboard_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cell = self.table.read(cx).selected_cell();
        let Some(row) = self.current(cx) else {
            if self.len(cx) > 0 {
                // The menu of the first cell, once its place is known.
                self.table.update(cx, |t, cx| t.set_selected_cell(0, 1, cx));
                let view = cx.weak_entity();
                window.on_next_frame(move |window, _| {
                    window.on_next_frame(move |window, cx| {
                        view.update(cx, |this, cx| this.keyboard_menu(window, cx)).ok();
                    });
                });
            }
            return;
        };
        let b = self.cells(cx).selected_at.get();
        let at = match cell {
            Some(_) => Point::new(b.left(), b.bottom()),
            None => window.mouse_position(),
        };
        self.open_menu(row, cell.map(|c| c.1), at, window, cx);
    }

    fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.table.read(cx);
        if let Some((row, col)) = t.selected_cell() {
            let text = t.delegate().cell_text(row, col, cx);
            let column = t.delegate().value(row, col).map(|(_, f, _)| f.name.to_string());
            ui::copy_field("Value", &column.unwrap_or_default(), text, cx);
        } else {
            let rows = t.selected_rows(cx);
            if !rows.is_empty() {
                self.on_ask(Ask::Copy(CopyAs::Rows(rows, Format::Csv)), window, cx);
            }
        }
    }

    fn copy_json(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.table.read(cx).selected_rows(cx);
        let Some(row) = self.current(cx) else { return };
        let rows = self.cells(cx).rows_for(row, &selected);
        if let [row] = rows[..] {
            // One row is one object, not a list of one.
            let text = self.cells(cx).written(&[row], Format::JsonLines);
            let object = serde_json::from_str::<Value>(&text).ok();
            let pretty = object
                .and_then(|o| serde_json::to_string_pretty(&o).ok())
                .unwrap_or(text);
            let column = self.cells(cx).secret_column();
            ui::copy_field("Row as JSON", &column, pretty, cx);
            notice::done("Copied the row as JSON", window, cx);
        } else {
            self.on_ask(Ask::Copy(CopyAs::Rows(rows, Format::Json)), window, cx);
        }
    }

    fn go_to(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(last) = self.len(cx).checked_sub(1) else {
            return;
        };
        let row = row.min(last);
        self.table.update(cx, |t, cx| {
            let col = t.selected_cell().map_or(1, |c| c.1);
            t.set_selected_cell(row, col, cx);
            t.scroll_to_row(row, cx);
        });
    }

    /// The first arrow key chooses a cell, in the selected row if there is one.
    fn pick_cell(&mut self, cx: &mut Context<Self>) {
        if self.table.read(cx).selected_cell().is_some() || self.len(cx) == 0 {
            cx.propagate();
            return;
        }
        let row = self.current(cx).unwrap_or(0);
        self.table.update(cx, |t, cx| t.set_selected_cell(row, 1, cx));
    }

    /// The keyboard comes here from somewhere else, with a cell to start from.
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle(cx).focus(window, cx);
        if self.current(cx).is_none() && self.len(cx) > 0 {
            self.table.update(cx, |t, cx| t.set_selected_cell(0, 1, cx));
        }
    }

    /// How far down the work is: the selected row or the last one in view.
    pub fn reach(&self, cx: &App) -> usize {
        let seen = self.table.read(cx).visible_range().rows().end;
        self.current(cx).map_or(seen, |r| seen.max(r + 1))
    }

    /// The selected rows from top to bottom, when there are several.
    pub fn several(&self, cx: &App) -> Option<Vec<usize>> {
        let mut rows = self.cells(cx).selected_rows.clone();
        rows.sort_unstable();
        (rows.len() > 1).then_some(rows)
    }

    pub fn let_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.table.update(cx, |t, cx| t.clear_selection(cx));
        self.focus_handle(cx).focus(window, cx);
    }

    pub fn copy_rows(&mut self, rows: Vec<usize>, format: Format, window: &mut Window, cx: &mut Context<Self>) {
        self.on_ask(Ask::Copy(CopyAs::Rows(rows, format)), window, cx);
    }

    fn select_row(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self.current(cx) {
            self.table.update(cx, |t, cx| t.set_selected_rows([row], cx));
        }
    }

    /// The columns by name, with whether each is shown.
    pub fn choices(&self, cx: &App) -> Vec<(String, bool)> {
        let cells = self.cells(cx);
        let shown = cells.shown.iter().map(|p| (cells.name_of(*p), true));
        let hidden = (0..cells.data.columns()).filter(|p| !cells.shown.contains(p));
        shown.chain(hidden.map(|p| (cells.name_of(p), false))).collect()
    }
}

/// The selected cell goes with its row. Without the row nothing is selected.
fn follow(t: &mut TableState<Cells>, at: Option<(u64, usize)>, cx: &mut Context<TableState<Cells>>) {
    let Some((id, col)) = at else { return };
    match t.delegate().ids.iter().position(|i| *i == id) {
        Some(row) if t.selected_cell() == Some((row, col)) => {}
        Some(row) => t.set_selected_cell(row, col, cx),
        None => t.clear_selection(cx),
    }
}

pub fn zone(common: &Common, cx: &App) -> Zone {
    match common.prefs.read(cx).utc {
        true => Zone::UTC,
        false => Zone(ui::local_offset()),
    }
}

impl Focusable for Grid {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.table.focus_handle(cx)
    }
}

impl Render for Grid {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rem = window.rem_size();
        if rem != self.rem {
            self.rem = rem;
            self.arrange(cx);
        }
        let table = div()
            .id("grid")
            .key_context("Grid")
            .size_full()
            .text_body()
            .on_action(cx.listener(|this, _: &ToggleRow, window, cx| this.toggle_row(window, cx)))
            .on_action(cx.listener(|this, _: &CopyCell, window, cx| this.copy(window, cx)))
            .on_action(cx.listener(|this, _: &CopyRowJson, window, cx| this.copy_json(window, cx)))
            .on_action(cx.listener(|this, _: &SelectRow, _, cx| this.select_row(cx)))
            .on_action(cx.listener(|this, _: &PickCell, _, cx| this.pick_cell(cx)))
            .on_action(cx.listener(|this, _: &FirstRow, _, cx| this.go_to(0, cx)))
            .on_action(cx.listener(|this, _: &LastRow, _, cx| this.go_to(usize::MAX, cx)))
            .on_action(cx.listener(|this, _: &ShowContextMenu, window, cx| this.keyboard_menu(window, cx)))
            .child(table(&self.table, "Rows", window, cx));
        let menu = self.menu.as_ref().map(|m| ui::popup(m.at, m.view.clone()));
        let narrow = window.viewport_size().width / rem < 76.;
        div()
            .relative()
            .size_full()
            .min_h_0()
            .map(|area| match (self.panel_open, narrow) {
                (false, _) => area.child(table),
                (true, true) => area.child(table).child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .bottom_0()
                        .w(rems(PANEL))
                        .max_w_full()
                        .shadow_lg()
                        .border_l_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().background)
                        .occlude()
                        .child(self.panel.clone()),
                ),
                (true, false) => area.child(self.split.show(
                    Span {
                        first: PANEL,
                        range: 16.0..48.,
                        share: 0.5,
                        rest: 7.,
                    },
                    self.panel.clone(),
                    table,
                    window,
                    cx,
                )),
            })
            .children(menu)
    }
}

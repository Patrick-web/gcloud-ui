//! What the grid is told about the rows of a Spanner table or query.

use super::Common;
use super::grid::{Grid, zone};
use super::state::Columns;
use crate::ui::grid::{Arrangement, Data, Entry, Head, Identity};
use crate::ui::row_panel::part_text;
use cloud_core::cells::{Format, Line, Shown};
use cloud_core::spanner::cell::{Field, for_export, head, row_for_export};
use cloud_core::spanner::export::{self, Writer};
use cloud_core::spanner::filter::{Filter, Op, json_path, ops_for};
use cloud_core::spanner::page::key_condition;
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::schema::{Schema, Table};
use cloud_core::spanner::sql::{quote_name, quote_part};
use cloud_core::spanner::value::{Type, Zone, compare, literal, plain};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Context, Subscription};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Where the rows came from, when they are those of one table.
#[derive(Clone)]
pub struct Source {
    pub schema: Arc<Schema>,
    pub table: Arc<Table>,
}

/// What the menus of Spanner rows ask of the tab.
#[derive(Debug, Clone)]
pub enum TableAsk {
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

#[derive(Clone)]
pub struct TableData {
    pub fields: Vec<Field>,
    pub types: Types,
    pub zone: Zone,
    pub source: Option<Source>,
    common: Common,
    /// Under which name the choice of columns is remembered. Results of a query are not.
    remembered: Option<String>,
}

impl TableData {
    pub fn new(common: Common, remembered: Option<String>, cx: &App) -> Self {
        Self {
            fields: vec![],
            types: Types::default(),
            zone: zone(&common, cx),
            source: None,
            common,
            remembered,
        }
    }

    fn is_key(&self, name: &str) -> bool {
        let source = self.source.as_ref();
        source.is_some_and(|s| s.table.key.iter().any(|k| k.column == name))
    }

    fn place_of(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }

    /// The row a foreign key of this column points at.
    pub fn points_at(&self, row: &[Value], column: &str) -> Option<(String, Vec<Filter>)> {
        let s = self.source.as_ref()?;
        let key = s.schema.points_to(&s.table.name, column)?;
        let mut filters = vec![];
        for (from, to) in key.columns.iter().zip(&key.to_columns) {
            let place = self.place_of(from)?;
            let v = row.get(place).filter(|v| !v.is_null())?;
            filters.push(Filter {
                column: to.clone(),
                path: vec![],
                op: Op::Is,
                value: plain(&self.fields[place].kind, v),
                on: true,
            });
        }
        Some((key.to.clone(), filters))
    }

    fn key_of(&self, row: &[Value]) -> Option<String> {
        let names: Vec<String> = self.fields.iter().map(|f| f.name.clone()).collect();
        key_condition(&self.source.as_ref()?.table, &names, row)
    }

    /// The filter for rows with the same value as a line of the row panel.
    fn filter_of(&self, line: &Line, row: &[Value]) -> Option<Filter> {
        self.source.as_ref()?;
        let (field, value) = (self.fields.get(line.column)?, row.get(line.column)?);
        let filter = |op, value| Filter {
            column: field.name.clone(),
            path: line.path.clone(),
            op,
            value,
            on: true,
        };
        if line.path.is_empty() {
            return match value {
                Value::Null => Some(filter(Op::Null, String::new())),
                v => ops_for(&field.kind, false)
                    .contains(&Op::Is)
                    .then(|| filter(Op::Is, plain(&field.kind, v))),
            };
        }
        // The place in a list inside a message has no name in SQL.
        let listed = line.path.iter().any(|p| p.parse::<usize>().is_ok());
        let reachable = match field.kind {
            Type::Json => true,
            Type::Proto(_) => !listed,
            _ => false,
        };
        match &line.shown {
            _ if !reachable || line.parts.is_some() => None,
            Shown::Null => Some(filter(Op::Null, String::new())),
            _ => Some(filter(Op::Is, part_text(self, line, row)?)),
        }
    }
}

impl Arrangement for Columns {
    fn shown(&self, all: &[String]) -> Vec<String> {
        Columns::shown(self, all)
    }

    fn widths(&self) -> &BTreeMap<String, f32> {
        &self.widths
    }

    fn hide(&mut self, name: String) {
        self.hidden.push(name);
    }

    fn set_order(&mut self, names: Vec<String>) {
        self.order = names;
    }

    fn widen(&mut self, widths: Vec<(String, f32)>) {
        self.widths.extend(widths);
    }
}

impl Data for TableData {
    type Ask = TableAsk;
    type Heads = Vec<(String, Type)>;
    type Columns = Columns;

    fn set_columns(&mut self, columns: Vec<(String, Type)>) -> bool {
        let names = columns.iter().map(|c| &c.0);
        let same = self.fields.len() == columns.len() && names.zip(&self.fields).all(|(a, b)| *a == b.name);
        self.fields = columns.into_iter().map(|(n, k)| Field::new(n, k)).collect();
        same
    }

    fn line(&self, place: usize, value: &Value) -> (Line, Option<Value>) {
        head(place, &self.fields[place], value, &self.types, self.zone)
    }

    fn line_copies(&self, line: &Line, row: &[Value]) -> Vec<(&'static str, String)> {
        let (Some(field), Some(value)) = (self.fields.get(line.column), row.get(line.column)) else {
            return vec![];
        };
        if line.path.is_empty() {
            return vec![
                ("Copy the value as SQL", literal(&field.kind, value)),
                ("Copy the name", field.name.clone()),
            ];
        }
        let path = format!("{}{}", field.name, &json_path(&line.path)[1..]);
        vec![("Copy the path", path)]
    }

    /// Only rows with the same value here, when this place can be filtered on.
    fn line_entries(&self, line: &Line, row: &[Value]) -> Vec<Entry<TableAsk>> {
        let Some(filter) = self.filter_of(line, row) else {
            return vec![];
        };
        let label = match filter.op {
            Op::Null => "Only rows with NULL here",
            _ => "Only rows with this value",
        };
        vec![Entry::new(label, IconName::ListFilter, TableAsk::Filter(filter))]
    }

    fn link(&self, row: &[Value], place: usize) -> Option<(String, TableAsk)> {
        let (table, filters) = self.points_at(row, &self.fields.get(place)?.name)?;
        Some((table.clone(), TableAsk::OpenRow { table, filters }))
    }

    fn kept(&self, cx: &App) -> Option<Columns> {
        let key = self.remembered.as_ref()?;
        Some(self.common.prefs.read(cx).columns.get(key).cloned().unwrap_or_default())
    }

    fn keep(&self, columns: &Columns, cx: &mut App) {
        let Some(key) = self.remembered.clone() else { return };
        self.common.prefs.update(cx, |p, cx| {
            if columns.is_default() {
                p.columns.remove(&key);
            } else {
                p.columns.insert(key, columns.clone());
            }
            cx.notify();
        });
    }

    fn arrange(&mut self, columns: &Columns) {
        for f in &mut self.fields {
            f.read_as = columns.read_as.get(&f.name).cloned();
        }
    }

    fn refresh(&mut self, cx: &App) -> bool {
        let zone = zone(&self.common, cx);
        std::mem::replace(&mut self.zone, zone) != zone
    }

    fn watch(&self, cx: &mut Context<Grid>) -> Option<Subscription> {
        Some(cx.observe(&self.common.prefs, |grid, _, cx| grid.reconsider(cx)))
    }

    fn columns(&self) -> usize {
        self.fields.len()
    }

    fn column(&self, place: usize) -> Option<Head<'_>> {
        let f = self.fields.get(place)?;
        Some(Head {
            name: &f.name,
            number: f.kind.is_number(),
            // Values with a structure.
            code: matches!(
                f.reads(),
                Type::Json | Type::Bytes | Type::Proto(_) | Type::Array(_) | Type::Struct(_)
            ),
            orderable: f.kind.is_ordered(),
            key: self.is_key(&f.name),
            private: false,
        })
    }

    /// Rows of a table are known by their key. Those of a view only by all their values, and those
    /// of a query by when they arrived.
    fn identity(&self) -> Identity {
        let Some(source) = &self.source else {
            return Identity::Arrival;
        };
        let place = |k: &str| self.fields.iter().position(|f| f.name == k);
        let key: Option<Vec<usize>> = source.table.key.iter().map(|k| place(&k.column)).collect();
        match key.filter(|k| !k.is_empty()) {
            Some(key) => Identity::Key(key),
            None => Identity::Values,
        }
    }

    fn show(&self, place: usize, value: &Value) -> Shown {
        self.fields[place].show(value, &self.types, self.zone)
    }

    fn text(&self, place: usize, value: &Value) -> String {
        self.fields[place].plain(value, &self.types)
    }

    fn compare(&self, place: usize, a: &Value, b: &Value) -> Ordering {
        compare(&self.fields[place].kind, a, b)
    }

    fn written(&self, rows: &[&[Value]], shown: &[usize], format: Format) -> String {
        // As shown, except for statements, which need every column to be repeatable.
        let places: Vec<usize> = match format {
            Format::Insert => (0..self.fields.len())
                .filter(|p| {
                    let column = self.source.as_ref().and_then(|s| s.table.column(&self.fields[*p].name));
                    column.is_none_or(|c| c.generated.is_none())
                })
                .collect(),
            _ => shown.to_vec(),
        };
        let fields: Vec<Field> = places.iter().map(|p| self.fields[*p].clone()).collect();
        let rows: Vec<Vec<Value>> = rows
            .iter()
            .map(|r| {
                let r: Vec<Value> = places.iter().map(|p| r[*p].clone()).collect();
                row_for_export(&fields, &r, &self.types, format)
            })
            .collect();
        let rows: Vec<&[Value]> = rows.iter().map(Vec::as_slice).collect();
        let table = self.source.as_ref().map_or("table_name", |s| s.table.name.as_str());
        Writer::new(format, &for_export(&fields, format), table).all(&rows)
    }

    fn column_entries(&self, place: usize) -> Vec<Entry<TableAsk>> {
        let Some(f) = self.fields.get(place) else { return vec![] };
        let name = f.name.clone();
        let mut out = vec![];
        if let Some(s) = &self.source {
            let edit = TableAsk::EditFilter { column: name.clone() };
            out.push(Entry::new("Filter on this column…", IconName::ListFilter, edit));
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
                out.push(Entry::new(
                    "Count the distinct values in a new tab",
                    IconName::ChartColumn,
                    TableAsk::Query(sql),
                ));
            }
        }
        if matches!(f.kind, Type::Bytes | Type::Proto(_)) {
            let read = TableAsk::ReadAs(name);
            out.push(Entry::new("Read as a protobuf type…", IconName::Braces, read));
        }
        out
    }

    fn cell_entries(&self, place: usize, row: &[Value]) -> Vec<Entry<TableAsk>> {
        let (Some(s), Some(f), Some(v)) = (&self.source, self.fields.get(place), row.get(place)) else {
            return vec![];
        };
        let filter = |op, value: String| {
            TableAsk::Filter(Filter {
                column: f.name.clone(),
                path: vec![],
                op,
                value,
                on: true,
            })
        };
        let comparable = ops_for(&f.kind, false).contains(&Op::Is);
        let mut out = vec![];
        if v.is_null() {
            out.push(Entry::new(
                "Only rows with NULL here",
                IconName::ListFilter,
                filter(Op::Null, String::new()),
            ));
            out.push(Entry::new(
                "Hide rows with NULL here",
                IconName::ListX,
                filter(Op::NotNull, String::new()),
            ));
        } else if comparable {
            out.push(Entry::new(
                "Only rows with this value",
                IconName::ListFilter,
                filter(Op::Is, plain(&f.kind, v)),
            ));
            out.push(Entry::new(
                "Hide rows with this value",
                IconName::ListX,
                filter(Op::IsNot, plain(&f.kind, v)),
            ));
        }
        if let Some((table, filters)) = self.points_at(row, &f.name) {
            let label = format!("Open the row in {table}");
            out.push(Entry::new(label, IconName::Link, TableAsk::OpenRow { table, filters }));
        }
        let wanted = match v {
            Value::Null => Some(format!("{} IS NULL", quote_part(&f.name))),
            v if comparable => Some(format!("{} = {}", quote_part(&f.name), literal(&f.kind, v))),
            _ => self.key_of(row),
        };
        if let Some(w) = wanted {
            let sql = format!("SELECT *\nFROM {}\nWHERE {w}\nLIMIT 100", quote_name(&s.table.name));
            out.push(Entry::new(
                "Query from here in a new tab",
                IconName::SquareTerminal,
                TableAsk::Query(sql),
            ));
        }
        out
    }

    fn copies(&self, place: usize, value: &Value) -> Vec<(&'static str, String)> {
        vec![("Copy the value as SQL", literal(&self.fields[place].kind, value))]
    }

    /// The row as statements that change it. They only fill a query tab.
    /// An UPDATE sets only the column that was pointed at, so that it writes over nothing else.
    fn row_entries(&self, pointed: Option<usize>, values: &[Value]) -> Vec<Entry<TableAsk>> {
        let (Some(source), Some(key)) = (&self.source, self.key_of(values)) else {
            return vec![];
        };
        let table = &source.table;
        let name = quote_name(&table.name);
        let writable = |f: &Field| table.column(&f.name).is_some_and(|c| c.generated.is_none());
        let settable = |f: &Field| writable(f) && !table.key.iter().any(|k| k.column == f.name);
        let pointed = pointed.and_then(|p| self.fields.get(p));
        let one = pointed.filter(|f| settable(f)).map(|f| f.name.clone());
        let sets: Vec<String> = self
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
            out.push(Entry::new(label, IconName::Pencil, TableAsk::Query(sql)));
        }
        let insert = export::insert(&table.name, &columns, &row);
        out.push(Entry::new(
            "Write an INSERT like this row",
            IconName::CopyPlus,
            TableAsk::Query(insert),
        ));
        let delete = format!("DELETE FROM {name}\nWHERE {key}");
        out.push(Entry::new(
            "Write a DELETE of this row",
            IconName::Trash,
            TableAsk::Query(delete),
        ));
        out
    }
}

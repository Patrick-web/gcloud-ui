//! What the grid is told about the rows of a Spanner table or query.

use super::grid::{Data, Entry, Head, Identity};
use cloud_core::cells::{Format, Shown};
use cloud_core::spanner::cell::{Field, for_export, row_for_export};
use cloud_core::spanner::export::{self, Writer};
use cloud_core::spanner::filter::{Filter, Op, ops_for};
use cloud_core::spanner::page::key_condition;
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::schema::{Schema, Table};
use cloud_core::spanner::sql::{quote_name, quote_part};
use cloud_core::spanner::value::{Type, Zone, compare, literal, plain};
use gpui_kit::assets::IconName;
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
}

impl TableData {
    pub fn new(zone: Zone) -> Self {
        Self {
            fields: vec![],
            types: Types::default(),
            zone,
            source: None,
        }
    }

    /// True when the columns have the same names as before.
    pub fn set_fields(&mut self, fields: Vec<(String, Type)>) -> bool {
        let same = self.fields.len() == fields.len() && self.fields.iter().zip(&fields).all(|(a, b)| a.name == b.0);
        self.fields = fields.into_iter().map(|(n, k)| Field::new(n, k)).collect();
        same
    }

    /// The types that the user reads bytes columns as.
    pub fn read_as(&mut self, chosen: &BTreeMap<String, String>) {
        for f in &mut self.fields {
            f.read_as = chosen.get(&f.name).cloned();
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
}

impl Data for TableData {
    type Ask = TableAsk;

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

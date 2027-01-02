//! Rows of a table as the shared grid shows them.

use crate::ui::grid::{Chosen, Data, Entry, Grid, Head, Identity};
use cloud_core::bigquery::{Field, Mode, TableRef, insert, quoted_name};
use cloud_core::cells::{Format, Line, Shown};
use cloud_core::copies::is_secret_name;
use cloud_core::spanner::export::Writer;
use cloud_core::spanner::value::{Type, compare};
use gpui_kit::{App, Context, Subscription};
use serde_json::Value;
use std::cmp::Ordering;

#[derive(Default, Clone)]
pub struct Rows {
    pub table: TableRef,
    pub fields: Vec<Field>,
}

fn word(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

fn cell(value: &Value) -> Shown {
    match value {
        Value::Null => Shown::Null,
        Value::String(s) if s.is_empty() => Shown::Empty,
        v => Shown::Text(word(v)),
    }
}

fn kind_of(field: &Field) -> Type {
    if field.mode == Mode::Repeated || field.is_record() {
        return Type::Json;
    }
    match field.kind.as_str() {
        "INT64" => Type::Int64,
        "FLOAT64" => Type::Float64,
        "NUMERIC" | "BIGNUMERIC" => Type::Numeric,
        "BOOL" => Type::Bool,
        "TIMESTAMP" => Type::Timestamp,
        "DATE" => Type::Date,
        _ => Type::String,
    }
}

/// The columns that are written, with what each holds.
pub(super) fn columns(fields: &[Field], shown: &[usize]) -> Vec<(String, Type)> {
    let chosen = shown.iter().filter_map(|p| fields.get(*p));
    chosen.map(|f| (f.name.clone(), kind_of(f))).collect()
}

/// Whether the column, or anything inside it, is named like a secret.
fn secret(field: &Field) -> bool {
    is_secret_name(&field.name) || field.fields.iter().any(secret)
}

impl Data for Rows {
    type Ask = ();
    type Heads = Vec<Field>;
    type Columns = Chosen;

    fn set_columns(&mut self, fields: Vec<Field>) -> bool {
        let same = self.fields == fields;
        self.fields = fields;
        same
    }

    fn columns(&self) -> usize {
        self.fields.len()
    }

    fn column(&self, place: usize) -> Option<Head<'_>> {
        let field = self.fields.get(place)?;
        Some(Head {
            name: &field.name,
            number: field.is_number() && field.mode != Mode::Repeated,
            code: false,
            orderable: !field.is_record() && field.mode != Mode::Repeated,
            key: false,
            private: secret(field),
        })
    }

    fn identity(&self) -> Identity {
        Identity::Arrival
    }

    fn show(&self, _: usize, value: &Value) -> Shown {
        cell(value)
    }

    fn text(&self, _: usize, value: &Value) -> String {
        word(value)
    }

    fn compare(&self, place: usize, a: &Value, b: &Value) -> Ordering {
        self.fields
            .get(place)
            .map_or(Ordering::Equal, |f| compare(&kind_of(f), a, b))
    }

    fn written(&self, rows: &[&[Value]], shown: &[usize], format: Format) -> String {
        if format == Format::Insert {
            // The rows of a query belong to no table.
            let name = match self.table.dataset.is_empty() {
                true => format!("`{}`", self.table.id),
                false => quoted_name(&self.table),
            };
            return insert(&name, &self.fields, rows, shown);
        }
        let columns = columns(&self.fields, shown);
        let narrow: Vec<Vec<Value>> = rows
            .iter()
            .map(|row| shown.iter().map(|p| row[*p].clone()).collect())
            .collect();
        let narrow: Vec<&[Value]> = narrow.iter().map(Vec::as_slice).collect();
        Writer::new(format, &columns, &self.table.id).all(&narrow)
    }

    fn column_entries(&self, _: usize) -> Vec<Entry<()>> {
        vec![]
    }

    fn cell_entries(&self, _: usize, _: &[Value]) -> Vec<Entry<()>> {
        vec![]
    }

    fn copies(&self, _: usize, value: &Value) -> Vec<(&'static str, String)> {
        match value {
            Value::Object(_) | Value::Array(_) => vec![("Copy the value as JSON", value.to_string())],
            _ => vec![],
        }
    }

    fn row_entries(&self, _: Option<usize>, _: &[Value]) -> Vec<Entry<()>> {
        vec![]
    }

    fn line(&self, place: usize, value: &Value) -> (Line, Option<Value>) {
        let field = self.fields.get(place);
        let opened = (value.is_object() || value.is_array()).then(|| value.clone());
        let line = Line {
            column: place,
            path: vec![],
            name: field.map(|f| f.name.clone()).unwrap_or_default(),
            kind: field.map(|f| match f.mode {
                Mode::Repeated => format!("ARRAY<{}>", f.kind),
                _ => f.kind.clone(),
            }),
            shown: cell(value),
            note: None,
            parts: None,
            open: false,
        };
        (line, opened)
    }

    fn line_copies(&self, line: &Line, _: &[Value]) -> Vec<(&'static str, String)> {
        vec![("Copy the name", line.name.clone())]
    }

    fn line_entries(&self, _: &Line, _: &[Value]) -> Vec<Entry<()>> {
        vec![]
    }

    fn link(&self, _: &[Value], _: usize) -> Option<(String, ())> {
        None
    }

    fn kept(&self, _: &App) -> Option<Chosen> {
        None
    }

    fn keep(&self, _: &Chosen, _: &mut App) {}

    fn arrange(&mut self, _: &Chosen) {}

    fn refresh(&mut self, _: &App) -> bool {
        false
    }

    fn watch(&self, _: &mut Context<Grid<Self>>) -> Option<Subscription> {
        None
    }
}

//! What the grid is told about the rows of a Spanner table or query.

use super::grid::{Data, Head, Identity};
use cloud_core::cells::{Format, Shown};
use cloud_core::spanner::cell::{Field, for_export, row_for_export};
use cloud_core::spanner::export::Writer;
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::schema::{Schema, Table};
use cloud_core::spanner::value::{Type, Zone, compare};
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
}

impl Data for TableData {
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
}

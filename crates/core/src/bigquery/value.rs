//! Rows as they travel: `{"f": [{"v": ...}]}` with numbers as text. They become plain JSON, a record
//! an object and a repeated field a list, with nothing rounded. NULL is JSON null and nothing else.

use super::{Field, Mode};
use serde_json::{Map, Value};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// The `rows` of a page, in the shape of their fields.
pub fn rows(fields: &[Field], rows: &Value) -> Vec<Vec<Value>> {
    rows.as_array()
        .into_iter()
        .flatten()
        .map(|row| cells(fields, row))
        .collect()
}

/// One value for each field, also when the row has fewer or more.
fn cells(fields: &[Field], record: &Value) -> Vec<Value> {
    let cells = &record["f"];
    let cell = |(place, field): (usize, &Field)| value(field, &cells[place]["v"]);
    fields.iter().enumerate().map(cell).collect()
}

/// Anything of a shape that the field does not lead one to expect is kept as it came.
fn value(field: &Field, wire: &Value) -> Value {
    match wire.as_array() {
        Some(items) if field.mode == Mode::Repeated => items.iter().map(|item| one(field, &item["v"])).collect(),
        _ => one(field, wire),
    }
}

fn one(field: &Field, wire: &Value) -> Value {
    match wire {
        Value::Object(_) if field.is_record() && wire["f"].is_array() => {
            let names = field.fields.iter().map(|f| f.name.clone());
            Value::Object(names.zip(cells(&field.fields, wire)).collect::<Map<_, _>>())
        }
        Value::String(text) => match field.kind.as_str() {
            "BOOL" if text == "true" => Value::Bool(true),
            "BOOL" if text == "false" => Value::Bool(false),
            "TIMESTAMP" => timestamp(text).map_or_else(|| wire.clone(), Value::String),
            _ => wire.clone(),
        },
        other => other.clone(),
    }
}

/// Microseconds since 1970 as a time in UTC. None when it is no such number.
pub fn timestamp(micros: &str) -> Option<String> {
    let nanos = i128::from(micros.parse::<i64>().ok()?) * 1000;
    let time = OffsetDateTime::from_unix_timestamp_nanos(nanos).ok()?;
    time.format(&Rfc3339).ok()
}

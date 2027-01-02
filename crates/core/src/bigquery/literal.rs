//! Rows written as a statement that BigQuery takes: every value in the form of its type.

use super::sql::quote_name;
use super::{Field, Mode};
use serde_json::Value;

/// `table` is the name as SQL takes it. `shown` says which columns, in which order.
pub fn insert(table: &str, fields: &[Field], rows: &[&[Value]], shown: &[usize]) -> String {
    let columns: Vec<&Field> = shown.iter().filter_map(|i| fields.get(*i)).collect();
    if rows.is_empty() || columns.is_empty() {
        return String::new();
    }
    let names: Vec<String> = columns.iter().map(|f| quote_name(&f.name)).collect();
    let line = |row: &&[Value]| {
        let cells: Vec<String> = shown
            .iter()
            .filter_map(|i| Some(literal(fields.get(*i)?, row.get(*i).unwrap_or(&Value::Null))))
            .collect();
        format!("({})", cells.join(", "))
    };
    let values: Vec<String> = rows.iter().map(line).collect();
    format!(
        "INSERT INTO {table} ({}) VALUES\n  {};",
        names.join(", "),
        values.join(",\n  ")
    )
}

fn literal(field: &Field, value: &Value) -> String {
    match value {
        Value::Array(parts) if field.mode == Mode::Repeated => {
            let parts: Vec<String> = parts.iter().map(|v| one(field, v)).collect();
            format!("[{}]", parts.join(", "))
        }
        v => one(field, v),
    }
}

fn one(field: &Field, value: &Value) -> String {
    let text = match value {
        Value::Null => return "NULL".into(),
        Value::Object(parts) if field.is_record() => {
            let parts: Vec<String> = field
                .fields
                .iter()
                .map(|f| {
                    let value = parts.get(&f.name).unwrap_or(&Value::Null);
                    format!("{} AS {}", literal(f, value), quote_name(&f.name))
                })
                .collect();
            return format!("STRUCT({})", parts.join(", "));
        }
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    match field.kind.as_str() {
        "INT64" | "BOOL" => text,
        "FLOAT64" if text.parse::<f64>().is_ok_and(f64::is_finite) => text,
        "FLOAT64" => format!("CAST({} AS FLOAT64)", quoted(&text)),
        "BYTES" => format!("FROM_BASE64({})", quoted(&text)),
        "GEOGRAPHY" => format!("ST_GEOGFROMTEXT({})", quoted(&text)),
        kind @ ("NUMERIC" | "BIGNUMERIC" | "DATE" | "DATETIME" | "TIME" | "TIMESTAMP" | "JSON") => {
            format!("{kind} {}", quoted(&text))
        }
        _ => quoted(&text),
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::from("'");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

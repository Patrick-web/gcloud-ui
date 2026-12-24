//! GoogleSQL functions that SQLite does not have.

use super::rewrite::{full_time, short_time};
use rusqlite::functions::{Context, FunctionFlags};
use rusqlite::types::Value as V;
use rusqlite::{Connection, Error, Result};
use serde_json::Value;

const FLAGS: FunctionFlags = FunctionFlags::SQLITE_UTF8.union(FunctionFlags::SQLITE_DETERMINISTIC);

fn fail<T>(text: String) -> Result<T> {
    Err(Error::UserFunctionError(text.into()))
}

fn text(c: &Context, i: usize) -> Result<Option<String>> {
    Ok(match c.get::<V>(i)? {
        V::Null => None,
        V::Text(t) => Some(t),
        V::Integer(n) => Some(n.to_string()),
        V::Real(n) => Some(n.to_string()),
        V::Blob(b) => Some(String::from_utf8_lossy(&b).into_owned()),
    })
}

/// Walks `$.a."b c"[0]`.
fn at_path<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    cloud_core::spanner::filter::parse_path(path)
        .iter()
        .try_fold(v, |v, p| match v {
            Value::Array(a) => a.get(p.parse::<usize>().ok()?),
            v => v.get(p),
        })
}

fn json_at(c: &Context, scalar: bool) -> Result<Option<String>> {
    let (Some(json), Some(path)) = (text(c, 0)?, text(c, 1)?) else {
        return Ok(None);
    };
    let v: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
    Ok(match at_path(&v, &path) {
        None => None,
        Some(Value::Null) if scalar => None,
        Some(Value::Object(_) | Value::Array(_)) if scalar => None,
        Some(Value::String(s)) if scalar => Some(s.clone()),
        Some(v) => Some(v.to_string()),
    })
}

fn cast(v: V, kind: &str) -> Result<V> {
    let base = kind.split('(').next().unwrap_or(kind).to_ascii_uppercase();
    let words = match &v {
        V::Null => return Ok(V::Null),
        V::Text(t) => t.clone(),
        V::Integer(i) => i.to_string(),
        V::Real(r) => r.to_string(),
        V::Blob(b) => {
            return Ok(if base == "BYTES" {
                v
            } else {
                V::Text(String::from_utf8_lossy(b).into_owned())
            });
        }
    };
    let bad = |t: &str| fail(format!("Bad {t} value: {words}"));
    Ok(match base.as_str() {
        "STRING" if words.len() == 30 && words.ends_with('Z') => V::Text(short_time(&words)),
        "STRING" | "DATE" | "JSON" => V::Text(words),
        "INT64" => match words
            .parse::<i64>()
            .ok()
            .or_else(|| Some(words.parse::<f64>().ok()?.round() as i64))
        {
            Some(i) => V::Integer(i),
            None => return bad("int64"),
        },
        "FLOAT64" | "NUMERIC" | "FLOAT32" => match words.parse() {
            Ok(f) => V::Real(f),
            Err(_) => return bad("double"),
        },
        "BOOL" => match words.to_lowercase().as_str() {
            "true" | "1" => V::Integer(1),
            "false" | "0" => V::Integer(0),
            _ => return bad("bool"),
        },
        "TIMESTAMP" => V::Text(full_time(&words)),
        "BYTES" => V::Blob(words.into_bytes()),
        _ => return fail(format!("Type not found: {kind}")),
    })
}

fn proto_get(c: &Context) -> Result<V> {
    let V::Blob(bytes) = c.get::<V>(0)? else {
        return Ok(V::Null);
    };
    let (name, path): (String, String) = (c.get(1)?, c.get(2)?);
    let pool = super::seed::pool();
    let Some(m) = pool.get_message_by_name(&name) else {
        return fail(format!("Type not found: {name}"));
    };
    let Ok(m) = prost_reflect::DynamicMessage::decode(m, bytes.as_slice()) else {
        return Ok(V::Null);
    };
    let options = prost_reflect::SerializeOptions::new()
        .use_proto_field_name(true)
        .skip_default_fields(false);
    let v = m
        .serialize_with_options(serde_json::value::Serializer, &options)
        .unwrap_or(Value::Null);
    Ok(match at_path(&v, &path) {
        None | Some(Value::Null) => V::Null,
        Some(Value::String(s)) => V::Text(s.clone()),
        Some(Value::Bool(b)) => V::Text(b.to_string()),
        Some(Value::Number(n)) => n.as_i64().map_or(V::Real(n.as_f64().unwrap_or(0.)), V::Integer),
        Some(v) => V::Text(v.to_string()),
    })
}

pub fn now() -> String {
    let t = time::OffsetDateTime::now_utc();
    t.format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}

pub fn add(c: &Connection) -> Result<()> {
    c.create_scalar_function("json_value", 2, FLAGS, |c| json_at(c, true))?;
    c.create_scalar_function("json_query", 2, FLAGS, |c| json_at(c, false))?;
    c.create_scalar_function("gcast", 2, FLAGS, |c| cast(c.get(0)?, &c.get::<String>(1)?))?;
    c.create_scalar_function("safe_gcast", 2, FLAGS, |c| {
        Ok(cast(c.get(0)?, &c.get::<String>(1)?).unwrap_or(V::Null))
    })?;
    c.create_scalar_function("proto_get", 3, FLAGS, proto_get)?;
    c.create_scalar_function("full_time", 1, FLAGS, |c| Ok(text(c, 0)?.map(|t| full_time(&t))))?;
    c.create_scalar_function("now_time", 0, FunctionFlags::SQLITE_UTF8, |_| Ok(full_time(&now())))?;
    c.create_scalar_function("generate_uuid", 0, FunctionFlags::SQLITE_UTF8, |_| {
        let n = time::OffsetDateTime::now_utc().unix_timestamp_nanos() as u64;
        Ok(super::seed::uuid(n))
    })?;
    c.create_scalar_function("lower", 1, FLAGS, |c| Ok(text(c, 0)?.map(|t| t.to_lowercase())))?;
    c.create_scalar_function("upper", 1, FLAGS, |c| Ok(text(c, 0)?.map(|t| t.to_uppercase())))?;
    c.create_scalar_function("starts_with", 2, FLAGS, |c| {
        Ok(text(c, 0)?.zip(text(c, 1)?).map(|(a, b)| a.starts_with(&b)))
    })?;
    c.create_scalar_function("strpos", 2, FLAGS, |c| {
        let found = text(c, 0)?.zip(text(c, 1)?);
        Ok(found.map(|(a, b)| a.find(&b).map_or(0, |i| a[..i].chars().count() as i64 + 1)))
    })?;
    c.create_scalar_function("array_length", 1, FLAGS, |c| {
        let list = text(c, 0)?.and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok());
        Ok(list.map(|l| l.len() as i64))
    })?;
    Ok(())
}

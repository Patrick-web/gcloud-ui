//! Spanner types, and values as they travel: JSON beside a type. NULL is JSON null and nothing else.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use time::UtcOffset;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Type {
    Bool,
    Int64,
    Float64,
    Float32,
    Numeric,
    String,
    Bytes,
    Timestamp,
    Date,
    Json,
    Uuid,
    Interval,
    Proto(String),
    Enum(String),
    Array(Box<Type>),
    Struct(Vec<(String, Type)>),
    Other(String),
}

impl Type {
    /// From the `type` object of a result.
    pub fn from_wire(t: &Value) -> Type {
        let fqn = || t["protoTypeFqn"].as_str().unwrap_or_default().to_string();
        match t["code"].as_str().unwrap_or_default() {
            "BOOL" => Type::Bool,
            "INT64" => Type::Int64,
            "FLOAT64" => Type::Float64,
            "FLOAT32" => Type::Float32,
            "NUMERIC" => Type::Numeric,
            "STRING" => Type::String,
            "BYTES" => Type::Bytes,
            "TIMESTAMP" => Type::Timestamp,
            "DATE" => Type::Date,
            "JSON" => Type::Json,
            "UUID" => Type::Uuid,
            "INTERVAL" => Type::Interval,
            "PROTO" => Type::Proto(fqn()),
            "ENUM" => Type::Enum(fqn()),
            "ARRAY" => Type::Array(Box::new(Type::from_wire(&t["arrayElementType"]))),
            "STRUCT" => Type::Struct(
                t["structType"]["fields"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|f| {
                        (
                            f["name"].as_str().unwrap_or_default().into(),
                            Type::from_wire(&f["type"]),
                        )
                    })
                    .collect(),
            ),
            other => Type::Other(other.into()),
        }
    }

    pub fn to_wire(&self) -> Value {
        match self {
            Type::Proto(fqn) => json!({"code": "PROTO", "protoTypeFqn": fqn}),
            Type::Enum(fqn) => json!({"code": "ENUM", "protoTypeFqn": fqn}),
            Type::Array(e) => json!({"code": "ARRAY", "arrayElementType": e.to_wire()}),
            Type::Struct(fields) => json!({"code": "STRUCT", "structType": {"fields":
                fields.iter().map(|(n, t)| json!({"name": n, "type": t.to_wire()})).collect::<Vec<_>>()}}),
            other => json!({"code": other.name()}),
        }
    }

    /// From a column definition such as `ARRAY<STRING(36)>`.
    pub fn parse(text: &str) -> Type {
        let text = text.trim();
        let inner = |prefix: &str| -> Option<String> {
            let rest = text
                .get(..prefix.len())
                .filter(|p| p.eq_ignore_ascii_case(prefix))
                .map(|_| &text[prefix.len()..])?;
            Some(
                rest.split_once('<')?
                    .1
                    .rsplit_once('>')?
                    .0
                    .trim_matches('`')
                    .to_string(),
            )
        };
        if let Some(t) = inner("ARRAY") {
            return Type::Array(Box::new(Type::parse(&t)));
        }
        if let Some(t) = inner("PROTO") {
            return Type::Proto(t);
        }
        if let Some(t) = inner("ENUM") {
            return Type::Enum(t);
        }
        let base = text.split('(').next().unwrap_or(text).to_ascii_uppercase();
        match Type::from_wire(&json!({"code": base})) {
            // A protobuf type may also be written by its bare name.
            Type::Other(_) if text.contains('.') => Type::Proto(text.trim_matches('`').into()),
            t => t,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Type::Bool => "BOOL".into(),
            Type::Int64 => "INT64".into(),
            Type::Float64 => "FLOAT64".into(),
            Type::Float32 => "FLOAT32".into(),
            Type::Numeric => "NUMERIC".into(),
            Type::String => "STRING".into(),
            Type::Bytes => "BYTES".into(),
            Type::Timestamp => "TIMESTAMP".into(),
            Type::Date => "DATE".into(),
            Type::Json => "JSON".into(),
            Type::Uuid => "UUID".into(),
            Type::Interval => "INTERVAL".into(),
            Type::Proto(f) | Type::Enum(f) => f.rsplit('.').next().unwrap_or(f).into(),
            Type::Array(e) => format!("ARRAY<{}>", e.name()),
            Type::Struct(_) => "STRUCT".into(),
            Type::Other(o) => o.clone(),
        }
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Type::Int64 | Type::Float64 | Type::Float32 | Type::Numeric)
    }

    /// Whether ORDER BY accepts it.
    pub fn is_ordered(&self) -> bool {
        !matches!(
            self,
            Type::Json | Type::Proto(_) | Type::Array(_) | Type::Struct(_) | Type::Other(_)
        )
    }

    /// Whether its values have parts.
    pub fn is_nested(&self) -> bool {
        matches!(self, Type::Json | Type::Proto(_) | Type::Array(_) | Type::Struct(_))
    }
}

/// How times are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zone(pub UtcOffset);

impl Zone {
    pub const UTC: Zone = Zone(UtcOffset::UTC);
}

/// What a cell shows. The look differs for NULL and an empty text, so no text can imitate them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Null,
    Empty,
    Text(String),
}

impl Shown {
    pub fn text(&self) -> &str {
        match self {
            Shown::Null => "NULL",
            Shown::Empty => "\"\"",
            Shown::Text(t) => t,
        }
    }
}

const CELL_CHARS: usize = 300;

/// The one-line form for a cell.
pub fn show(t: &Type, v: &Value, zone: Zone) -> Shown {
    let text = match (t, v) {
        (_, Value::Null) => return Shown::Null,
        (Type::Timestamp, Value::String(s)) => local_time(s, zone),
        (Type::Bytes | Type::Proto(_), Value::String(s)) => {
            let bytes = BASE64.decode(s).unwrap_or_default();
            let hex: String = bytes.iter().take(24).map(|b| format!("{b:02x}")).collect();
            let more = if bytes.len() > 24 { "…" } else { "" };
            format!("{} · {hex}{more}", crate::format::bytes(bytes.len() as u64))
        }
        (_, Value::String(s)) if s.is_empty() => return Shown::Empty,
        (_, Value::String(s)) => one_line(s),
        (_, Value::Bool(b)) => b.to_string(),
        (_, Value::Number(n)) => n.to_string(),
        _ => one_line(&readable(t, v).to_string()),
    };
    Shown::Text(text)
}

pub fn one_line(s: &str) -> String {
    let mut out: String = s
        .chars()
        .take(CELL_CHARS)
        .map(|c| match c {
            '\n' => '⏎',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    if s.len() > out.len() && s.chars().nth(CELL_CHARS).is_some() {
        out.push('…');
    }
    out
}

/// `2026-12-24 09:12:44.123` in the zone. Spanner keeps nanoseconds; the row panel shows them all.
fn local_time(s: &str, zone: Zone) -> String {
    let Some(t) = crate::format::parse_time(s) else {
        return s.to_string();
    };
    let t = t.to_offset(zone.0);
    let mut out = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    );
    if t.millisecond() > 0 {
        out.push_str(&format!(".{:03}", t.millisecond()));
    }
    out
}

/// The value as JSON a person can read: structs by name, JSON columns opened.
pub fn readable(t: &Type, v: &Value) -> Value {
    match (t, v) {
        (_, Value::Null) => Value::Null,
        (Type::Json, Value::String(s)) => serde_json::from_str(s).unwrap_or_else(|_| v.clone()),
        (Type::Array(e), Value::Array(items)) => items.iter().map(|i| readable(e, i)).collect(),
        (Type::Struct(fields), Value::Array(items)) => {
            let mut map = Map::new();
            for (i, ((name, t), v)) in fields.iter().zip(items).enumerate() {
                let mut key = if name.is_empty() { format!("_{i}") } else { name.clone() };
                while map.contains_key(&key) {
                    key.push('_');
                }
                map.insert(key, readable(t, v));
            }
            Value::Object(map)
        }
        // INT64 stays text: many readers round a JSON number above 2^53.
        _ => v.clone(),
    }
}

/// The order of two values of one type. Nothing comes after everything.
pub fn compare(t: &Type, a: &Value, b: &Value) -> Ordering {
    match (a.is_null(), b.is_null()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    let text = |v: &Value| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
    match t {
        Type::Int64 | Type::Numeric => decimal(&text(a), &text(b)),
        Type::Float64 | Type::Float32 => {
            let n = |v: &Value| v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(f64::NAN);
            n(a).total_cmp(&n(b))
        }
        Type::Timestamp => match (crate::format::parse_time(&text(a)), crate::format::parse_time(&text(b))) {
            (Some(a), Some(b)) => a.cmp(&b),
            _ => text(a).cmp(&text(b)),
        },
        _ => text(a).cmp(&text(b)),
    }
}

/// Compares written numbers digit by digit, because NUMERIC holds more digits than a float.
fn decimal(a: &str, b: &str) -> Ordering {
    let split = |s: &str| {
        let (negative, digits) = match s.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, s),
        };
        let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
        let (whole, part) = (whole.trim_start_matches('0'), part.trim_end_matches('0'));
        (negative, whole.to_string(), part.to_string())
    };
    let (na, wa, pa) = split(a);
    let (nb, wb, pb) = split(b);
    let zero = |w: &str, p: &str| w.is_empty() && p.is_empty();
    let sign = |n: bool, z: bool| {
        if z {
            0
        } else if n {
            -1
        } else {
            1
        }
    };
    let (sa, sb) = (sign(na, zero(&wa, &pa)), sign(nb, zero(&wb, &pb)));
    let size = (wa.len(), wa, pa).cmp(&(wb.len(), wb, pb));
    sa.cmp(&sb).then(if sa < 0 { size.reverse() } else { size })
}

/// The exact text of a value, for copying one cell.
pub fn plain(t: &Type, v: &Value) -> String {
    match (t, v) {
        (_, Value::Null) => "NULL".into(),
        (_, Value::String(s)) => s.clone(),
        (_, Value::Bool(_) | Value::Number(_)) => v.to_string(),
        _ => serde_json::to_string_pretty(&readable(t, v)).unwrap_or_default(),
    }
}

/// The value written in SQL.
pub fn literal(t: &Type, v: &Value) -> String {
    let text = || v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
    match (t, v) {
        (_, Value::Null) => "NULL".into(),
        (Type::Bool, _) => text().to_uppercase(),
        (Type::Int64, _) => text(),
        (Type::Float64 | Type::Float32, Value::String(s)) => format!("CAST({} AS {})", quoted(s), t.name()),
        (Type::Float64 | Type::Float32, _) => text(),
        (Type::Numeric, _) => format!("NUMERIC {}", quoted(&text())),
        (Type::Timestamp, _) => format!("TIMESTAMP {}", quoted(&text())),
        (Type::Date, _) => format!("DATE {}", quoted(&text())),
        (Type::Json, _) => format!("JSON {}", quoted(&text())),
        (Type::Uuid, _) => format!("CAST({} AS UUID)", quoted(&text())),
        (Type::Bytes, _) => format!("FROM_BASE64({})", quoted(&text())),
        (Type::Proto(f), _) => format!("CAST(FROM_BASE64({}) AS `{f}`)", quoted(&text())),
        (Type::Enum(f), _) => format!("CAST({} AS `{f}`)", text()),
        (Type::Array(e), Value::Array(items)) => {
            format!(
                "[{}]",
                items.iter().map(|i| literal(e, i)).collect::<Vec<_>>().join(", ")
            )
        }
        (Type::Struct(fields), Value::Array(items)) => format!(
            "STRUCT({})",
            fields
                .iter()
                .zip(items)
                .map(|((_, t), v)| literal(t, v))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => quoted(&text()),
    }
}

/// A string in SQL quotes.
pub fn quoted(s: &str) -> String {
    let mut out = String::from("'");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// Reads what a person typed as a value of the type, or says what is wrong with it.
pub fn parse_input(t: &Type, text: &str) -> Result<Value, String> {
    let trimmed = text.trim();
    let as_text = || Ok(Value::String(trimmed.to_string()));
    match t {
        Type::String | Type::Other(_) | Type::Interval => Ok(Value::String(text.to_string())),
        Type::Bool => match trimmed.to_ascii_lowercase().as_str() {
            "true" => Ok(true.into()),
            "false" => Ok(false.into()),
            _ => Err("Type true or false".into()),
        },
        Type::Int64 => match trimmed.parse::<i64>() {
            Ok(n) => Ok(Value::String(n.to_string())),
            Err(_) => Err("Type a whole number".into()),
        },
        Type::Float64 | Type::Float32 => match trimmed.to_ascii_lowercase().as_str() {
            "nan" => Ok("NaN".into()),
            "infinity" | "inf" => Ok("Infinity".into()),
            "-infinity" | "-inf" => Ok("-Infinity".into()),
            _ => trimmed
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map(Value::from)
                .ok_or_else(|| "Type a number".into()),
        },
        Type::Numeric => {
            let digits = trimmed.trim_start_matches(['-', '+']);
            let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
            let ok = !digits.is_empty()
                && format!("{whole}{part}").chars().all(|c| c.is_ascii_digit())
                && !(whole.is_empty() && part.is_empty());
            match ok {
                true if whole.len() <= 29 && part.len() <= 9 => as_text(),
                true => Err("NUMERIC holds 29 digits before the point and 9 after it".into()),
                false => Err("Type a number, such as 12.50".into()),
            }
        }
        Type::Date => {
            let format = time::macros::format_description!("[year]-[month]-[day]");
            time::Date::parse(trimmed, format)
                .map(|_| Value::String(trimmed.into()))
                .map_err(|_| "Type a date, such as 2026-12-24".into())
        }
        Type::Timestamp => {
            // `2026-12-24`, `2026-12-24 09:30`, `2026-12-24T09:30:00Z`. Without a zone it is UTC.
            let mut full = trimmed.replacen(' ', "T", 1);
            if full.len() == 10 {
                full.push_str("T00:00:00");
            }
            if full.len() == 16 {
                full.push_str(":00");
            }
            let zoned = full.ends_with(['Z', 'z']) || full.get(19..).is_some_and(|rest| rest.contains(['+', '-']));
            if !zoned {
                full.push('Z');
            }
            time::OffsetDateTime::parse(&full, &time::format_description::well_known::Rfc3339)
                .ok()
                .and_then(|t| {
                    t.to_offset(UtcOffset::UTC)
                        .format(&time::format_description::well_known::Rfc3339)
                        .ok()
                })
                .map(Value::String)
                .ok_or_else(|| "Type a time, such as 2026-12-24 09:30 (UTC) or 2026-12-24T09:30:00+02:00".into())
        }
        Type::Json => serde_json::from_str::<Value>(trimmed)
            .map(|_| Value::String(trimmed.into()))
            .map_err(|e| format!("This is not valid JSON: {e}")),
        Type::Uuid => {
            let ok = trimmed.len() == 36
                && trimmed.chars().enumerate().all(|(i, c)| match i {
                    8 | 13 | 18 | 23 => c == '-',
                    _ => c.is_ascii_hexdigit(),
                });
            match ok {
                true => Ok(Value::String(trimmed.to_lowercase())),
                false => Err("Type a UUID, such as 1b4e28ba-2fa1-41d2-883f-0016d3cca427".into()),
            }
        }
        Type::Bytes | Type::Proto(_) => match BASE64.decode(trimmed) {
            Ok(_) => as_text(),
            Err(_) => Err("Type the bytes as base64".into()),
        },
        Type::Enum(_) => match trimmed.parse::<i64>() {
            Ok(_) => as_text(),
            Err(_) => Err("Type the number of the value".into()),
        },
        Type::Array(e) => {
            let items: Vec<Value> =
                serde_json::from_str(trimmed).map_err(|_| "Type a JSON list, such as [\"a\", \"b\"]".to_string())?;
            items
                .iter()
                .map(|i| match i {
                    Value::Null => Ok(Value::Null),
                    Value::String(s) => parse_input(e, s),
                    other => parse_input(e, &other.to_string()),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Array)
        }
        Type::Struct(_) => Err("A STRUCT cannot be typed here".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_ordered_as_numbers_and_nothing_comes_last() {
        let sorted = |t: Type, list: &[Value]| {
            let mut v = list.to_vec();
            v.sort_by(|a, b| compare(&t, a, b));
            v
        };
        let s = |t: &str| json!(t);
        assert_eq!(
            sorted(Type::Int64, &[s("10"), Value::Null, s("9"), s("-10"), s("-9"), s("0")]),
            [s("-10"), s("-9"), s("0"), s("9"), s("10"), Value::Null]
        );
        assert_eq!(
            sorted(
                Type::Numeric,
                &[s("1.5"), s("1.25"), s("-0.5"), s("12345678901234567890.1"), s("1")]
            ),
            [s("-0.5"), s("1"), s("1.25"), s("1.5"), s("12345678901234567890.1")]
        );
        assert_eq!(compare(&Type::Numeric, &s("-0"), &s("0.00")), Ordering::Equal);
        assert_eq!(
            sorted(Type::Float64, &[json!(2.5), json!(-1), s("Infinity")])[2],
            s("Infinity")
        );
        let times = [s("2024-05-01T10:00:00.5Z"), s("2024-05-01T10:00:00Z")];
        assert_eq!(sorted(Type::Timestamp, &times)[0], times[1]);
    }

    #[test]
    fn null_empty_and_the_text_null_look_different() {
        let show = |v| show(&Type::String, &v, Zone::UTC);
        assert_eq!(show(Value::Null), Shown::Null);
        assert_eq!(show(json!("")), Shown::Empty);
        assert_eq!(show(json!("NULL")), Shown::Text("NULL".into()));
    }

    #[test]
    fn numbers_keep_every_digit() {
        let v = json!("9223372036854775807");
        assert_eq!(show(&Type::Int64, &v, Zone::UTC).text(), "9223372036854775807");
        assert_eq!(
            plain(&Type::Numeric, &json!("99999999999999999999.123456789")),
            "99999999999999999999.123456789"
        );
        assert_eq!(literal(&Type::Int64, &v), "9223372036854775807");
        assert_eq!(
            readable(&Type::Array(Box::new(Type::Int64)), &json!([v])),
            json!(["9223372036854775807"])
        );
    }

    #[test]
    fn a_time_is_shown_in_the_chosen_zone() {
        let v = json!("2026-12-24T23:30:05.120Z");
        assert_eq!(show(&Type::Timestamp, &v, Zone::UTC).text(), "2026-12-24 23:30:05.120");
        let zone = Zone(UtcOffset::from_hms(2, 0, 0).unwrap());
        assert_eq!(show(&Type::Timestamp, &v, zone).text(), "2026-12-25 01:30:05.120");
    }

    #[test]
    fn long_and_nested_values_become_one_line() {
        let long = "a\nb".repeat(500);
        let text = show(&Type::String, &json!(long), Zone::UTC);
        assert_eq!(text.text().chars().count(), CELL_CHARS + 1);
        assert!(!text.text().contains('\n') && text.text().ends_with('…'));
        assert_eq!(show(&Type::Json, &json!("{\"a\":1}"), Zone::UTC).text(), "{\"a\":1}");
        assert_eq!(show(&Type::Bytes, &json!("AAH/"), Zone::UTC).text(), "3 B · 0001ff");
        let t = Type::Struct(vec![
            ("a".into(), Type::Int64),
            ("a".into(), Type::Bool),
            ("".into(), Type::Json),
        ]);
        assert_eq!(
            readable(&t, &json!(["1", true, "[2]"])),
            json!({"a": "1", "a_": true, "_2": [2]})
        );
    }

    #[test]
    fn types_are_read_from_results_and_from_the_schema() {
        let wire = json!({"code": "ARRAY", "arrayElementType": {"code": "PROTO", "protoTypeFqn": "shop.v1.Order"}});
        let t = Type::from_wire(&wire);
        assert_eq!(t, Type::Array(Box::new(Type::Proto("shop.v1.Order".into()))));
        assert_eq!(t.to_wire(), wire);
        assert_eq!(Type::parse("ARRAY<PROTO<shop.v1.Order>>"), t);
        assert_eq!(Type::parse("STRING(MAX)"), Type::String);
        assert_eq!(Type::parse("ENUM<shop.v1.State>"), Type::Enum("shop.v1.State".into()));
        assert_eq!(Type::parse("ARRAY<STRING(36)>"), Type::Array(Box::new(Type::String)));
    }

    #[test]
    fn literals_cannot_break_out_of_their_quotes() {
        assert_eq!(
            literal(&Type::String, &json!("a' OR 1=1 -- \\")),
            "'a\\' OR 1=1 -- \\\\'"
        );
        assert_eq!(literal(&Type::String, &json!("NULL")), "'NULL'");
        assert_eq!(literal(&Type::String, &Value::Null), "NULL");
        assert_eq!(literal(&Type::Float64, &json!("NaN")), "CAST('NaN' AS FLOAT64)");
        assert_eq!(
            literal(&Type::Array(Box::new(Type::Date)), &json!(["2026-01-01", null])),
            "[DATE '2026-01-01', NULL]"
        );
    }

    #[test]
    fn typed_values_are_checked_before_they_are_sent() {
        assert_eq!(parse_input(&Type::String, "0012"), Ok(json!("0012")));
        assert_eq!(parse_input(&Type::Int64, " 12 "), Ok(json!("12")));
        assert_eq!(parse_input(&Type::Float64, "1.5"), Ok(json!(1.5)));
        assert_eq!(
            parse_input(&Type::Timestamp, "2026-12-24 09:30"),
            Ok(json!("2026-12-24T09:30:00Z"))
        );
        assert_eq!(
            parse_input(&Type::Timestamp, "2026-12-24T09:30:00+02:00"),
            Ok(json!("2026-12-24T07:30:00Z"))
        );
        assert_eq!(
            parse_input(&Type::Array(Box::new(Type::Int64)), "[1, null]"),
            Ok(json!(["1", null]))
        );
        for (t, bad) in [
            (Type::Int64, "1.5"),
            (Type::Int64, "9223372036854775808"),
            (Type::Bool, "yes"),
            (Type::Date, "24-12-2026"),
            (Type::Timestamp, "soon"),
            (Type::Numeric, "1.0000000001"),
            (Type::Json, "{a}"),
            (Type::Uuid, "1b4e28ba"),
            (Type::Bytes, "%%"),
        ] {
            assert!(parse_input(&t, bad).is_err(), "{t:?} {bad}");
        }
    }
}

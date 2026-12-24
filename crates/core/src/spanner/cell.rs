//! A value on screen: one line in a cell, a tree in the row panel, and what a copy holds.

use super::export::Format;
use super::proto::Types;
use super::value::{Shown, Type, Zone, one_line, plain, readable, show};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub kind: Type,
    /// A message type that the user chose for the bytes of this column.
    pub read_as: Option<String>,
}

impl Field {
    pub fn new(name: impl Into<String>, kind: Type) -> Self {
        Self {
            name: name.into(),
            kind,
            read_as: None,
        }
    }

    /// The type it is decoded with.
    pub fn reads(&self) -> Type {
        match (&self.read_as, &self.kind) {
            (Some(m), Type::Bytes | Type::Proto(_)) => Type::Proto(m.clone()),
            (Some(m), Type::Array(e)) if matches!(**e, Type::Bytes) => Type::Array(Box::new(Type::Proto(m.clone()))),
            _ => self.kind.clone(),
        }
    }

    /// The value with its parts, when it has any and they can be read.
    pub fn open(&self, v: &Value, types: &Types) -> Option<Value> {
        if v.is_null() {
            return None;
        }
        types.open(&self.reads(), v).or_else(|| match &self.kind {
            Type::Json | Type::Struct(_) | Type::Array(_) => Some(readable(&self.kind, v)),
            _ => None,
        })
    }

    /// Why a protobuf value is only shown as bytes.
    pub fn trouble(&self, v: &Value, types: &Types) -> Option<String> {
        match self.reads() {
            Type::Proto(name) if !v.is_null() => types.decode(&name, v).err(),
            _ => None,
        }
    }

    /// The one line for a cell.
    pub fn show(&self, v: &Value, types: &Types, zone: Zone) -> Shown {
        match types.open(&self.reads(), v) {
            Some(Value::String(s)) => Shown::Text(s),
            Some(opened) => Shown::Text(one_line(&opened.to_string())),
            None => show(&self.kind, v, zone),
        }
    }

    /// The exact text, for copying.
    pub fn plain(&self, v: &Value, types: &Types) -> String {
        match types.open(&self.reads(), v) {
            Some(Value::String(s)) => s,
            Some(opened) => serde_json::to_string_pretty(&opened).unwrap_or_default(),
            None => plain(&self.kind, v),
        }
    }
}

/// Columns and one row as a file or the clipboard gets them: decoded for people, raw for SQL.
pub fn for_export(fields: &[Field], format: Format) -> Vec<(String, Type)> {
    let kind = |f: &Field| match f.reads() {
        t if format == Format::Insert => match t {
            _ if f.read_as.is_some() => f.kind.clone(),
            t => t,
        },
        Type::Proto(_) => Type::Json,
        Type::Enum(_) => Type::String,
        Type::Array(e) if matches!(*e, Type::Proto(_)) => Type::Array(Box::new(Type::Json)),
        Type::Array(e) if matches!(*e, Type::Enum(_)) => Type::Array(Box::new(Type::String)),
        t => t,
    };
    fields.iter().map(|f| (f.name.clone(), kind(f))).collect()
}

pub fn row_for_export(fields: &[Field], row: &[Value], types: &Types, format: Format) -> Vec<Value> {
    if format == Format::Insert {
        return row.to_vec();
    }
    let as_text = |v: Value| match v {
        Value::Null => Value::Null,
        v => Value::String(v.to_string()),
    };
    fields
        .iter()
        .zip(row)
        .map(|(f, v)| match (f.reads(), types.open(&f.reads(), v)) {
            (Type::Proto(_), Some(o)) => as_text(o),
            (Type::Array(e), Some(Value::Array(items))) if matches!(*e, Type::Proto(_)) => {
                items.into_iter().map(as_text).collect()
            }
            (_, Some(o)) => o,
            // Cannot be decoded: the bytes, as text.
            (Type::Proto(_), None) => v.clone(),
            (_, None) => v.clone(),
        })
        .collect()
}

/// A line of the row panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The column, by place.
    pub column: usize,
    /// The way from the column to this part. Empty for the column itself.
    pub path: Vec<String>,
    pub name: String,
    /// The type, for a column.
    pub kind: Option<String>,
    pub shown: Shown,
    /// More about the value: the exact time, or why it cannot be decoded.
    pub note: Option<String>,
    /// Number of parts, when it has any.
    pub parts: Option<usize>,
    pub open: bool,
}

impl Line {
    pub fn key(&self) -> String {
        std::iter::once(self.column.to_string())
            .chain(self.path.iter().cloned())
            .collect::<Vec<_>>()
            .join("\u{1f}")
    }
}

/// More lines than anybody reads.
const MAX_LINES: usize = 5_000;
const MAX_TEXT: usize = 20_000;

/// Every column with its parts. `folded` holds the keys of the lines that are shut.
pub fn lines(
    fields: &[Field],
    row: &[Value],
    types: &Types,
    zone: Zone,
    search: &str,
    folded: &HashSet<String>,
) -> Vec<Line> {
    let mut out = vec![];
    let search = search.trim().to_lowercase();
    for (i, (f, v)) in fields.iter().zip(row).enumerate() {
        let mut mine = vec![];
        let opened = f.open(v, types).filter(|o| o.is_object() || o.is_array());
        let shown = match (&opened, &f.kind) {
            (Some(o), _) => Shown::Text(one_line(&o.to_string())),
            (None, _) => match f.show(v, types, zone) {
                // A cell shows the start of a long text; here all of it is read.
                Shown::Text(t) => match (&f.kind, v) {
                    (Type::String | Type::Json, Value::String(s)) => Shown::Text(cut(s)),
                    _ => Shown::Text(t),
                },
                other => other,
            },
        };
        let note = match (&f.kind, v) {
            (Type::Timestamp, Value::String(s)) => Some(s.clone()),
            (Type::Enum(_), Value::String(s)) if shown.text() != s => Some(s.clone()),
            (Type::Bytes | Type::Proto(_), _) => f.trouble(v, types),
            _ => None,
        };
        let head = Line {
            column: i,
            path: vec![],
            name: f.name.clone(),
            kind: Some(f.reads().name()),
            shown,
            note,
            parts: opened.as_ref().map(size),
            open: false,
        };
        mine.push(head);
        if let Some(o) = &opened {
            branch(i, &[], o, &mut mine);
        }
        if !search.is_empty() {
            mine = keep_found(mine, &search);
        }
        fold(&mut mine, folded, !search.is_empty());
        out.extend(mine);
        if out.len() > MAX_LINES {
            out.truncate(MAX_LINES);
            break;
        }
    }
    out
}

fn cut(s: &str) -> String {
    match s.char_indices().nth(MAX_TEXT) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_string(),
    }
}

fn size(v: &Value) -> usize {
    v.as_object()
        .map(|o| o.len())
        .or(v.as_array().map(Vec::len))
        .unwrap_or(0)
}

fn branch(column: usize, path: &[String], v: &Value, out: &mut Vec<Line>) {
    let parts: Vec<(String, &Value)> = match v {
        Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(items) => items.iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
        _ => return,
    };
    for (name, v) in parts {
        if out.len() >= MAX_LINES {
            return;
        }
        let mut path = path.to_vec();
        path.push(name.clone());
        let nested = v.is_object() || v.is_array();
        out.push(Line {
            column,
            path: path.clone(),
            name,
            kind: None,
            shown: match v {
                Value::Null => Shown::Null,
                Value::String(s) if s.is_empty() => Shown::Empty,
                Value::String(s) => Shown::Text(cut(s)),
                v => Shown::Text(one_line(&v.to_string())),
            },
            note: None,
            parts: nested.then(|| size(v)),
            open: false,
        });
        if nested {
            branch(column, &path, v, out);
        }
    }
}

/// The lines that fit, with what they are inside of. A column that fits keeps all its parts.
fn keep_found(lines: Vec<Line>, search: &str) -> Vec<Line> {
    let fits = |l: &Line| {
        l.name.to_lowercase().contains(search)
            || (l.parts.is_none() && l.shown != Shown::Null && l.shown.text().to_lowercase().contains(search))
    };
    let found: Vec<Vec<String>> = lines.iter().filter(|l| fits(l)).map(|l| l.path.clone()).collect();
    lines
        .into_iter()
        .filter(|l| found.iter().any(|f| f.starts_with(&l.path) || l.path.starts_with(f)))
        .collect()
}

/// Drops what is inside of shut lines, and says which are open. A search opens everything.
fn fold(lines: &mut Vec<Line>, folded: &HashSet<String>, all_open: bool) {
    let mut shut: Option<Vec<String>> = None;
    lines.retain_mut(|l| {
        if let Some(s) = &shut {
            if l.path.starts_with(s) && l.path.len() > s.len() {
                return false;
            }
            shut = None;
        }
        if l.parts.is_some() {
            l.open = all_open || !folded.contains(&l.key());
            if !l.open {
                shut = Some(l.path.clone());
            }
        }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn all(fields: &[Field], row: &[Value], search: &str, folded: &[&str]) -> Vec<String> {
        let folded = folded.iter().map(|s| s.replace('/', "\u{1f}")).collect();
        lines(fields, row, &Types::default(), Zone::UTC, search, &folded)
            .iter()
            .map(|l| {
                let sign = match (l.parts, l.open) {
                    (None, _) => " ",
                    (_, true) => "-",
                    _ => "+",
                };
                format!(
                    "{}{sign}{}={}",
                    "  ".repeat(l.path.len()),
                    l.name,
                    if l.parts.is_some() { "" } else { l.shown.text() }
                )
            })
            .collect()
    }

    fn sample() -> (Vec<Field>, Vec<Value>) {
        (
            vec![
                Field::new("Id", Type::Int64),
                Field::new("Meta", Type::Json),
                Field::new("Note", Type::String),
            ],
            vec![json!("7"), json!(r#"{"a":{"b":[1,null]},"city":"Lagos"}"#), Value::Null],
        )
    }

    #[test]
    fn a_row_is_a_tree_whose_parts_fold() {
        let (f, r) = sample();
        assert_eq!(
            all(&f, &r, "", &[]),
            [
                " Id=7",
                "-Meta=",
                "  -a=",
                "    -b=",
                "       0=1",
                "       1=NULL",
                "   city=Lagos",
                " Note=NULL"
            ]
        );
        assert_eq!(
            all(&f, &r, "", &["1/a"]),
            [" Id=7", "-Meta=", "  +a=", "   city=Lagos", " Note=NULL"]
        );
        assert_eq!(all(&f, &r, "", &["1"]), [" Id=7", "+Meta=", " Note=NULL"]);
    }

    #[test]
    fn a_search_finds_names_and_values_and_shows_where_they_are() {
        let (f, r) = sample();
        assert_eq!(all(&f, &r, "lagos", &["1"]), ["-Meta=", "   city=Lagos"]);
        assert_eq!(
            all(&f, &r, "b", &[]),
            ["-Meta=", "  -a=", "    -b=", "       0=1", "       1=NULL"]
        );
        assert!(all(&f, &r, "null", &[]).is_empty(), "NULL is not a text");
        assert_eq!(all(&f, &r, "note", &[]), [" Note=NULL"]);
    }

    #[test]
    fn times_keep_every_digit_beside_the_readable_form() {
        let f = [Field::new("At", Type::Timestamp)];
        let l = lines(
            &f,
            &[json!("2026-12-24T08:00:00.123456789Z")],
            &Types::default(),
            Zone::UTC,
            "",
            &HashSet::new(),
        );
        assert_eq!(l[0].shown.text(), "2026-12-24 08:00:00.123");
        assert_eq!(l[0].note.as_deref(), Some("2026-12-24T08:00:00.123456789Z"));
    }

    #[test]
    fn bytes_that_do_not_decode_stay_bytes_and_say_why() {
        let mut f = Field::new("Body", Type::Bytes);
        f.read_as = Some("shop.v1.Money".into());
        let l = lines(
            &[f.clone()],
            &[json!("//8=")],
            &Types::default(),
            Zone::UTC,
            "",
            &HashSet::new(),
        );
        assert!(l[0].shown.text().contains("ffff"), "{l:?}");
        assert!(l[0].note.is_some());
        assert_eq!(
            row_for_export(&[f], &[json!("//8=")], &Types::default(), Format::Csv),
            [json!("//8=")]
        );
    }

    #[test]
    fn a_long_text_is_whole_in_the_panel() {
        let long = "word ".repeat(500);
        let f = [Field::new("Note", Type::String)];
        let l = lines(&f, &[json!(long)], &Types::default(), Zone::UTC, "", &HashSet::new());
        assert_eq!(l[0].shown.text(), long);
    }
}

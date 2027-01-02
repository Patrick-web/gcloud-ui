//! What rows on a screen are, whichever product they came from: one cell, and one row as a tree.

use crate::spanner::value::one_line;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sort {
    pub column: String,
    pub descending: bool,
}

/// A form that rows are written in, for a file or the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Json,
    JsonLines,
    Insert,
    /// Tabs between the cells, for pasting into a spreadsheet. Only for the clipboard.
    Text,
}

impl Format {
    pub const ALL: [Format; 4] = [Format::Csv, Format::Json, Format::JsonLines, Format::Insert];

    pub const fn label(self) -> &'static str {
        match self {
            Format::Csv => "CSV",
            Format::Json => "JSON",
            Format::JsonLines => "JSON Lines",
            Format::Insert => "INSERT statements",
            Format::Text => "text",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Format::Csv => "csv",
            Format::Json => "json",
            Format::JsonLines => "jsonl",
            Format::Insert => "sql",
            Format::Text => "txt",
        }
    }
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

/// One row as a tree: the line of each column, each followed by the parts of its value.
/// `folded` holds the keys of the lines that are shut.
pub fn tree(columns: impl Iterator<Item = (Line, Option<Value>)>, search: &str, folded: &HashSet<String>) -> Vec<Line> {
    let mut out = vec![];
    let search = search.trim().to_lowercase();
    for (mut head, opened) in columns {
        head.parts = opened.as_ref().map(size);
        let column = head.column;
        let mut mine = vec![head];
        if let Some(o) = &opened {
            branch(column, &[], o, &mut mine);
        }
        if !search.is_empty() {
            mine = keep_found(mine, &search);
        }
        fold(&mut mine, folded);
        out.extend(mine);
        if out.len() > MAX_LINES {
            out.truncate(MAX_LINES);
            break;
        }
    }
    out
}

pub fn cut(s: &str) -> String {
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

/// Drops what is inside of shut lines, and says which are open.
fn fold(lines: &mut Vec<Line>, folded: &HashSet<String>) {
    let mut shut: Option<Vec<String>> = None;
    lines.retain_mut(|l| {
        if let Some(s) = &shut {
            if l.path.starts_with(s) && l.path.len() > s.len() {
                return false;
            }
            shut = None;
        }
        if l.parts.is_some() {
            l.open = !folded.contains(&l.key());
            if !l.open {
                shut = Some(l.path.clone());
            }
        }
        true
    });
}

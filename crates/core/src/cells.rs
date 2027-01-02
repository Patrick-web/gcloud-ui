//! What rows on a screen are, whichever product they came from.

use serde::{Deserialize, Serialize};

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

    pub fn label(self) -> &'static str {
        match self {
            Format::Csv => "CSV",
            Format::Json => "JSON",
            Format::JsonLines => "JSON Lines",
            Format::Insert => "INSERT statements",
            Format::Text => "text",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Format::Csv => "csv",
            Format::Json => "json",
            Format::JsonLines => "jsonl",
            Format::Insert => "sql",
            Format::Text => "txt",
        }
    }
}

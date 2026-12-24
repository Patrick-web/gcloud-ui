//! Rows as text, for the clipboard and for files.

use super::sql::{quote_name, quote_part};
use super::value::{Type, literal, plain, readable};
use serde_json::{Map, Value};

pub type Columns = [(String, Type)];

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

/// Writes rows one by one, so that a file never has to fit in memory.
pub struct Writer {
    format: Format,
    columns: Vec<(String, Type)>,
    table: String,
    rows: usize,
}

impl Writer {
    pub fn new(format: Format, columns: &Columns, table: &str) -> Self {
        Self {
            format,
            columns: columns.to_vec(),
            table: table.to_string(),
            rows: 0,
        }
    }

    pub fn start(&self) -> String {
        match self.format {
            Format::Csv => csv_line(self.columns.iter().map(|(n, _)| n.clone())),
            Format::Text => tab_line(self.columns.iter().map(|(n, _)| n.clone())),
            Format::Json => "[".into(),
            _ => String::new(),
        }
    }

    pub fn row(&mut self, row: &[Value]) -> String {
        self.rows += 1;
        match self.format {
            // An empty field is NULL; an empty text is a pair of quotes.
            Format::Csv => csv_line(self.columns.iter().zip(row).map(|((_, t), v)| match v {
                Value::Null => String::new(),
                Value::Array(_) => readable(t, v).to_string(),
                v => plain(t, v),
            }))
            .replace_nulls(row),
            Format::Json => {
                let comma = if self.rows > 1 { ",\n" } else { "\n" };
                format!("{comma}{}", object(&self.columns, row))
            }
            Format::JsonLines => format!("{}\n", object(&self.columns, row)),
            Format::Text => tab_line(self.columns.iter().zip(row).map(|((_, t), v)| match v {
                Value::Null => String::new(),
                Value::Array(_) => readable(t, v).to_string(),
                v => plain(t, v),
            })),
            Format::Insert => format!("{};\n", insert(&self.table, &self.columns, row)),
        }
    }

    pub fn end(&self) -> String {
        match self.format {
            Format::Json => "\n]\n".into(),
            _ => String::new(),
        }
    }

    pub fn all(mut self, rows: &[&[Value]]) -> String {
        let mut out = self.start();
        for r in rows {
            out.push_str(&self.row(r));
        }
        out + &self.end()
    }
}

/// Keeps "nothing" and "an empty text" apart in CSV.
trait ReplaceNulls {
    fn replace_nulls(self, row: &[Value]) -> String;
}

impl ReplaceNulls for String {
    fn replace_nulls(self, row: &[Value]) -> String {
        if !row.iter().any(Value::is_null) {
            return self;
        }
        // Only nulls give a quoted empty field here that has to lose its quotes.
        let mut fields = split_quoted(self.trim_end_matches("\r\n"));
        for (f, v) in fields.iter_mut().zip(row) {
            if v.is_null() {
                f.clear();
            }
        }
        fields.join(",") + "\r\n"
    }
}

fn split_quoted(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        out.last_mut().expect("never empty").push(c);
    }
    out
}

/// A spreadsheet would run it as a formula.
fn risky(f: &str) -> bool {
    f.starts_with(['=', '+', '-', '@', '\t', '\r']) && f.parse::<f64>().is_err()
}

fn tab_line(fields: impl Iterator<Item = String>) -> String {
    let cells: Vec<String> = fields
        .map(|f| {
            format!(
                "{}{}",
                if risky(&f) { "'" } else { "" },
                f.replace(['\t', '\n', '\r'], " ")
            )
        })
        .collect();
    cells.join("\t") + "\n"
}

/// Every field is quoted. One that a spreadsheet would run as a formula gets an apostrophe,
/// except for plain numbers.
fn csv_line(fields: impl Iterator<Item = String>) -> String {
    let quoted: Vec<String> = fields
        .map(|f| {
            let risky = risky(&f);
            format!("\"{}{}\"", if risky { "'" } else { "" }, f.replace('"', "\"\""))
        })
        .collect();
    quoted.join(",") + "\r\n"
}

pub fn object(columns: &Columns, row: &[Value]) -> Value {
    let mut map = Map::new();
    for (i, ((name, t), v)) in columns.iter().zip(row).enumerate() {
        let mut key = if name.is_empty() { format!("_{i}") } else { name.clone() };
        while map.contains_key(&key) {
            key.push('_');
        }
        map.insert(key, readable(t, v));
    }
    Value::Object(map)
}

pub fn insert(table: &str, columns: &Columns, row: &[Value]) -> String {
    let names: Vec<String> = columns.iter().map(|(n, _)| quote_part(n)).collect();
    let values: Vec<String> = columns.iter().zip(row).map(|((_, t), v)| literal(t, v)).collect();
    format!(
        "INSERT INTO {} ({})\nVALUES ({})",
        quote_name(table),
        names.join(", "),
        values.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn columns() -> Vec<(String, Type)> {
        vec![
            ("Id".into(), Type::Int64),
            ("Note".into(), Type::String),
            ("Meta".into(), Type::Json),
        ]
    }

    #[test]
    fn text_has_one_line_for_each_row_and_no_formulas() {
        let row = [json!("-5"), json!("=A1\nb\tc"), Value::Null];
        assert_eq!(
            Writer::new(Format::Text, &columns(), "").all(&[&row]),
            "Id\tNote\tMeta\n-5\t'=A1 b c\t\n"
        );
    }

    #[test]
    fn csv_keeps_null_and_empty_apart_and_disarms_formulas() {
        let rows = [
            vec![json!("-5"), json!("=HYPERLINK(\"x\")"), Value::Null],
            vec![Value::Null, json!(""), json!("{\"a\":\"b,c\"}")],
        ];
        let rows: Vec<&[Value]> = rows.iter().map(Vec::as_slice).collect();
        let out = Writer::new(Format::Csv, &columns(), "").all(&rows);
        assert_eq!(
            out,
            "\"Id\",\"Note\",\"Meta\"\r\n\"-5\",\"'=HYPERLINK(\"\"x\"\")\",\r\n,\"\",\"{\"\"a\"\":\"\"b,c\"\"}\"\r\n"
        );
    }

    #[test]
    fn json_opens_nested_values_and_is_valid() {
        let row = [json!("1"), Value::Null, json!("{\"a\":[1]}")];
        let out = Writer::new(Format::Json, &columns(), "").all(&[&row, &row]);
        let read: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(read[1], json!({"Id": "1", "Note": null, "Meta": {"a": [1]}}));
        assert_eq!(Writer::new(Format::Json, &columns(), "").all(&[]).trim(), "[\n]");
        assert_eq!(
            Writer::new(Format::JsonLines, &columns(), "")
                .all(&[&row, &row])
                .lines()
                .count(),
            2
        );
    }

    #[test]
    fn insert_statements_carry_the_types() {
        let row = [json!("1"), json!("it's"), Value::Null];
        assert_eq!(
            insert("sales.Order", &columns(), &row),
            "INSERT INTO sales.`Order` (Id, Note, Meta)\nVALUES (1, 'it\\'s', NULL)"
        );
    }
}

//! One database: a SQLite file that answers GoogleSQL well enough for the app.

use super::model::{Change, Model, read};
use super::{functions, rewrite};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use cloud_core::spanner::sql::{Kind, classify, tokens};
use cloud_core::spanner::value::Type;
use rusqlite::types::Value as Stored;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn base64(bytes: &[u8]) -> String {
    BASE64.encode(bytes)
}

/// A refusal, as Spanner words it.
#[derive(Debug, Clone)]
pub struct Refusal {
    pub code: u16,
    pub status: &'static str,
    pub message: String,
}

impl Refusal {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self {
            code: 400,
            status: "INVALID_ARGUMENT",
            message: message.into(),
        }
    }

    pub fn aborted() -> Self {
        Self {
            code: 409,
            status: "ABORTED",
            message: "Transaction was aborted.".into(),
        }
    }
}

impl From<String> for Refusal {
    fn from(message: String) -> Self {
        Self::invalid(message)
    }
}

#[derive(Debug, Clone)]
pub struct Database {
    pub path: PathBuf,
    pub model: Model,
    pub protos: Option<Vec<u8>>,
    /// Only follow the schema: the file already holds everything.
    pub filled: bool,
}

pub struct Answer {
    pub fields: Vec<(String, Type)>,
    pub rows: Vec<Vec<Value>>,
    /// Rows changed, for DML.
    pub changed: Option<usize>,
}

pub fn open(path: &Path) -> Result<Connection, String> {
    let c = Connection::open_with_flags(path, OpenFlags::default()).map_err(|e| e.to_string())?;
    // A query comes from outside: it gets the one file, and no other (ATTACH, VACUUM INTO).
    c.set_limit(rusqlite::limits::Limit::SQLITE_LIMIT_ATTACHED, 0)
        .map_err(|e| e.to_string())?;
    c.busy_timeout(std::time::Duration::from_millis(50))
        .map_err(|e| e.to_string())?;
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=OFF; PRAGMA foreign_keys=ON;")
        .map_err(|e| e.to_string())?;
    functions::add(&c).map_err(|e| e.to_string())?;
    Ok(c)
}

/// The type of a written column. A bare name can be a message or an enum.
pub fn column_type(written: &str) -> Type {
    match Type::parse(written) {
        Type::Proto(name) if super::seed::pool().get_enum_by_name(&name).is_some() => Type::Enum(name),
        t => t,
    }
}

impl Database {
    pub fn create(path: PathBuf) -> Self {
        let db = Self {
            path,
            model: Model::default(),
            protos: None,
            filled: false,
        };
        db.write_information_schema().expect("write the information schema");
        db
    }

    fn declared(&mut self, written: &str) -> String {
        format!("BLOB_T{}", self.model.type_place(column_type(written)))
    }

    /// Applies a statement without refreshing the information schema.
    fn change(&mut self, c: &Connection, sql: &str) -> Result<(), String> {
        let q = rewrite::quote_name;
        let filled = self.filled;
        let run = |s: String| {
            if filled {
                Ok(())
            } else {
                c.execute_batch(&s).map_err(|e| e.to_string())
            }
        };
        let list = |names: &[(String, bool)]| {
            names
                .iter()
                .map(|(n, d)| format!("{}{}", q(n), if *d { " DESC" } else { "" }))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match read(sql)? {
            Change::CreateTable(t) => {
                if self.model.table(&t.name).is_some() {
                    return Err(format!("Duplicate name in schema: {}.", t.name));
                }
                let mut parts = vec![];
                for col in &t.columns {
                    let mut s = format!("{} {}", q(&col.name), self.declared(&col.written));
                    if col.not_null {
                        s.push_str(" NOT NULL");
                    }
                    if let Some(d) = &col.default {
                        s.push_str(&format!(" DEFAULT ({})", rewrite::to_sqlite(d, &self.model)?));
                    }
                    parts.push(s);
                }
                parts.push(format!("PRIMARY KEY ({})", list(&t.key)));
                if let Some((parent, rule)) = &t.parent {
                    let keys = self
                        .model
                        .table(parent)
                        .ok_or_else(|| format!("Table not found: {parent}"))?
                        .key
                        .clone();
                    let names: Vec<String> = keys.iter().map(|k| q(&k.0)).collect();
                    let names = names.join(", ");
                    parts.push(format!(
                        "FOREIGN KEY ({names}) REFERENCES {} ({names}) ON DELETE {rule}",
                        q(parent)
                    ));
                }
                run(format!("CREATE TABLE {} ({})", q(&t.name), parts.join(", ")))?;
                self.model.tables.push(t);
            }
            Change::CreateIndex(i) => {
                run(format!(
                    "CREATE {}INDEX {} ON {} ({})",
                    if i.unique { "UNIQUE " } else { "" },
                    q(&i.name),
                    q(&i.table),
                    list(&i.columns)
                ))?;
                self.model.indexes.push(i);
            }
            Change::CreateView(name, select) => {
                run(format!(
                    "CREATE VIEW {} AS {}",
                    q(&name),
                    rewrite::to_sqlite(&select, &self.model)?
                ))?;
                self.model.views.push((name, select));
            }
            Change::AddColumn(table, col) => {
                let kind = self.declared(&col.written);
                run(format!("ALTER TABLE {} ADD COLUMN {} {kind}", q(&table), q(&col.name)))?;
                let t = self
                    .model
                    .tables
                    .iter_mut()
                    .find(|t| t.name.eq_ignore_ascii_case(&table));
                t.ok_or_else(|| format!("Table not found: {table}"))?.columns.push(col);
            }
            Change::DropColumn(table, column) => {
                run(format!("ALTER TABLE {} DROP COLUMN {}", q(&table), q(&column)))?;
                if let Some(t) = self
                    .model
                    .tables
                    .iter_mut()
                    .find(|t| t.name.eq_ignore_ascii_case(&table))
                {
                    t.columns.retain(|c| !c.name.eq_ignore_ascii_case(&column));
                }
            }
            Change::Drop(what, name) => {
                if what == "TABLE" {
                    if let Some(child) = self
                        .model
                        .tables
                        .iter()
                        .find(|t| t.parent.as_ref().is_some_and(|p| p.0 == name))
                    {
                        return Err(format!(
                            "Cannot drop table {name} with interleaved tables: {}.",
                            child.name
                        ));
                    }
                    if let Some(i) = self.model.indexes.iter().find(|i| i.table == name) {
                        return Err(format!("Cannot drop table {name} with indices: {}.", i.name));
                    }
                }
                run(format!("DROP {what} {}", q(&name))).map_err(|_| format!("{} not found: {name}", title(what)))?;
                self.model.tables.retain(|t| t.name != name || what != "TABLE");
                self.model.indexes.retain(|t| t.name != name || what != "INDEX");
                self.model.views.retain(|t| t.0 != name || what != "VIEW");
                let gone = [what.to_string(), name];
                self.model.ddl.retain(|s| !names_it(s, &gone[0], &gone[1]));
                return Ok(());
            }
            Change::Nothing => {}
        }
        self.model.ddl.push(sql.trim().trim_end_matches(';').to_string());
        Ok(())
    }

    pub fn apply_ddl(&mut self, sql: &str) -> Result<(), String> {
        let c = open(&self.path)?;
        self.change(&c, sql)
    }

    pub fn insert(&mut self, table: &str, rows: &[Vec<Value>]) -> Result<(), String> {
        if self.filled {
            return Ok(());
        }
        let t = self
            .model
            .table(table)
            .ok_or_else(|| format!("Table not found: {table}"))?;
        let types: Vec<Type> = t.columns.iter().map(|c| column_type(&c.written)).collect();
        let marks = vec!["?"; types.len()].join(",");
        let sql = format!("INSERT INTO {} VALUES ({marks})", rewrite::quote_name(table));
        let mut c = open(&self.path)?;
        let tx = c.transaction().map_err(|e| e.to_string())?;
        {
            let mut s = tx.prepare(&sql).map_err(|e| e.to_string())?;
            for r in rows {
                let values = types.iter().zip(r).map(|(t, v)| to_stored(t, v));
                s.execute(rusqlite::params_from_iter(values))
                    .map_err(|e| format!("{table}: {e}"))?;
            }
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn write_information_schema(&self) -> Result<(), String> {
        let mut c = open(&self.path)?;
        let tx = c.transaction().map_err(|e| e.to_string())?;
        super::information::write(&tx, &self.model).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    /// Runs a query or DML on an open connection.
    pub fn run(&self, c: &Connection, sql: &str, params: &Value, types: &Value) -> Result<Answer, Refusal> {
        let kind = classify(sql);
        let rewritten = rewrite::to_sqlite(sql, &self.model)?;
        let mut s = c.prepare(&rewritten).map_err(|e| self.explain(sql, e))?;
        for i in 1..=s.parameter_count() {
            let Some(name) = s.parameter_name(i).map(|n| n.trim_start_matches('@').to_string()) else {
                continue;
            };
            let Some(v) = params.get(&name) else {
                return Err(Refusal::invalid(format!("No parameter found for binding: {name}")));
            };
            let t = Type::from_wire(&types[&name]);
            s.raw_bind_parameter(i, to_stored(&t, v))
                .map_err(|e| Refusal::invalid(e.to_string()))?;
        }
        let target = match &kind {
            Kind::Dml { table, .. } => self.model.table(table).cloned(),
            _ => None,
        };
        let mut fields: Vec<(String, Option<Type>)> = s
            .columns()
            .iter()
            .map(|col| {
                let place = col
                    .decl_type()
                    .and_then(|d| d.strip_prefix("BLOB_T")?.parse::<usize>().ok());
                let from_table = || target.as_ref()?.columns.iter().find(|c| c.name == col.name());
                let bool = (col.decl_type() == Some("BLOB_BOOL")).then_some(Type::Bool);
                let t = place
                    .and_then(|p| self.model.types.get(p).cloned())
                    .or(bool)
                    .or_else(|| from_table().map(|c| column_type(&c.written)));
                (col.name().to_string(), t)
            })
            .collect();
        // SQLite names a column without an alias after its text; Spanner leaves it empty.
        for f in &mut fields {
            if f.1.is_none() && f.0.contains(['(', ' ', '\'']) || f.0.parse::<f64>().is_ok() {
                f.0.clear();
            }
        }
        let mut raw: Vec<Vec<Stored>> = vec![];
        let width = fields.len();
        let mut rows = s.raw_query();
        while let Some(r) = rows.next().map_err(|e| self.explain(sql, e))? {
            raw.push(
                (0..width)
                    .map(|i| r.get_ref(i).map(Stored::from).unwrap_or(Stored::Null))
                    .collect(),
            );
        }
        drop(rows);
        let changed = matches!(kind, Kind::Dml { .. }).then(|| c.changes() as usize);
        let fields: Vec<(String, Type)> = fields
            .into_iter()
            .enumerate()
            .map(|(i, (n, t))| (n, t.unwrap_or_else(|| guess(raw.iter().map(|r| &r[i])))))
            .collect();
        let rows = raw
            .iter()
            .map(|r| r.iter().zip(&fields).map(|(v, (_, t))| from_stored(t, v)).collect())
            .collect();
        Ok(Answer { fields, rows, changed })
    }

    /// Turns what SQLite says into what Spanner would say.
    fn explain(&self, sql: &str, e: rusqlite::Error) -> Refusal {
        let text = match &e {
            rusqlite::Error::SqliteFailure(f, m) => {
                use rusqlite::ErrorCode::*;
                if matches!(f.code, DatabaseBusy | DatabaseLocked) {
                    return Refusal::aborted();
                }
                m.clone().unwrap_or_else(|| f.to_string())
            }
            rusqlite::Error::SqlInputError { msg, .. } => msg.clone(),
            other => other.to_string(),
        };
        let at = |word: &str| {
            let place = tokens(sql)
                .iter()
                .find(|t| t.name(sql).eq_ignore_ascii_case(word))
                .map_or(sql.len(), |t| t.range.start);
            let line = sql[..place].matches('\n').count() + 1;
            let column = place - sql[..place].rfind('\n').map_or(0, |i| i + 1) + 1;
            format!("[at {line}:{column}]")
        };
        let after = |mark: &str| {
            text.split_once(mark)
                .map(|(_, r)| r.trim().trim_matches('"').to_string())
        };
        if let Some(name) = after("no such column: ") {
            let short = name.rsplit('.').next().unwrap_or(&name).trim_matches('"');
            return Refusal::invalid(format!("Unrecognized name: {name} {}", at(short)));
        }
        if let Some(name) = after("no such table: ") {
            let name = name.trim_start_matches("main.");
            return Refusal::invalid(format!(
                "Table not found: {name} {}",
                at(name.rsplit('.').next().unwrap_or(name))
            ));
        }
        if let Some(name) = after("no such function: ") {
            return Refusal::invalid(format!("Function not found: {name} {}", at(&name)));
        }
        if let Some(rest) = text.strip_prefix("near \"") {
            let word = rest.split('"').next().unwrap_or_default();
            return Refusal::invalid(format!("Syntax error: Unexpected \"{word}\" {}", at(word)));
        }
        if text.contains("incomplete input") {
            return Refusal::invalid(format!("Syntax error: Unexpected end of statement {}", at("\0")));
        }
        if let Some(columns) = after("UNIQUE constraint failed: ") {
            let table = columns.split('.').next().unwrap_or_default().to_string();
            return Refusal {
                code: 409,
                status: "ALREADY_EXISTS",
                message: format!("Row in table {table} already exists"),
            };
        }
        if text.contains("constraint failed") {
            let message = match after("NOT NULL constraint failed: ") {
                Some(c) => format!("{c} must not be NULL."),
                None => "Integrity constraint violation: parent and child rows do not match.".into(),
            };
            return Refusal {
                code: 400,
                status: "FAILED_PRECONDITION",
                message,
            };
        }
        Refusal::invalid(text)
    }
}

fn title(word: &str) -> String {
    word[..1].to_string() + &word[1..].to_lowercase()
}

fn names_it(statement: &str, what: &str, name: &str) -> bool {
    match (read(statement), what) {
        (Ok(Change::CreateTable(t)), "TABLE") => t.name == name,
        (Ok(Change::AddColumn(t, _)), "TABLE") => t == name,
        (Ok(Change::CreateIndex(i)), "INDEX") => i.name == name,
        (Ok(Change::CreateView(n, _)), "VIEW") => n == name,
        _ => false,
    }
}

fn guess<'a>(mut values: impl Iterator<Item = &'a Stored>) -> Type {
    match values.find(|v| !matches!(v, Stored::Null)) {
        Some(Stored::Real(_)) => Type::Float64,
        Some(Stored::Text(t)) if t.len() == 30 && t.ends_with('Z') && t.as_bytes()[10] == b'T' => Type::Timestamp,
        Some(Stored::Text(_)) => Type::String,
        Some(Stored::Blob(_)) => Type::Bytes,
        _ => Type::Int64,
    }
}

/// From the API's form to SQLite's.
pub fn to_stored(t: &Type, v: &Value) -> Stored {
    match (t, v) {
        (_, Value::Null) => Stored::Null,
        (_, Value::Bool(b)) => Stored::Integer(i64::from(*b)),
        (Type::Int64 | Type::Enum(_), Value::String(s)) => s.parse().map_or(Stored::Text(s.clone()), Stored::Integer),
        (Type::Float64 | Type::Float32, Value::Number(n)) => Stored::Real(n.as_f64().unwrap_or_default()),
        (Type::Numeric, Value::String(s)) => match s.parse::<f64>() {
            // Kept as text when a double cannot hold every digit.
            Ok(f) if s.trim_matches(['-', '0']).replace('.', "").len() <= 15 => Stored::Real(f),
            _ => Stored::Text(s.clone()),
        },
        (Type::Bytes | Type::Proto(_), Value::String(s)) => BASE64.decode(s).map_or(Stored::Null, Stored::Blob),
        (Type::Timestamp, Value::String(s)) => Stored::Text(rewrite::full_time(s)),
        (Type::Array(e), Value::Array(items)) => {
            let items: Vec<Value> = items
                .iter()
                .map(|i| match to_stored(e, i) {
                    Stored::Integer(n) if **e != Type::Bool => json!(n),
                    Stored::Text(t) => json!(t),
                    _ => i.clone(),
                })
                .collect();
            Stored::Text(Value::Array(items).to_string())
        }
        (_, Value::String(s)) => Stored::Text(s.clone()),
        (_, Value::Number(n)) => n
            .as_i64()
            .map_or(Stored::Real(n.as_f64().unwrap_or_default()), Stored::Integer),
        (_, other) => Stored::Text(other.to_string()),
    }
}

/// From SQLite's form to the API's.
fn from_stored(t: &Type, v: &Stored) -> Value {
    match (t, v) {
        (_, Stored::Null) => Value::Null,
        (Type::Bool, Stored::Integer(i)) => json!(*i != 0),
        (Type::Array(e), Stored::Text(s)) => match serde_json::from_str(s) {
            Ok(Value::Array(items)) => items
                .iter()
                .map(|i| match i {
                    Value::Number(n) if matches!(**e, Type::Int64 | Type::Enum(_)) => json!(n.to_string()),
                    other => other.clone(),
                })
                .collect(),
            _ => Value::Null,
        },
        (Type::Timestamp, Stored::Text(s)) => json!(rewrite::short_time(s)),
        (Type::Numeric, Stored::Real(f)) => json!(f.to_string()),
        (Type::Float64 | Type::Float32, Stored::Integer(i)) => json!(*i as f64),
        (Type::Float64 | Type::Float32, Stored::Real(f)) => json!(f),
        (_, Stored::Integer(i)) => json!(i.to_string()),
        (_, Stored::Real(f)) => json!(f),
        (_, Stored::Text(s)) => json!(s),
        (_, Stored::Blob(b)) => json!(base64(b)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_query_cannot_reach_other_files() {
        let folder = tempfile::tempdir().unwrap();
        let c = super::open(&folder.path().join("a.db")).unwrap();
        let other = folder.path().join("written.db");
        assert!(c.execute_batch(&format!("ATTACH '{}' AS x", other.display())).is_err());
        assert!(c.execute_batch(&format!("VACUUM INTO '{}'", other.display())).is_err());
        assert!(!other.exists());
    }
}

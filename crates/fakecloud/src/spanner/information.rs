//! INFORMATION_SCHEMA, written from the model as ordinary tables.

use super::model::Model;
use super::store::column_type;
use cloud_core::spanner::value::Type;
use rusqlite::types::Value as V;
use rusqlite::{Result, Transaction};

const TABLES: &[(&str, &[&str])] = &[
    (
        "TABLES",
        &[
            "TABLE_CATALOG",
            "TABLE_SCHEMA",
            "TABLE_NAME",
            "TABLE_TYPE",
            "PARENT_TABLE_NAME",
            "ON_DELETE_ACTION",
            "SPANNER_STATE",
            "INTERLEAVE_TYPE",
            "ROW_DELETION_POLICY_EXPRESSION",
        ],
    ),
    (
        "COLUMNS",
        &[
            "TABLE_CATALOG",
            "TABLE_SCHEMA",
            "TABLE_NAME",
            "COLUMN_NAME",
            "ORDINAL_POSITION",
            "COLUMN_DEFAULT",
            "IS_NULLABLE",
            "SPANNER_TYPE",
            "IS_GENERATED",
            "GENERATION_EXPRESSION",
            "IS_STORED",
        ],
    ),
    (
        "COLUMN_OPTIONS",
        &[
            "TABLE_CATALOG",
            "TABLE_SCHEMA",
            "TABLE_NAME",
            "COLUMN_NAME",
            "OPTION_NAME",
            "OPTION_TYPE",
            "OPTION_VALUE",
        ],
    ),
    (
        "INDEXES",
        &[
            "TABLE_CATALOG",
            "TABLE_SCHEMA",
            "TABLE_NAME",
            "INDEX_NAME",
            "INDEX_TYPE",
            "PARENT_TABLE_NAME",
            "IS_UNIQUE",
            "IS_NULL_FILTERED",
            "INDEX_STATE",
            "SPANNER_IS_MANAGED",
        ],
    ),
    (
        "INDEX_COLUMNS",
        &[
            "TABLE_CATALOG",
            "TABLE_SCHEMA",
            "TABLE_NAME",
            "INDEX_NAME",
            "INDEX_TYPE",
            "COLUMN_NAME",
            "ORDINAL_POSITION",
            "COLUMN_ORDERING",
            "IS_NULLABLE",
            "SPANNER_TYPE",
        ],
    ),
    (
        "REFERENTIAL_CONSTRAINTS",
        &[
            "CONSTRAINT_CATALOG",
            "CONSTRAINT_SCHEMA",
            "CONSTRAINT_NAME",
            "UNIQUE_CONSTRAINT_CATALOG",
            "UNIQUE_CONSTRAINT_SCHEMA",
            "UNIQUE_CONSTRAINT_NAME",
            "MATCH_OPTION",
            "UPDATE_RULE",
            "DELETE_RULE",
            "SPANNER_STATE",
        ],
    ),
    (
        "KEY_COLUMN_USAGE",
        &[
            "CONSTRAINT_CATALOG",
            "CONSTRAINT_SCHEMA",
            "CONSTRAINT_NAME",
            "TABLE_CATALOG",
            "TABLE_SCHEMA",
            "TABLE_NAME",
            "COLUMN_NAME",
            "ORDINAL_POSITION",
            "POSITION_IN_UNIQUE_CONSTRAINT",
        ],
    ),
    (
        "TABLE_CONSTRAINTS",
        &[
            "CONSTRAINT_CATALOG",
            "CONSTRAINT_SCHEMA",
            "CONSTRAINT_NAME",
            "TABLE_CATALOG",
            "TABLE_SCHEMA",
            "TABLE_NAME",
            "CONSTRAINT_TYPE",
        ],
    ),
    (
        "CHECK_CONSTRAINTS",
        &[
            "CONSTRAINT_CATALOG",
            "CONSTRAINT_SCHEMA",
            "CONSTRAINT_NAME",
            "CHECK_CLAUSE",
            "SPANNER_STATE",
        ],
    ),
];

fn t(s: impl Into<String>) -> V {
    V::Text(s.into())
}

fn option(s: Option<impl Into<String>>) -> V {
    s.map_or(V::Null, |s| V::Text(s.into()))
}

fn split(name: &str) -> (String, String) {
    match name.split_once('.') {
        Some((s, n)) => (s.into(), n.into()),
        None => (String::new(), name.into()),
    }
}

fn written(kind: &str) -> String {
    match column_type(kind) {
        Type::Proto(n) => format!("PROTO<{n}>"),
        Type::Enum(n) => format!("ENUM<{n}>"),
        _ => kind.to_string(),
    }
}

pub fn write(tx: &Transaction, m: &Model) -> Result<()> {
    for (name, columns) in TABLES {
        let list: Vec<String> = columns
            .iter()
            .map(|c| {
                let bool = matches!(*c, "IS_UNIQUE" | "IS_NULL_FILTERED" | "SPANNER_IS_MANAGED");
                format!("\"{c}\" {}", if bool { "BLOB_BOOL" } else { "BLOB" })
            })
            .collect();
        tx.execute_batch(&format!(
            "DROP TABLE IF EXISTS \"INFORMATION_SCHEMA.{name}\"; CREATE TABLE \"INFORMATION_SCHEMA.{name}\" ({})",
            list.join(", ")
        ))?;
    }
    let add = |table: &str, row: Vec<V>| -> Result<()> {
        let marks = vec!["?"; row.len()].join(",");
        let mut s = tx.prepare_cached(&format!("INSERT INTO \"INFORMATION_SCHEMA.{table}\" VALUES ({marks})"))?;
        s.execute(rusqlite::params_from_iter(row)).map(|_| ())
    };
    let none = || V::Null;
    let table = |name: &str, kind: &str, parent: V, rule: V, policy: V| {
        let (s, n) = split(name);
        add(
            "TABLES",
            vec![t(""), t(s), t(n), t(kind), parent, rule, t("COMMITTED"), none(), policy],
        )
    };
    let column = |table: &str, i: usize, name: &str, kind: &str, null: bool, default: V, generated: V| {
        let (s, n) = split(table);
        let is = if matches!(generated, V::Null) {
            "NEVER"
        } else {
            "ALWAYS"
        };
        let stored = if matches!(generated, V::Null) { none() } else { t("YES") };
        let null = if null { "YES" } else { "NO" };
        let place = V::Integer(i as i64 + 1);
        add(
            "COLUMNS",
            vec![
                t(""),
                t(s),
                t(n),
                t(name),
                place,
                default,
                t(null),
                t(kind),
                t(is),
                generated,
                stored,
            ],
        )
    };
    for (name, columns) in TABLES {
        let full = format!("INFORMATION_SCHEMA.{name}");
        table(&full, "VIEW", none(), none(), none())?;
        for (i, c) in columns.iter().enumerate() {
            let kind = if c.contains("POSITION") { "INT64" } else { "STRING(MAX)" };
            column(&full, i, c, kind, true, none(), none())?;
        }
    }
    for x in &m.tables {
        let (schema, name) = split(&x.name);
        let (parent, rule) = match &x.parent {
            Some((p, r)) => (t(split(p).1), t(r.clone())),
            None => (none(), none()),
        };
        table(&x.name, "BASE TABLE", parent, rule, option(x.row_deletion.clone()))?;
        for (i, c) in x.columns.iter().enumerate() {
            column(
                &x.name,
                i,
                &c.name,
                &written(&c.written),
                !c.not_null,
                option(c.default.clone()),
                option(c.generated.clone()),
            )?;
            for (k, v) in &c.options {
                let place = [t(""), t(schema.clone()), t(name.clone()), t(c.name.clone())];
                let row = place.into_iter().chain([t(k.clone()), t("BOOL"), t(v.clone())]);
                add("COLUMN_OPTIONS", row.collect())?;
            }
        }
        let kind_of = |c: &str| {
            x.columns
                .iter()
                .find(|k| k.name == c)
                .map(|k| written(&k.written))
                .unwrap_or_default()
        };
        let index = |i: &str, kind: &str, unique: bool, filtered: bool, state: V| {
            add(
                "INDEXES",
                vec![
                    t(""),
                    t(schema.clone()),
                    t(name.clone()),
                    t(i),
                    t(kind),
                    t(""),
                    V::Integer(unique.into()),
                    V::Integer(filtered.into()),
                    state,
                    V::Integer(0),
                ],
            )
        };
        let index_column = |i: &str, kind: &str, c: &str, place: V, order: V| {
            add(
                "INDEX_COLUMNS",
                vec![
                    t(""),
                    t(schema.clone()),
                    t(name.clone()),
                    t(i),
                    t(kind),
                    t(c),
                    place,
                    order,
                    t("NO"),
                    t(kind_of(c)),
                ],
            )
        };
        let order = |desc: bool| t(if desc { "DESC" } else { "ASC" });
        index("PRIMARY_KEY", "PRIMARY_KEY", true, false, none())?;
        let pk = format!("PK_{name}");
        let constraint = |n: &str, kind: &str| {
            add(
                "TABLE_CONSTRAINTS",
                vec![
                    t(""),
                    t(schema.clone()),
                    t(n),
                    t(""),
                    t(schema.clone()),
                    t(name.clone()),
                    t(kind),
                ],
            )
        };
        let usage = |n: &str, c: &str, i: usize, to: V| {
            add(
                "KEY_COLUMN_USAGE",
                vec![
                    t(""),
                    t(schema.clone()),
                    t(n),
                    t(""),
                    t(schema.clone()),
                    t(name.clone()),
                    t(c),
                    V::Integer(i as i64 + 1),
                    to,
                ],
            )
        };
        constraint(&pk, "PRIMARY KEY")?;
        for (i, (c, desc)) in x.key.iter().enumerate() {
            index_column("PRIMARY_KEY", "PRIMARY_KEY", c, V::Integer(i as i64 + 1), order(*desc))?;
            usage(&pk, c, i, none())?;
        }
        for ix in m.indexes.iter().filter(|i| i.table == x.name) {
            index(&ix.name, "INDEX", ix.unique, ix.null_filtered, t("READ_WRITE"))?;
            for (i, (c, desc)) in ix.columns.iter().enumerate() {
                index_column(&ix.name, "INDEX", c, V::Integer(i as i64 + 1), order(*desc))?;
            }
            for c in &ix.stored {
                index_column(&ix.name, "INDEX", c, none(), none())?;
            }
        }
        for (n, columns, to, _) in &x.foreign_keys {
            constraint(n, "FOREIGN KEY")?;
            let (to_schema, to_name) = split(to);
            add(
                "REFERENTIAL_CONSTRAINTS",
                vec![
                    t(""),
                    t(schema.clone()),
                    t(n.clone()),
                    t(""),
                    t(to_schema),
                    t(format!("PK_{to_name}")),
                    t("SIMPLE"),
                    t("NO ACTION"),
                    t("NO ACTION"),
                    t("COMMITTED"),
                ],
            )?;
            for (i, c) in columns.iter().enumerate() {
                usage(n, c, i, V::Integer(i as i64 + 1))?;
            }
        }
        for (n, clause) in &x.checks {
            constraint(n, "CHECK")?;
            add(
                "CHECK_CONSTRAINTS",
                vec![
                    t(""),
                    t(schema.clone()),
                    t(n.clone()),
                    t(clause.clone()),
                    t("COMMITTED"),
                ],
            )?;
        }
        for c in x.columns.iter().filter(|c| c.not_null) {
            let n = format!("CK_IS_NOT_NULL_{name}_{}", c.name);
            constraint(&n, "CHECK")?;
            add(
                "CHECK_CONSTRAINTS",
                vec![
                    t(""),
                    t(schema.clone()),
                    t(n),
                    t(format!("{} IS NOT NULL", c.name)),
                    t("COMMITTED"),
                ],
            )?;
        }
    }
    for (name, select) in &m.views {
        table(name, "VIEW", none(), none(), none())?;
        // The seeded view takes its columns from one table.
        let from = m.tables.iter().find(|x| select.contains(&format!("FROM {}", x.name)));
        let head = select.split("FROM").next().unwrap_or_default();
        let columns = from
            .into_iter()
            .flat_map(|x| &x.columns)
            .filter(|c| head.contains(&format!(".{}", c.name)));
        for (i, c) in columns.enumerate() {
            column(name, i, &c.name, &written(&c.written), true, none(), none())?;
        }
    }
    Ok(())
}

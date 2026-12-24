//! A database's tables, read from INFORMATION_SCHEMA rows, and its DDL.

use super::sql::{TokenKind, quote_name, tokens};
use super::value::Type;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

pub const TABLES: &str = "SELECT TABLE_SCHEMA, TABLE_NAME, TABLE_TYPE, PARENT_TABLE_NAME, ON_DELETE_ACTION, \
ROW_DELETION_POLICY_EXPRESSION FROM INFORMATION_SCHEMA.TABLES ORDER BY TABLE_SCHEMA, TABLE_NAME";
pub const COLUMNS: &str = "SELECT TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, SPANNER_TYPE, IS_NULLABLE, COLUMN_DEFAULT, \
GENERATION_EXPRESSION, IS_STORED FROM INFORMATION_SCHEMA.COLUMNS ORDER BY TABLE_SCHEMA, TABLE_NAME, ORDINAL_POSITION";
pub const OPTIONS: &str = "SELECT TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, OPTION_NAME, OPTION_VALUE \
FROM INFORMATION_SCHEMA.COLUMN_OPTIONS ORDER BY TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, OPTION_NAME";
pub const INDEXES: &str = "SELECT i.TABLE_SCHEMA, i.TABLE_NAME, i.INDEX_NAME, i.INDEX_TYPE, i.IS_UNIQUE, \
i.IS_NULL_FILTERED, i.INDEX_STATE, i.SPANNER_IS_MANAGED, c.COLUMN_NAME, c.ORDINAL_POSITION, c.COLUMN_ORDERING \
FROM INFORMATION_SCHEMA.INDEXES AS i JOIN INFORMATION_SCHEMA.INDEX_COLUMNS AS c \
ON i.TABLE_SCHEMA = c.TABLE_SCHEMA AND i.TABLE_NAME = c.TABLE_NAME AND i.INDEX_NAME = c.INDEX_NAME \
ORDER BY i.TABLE_SCHEMA, i.TABLE_NAME, i.INDEX_NAME, c.ORDINAL_POSITION";
pub const FOREIGN_KEYS: &str = "SELECT r.CONSTRAINT_NAME, k.TABLE_SCHEMA, k.TABLE_NAME, k.COLUMN_NAME, \
u.TABLE_SCHEMA AS TO_SCHEMA, u.TABLE_NAME AS TO_TABLE, u.COLUMN_NAME AS TO_COLUMN, r.DELETE_RULE \
FROM INFORMATION_SCHEMA.REFERENTIAL_CONSTRAINTS AS r \
JOIN INFORMATION_SCHEMA.KEY_COLUMN_USAGE AS k \
ON k.CONSTRAINT_SCHEMA = r.CONSTRAINT_SCHEMA AND k.CONSTRAINT_NAME = r.CONSTRAINT_NAME \
JOIN INFORMATION_SCHEMA.KEY_COLUMN_USAGE AS u \
ON u.CONSTRAINT_SCHEMA = r.UNIQUE_CONSTRAINT_SCHEMA AND u.CONSTRAINT_NAME = r.UNIQUE_CONSTRAINT_NAME \
AND u.ORDINAL_POSITION = k.POSITION_IN_UNIQUE_CONSTRAINT \
ORDER BY r.CONSTRAINT_NAME, k.ORDINAL_POSITION";
pub const CHECKS: &str = "SELECT t.TABLE_SCHEMA, t.TABLE_NAME, c.CONSTRAINT_NAME, c.CHECK_CLAUSE \
FROM INFORMATION_SCHEMA.CHECK_CONSTRAINTS AS c JOIN INFORMATION_SCHEMA.TABLE_CONSTRAINTS AS t \
ON t.CONSTRAINT_SCHEMA = c.CONSTRAINT_SCHEMA AND t.CONSTRAINT_NAME = c.CONSTRAINT_NAME \
WHERE t.CONSTRAINT_TYPE = 'CHECK' ORDER BY c.CONSTRAINT_NAME";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TableKind {
    Table,
    View,
    System,
}

impl TableKind {
    pub fn label(self) -> &'static str {
        match self {
            TableKind::Table => "Tables",
            TableKind::View => "Views",
            TableKind::System => "System tables",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub kind: Type,
    /// As written, with its length: `STRING(36)`.
    pub written: String,
    pub nullable: bool,
    pub default: Option<String>,
    pub generated: Option<String>,
    /// Such as `allow_commit_timestamp`, with their values.
    pub options: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPart {
    pub column: String,
    pub descending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    pub name: String,
    pub kind: String,
    pub unique: bool,
    pub null_filtered: bool,
    pub managed: bool,
    pub state: String,
    pub columns: Vec<KeyPart>,
    pub stored: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignKey {
    pub name: String,
    pub from: String,
    pub columns: Vec<String>,
    pub to: String,
    pub to_columns: Vec<String>,
    pub on_delete: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// With its schema when it has a named one: `sales.Orders`.
    pub name: String,
    pub kind: TableKind,
    pub parent: Option<String>,
    pub on_delete: Option<String>,
    pub row_deletion: Option<String>,
    pub columns: Vec<Column>,
    pub key: Vec<KeyPart>,
    pub indexes: Vec<Index>,
    pub checks: Vec<(String, String)>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn sql_name(&self) -> String {
        quote_name(&self.name)
    }

    pub fn is_key(&self, column: &str) -> bool {
        self.key.iter().any(|k| k.column == column)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Schema {
    /// Tables, views, system tables; parents before their children.
    pub tables: Vec<Table>,
    pub foreign_keys: Vec<ForeignKey>,
}

/// The answers to the queries above, each row as JSON values.
#[derive(Debug, Clone, Default)]
pub struct Rows {
    pub tables: Vec<Vec<Value>>,
    pub columns: Vec<Vec<Value>>,
    pub options: Vec<Vec<Value>>,
    pub indexes: Vec<Vec<Value>>,
    pub foreign_keys: Vec<Vec<Value>>,
    pub checks: Vec<Vec<Value>>,
}

fn text(row: &[Value], i: usize) -> String {
    match row.get(i) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => if *b { "YES" } else { "NO" }.into(),
        _ => String::new(),
    }
}

fn optional(row: &[Value], i: usize) -> Option<String> {
    Some(text(row, i)).filter(|s| !s.is_empty())
}

fn full_name(schema: &str, name: &str) -> String {
    if schema.is_empty() {
        name.into()
    } else {
        format!("{schema}.{name}")
    }
}

impl Schema {
    pub fn read(rows: &Rows) -> Schema {
        let mut found: BTreeMap<(TableKind, String), Table> = BTreeMap::new();
        for r in &rows.tables {
            let schema = text(r, 0);
            let kind = match schema.as_str() {
                "INFORMATION_SCHEMA" | "SPANNER_SYS" => TableKind::System,
                _ if text(r, 2) == "VIEW" => TableKind::View,
                _ => TableKind::Table,
            };
            let name = full_name(&schema, &text(r, 1));
            let table = Table {
                name: name.clone(),
                kind,
                parent: optional(r, 3).map(|p| full_name(&schema, &p)),
                on_delete: optional(r, 4),
                row_deletion: optional(r, 5),
                columns: vec![],
                key: vec![],
                indexes: vec![],
                checks: vec![],
            };
            found.insert((kind, name), table);
        }
        let mut by_name: HashMap<String, &mut Table> = found.iter_mut().map(|(k, t)| (k.1.clone(), t)).collect();
        for r in &rows.columns {
            if let Some(t) = by_name.get_mut(&full_name(&text(r, 0), &text(r, 1))) {
                let written = text(r, 3);
                t.columns.push(Column {
                    name: text(r, 2),
                    kind: Type::parse(&written),
                    written,
                    nullable: text(r, 4) != "NO",
                    default: optional(r, 5),
                    generated: optional(r, 6),
                    options: vec![],
                });
            }
        }
        for r in &rows.options {
            let table = by_name.get_mut(&full_name(&text(r, 0), &text(r, 1)));
            if let Some(c) = table.and_then(|t| t.columns.iter_mut().find(|c| c.name == text(r, 2))) {
                c.options.push((text(r, 3), text(r, 4)));
            }
        }
        for r in &rows.indexes {
            let Some(t) = by_name.get_mut(&full_name(&text(r, 0), &text(r, 1))) else {
                continue;
            };
            let (name, kind, column) = (text(r, 2), text(r, 3), text(r, 8));
            let part = KeyPart {
                column: column.clone(),
                descending: text(r, 10).starts_with("DESC"),
            };
            if kind == "PRIMARY_KEY" {
                t.key.push(part);
                continue;
            }
            if t.indexes.last().is_none_or(|i| i.name != name) {
                t.indexes.push(Index {
                    name,
                    kind,
                    unique: text(r, 4) == "YES",
                    null_filtered: text(r, 5) == "YES",
                    managed: text(r, 7) == "YES",
                    state: text(r, 6),
                    columns: vec![],
                    stored: vec![],
                });
            }
            let index = t.indexes.last_mut().expect("just added");
            // A stored column has no place in the order.
            if r.get(9).is_none_or(Value::is_null) {
                index.stored.push(column);
            } else {
                index.columns.push(part);
            }
        }
        for r in &rows.checks {
            // Every NOT NULL column also has such a check, which the column list already tells.
            if let Some(t) = by_name.get_mut(&full_name(&text(r, 0), &text(r, 1)))
                && !text(r, 2).starts_with("CK_IS_NOT_NULL_")
            {
                t.checks.push((text(r, 2), text(r, 3)));
            }
        }
        let mut foreign_keys: Vec<ForeignKey> = vec![];
        for r in &rows.foreign_keys {
            let name = text(r, 0);
            let from = full_name(&text(r, 1), &text(r, 2));
            if foreign_keys.last().is_none_or(|k| k.name != name || k.from != from) {
                foreign_keys.push(ForeignKey {
                    name,
                    from,
                    columns: vec![],
                    to: full_name(&text(r, 4), &text(r, 5)),
                    to_columns: vec![],
                    on_delete: text(r, 7),
                });
            }
            let key = foreign_keys.last_mut().expect("just added");
            key.columns.push(text(r, 3));
            key.to_columns.push(text(r, 6));
        }
        Schema {
            tables: family_order(found.into_values().collect()),
            foreign_keys,
        }
    }

    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name.eq_ignore_ascii_case(name))
    }

    pub fn children(&self, name: &str) -> impl Iterator<Item = &Table> {
        self.tables.iter().filter(move |t| t.parent.as_deref() == Some(name))
    }

    /// How deep the table is interleaved.
    pub fn depth(&self, table: &Table) -> usize {
        let mut depth = 0;
        let mut parent = table.parent.as_deref();
        while let Some(p) = parent {
            depth += 1;
            parent = self.table(p).and_then(|t| t.parent.as_deref()).filter(|_| depth < 10);
        }
        depth
    }

    /// The foreign key a column belongs to, when it points somewhere.
    pub fn points_to(&self, table: &str, column: &str) -> Option<&ForeignKey> {
        self.foreign_keys
            .iter()
            .find(|k| k.from == table && k.columns.iter().any(|c| c == column))
    }

    /// Its own foreign keys, and those of other tables that point at it.
    pub fn keys_of(&self, table: &str) -> (Vec<&ForeignKey>, Vec<&ForeignKey>) {
        let of = |end: fn(&ForeignKey) -> &str| self.foreign_keys.iter().filter(|k| end(k) == table).collect();
        (of(|k| &k.from), of(|k| &k.to))
    }

    /// The tables that fit the search, with the parents that show where they are.
    pub fn search(&self, query: &str) -> Vec<&Table> {
        let query = query.trim();
        if query.is_empty() {
            return self.tables.iter().collect();
        }
        let mut keep = std::collections::HashSet::new();
        for t in self.tables.iter().filter(|t| fits(&t.name, query)) {
            let mut at = Some(t);
            while let Some(t) = at {
                if !keep.insert(t.name.as_str()) {
                    break;
                }
                at = t.parent.as_deref().and_then(|p| self.table(p));
            }
        }
        self.tables.iter().filter(|t| keep.contains(t.name.as_str())).collect()
    }
}

/// Any part of the name, every word in any order, or the initials: `cph` finds `CustomerPriceHistory`.
pub fn fits(name: &str, query: &str) -> bool {
    let lower = name.to_lowercase();
    let words = query.to_lowercase();
    if words.split_whitespace().all(|w| lower.contains(w)) {
        return true;
    }
    let initials: String = initials(name).into_iter().flat_map(|(_, c)| c.to_lowercase()).collect();
    query.len() > 1 && initials.starts_with(&words)
}

/// The first letter of every word in the last part of a name, with its place.
pub(super) fn initials(name: &str) -> Vec<(usize, char)> {
    let start = name.rfind('.').map_or(0, |dot| dot + 1);
    let mut before = '_';
    let mut out = vec![];
    for (i, c) in name[start..].char_indices() {
        if c.is_alphanumeric() && (before == '_' || (c.is_uppercase() && !before.is_uppercase())) {
            out.push((start + i, c));
        }
        before = c;
    }
    out
}

/// Every child directly after its parent.
fn family_order(tables: Vec<Table>) -> Vec<Table> {
    let names: std::collections::HashSet<String> = tables.iter().map(|t| t.name.clone()).collect();
    let mut children: HashMap<String, Vec<Table>> = HashMap::new();
    let mut roots = vec![];
    for t in tables {
        match t.parent.clone().filter(|p| names.contains(p) && *p != t.name) {
            Some(p) => children.entry(p).or_default().push(t),
            None => roots.push(t),
        }
    }
    fn place(t: Table, children: &mut HashMap<String, Vec<Table>>, out: &mut Vec<Table>) {
        let mine = children.remove(&t.name).unwrap_or_default();
        out.push(t);
        for c in mine {
            place(c, children, out);
        }
    }
    let mut out = vec![];
    for t in roots {
        place(t, &mut children, &mut out);
    }
    out
}

/// The statements that concern one table: its own, its indexes, and later changes to it.
pub fn ddl_of<'a>(statements: &'a [String], table: &str) -> Vec<&'a str> {
    statements
        .iter()
        .map(String::as_str)
        .filter(|s| concerns(s, table))
        .collect()
}

fn concerns(statement: &str, table: &str) -> bool {
    let t: Vec<_> = tokens(statement)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    let word = |i: usize| {
        t.get(i)
            .map(|t| t.text(statement).to_ascii_uppercase())
            .unwrap_or_default()
    };
    // The first name after TABLE or VIEW, or after ON for an index.
    let from = match word(0).as_str() {
        "CREATE" | "ALTER" => match t.iter().position(|w| {
            ["TABLE", "VIEW", "INDEX"]
                .iter()
                .any(|k| w.text(statement).eq_ignore_ascii_case(k))
        }) {
            Some(i) if word(i) == "INDEX" => t.iter().position(|w| w.text(statement).eq_ignore_ascii_case("ON")),
            other => other,
        },
        _ => None,
    };
    let Some(mut i) = from.map(|i| i + 1) else {
        return false;
    };
    while matches!(word(i).as_str(), "IF" | "NOT" | "EXISTS") {
        i += 1;
    }
    let mut name = String::new();
    while let Some(part) = t.get(i) {
        name.push_str(&part.name(statement));
        if t.get(i + 1).is_none_or(|d| d.text(statement) != ".") {
            break;
        }
        name.push('.');
        i += 2;
    }
    name.eq_ignore_ascii_case(table)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// A small shop, used by the other tests of this module too.
    pub fn shop() -> Schema {
        let rows = |v: Value| -> Vec<Vec<Value>> { serde_json::from_value(v).unwrap() };
        Schema::read(&Rows {
            tables: rows(json!([
                ["", "Customers", "BASE TABLE", null, null, null],
                ["", "Lines", "BASE TABLE", "Orders", "CASCADE", null],
                [
                    "",
                    "Orders",
                    "BASE TABLE",
                    null,
                    null,
                    "OLDER_THAN(CreatedAt, INTERVAL 30 DAY)"
                ],
                ["", "OpenOrders", "VIEW", null, null, null],
                ["INFORMATION_SCHEMA", "TABLES", "VIEW", null, null, null],
                ["sales", "Order", "BASE TABLE", null, null, null]
            ])),
            columns: rows(json!([
                ["", "Customers", "Id", "STRING(36)", "NO", null, null, null],
                ["", "Orders", "Id", "INT64", "NO", null, null, null],
                ["", "Orders", "CustomerId", "STRING(36)", "YES", null, null, null],
                ["", "Orders", "Status", "STRING(MAX)", "NO", "'NEW'", null, null],
                ["", "Orders", "Meta", "JSON", "YES", null, null, null],
                ["", "Orders", "Detail", "PROTO<shop.v1.Order>", "YES", null, null, null],
                ["", "Orders", "CreatedAt", "TIMESTAMP", "NO", null, null, null],
                ["", "Lines", "Id", "INT64", "NO", null, null, null],
                ["", "Lines", "Line", "INT64", "NO", null, null, null]
            ])),
            options: rows(json!([["", "Orders", "CreatedAt", "allow_commit_timestamp", "TRUE"]])),
            indexes: rows(json!([
                [
                    "",
                    "Customers",
                    "PRIMARY_KEY",
                    "PRIMARY_KEY",
                    true,
                    false,
                    null,
                    false,
                    "Id",
                    "1",
                    "ASC"
                ],
                [
                    "",
                    "Lines",
                    "PRIMARY_KEY",
                    "PRIMARY_KEY",
                    true,
                    false,
                    null,
                    false,
                    "Id",
                    "1",
                    "ASC"
                ],
                [
                    "",
                    "Lines",
                    "PRIMARY_KEY",
                    "PRIMARY_KEY",
                    true,
                    false,
                    null,
                    false,
                    "Line",
                    "2",
                    "DESC"
                ],
                [
                    "",
                    "Orders",
                    "ByStatus",
                    "INDEX",
                    false,
                    true,
                    "READ_WRITE",
                    false,
                    "Status",
                    "1",
                    "ASC"
                ],
                [
                    "",
                    "Orders",
                    "ByStatus",
                    "INDEX",
                    false,
                    true,
                    "READ_WRITE",
                    false,
                    "CustomerId",
                    null,
                    null
                ],
                [
                    "",
                    "Orders",
                    "PRIMARY_KEY",
                    "PRIMARY_KEY",
                    true,
                    false,
                    null,
                    false,
                    "Id",
                    "1",
                    "ASC"
                ]
            ])),
            foreign_keys: rows(json!([[
                "FK_Customer",
                "",
                "Orders",
                "CustomerId",
                "",
                "Customers",
                "Id",
                "NO ACTION"
            ]])),
            checks: rows(json!([
                ["", "Orders", "CK_IS_NOT_NULL_Orders_Id", "Id IS NOT NULL"],
                ["", "Orders", "CK_Status", "Status != ''"]
            ])),
        })
    }

    #[test]
    fn the_schema_is_read_with_children_under_their_parent() {
        let s = shop();
        let names: Vec<_> = s.tables.iter().map(|t| (t.name.as_str(), t.kind, s.depth(t))).collect();
        assert_eq!(
            names,
            [
                ("Customers", TableKind::Table, 0),
                ("Orders", TableKind::Table, 0),
                ("Lines", TableKind::Table, 1),
                ("sales.Order", TableKind::Table, 0),
                ("OpenOrders", TableKind::View, 0),
                ("INFORMATION_SCHEMA.TABLES", TableKind::System, 0),
            ]
        );
        let orders = s.table("orders").unwrap();
        assert_eq!(orders.key.len(), 1);
        assert_eq!(orders.indexes[0].stored, ["CustomerId"]);
        assert!(orders.indexes[0].null_filtered);
        assert_eq!(orders.checks, [("CK_Status".into(), "Status != ''".into())]);
        assert_eq!(orders.column("Status").unwrap().default.as_deref(), Some("'NEW'"));
        assert!(s.table("Lines").unwrap().key[1].descending);
        assert_eq!(s.points_to("Orders", "CustomerId").unwrap().to, "Customers");
        assert_eq!(s.table("sales.Order").unwrap().sql_name(), "sales.`Order`");
    }

    #[test]
    fn a_column_knows_its_options_and_a_table_who_points_at_it() {
        let s = shop();
        let orders = s.table("Orders").unwrap();
        let options = &orders.column("CreatedAt").unwrap().options;
        assert_eq!(
            options[..],
            [("allow_commit_timestamp".to_string(), "TRUE".to_string())]
        );
        assert!(orders.column("Id").unwrap().options.is_empty());
        let (own, others) = s.keys_of("Orders");
        assert_eq!((own.len(), others.len()), (1, 0));
        assert_eq!(s.keys_of("Customers").1[0].from, "Orders");
    }

    #[test]
    fn a_table_is_found_by_part_words_or_initials_and_keeps_its_parent() {
        let s = shop();
        let names = |q| s.search(q).iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("lin"), ["Orders", "Lines"]);
        assert_eq!(names("  "), s.tables.iter().map(|t| t.name.clone()).collect::<Vec<_>>());
        assert!(names("zzz").is_empty());
        assert!(fits("CustomerPriceHistory", "cph"));
        assert!(fits("customer_price_history", "cph"));
        assert!(fits("CustomerPriceHistory", "hist cust"));
        assert!(!fits("CustomerPriceHistory", "xph"));
    }

    #[test]
    fn the_ddl_of_one_table_leaves_out_its_namesakes() {
        let all: Vec<String> = [
            "CREATE TABLE Orders (\n  Id INT64 -- ON Lines\n) PRIMARY KEY(Id)",
            "CREATE TABLE OrdersArchive (Id INT64) PRIMARY KEY(Id)",
            "CREATE UNIQUE NULL_FILTERED INDEX ByStatus ON Orders(Status)",
            "CREATE INDEX Orders ON Other(Id)",
            "ALTER TABLE `Orders` ADD CONSTRAINT x CHECK (Id > 0)",
            "CREATE TABLE sales.Orders (Id INT64) PRIMARY KEY(Id)",
        ]
        .map(String::from)
        .into();
        let mine = ddl_of(&all, "Orders");
        assert_eq!(mine.len(), 3);
        assert!(mine[0].contains("Orders (") && mine[1].contains("ByStatus") && mine[2].contains("CHECK"));
        assert_eq!(ddl_of(&all, "sales.Orders").len(), 1);
    }
}

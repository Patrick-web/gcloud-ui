//! What the editor offers while one writes: datasets, tables, columns and nested fields.

use super::sql::{Used, quote_name, used};
use super::{Field, TableRef};
use crate::spanner::complete::{About, Offer};
use crate::spanner::sql::{TokenKind, keywords, tokens};
use std::ops::Range;

const FUNCTIONS: [&str; 20] = [
    "ANY_VALUE",
    "APPROX_COUNT_DISTINCT",
    "ARRAY_AGG",
    "ARRAY_LENGTH",
    "AVG",
    "CAST",
    "COALESCE",
    "CONCAT",
    "COUNT",
    "COUNTIF",
    "DATE",
    "DATE_TRUNC",
    "IFNULL",
    "MAX",
    "MIN",
    "SAFE_CAST",
    "SUBSTR",
    "SUM",
    "TIMESTAMP_TRUNC",
    "UNNEST",
];
const MOST: usize = 50;

/// The names that are known so far.
#[derive(Default)]
pub struct Names<'a> {
    pub datasets: Vec<&'a str>,
    /// Of the datasets that were listed.
    pub tables: Vec<&'a TableRef>,
    /// Of the tables whose schema was read.
    pub schemas: Vec<(&'a TableRef, &'a [Field])>,
}

impl Names<'_> {
    fn fields_of(&self, dataset: &str, table: &str) -> Option<&[Field]> {
        let found = self.schemas.iter().find(|(t, _)| t.dataset == dataset && t.id == table);
        found.map(|(_, f)| *f)
    }
}

/// The part that is being typed, and what can stand there.
pub fn offers(sql: &str, cursor: usize, names: &Names) -> (Range<usize>, Vec<Offer>) {
    let cursor = cursor.min(sql.len());
    let head = &sql[..cursor];
    let path_char = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '`' | '-');
    let start = head
        .char_indices()
        .rev()
        .take_while(|(_, c)| path_char(*c))
        .last()
        .map_or(cursor, |(i, _)| i);
    let written = &head[start..];
    let mut parts: Vec<&str> = written.split('.').map(|p| p.trim_matches('`')).collect();
    let word = parts.pop().unwrap_or_default();
    let typed = cursor - word.len()..cursor;
    let all = tokens(head);
    // Inside a text or a comment nothing is offered.
    let inside = all
        .last()
        .is_some_and(|t| t.range.end == cursor && matches!(t.kind, TokenKind::String | TokenKind::Comment));
    if inside {
        return (typed, vec![]);
    }
    let previous = all
        .iter()
        .rfind(|t| t.range.end <= start && t.kind != TokenKind::Comment)
        .map(|t| t.text(head).to_ascii_uppercase());
    let found = match previous.as_deref() {
        Some("FROM" | "JOIN") => places(&parts, names),
        _ if parts.is_empty() => everything(sql, names),
        _ => members(sql, &parts, names),
    };
    (typed, rank(found, word))
}

fn offer(label: &str, detail: impl Into<String>, about: About) -> Offer {
    Offer {
        label: label.to_string(),
        insert: quote_name(label),
        detail: detail.into(),
        about,
    }
}

/// What can stand where a table is named.
fn places(parts: &[&str], names: &Names) -> Vec<Offer> {
    let datasets = || names.datasets.iter().map(|d| offer(d, "dataset", About::Table));
    match parts.last() {
        // A project, or nothing yet.
        None => datasets().collect(),
        Some(last) if !names.datasets.contains(last) => datasets().collect(),
        Some(dataset) => names
            .tables
            .iter()
            .filter(|t| t.dataset == *dataset)
            .map(|t| offer(&t.id, t.kind.word(), About::Table))
            .collect(),
    }
}

fn column(f: &Field) -> Offer {
    let mut detail = f.kind.clone();
    if f.mode == super::Mode::Repeated {
        detail = format!("ARRAY of {detail}");
    }
    offer(&f.name, detail, About::Column)
}

/// The fields that a name of the statement stands for: a table, or what `UNNEST` opened.
fn fields_of<'a>(name: &str, all: &[Used], names: &'a Names, depth: usize) -> Option<&'a [Field]> {
    let named = |u: &&Used| match &u.alias {
        Some(a) => a == name,
        None => u.parts.last().is_some_and(|p| p == name),
    };
    let found = all.iter().find(named)?;
    if let Some((dataset, table)) = found.table()
        && let Some(fields) = names.fields_of(dataset, table)
    {
        return Some(fields);
    }
    // A path into another name, as `UNNEST(o.items)`.
    if depth > 4 {
        return None;
    }
    let parts: Vec<&str> = found.parts.iter().map(String::as_str).collect();
    walk(&parts, all, names, depth + 1)
}

/// The fields at a path, which starts with a name of the statement or with a column.
fn walk<'a>(parts: &[&str], all: &[Used], names: &'a Names, depth: usize) -> Option<&'a [Field]> {
    let (first, rest) = parts.split_first()?;
    let (mut fields, rest) = match fields_of(first, all, names, depth) {
        Some(fields) => (fields, rest),
        None => {
            let mut tables = all.iter().filter_map(|u| names.fields_of(u.table()?.0, u.table()?.1));
            (tables.find(|f| f.iter().any(|f| f.name == *first))?, parts)
        }
    };
    for part in rest {
        fields = &fields.iter().find(|f| f.name == *part)?.fields;
    }
    Some(fields)
}

fn members(sql: &str, parts: &[&str], names: &Names) -> Vec<Offer> {
    match walk(parts, &used(sql), names, 0) {
        Some(fields) => fields.iter().map(column).collect(),
        None => places(parts, names),
    }
}

fn everything(sql: &str, names: &Names) -> Vec<Offer> {
    let all = used(sql);
    let mut out = vec![];
    for u in &all {
        if let Some((dataset, table)) = u.table()
            && let Some(fields) = names.fields_of(dataset, table)
        {
            out.extend(fields.iter().map(column));
        }
        if let Some(alias) = &u.alias {
            out.push(offer(alias, u.parts.join("."), About::Table));
        }
    }
    out.extend(keywords().map(|k| Offer {
        label: k.to_string(),
        insert: k.to_string(),
        detail: String::new(),
        about: About::Keyword,
    }));
    out.extend(FUNCTIONS.iter().map(|f| Offer {
        label: f.to_string(),
        insert: format!("{f}("),
        detail: "function".into(),
        about: About::Function,
    }));
    out
}

/// Those that start like the word, in the order columns, tables, functions, keywords.
fn rank(mut offers: Vec<Offer>, word: &str) -> Vec<Offer> {
    let word = word.to_ascii_lowercase();
    offers.retain(|o| o.label.to_ascii_lowercase().starts_with(&word));
    let order = |a: &About| match a {
        About::Column => 0,
        About::Table => 1,
        About::Function => 2,
        About::Keyword => 3,
    };
    offers.sort_by_key(|o| order(&o.about));
    let mut seen = std::collections::HashSet::new();
    offers.retain(|o| seen.insert(o.label.clone()));
    offers.truncate(MOST);
    offers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bigquery::{Mode, TableKind};

    fn field(name: &str, kind: &str, mode: Mode, fields: Vec<Field>) -> Field {
        Field {
            name: name.into(),
            kind: kind.into(),
            mode,
            fields,
            ..Default::default()
        }
    }

    fn table(dataset: &str, id: &str) -> TableRef {
        TableRef {
            project: "northwind-prod-4481".into(),
            dataset: dataset.into(),
            id: id.into(),
            kind: TableKind::Table,
        }
    }

    /// `|` is the cursor.
    fn labels(sql: &str) -> Vec<String> {
        let cursor = sql.find('|').unwrap();
        let sql = sql.replace('|', "");
        let (orders, logs) = (table("sales", "orders"), table("sales", "web-logs"));
        let leaf = |n, k| field(n, k, Mode::Nullable, vec![]);
        let fields = vec![
            leaf("order_id", "INT64"),
            field(
                "customer",
                "STRUCT",
                Mode::Nullable,
                vec![
                    leaf("email", "STRING"),
                    field("address", "STRUCT", Mode::Nullable, vec![leaf("city", "STRING")]),
                ],
            ),
            field("items", "STRUCT", Mode::Repeated, vec![leaf("sku", "STRING")]),
        ];
        let names = Names {
            datasets: vec!["sales", "analytics"],
            tables: vec![&orders, &logs],
            schemas: vec![(&orders, &fields)],
        };
        let (_, found) = offers(&sql, cursor, &names);
        found.into_iter().map(|o| o.insert).collect()
    }

    #[test]
    fn datasets_and_their_tables_are_offered_after_from() {
        assert_eq!(labels("select * from sa|"), ["sales"]);
        assert_eq!(labels("select * from sales.|"), ["orders", "`web-logs`"]);
        assert_eq!(labels("select * from northwind-prod-4481.an|"), ["analytics"]);
        assert_eq!(labels("select * from `northwind-prod-4481`.sales.o|"), ["orders"]);
    }

    #[test]
    fn columns_and_nested_fields_are_offered() {
        assert_eq!(labels("select ord| from sales.orders")[0], "order_id");
        assert_eq!(labels("select customer.| from sales.orders"), ["email", "address"]);
        assert_eq!(labels("select o.customer.address.| from sales.orders o"), ["city"]);
        assert_eq!(labels("select o.cu| from sales.orders as o"), ["customer"]);
        assert_eq!(labels("select i.| from sales.orders o, unnest(o.items) as i"), ["sku"]);
    }

    #[test]
    fn nothing_is_offered_inside_a_text() {
        assert!(labels("select 'sa|").is_empty());
        assert!(labels("select 1 -- sa|").is_empty());
    }
}

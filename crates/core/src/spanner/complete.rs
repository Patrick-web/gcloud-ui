//! What the editor offers while SQL is being written.

use super::schema::{Schema, TableKind, fits};
use super::sql::{TokenKind, keywords, quote_name, quote_part, statement_at, tables_used, tokens};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum About {
    Column,
    Table,
    Function,
    Keyword,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub label: String,
    pub insert: String,
    pub detail: String,
    pub about: About,
}

const FUNCTIONS: &[(&str, &str)] = &[
    ("ANY_VALUE", "any value of the group"),
    ("ARRAY_AGG", "the group as an array"),
    ("ARRAY_LENGTH", "number of elements"),
    ("AVG", "average"),
    ("CAST", "CAST(x AS type)"),
    ("COALESCE", "first value that is not NULL"),
    ("CONCAT", "joins texts"),
    ("COUNT", "number of rows"),
    ("COUNTIF", "rows that fit"),
    ("CURRENT_DATE", "today"),
    ("CURRENT_TIMESTAMP", "now"),
    ("DATE_DIFF", "DATE_DIFF(a, b, DAY)"),
    ("DATE_TRUNC", "DATE_TRUNC(d, MONTH)"),
    ("EXTRACT", "EXTRACT(YEAR FROM t)"),
    ("FORMAT_TIMESTAMP", "FORMAT_TIMESTAMP(pattern, t)"),
    ("FROM_BASE64", "text to bytes"),
    ("GENERATE_UUID", "a new random id"),
    ("IFNULL", "a value in place of NULL"),
    ("JSON_QUERY", "part of a JSON value, as JSON"),
    ("JSON_VALUE", "part of a JSON value, as text"),
    ("LENGTH", "number of characters"),
    ("LOWER", "small letters"),
    ("MAX", "largest"),
    ("MIN", "smallest"),
    ("PENDING_COMMIT_TIMESTAMP", "the time of this commit"),
    ("REGEXP_CONTAINS", "REGEXP_CONTAINS(text, r'...')"),
    ("REPLACE", "replaces part of a text"),
    ("ROUND", "rounds a number"),
    ("SAFE_CAST", "CAST that gives NULL when it fails"),
    ("SPLIT", "a text as an array"),
    ("STARTS_WITH", "STARTS_WITH(text, start)"),
    ("STRPOS", "place of a text, 0 when absent"),
    ("SUBSTR", "part of a text"),
    ("SUM", "sum"),
    ("TIMESTAMP_DIFF", "TIMESTAMP_DIFF(a, b, HOUR)"),
    ("TIMESTAMP_SUB", "TIMESTAMP_SUB(t, INTERVAL 1 DAY)"),
    ("TIMESTAMP_TRUNC", "TIMESTAMP_TRUNC(t, DAY)"),
    ("TO_BASE64", "bytes to text"),
    ("TRIM", "without outer spaces"),
    ("UPPER", "capital letters"),
];

const MOST: usize = 50;

/// The offers for the text before the cursor, best first, and the part they replace.
pub fn offers(sql: &str, cursor: usize, schema: Option<&Schema>) -> (Range<usize>, Vec<Offer>) {
    let all = tokens(sql);
    let at = all.iter().position(|t| t.range.start < cursor && cursor <= t.range.end);
    let here = at.map(|i| &all[i]);
    if here.is_some_and(|t| {
        matches!(
            t.kind,
            TokenKind::String | TokenKind::Comment | TokenKind::Number | TokenKind::Param
        )
    }) {
        return (cursor..cursor, vec![]);
    }
    let typed = here.filter(|t| t.kind == TokenKind::Word);
    let range = typed.map_or(cursor..cursor, |t| t.range.start..cursor);
    let word = &sql[range.clone()];
    let before: Vec<_> = all
        .iter()
        .filter(|t| t.range.end <= range.start && t.kind != TokenKind::Comment)
        .collect();
    let last = before.last().map(|t| t.text(sql)).unwrap_or_default();

    let statement = statement_at(sql, cursor).map(|r| &sql[r]).unwrap_or(sql);
    let used = tables_used(statement);
    let mut out = vec![];

    if last == "." {
        // After `alias.` only its columns make sense; after `schema.` its tables.
        let owner = before.iter().rev().nth(1).map(|t| t.name(sql)).unwrap_or_default();
        if let Some(s) = schema {
            let table = used
                .iter()
                .find(|(_, a)| a.eq_ignore_ascii_case(&owner))
                .map(|(t, _)| t.as_str());
            if let Some(t) = table.and_then(|t| s.table(t)) {
                columns_of(t, word, &mut out);
            }
            let prefix = format!("{}.", owner.to_lowercase());
            for t in s.tables.iter().filter(|t| t.name.to_lowercase().starts_with(&prefix)) {
                let short = &t.name[prefix.len()..];
                if fits(short, word) {
                    out.push(table_offer(short, quote_part(short), t.kind));
                }
            }
        }
        return (range, rank(out, word));
    }
    if word.is_empty() && !matches!(last.to_ascii_uppercase().as_str(), "FROM" | "JOIN" | "UPDATE" | "INTO") {
        return (range, vec![]);
    }
    let wants_table = ["FROM", "JOIN", "UPDATE", "INTO"]
        .iter()
        .any(|w| last.eq_ignore_ascii_case(w));
    if let Some(s) = schema {
        if !wants_table {
            for (name, _) in &used {
                if let Some(t) = s.table(name) {
                    columns_of(t, word, &mut out);
                }
            }
        }
        for t in s
            .tables
            .iter()
            .filter(|t| fits(&t.name, word) && (t.kind != TableKind::System || !word.is_empty()))
        {
            out.push(table_offer(&t.name, t.sql_name(), t.kind));
        }
    }
    if !wants_table {
        let up = word.to_uppercase();
        out.extend(
            FUNCTIONS
                .iter()
                .filter(|(f, _)| f.starts_with(&up))
                .map(|(f, d)| Offer {
                    label: f.to_string(),
                    insert: format!("{f}("),
                    detail: d.to_string(),
                    about: About::Function,
                }),
        );
        out.extend(keywords().filter(|k| k.starts_with(&up)).map(|k| Offer {
            label: k.to_string(),
            insert: k.to_string(),
            detail: String::new(),
            about: About::Keyword,
        }));
    }
    (range, rank(out, word))
}

fn table_offer(label: &str, insert: String, kind: TableKind) -> Offer {
    Offer {
        label: label.to_string(),
        insert,
        detail: match kind {
            TableKind::View => "view",
            _ => "table",
        }
        .into(),
        about: About::Table,
    }
}

fn columns_of(t: &super::schema::Table, word: &str, out: &mut Vec<Offer>) {
    for c in t.columns.iter().filter(|c| fits(&c.name, word)) {
        let key = if t.is_key(&c.name) { " · key" } else { "" };
        out.push(Offer {
            label: c.name.clone(),
            insert: quote_part(&c.name),
            detail: format!("{} · {}{key}", c.written, quote_name(&t.name)),
            about: About::Column,
        });
    }
}

/// What starts with the word first, then columns, tables, functions, keywords.
fn rank(mut offers: Vec<Offer>, word: &str) -> Vec<Offer> {
    let lower = word.to_lowercase();
    let mut seen = std::collections::HashSet::new();
    offers.retain(|o| seen.insert((o.label.clone(), o.about)));
    offers.sort_by_key(|o| {
        let label = o.label.to_lowercase();
        (label != lower, !label.starts_with(&lower), o.about)
    });
    offers.truncate(MOST);
    offers
}

#[cfg(test)]
mod tests {
    use super::super::schema::tests::shop;
    use super::*;

    /// `|` marks the cursor.
    fn at(text: &str) -> (String, Vec<String>) {
        let cursor = text.find('|').unwrap();
        let sql = text.replacen('|', "", 1);
        let (range, offers) = offers(&sql, cursor, Some(&shop()));
        (sql[range].to_string(), offers.into_iter().map(|o| o.insert).collect())
    }

    #[test]
    fn columns_come_from_the_tables_in_the_statement() {
        let (word, found) = at("SELECT Sta| FROM Orders WHERE 1 = 1; SELECT * FROM Lines");
        assert_eq!(word, "Sta");
        assert_eq!(found[0], "Status");
        assert!(!at("SELECT Sta| FROM Lines").1.contains(&"Status".to_string()));
    }

    #[test]
    fn an_alias_and_a_dot_offer_only_its_columns() {
        let (_, found) = at("SELECT o.| FROM Orders AS o JOIN Lines l ON l.Id = o.Id");
        assert_eq!(found, ["Id", "CustomerId", "Status", "Meta", "Detail", "CreatedAt"]);
        assert_eq!(at("SELECT l.L| FROM Orders o JOIN Lines l").1, ["Line"]);
    }

    #[test]
    fn tables_come_after_from_and_reserved_names_are_quoted() {
        let (_, found) = at("SELECT * FROM |");
        assert!(found.contains(&"Orders".to_string()) && !found.contains(&"SELECT".to_string()));
        assert!(at("SELECT * FROM order|").1.contains(&"sales.`Order`".to_string()));
        assert_eq!(at("SELECT * FROM sales.|").1, ["`Order`"]);
    }

    #[test]
    fn functions_and_keywords_are_offered_but_nothing_inside_text() {
        assert_eq!(at("SELECT JSON_V|").1, ["JSON_VALUE("]);
        assert!(at("SEL|").1.contains(&"SELECT".to_string()));
        assert!(at("SELECT 'Sta|' FROM Orders").1.is_empty());
        assert!(at("SELECT 1 -- Sta|").1.is_empty());
        assert!(at("SELECT 1 |").1.is_empty());
    }
}

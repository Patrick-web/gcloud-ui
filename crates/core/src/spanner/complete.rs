//! What the editor offers while SQL is being written.

use super::proto::Types;
use super::schema::{Schema, TableKind, fits, initials};
use super::sql::{TokenKind, keywords, quote_name, quote_part, statement_at, tables_used, tokens};
use super::value::Type;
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

/// The offers after `o.Detail.` or `Detail.ship_to.`: fields of a protobuf column.
pub fn fields_at(sql: &str, cursor: usize, schema: &Schema, types: &Types) -> Option<(Range<usize>, Vec<Offer>)> {
    let all: Vec<_> = tokens(sql)
        .into_iter()
        .filter(|t| t.range.start < cursor && t.kind != TokenKind::Comment)
        .collect();
    let typed = all
        .last()
        .filter(|t| t.kind == TokenKind::Word && cursor <= t.range.end)
        .map(|t| t.range.start);
    let range = typed.unwrap_or(cursor)..cursor;
    // The names before it, back to where the chain of dots starts.
    let mut before = all.iter().rev().skip(usize::from(typed.is_some()));
    let mut chain = vec![];
    while before.next().is_some_and(|t| t.text(sql) == ".") {
        chain.insert(0, before.next()?.name(sql));
    }
    let statement = statement_at(sql, cursor).map(|r| &sql[r]).unwrap_or(sql);
    let used = tables_used(statement);
    let owner = used
        .iter()
        .find(|(_, a)| chain.first().is_some_and(|c| a.eq_ignore_ascii_case(c)));
    let (column, path) = match owner {
        Some((table, _)) => (schema.table(table)?.column(chain.get(1)?)?, chain.get(2..)?),
        None => {
            let mut tables = used.iter().filter_map(|(t, _)| schema.table(t));
            (tables.find_map(|t| t.column(chain.first()?))?, chain.get(1..)?)
        }
    };
    let Type::Proto(message) = &column.kind else {
        return None;
    };
    let word = &sql[range.clone()];
    let fields = types.fields(message, path)?;
    let offers = fields.into_iter().filter(|f| fits(&f.name, word)).map(|f| Offer {
        insert: quote_part(&f.name),
        label: f.name,
        detail: f.kind,
        about: About::Column,
    });
    Some((range, rank(offers.collect(), word)))
}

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

/// What a part of the text is, for its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    Keyword,
    Type,
    Function,
    Name,
    Param,
    Hint,
    String,
    Number,
    Comment,
}

const TYPES: &[&str] = &[
    "ARRAY",
    "BOOL",
    "BYTES",
    "DATE",
    "FLOAT32",
    "FLOAT64",
    "INT64",
    "INTERVAL",
    "JSON",
    "NUMERIC",
    "STRING",
    "STRUCT",
    "TIMESTAMP",
    "TOKENLIST",
    "UUID",
];

/// The parts of GoogleSQL text that have a colour, from start to end.
pub fn paint(sql: &str) -> Vec<(Range<usize>, Paint)> {
    let all = tokens(sql);
    let mut hint = 0;
    let mut out = vec![];
    for (i, t) in all.iter().enumerate() {
        let text = t.text(sql);
        let next = all.get(i + 1).map(|n| n.text(sql)).unwrap_or_default();
        let before = i.checked_sub(1).map(|b| all[b].text(sql)).unwrap_or_default();
        if hint > 0 || (text == "@" && next == "{") || text == "@{" {
            hint += usize::from(text.ends_with('{'));
            hint = match text {
                "@" => 1,
                "{" if before == "@" => 1,
                "}" => 0,
                _ => hint,
            };
            out.push((t.range.clone(), Paint::Hint));
            continue;
        }
        let paint = match t.kind {
            TokenKind::Comment => Paint::Comment,
            TokenKind::String => Paint::String,
            TokenKind::Number => Paint::Number,
            TokenKind::Param => Paint::Param,
            TokenKind::QuotedName => Paint::Name,
            TokenKind::Word => {
                let up = text.to_ascii_uppercase();
                let word = keywords().any(|k| k == up);
                if before == "." {
                    Paint::Name
                } else if TYPES.contains(&up.as_str()) && next != "(" {
                    Paint::Type
                } else if next == "(" && (!word || matches!(up.as_str(), "IF" | "CAST" | "EXTRACT")) {
                    Paint::Function
                } else if word {
                    Paint::Keyword
                } else {
                    Paint::Name
                }
            }
            _ => continue,
        };
        out.push((t.range.clone(), paint));
    }
    out
}

/// What the name at this place is: the part of the text, a title and lines about it.
pub fn about(sql: &str, at: usize, schema: Option<&Schema>) -> Option<(Range<usize>, String, Vec<String>)> {
    let all = tokens(sql);
    let i = all
        .iter()
        .position(|t| t.range.contains(&at))
        .or_else(|| all.iter().position(|t| t.range.end == at))?;
    let t = &all[i];
    if !matches!(t.kind, TokenKind::Word | TokenKind::QuotedName) {
        return None;
    }
    let name = t.name(sql);
    let next = all.get(i + 1).map(|n| n.text(sql)).unwrap_or_default();
    if next == "(" {
        let (f, d) = FUNCTIONS.iter().find(|(f, _)| f.eq_ignore_ascii_case(&name))?;
        return Some((t.range.clone(), f.to_string(), vec![d.to_string()]));
    }
    let schema = schema?;
    let before = |back: usize| i.checked_sub(back).map(|b| all[b].name(sql)).unwrap_or_default();
    let owner = if i >= 2 && all[i - 1].text(sql) == "." {
        before(2)
    } else {
        String::new()
    };
    let full = if owner.is_empty() {
        name.clone()
    } else {
        format!("{owner}.{name}")
    };
    if let Some(t2) = schema.table(&full) {
        let mut lines = vec![match t2.kind {
            TableKind::View => format!("View with {} columns", t2.columns.len()),
            _ => format!("Table with {} columns", t2.columns.len()),
        }];
        let key: Vec<&str> = t2.key.iter().map(|k| k.column.as_str()).collect();
        if !key.is_empty() {
            lines.push(format!("Key: {}", key.join(", ")));
        }
        return Some((t.range.clone(), t2.name.clone(), lines));
    }
    let statement = statement_at(sql, at).map(|r| &sql[r]).unwrap_or(sql);
    let used = tables_used(statement);
    let (table, c) = used
        .iter()
        .filter(|(table, alias)| {
            owner.is_empty() || alias.eq_ignore_ascii_case(&owner) || table.eq_ignore_ascii_case(&owner)
        })
        .filter_map(|(table, _)| schema.table(table))
        .find_map(|t| Some((t, t.column(&name)?)))?;
    let mut lines = vec![format!("{}{}", c.written, if c.nullable { "" } else { " NOT NULL" })];
    if table.is_key(&c.name) {
        lines.push("Part of the key".into());
    }
    Some((t.range.clone(), format!("{}.{}", table.name, c.name), lines))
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
            detail: format!("{} · {}{key}", short_type(&c.written), quote_name(&t.name)),
            about: About::Column,
        });
    }
}

/// `PROTO<shop.v1.Order>` as `PROTO<Order>`, so that a list has room for it.
fn short_type(written: &str) -> String {
    let mut out = String::new();
    for part in written.split_inclusive(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')) {
        out.push_str(part.rsplit('.').next().unwrap_or(part));
    }
    out
}

/// The letters of an offer that were typed. `query` may hold what stands before the word, such as `o.`.
pub fn letters_typed(query: &str, label: &str) -> Vec<Range<usize>> {
    let start = query
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_')
        .last()
        .map_or(query.len(), |(i, _)| i);
    let word = query[start..].to_ascii_lowercase();
    if word.is_empty() {
        return vec![];
    }
    if let Some(at) = label.to_ascii_lowercase().find(&word) {
        return std::iter::once(at..at + word.len()).collect();
    }
    let first = initials(label);
    let same = first
        .iter()
        .zip(word.chars())
        .all(|((_, a), b)| a.to_ascii_lowercase() == b);
    match same && word.chars().count() <= first.len() {
        true => first
            .iter()
            .take(word.chars().count())
            .map(|(i, c)| *i..i + c.len_utf8())
            .collect(),
        false => vec![],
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

    #[test]
    fn google_sql_has_its_own_colours() {
        let sql = "SELECT @{x=1} a.Order, CAST(@p AS STRUCT<n STRING>), `Group`, COUNT(*) FROM T -- end";
        let seen: Vec<_> = paint(sql).into_iter().map(|(r, p)| (&sql[r], p)).collect();
        let is = |text: &str| seen.iter().find(|(t, _)| *t == text).map(|(_, p)| *p);
        assert_eq!(is("SELECT"), Some(Paint::Keyword));
        assert_eq!(is("x"), Some(Paint::Hint));
        assert_eq!(is("}"), Some(Paint::Hint));
        assert_eq!(is("a"), Some(Paint::Name), "the hint has ended");
        assert_eq!(is("Order"), Some(Paint::Name), "after a dot it is a column");
        assert_eq!(is("CAST"), Some(Paint::Function));
        assert_eq!(is("COUNT"), Some(Paint::Function));
        assert_eq!(is("@p"), Some(Paint::Param));
        assert_eq!((is("STRUCT"), is("STRING")), (Some(Paint::Type), Some(Paint::Type)));
        assert_eq!(is("`Group`"), Some(Paint::Name));
        assert_eq!(is("-- end"), Some(Paint::Comment));
    }

    #[test]
    fn a_name_is_explained() {
        let s = shop();
        let sql = "SELECT o.Id, COUNT(*) FROM Orders AS o";
        let (_, title, lines) = about(sql, sql.find("Orders").unwrap(), Some(&s)).unwrap();
        assert_eq!(title, "Orders");
        assert!(lines[1].starts_with("Key: "), "{lines:?}");
        let (range, title, lines) = about(sql, sql.find("Id").unwrap(), Some(&s)).unwrap();
        assert_eq!((&sql[range], title.as_str()), ("Id", "Orders.Id"));
        assert!(lines[0].contains("INT64"), "{lines:?}");
        assert_eq!(about(sql, sql.find("COUNT").unwrap(), None).unwrap().1, "COUNT");
        assert!(about(sql, 0, Some(&s)).is_none());
    }

    #[test]
    fn only_typed_letters_are_marked() {
        let marked = |query: &str, label: &str| -> Vec<String> {
            let ranges = letters_typed(query, label);
            ranges.into_iter().map(|r| label[r].to_string()).collect()
        };
        assert!(marked("o.", "OrderId").is_empty(), "nothing is typed after the dot");
        assert!(marked("", "OrderId").is_empty());
        assert_eq!(marked("o.cu", "CustomerId"), ["Cu"]);
        assert_eq!(marked("total", "GrandTotal"), ["Total"], "in the middle too");
        assert_eq!(marked("cph", "CustomerPriceHistory"), ["C", "P", "H"]);
    }

    #[test]
    fn a_long_type_leaves_room_for_the_table() {
        let sql = "SELECT o.Det FROM Orders o";
        let (_, found) = offers(sql, 12, Some(&shop()));
        assert_eq!(found[0].detail, "PROTO<Order> · Orders");
        assert_eq!(
            short_type("ARRAY<STRUCT<a.b.X, STRING(MAX)>>"),
            "ARRAY<STRUCT<X, STRING(MAX)>>"
        );
    }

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

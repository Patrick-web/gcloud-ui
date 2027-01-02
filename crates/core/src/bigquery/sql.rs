//! Names and layout of BigQuery SQL. The tokens are those of GoogleSQL, which Spanner reads too.

use crate::spanner::sql::{self, Token, TokenKind, tokens};
use std::ops::Range;

/// A dataset, table or column, as SQL accepts it: quoted when it has a hyphen or is reserved.
pub fn quote_name(name: &str) -> String {
    sql::quote_part(name)
}

/// The same SQL, one clause per line. A name with hyphens that stands where a table is named gets
/// backticks first, since its parts would else be read as a subtraction.
pub fn format(sql: &str) -> String {
    let mut out = sql.to_string();
    for range in hyphenated(sql).into_iter().rev() {
        out.replace_range(range.clone(), &format!("`{}`", &sql[range]));
    }
    sql::format(&out)
}

const BEFORE_A_TABLE: [&str; 5] = ["FROM", "JOIN", "INTO", "UPDATE", "TABLE"];

/// The unquoted parts with a hyphen in the names of tables, such as a project in `a-b.sales.orders`.
fn hyphenated(sql: &str) -> Vec<Range<usize>> {
    let all = tokens(sql);
    let touching = |a: &Token, b: &Token| a.range.end == b.range.start;
    let word = |t: &Token| matches!(t.kind, TokenKind::Word | TokenKind::Number);
    let mut found = vec![];
    for (i, t) in all.iter().enumerate() {
        if !BEFORE_A_TABLE.iter().any(|w| t.is(sql, w)) {
            continue;
        }
        // The parts of the first name, without a space between them.
        let mut at = i + 1;
        let (Some(first), mut joined) = (all.get(at).filter(|t| word(t)), false) else {
            continue;
        };
        let mut end = first.range.end;
        while let (Some(last), Some(sign), Some(next)) = (all.get(at), all.get(at + 1), all.get(at + 2))
            && sign.is_punct(sql, "-")
            && word(next)
            && touching(last, sign)
            && touching(sign, next)
        {
            (at, end, joined) = (at + 2, next.range.end, true);
        }
        if joined {
            found.push(first.range.start..end);
        }
    }
    found
}

/// A table that a statement reads, as its parts without quotes, and the name it goes by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    pub parts: Vec<String>,
    pub alias: Option<String>,
}

impl Used {
    /// The dataset and the table, when both are named. A project may stand before them.
    pub fn table(&self) -> Option<(&str, &str)> {
        match self.parts.as_slice() {
            [.., dataset, table] => Some((dataset, table)),
            _ => None,
        }
    }
}

/// The tables after `FROM` and `JOIN`, and the paths that `UNNEST` opens.
pub fn used(sql: &str) -> Vec<Used> {
    let all: Vec<Token> = tokens(sql)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    let mut out = vec![];
    let mut listing = false;
    let mut i = 0;
    while i < all.len() {
        let t = &all[i];
        let unnest = t.is(sql, "UNNEST") && all.get(i + 1).is_some_and(|n| n.is_punct(sql, "("));
        let from = t.is(sql, "FROM") || t.is(sql, "JOIN");
        if !(unnest || from || listing && t.is_punct(sql, ",")) {
            i += 1;
            continue;
        }
        let mut at = i + if unnest { 2 } else { 1 };
        if !unnest && all.get(at).is_some_and(|t| t.is(sql, "UNNEST")) {
            i = at;
            continue;
        }
        let (parts, after) = path(sql, &all, at);
        at = after;
        if unnest && all.get(at).is_some_and(|t| t.is_punct(sql, ")")) {
            at += 1;
        }
        if parts.is_empty() {
            i += 1;
            continue;
        }
        if all.get(at).is_some_and(|t| t.is(sql, "AS")) {
            at += 1;
        }
        let alias = all
            .get(at)
            .filter(|t| t.kind == TokenKind::QuotedName || t.kind == TokenKind::Word && !sql::is_keyword(t.text(sql)))
            .map(|t| t.text(sql).trim_matches('`').to_string());
        at += usize::from(alias.is_some());
        out.push(Used { parts, alias });
        listing = true;
        i = at.max(i + 1);
    }
    out
}

/// A path of names from `at`, and the token after it. A quoted name may hold several parts.
fn path(sql: &str, all: &[Token], mut at: usize) -> (Vec<String>, usize) {
    let mut parts: Vec<String> = vec![];
    let mut joined = String::new();
    while let Some(t) = all.get(at) {
        if !matches!(t.kind, TokenKind::Word | TokenKind::QuotedName | TokenKind::Number) {
            break;
        }
        joined.push_str(t.text(sql).trim_matches('`'));
        let next = all.get(at + 1);
        // A hyphen without spaces belongs to the name.
        if next.is_some_and(|n| n.is_punct(sql, "-") && t.range.end == n.range.start) {
            joined.push('-');
            at += 2;
            continue;
        }
        parts.extend(std::mem::take(&mut joined).split('.').map(str::to_string));
        at += 1;
        if !next.is_some_and(|n| n.is_punct(sql, ".")) {
            break;
        }
        at += 1;
    }
    (parts, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_with_hyphens_or_reserved_words_are_quoted() {
        assert_eq!(quote_name("orders"), "orders");
        assert_eq!(quote_name("web-logs"), "`web-logs`");
        assert_eq!(quote_name("select"), "`select`");
        assert_eq!(quote_name("Order"), "`Order`");
        assert_eq!(quote_name("2024"), "`2024`");
    }

    /// The tokens that mean something: quoting a hyphenated name doesn't change it.
    fn meaning(sql: &str) -> String {
        let all = tokens(sql);
        let texts = all.iter().map(|t| t.text(sql).trim_matches('`').to_lowercase());
        texts.collect::<Vec<_>>().concat()
    }

    #[test]
    fn formatting_changes_the_layout_and_never_the_meaning() {
        let cases = [
            "select * from northwind-prod-4481.sales.orders as o join sales.customers c on o.a=c.a",
            "select o.total-1, 5 -2 from `northwind-prod-4481.sales.orders` o where a>=1 and b!=2 and c<<1>0",
            "select cast(x as struct<a int64, b array<string>>), safe.substr(s,1), r'\\d+', '''a\n''' from d.t # end",
            "select item.sku from sales.orders, unnest(items) as item where note like @note -- why",
            "with a as (select 1e-5 x) select x||'y', date '2026-01-01', interval 1 day from a qualify x=1",
        ];
        for sql in cases {
            let out = format(sql);
            assert_eq!(meaning(&out), meaning(sql), "{out}");
            assert_eq!(format(&out), out, "formatting twice changes nothing");
        }
        assert_eq!(
            format("select a from northwind-prod-4481.sales.orders where a = 1"),
            "SELECT a\nFROM `northwind-prod-4481.sales.orders`\nWHERE a = 1"
        );
    }

    #[test]
    fn the_tables_of_a_statement_are_found_with_their_names() {
        let sql = "SELECT * FROM northwind-prod-4481.sales.orders AS o, UNNEST(o.items) item \
                   JOIN `sales.customers` c USING (a) WHERE 1=1";
        let found = used(sql);
        let parts: Vec<String> = found.iter().map(|u| u.parts.join("/")).collect();
        assert_eq!(
            parts,
            ["northwind-prod-4481/sales/orders", "o/items", "sales/customers"]
        );
        let names: Vec<_> = found.iter().map(|u| u.alias.as_deref()).collect();
        assert_eq!(names, [Some("o"), Some("item"), Some("c")]);
        assert_eq!(found[2].table(), Some(("sales", "customers")));
    }
}

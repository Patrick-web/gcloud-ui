//! Reads GoogleSQL text into tokens, enough to split, classify, complete and format it.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Word,
    /// `` `name` ``
    QuotedName,
    String,
    Number,
    /// `@name`, without `@@system` variables.
    Param,
    Punct,
    Comment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub range: Range<usize>,
}

impl Token {
    pub fn text<'a>(&self, sql: &'a str) -> &'a str {
        &sql[self.range.clone()]
    }

    pub(crate) fn is(&self, sql: &str, word: &str) -> bool {
        self.kind == TokenKind::Word && self.text(sql).eq_ignore_ascii_case(word)
    }

    pub(crate) fn is_punct(&self, sql: &str, p: &str) -> bool {
        self.kind == TokenKind::Punct && self.text(sql) == p
    }

    /// The name without its quotes.
    pub fn name(&self, sql: &str) -> String {
        match self.kind {
            TokenKind::QuotedName => self.text(sql).trim_matches('`').to_string(),
            _ => self.text(sql).to_string(),
        }
    }
}

pub fn tokens(sql: &str) -> Vec<Token> {
    let b = sql.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let start = i;
        let c = b[i];
        let kind = match c {
            _ if c.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            b'#' => {
                i = line_end(b, i);
                TokenKind::Comment
            }
            b'-' if b.get(i + 1) == Some(&b'-') => {
                i = line_end(b, i);
                TokenKind::Comment
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = sql[i + 2..].find("*/").map_or(b.len(), |n| i + 2 + n + 2);
                TokenKind::Comment
            }
            b'`' => {
                i = string_end(b, i);
                TokenKind::QuotedName
            }
            b'\'' | b'"' => {
                i = string_end(b, i);
                TokenKind::String
            }
            _ if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) => {
                i += 1;
                while i < b.len()
                    && (b[i].is_ascii_alphanumeric()
                        || b[i] == b'.'
                        || (matches!(b[i], b'+' | b'-')
                            && matches!(b[i - 1], b'e' | b'E')
                            && !sql[start..i].starts_with("0x")))
                {
                    i += 1;
                }
                TokenKind::Number
            }
            _ if c == b'_' || c.is_ascii_alphabetic() || c >= 0x80 => {
                while i < b.len() && (b[i] == b'_' || b[i].is_ascii_alphanumeric() || b[i] >= 0x80) {
                    i += 1;
                }
                let prefix = matches!(sql[start..i].to_ascii_lowercase().as_str(), "r" | "b" | "rb" | "br");
                if prefix && matches!(b.get(i), Some(b'\'' | b'"')) {
                    i = string_end(b, i);
                    TokenKind::String
                } else {
                    TokenKind::Word
                }
            }
            b'@' if b.get(i + 1).is_some_and(|n| *n == b'_' || n.is_ascii_alphabetic()) => {
                i += 1;
                while i < b.len() && (b[i] == b'_' || b[i].is_ascii_alphanumeric()) {
                    i += 1;
                }
                TokenKind::Param
            }
            b'@' if b.get(i + 1) == Some(&b'@') => {
                i += 2;
                TokenKind::Punct
            }
            _ => {
                let two = sql.get(i..i + 2).unwrap_or_default();
                i += if matches!(two, "<=" | ">=" | "!=" | "<>" | "||" | "<<" | ">>" | "=>" | "|>") {
                    2
                } else {
                    1
                };
                TokenKind::Punct
            }
        };
        out.push(Token { kind, range: start..i });
    }
    out
}

fn line_end(b: &[u8], from: usize) -> usize {
    b[from..].iter().position(|c| *c == b'\n').map_or(b.len(), |n| from + n)
}

/// The end of the quoted text that starts at `from`, which may be tripled.
fn string_end(b: &[u8], from: usize) -> usize {
    let q = b[from];
    let triple = q != b'`' && b.get(from + 1) == Some(&q) && b.get(from + 2) == Some(&q);
    let mut i = from + if triple { 3 } else { 1 };
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            c if c == q && !triple => return i + 1,
            c if c == q && b.get(i + 1) == Some(&q) && b.get(i + 2) == Some(&q) => return i + 3,
            _ => i += 1,
        }
    }
    b.len()
}

/// The statements in the text, without the semicolons. Comments alone are not a statement.
pub fn statements(sql: &str) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut current: Option<Range<usize>> = None;
    for t in tokens(sql) {
        if t.is_punct(sql, ";") {
            out.extend(current.take());
        } else if t.kind != TokenKind::Comment {
            let start = current.as_ref().map_or(t.range.start, |c| c.start);
            current = Some(start..t.range.end);
        }
    }
    out.extend(current);
    out
}

/// The statement the cursor is in or directly after.
pub fn statement_at(sql: &str, cursor: usize) -> Option<Range<usize>> {
    let all = statements(sql);
    all.iter()
        .find(|r| cursor <= r.end || sql[r.end..cursor.min(sql.len())].trim_matches([' ', '\t']) == ";")
        .or(all.last())
        .cloned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Insert,
    Update,
    Delete,
}

impl Verb {
    pub fn word(self) -> &'static str {
        match self {
            Verb::Insert => "INSERT",
            Verb::Update => "UPDATE",
            Verb::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Only the rows that fit the condition.
    Some,
    /// Every row: there is no WHERE, or it is always true.
    Everything,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Query,
    Dml {
        verb: Verb,
        table: String,
        reach: Reach,
        /// Has its own THEN RETURN.
        returns: bool,
    },
    Ddl {
        /// The name of what a DROP removes.
        drops: Option<String>,
    },
    /// Not understood. Treated as a change, to be safe.
    Other,
}

impl Kind {
    pub fn is_change(&self) -> bool {
        *self != Kind::Query
    }
}

/// What one statement does.
pub fn classify(sql: &str) -> Kind {
    let all: Vec<Token> = tokens(sql)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    let mut t = without_hints(sql, &all);
    while t.first().is_some_and(|f| f.is_punct(sql, "(")) {
        t.remove(0);
    }
    let Some(first) = t.first() else {
        return Kind::Other;
    };
    let word = first.text(sql).to_ascii_uppercase();
    if first.kind != TokenKind::Word {
        return Kind::Other;
    }
    match word.as_str() {
        "SELECT" | "FROM" | "GRAPH" | "TABLE" | "VALUES" => Kind::Query,
        "WITH" => {
            let at = top_level(sql, &t).find(|(_, t)| {
                ["SELECT", "FROM", "INSERT", "UPDATE", "DELETE"]
                    .iter()
                    .any(|w| t.is(sql, w))
            });
            match at {
                Some((_, w)) if w.is(sql, "SELECT") || w.is(sql, "FROM") => Kind::Query,
                Some((i, _)) => dml(sql, &t[i..]),
                None => Kind::Other,
            }
        }
        "INSERT" | "UPDATE" | "DELETE" => dml(sql, &t),
        "DROP" => Kind::Ddl {
            drops: Some(dropped(sql, &t)),
        },
        "ALTER" => Kind::Ddl {
            drops: t.windows(2).find(|w| w[0].is(sql, "DROP")).map(|w| {
                if w[1].is(sql, "COLUMN") {
                    column_after(sql, &t)
                } else {
                    w[1].name(sql)
                }
            }),
        },
        "CREATE" | "GRANT" | "REVOKE" | "ANALYZE" | "RENAME" => Kind::Ddl { drops: None },
        _ => Kind::Other,
    }
}

fn column_after(sql: &str, t: &[Token]) -> String {
    let i = t.iter().position(|t| t.is(sql, "COLUMN")).unwrap_or(0);
    path_at(sql, &t[skip_if_exists(sql, t, i + 1)..]).0
}

/// Every token at the outermost level, with its place.
fn top_level<'a>(sql: &'a str, t: &'a [Token]) -> impl Iterator<Item = (usize, &'a Token)> {
    let mut depth = 0i32;
    t.iter().enumerate().filter(move |(_, t)| {
        if t.kind == TokenKind::Punct {
            match t.text(sql) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                _ => {}
            }
        }
        depth == 0
    })
}

/// Drops `@{...}` hints, wherever they are.
fn without_hints(sql: &str, t: &[Token]) -> Vec<Token> {
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        if t[i].is_punct(sql, "@") && t.get(i + 1).is_some_and(|n| n.is_punct(sql, "{")) {
            while i < t.len() && !t[i].is_punct(sql, "}") {
                i += 1;
            }
        } else {
            out.push(t[i].clone());
        }
        i += 1;
    }
    out
}

fn skip_if_exists(sql: &str, t: &[Token], mut i: usize) -> usize {
    if t.get(i).is_some_and(|w| w.is(sql, "IF")) {
        i += 1;
        while t.get(i).is_some_and(|w| w.is(sql, "NOT") || w.is(sql, "EXISTS")) {
            i += 1;
        }
    }
    i.min(t.len())
}

fn dropped(sql: &str, t: &[Token]) -> String {
    let kinds = [
        "TABLE",
        "INDEX",
        "VIEW",
        "SCHEMA",
        "SEQUENCE",
        "ROLE",
        "MODEL",
        "STREAM",
        "BUNDLE",
        "GROUP",
        "FUNCTION",
        "GRAPH",
        "STATISTICS",
    ];
    let i = t.iter().position(|w| kinds.iter().any(|k| w.is(sql, k))).unwrap_or(0);
    path_at(sql, &t[skip_if_exists(sql, t, i + 1)..]).0
}

/// A dotted name and how many tokens it takes.
fn path_at(sql: &str, t: &[Token]) -> (String, usize) {
    let mut name = String::new();
    let mut n = 0;
    while let Some(part) = t.get(n) {
        if !matches!(part.kind, TokenKind::Word | TokenKind::QuotedName) {
            break;
        }
        name.push_str(&part.name(sql));
        n += 1;
        if !t.get(n).is_some_and(|d| d.is_punct(sql, ".")) {
            break;
        }
        name.push('.');
        n += 1;
    }
    (name, n)
}

fn dml(sql: &str, t: &[Token]) -> Kind {
    let verb = match t[0].text(sql).to_ascii_uppercase().as_str() {
        "INSERT" => Verb::Insert,
        "UPDATE" => Verb::Update,
        _ => Verb::Delete,
    };
    let mut i = 1;
    let skip: &[&str] = if verb == Verb::Insert {
        &["OR", "UPDATE", "IGNORE", "INTO"]
    } else {
        &["FROM"]
    };
    while t.get(i).is_some_and(|w| skip.iter().any(|s| w.is(sql, s))) {
        i += 1;
    }
    let table = path_at(sql, &t[i.min(t.len())..]).0;
    let top: Vec<(usize, &Token)> = top_level(sql, t).collect();
    let returns = top
        .windows(2)
        .find(|w| w[0].1.is(sql, "THEN") && w[1].1.is(sql, "RETURN"));
    let end = returns.map_or(t.len(), |w| w[0].0);
    let condition = top.iter().find(|(_, w)| w.is(sql, "WHERE")).map(|(i, _)| *i + 1);
    let reach = match condition {
        _ if verb == Verb::Insert => Reach::Some,
        Some(from) if from <= end && !always_true(sql, &t[from..end]) => Reach::Some,
        _ => Reach::Everything,
    };
    Kind::Dml {
        verb,
        table,
        reach,
        returns: returns.is_some(),
    }
}

fn always_true(sql: &str, t: &[Token]) -> bool {
    let split = |word: &str| -> Vec<&[Token]> {
        let cuts: Vec<usize> = top_level(sql, t)
            .filter(|(_, w)| w.is(sql, word))
            .map(|(i, _)| i)
            .collect();
        let mut parts = vec![];
        let mut from = 0;
        for c in cuts {
            parts.push(&t[from..c]);
            from = c + 1;
        }
        parts.push(&t[from..]);
        parts
    };
    let any = split("OR");
    if any.len() > 1 {
        return any.iter().any(|p| always_true(sql, p));
    }
    // `BETWEEN a AND b` splits oddly, which only ever makes this say "not always true".
    let all = split("AND");
    if all.len() > 1 {
        return all.iter().all(|p| always_true(sql, p));
    }
    match t {
        [open, inner @ .., close] if open.is_punct(sql, "(") && close.is_punct(sql, ")") => always_true(sql, inner),
        [w] => w.is(sql, "TRUE"),
        [a, op, b] => {
            op.is_punct(sql, "=") && a.text(sql).eq_ignore_ascii_case(b.text(sql)) && a.kind != TokenKind::Param
        }
        _ => false,
    }
}

/// The names of the `@parameters`, in order of first use.
pub fn params(sql: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for t in tokens(sql).iter().filter(|t| t.kind == TokenKind::Param) {
        let name = &t.text(sql)[1..];
        if !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// The same change, but answering with the rows it touched.
pub fn with_returned_rows(sql: &str) -> String {
    match classify(sql) {
        // A new line, because the text may end in a comment.
        Kind::Dml { returns: false, .. } => format!("{sql}\nTHEN RETURN *"),
        _ => sql.to_string(),
    }
}

/// Counts the rows that an UPDATE or DELETE reaches, with its own condition.
pub fn count_reached(sql: &str) -> Option<String> {
    let all: Vec<Token> = tokens(sql)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    let t = without_hints(sql, &all);
    let top: Vec<&Token> = top_level(sql, &t).map(|(_, t)| t).collect();
    let verb = top.first()?;
    let place = |word: &str| top.iter().position(|w| w.is(sql, word));
    let end = place("THEN").unwrap_or(top.len());
    let condition = place("WHERE").unwrap_or(end);
    let (from, to) = match (verb.is(sql, "DELETE"), verb.is(sql, "UPDATE")) {
        (true, _) => (if top.get(1)?.is(sql, "FROM") { 2 } else { 1 }, condition),
        (_, true) => (1, place("SET")?),
        _ => return None,
    };
    let text = |from: usize, to: usize| {
        let (first, last) = (top.get(from)?, top.get(to.checked_sub(1)?)?);
        sql.get(first.range.start..last.range.end)
    };
    let mut out = format!("SELECT COUNT(*) FROM {}", text(from, to)?);
    if condition < end {
        // On its own line, because the text may hold a comment that ends with the line.
        out = format!("{out}\n{}", text(condition, end)?);
    }
    Some(out)
}

/// The columns that an UPDATE sets.
pub fn columns_set(sql: &str) -> Vec<String> {
    let all: Vec<Token> = tokens(sql)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    let t = without_hints(sql, &all);
    if !t.first().is_some_and(|w| w.is(sql, "UPDATE")) {
        return vec![];
    }
    let top: Vec<&Token> = top_level(sql, &t).map(|(_, t)| t).collect();
    let from = top.iter().position(|w| w.is(sql, "SET")).map_or(top.len(), |i| i + 1);
    let to = top.iter().position(|w| w.is(sql, "WHERE")).unwrap_or(top.len());
    let mut out = vec![];
    // A name stands right before its `=`, at the start or after a comma.
    let mut starts = true;
    for i in from..to {
        if starts && let Some(at) = (i..to).find(|j| top[*j].is_punct(sql, "=")).filter(|at| *at > i) {
            out.push(top[at - 1].name(sql));
        }
        starts = top[i].is_punct(sql, ",");
    }
    out
}

/// The tables a statement reads or writes, with the name each goes by in it.
pub fn tables_used(sql: &str) -> Vec<(String, String)> {
    let all: Vec<Token> = tokens(sql)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    let t = without_hints(sql, &all);
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        let starts = ["FROM", "JOIN", "UPDATE", "INTO"].iter().any(|w| t[i].is(sql, w));
        i += 1;
        if !starts {
            continue;
        }
        loop {
            let (table, n) = path_at(sql, &t[i.min(t.len())..]);
            if n == 0 || is_keyword(&table) {
                break;
            }
            i += n;
            if t.get(i).is_some_and(|w| w.is(sql, "AS")) {
                i += 1;
            }
            let alias = t
                .get(i)
                .filter(|a| a.kind == TokenKind::QuotedName || (a.kind == TokenKind::Word && !is_keyword(a.text(sql))))
                .map(|a| a.name(sql));
            if alias.is_some() {
                i += 1;
            }
            let short = table.rsplit('.').next().unwrap_or(&table).to_string();
            out.push((table, alias.unwrap_or(short)));
            if t.get(i).is_some_and(|c| c.is_punct(sql, ",")) {
                i += 1;
            } else {
                break;
            }
        }
    }
    out
}

/// The words that cannot be a name without quotes.
pub const RESERVED: &[&str] = &[
    "ALL",
    "AND",
    "ANY",
    "ARRAY",
    "AS",
    "ASC",
    "ASSERT_ROWS_MODIFIED",
    "AT",
    "BETWEEN",
    "BY",
    "CASE",
    "CAST",
    "COLLATE",
    "CONTAINS",
    "CREATE",
    "CROSS",
    "CUBE",
    "CURRENT",
    "DEFAULT",
    "DEFINE",
    "DESC",
    "DISTINCT",
    "ELSE",
    "END",
    "ENUM",
    "ESCAPE",
    "EXCEPT",
    "EXCLUDE",
    "EXISTS",
    "EXTRACT",
    "FALSE",
    "FETCH",
    "FOLLOWING",
    "FOR",
    "FROM",
    "FULL",
    "GROUP",
    "GROUPING",
    "GROUPS",
    "HASH",
    "HAVING",
    "IF",
    "IGNORE",
    "IN",
    "INNER",
    "INTERSECT",
    "INTERVAL",
    "INTO",
    "IS",
    "JOIN",
    "LATERAL",
    "LEFT",
    "LIKE",
    "LIMIT",
    "LOOKUP",
    "MERGE",
    "NATURAL",
    "NEW",
    "NO",
    "NOT",
    "NULL",
    "NULLS",
    "OF",
    "ON",
    "OR",
    "ORDER",
    "OUTER",
    "OVER",
    "PARTITION",
    "PRECEDING",
    "PROTO",
    "RANGE",
    "RECURSIVE",
    "RESPECT",
    "RIGHT",
    "ROLLUP",
    "ROWS",
    "SELECT",
    "SET",
    "SOME",
    "STRUCT",
    "TABLESAMPLE",
    "THEN",
    "TO",
    "TREAT",
    "TRUE",
    "UNBOUNDED",
    "UNION",
    "UNNEST",
    "USING",
    "WHEN",
    "WHERE",
    "WINDOW",
    "WITH",
    "WITHIN",
];

/// Words that are written in capitals but may also be names.
const SOFT: &[&str] = &[
    "ALTER",
    "COLUMN",
    "DATE",
    "DELETE",
    "DROP",
    "INDEX",
    "INSERT",
    "INTERLEAVE",
    "KEY",
    "OFFSET",
    "PRIMARY",
    "RETURN",
    "TABLE",
    "TIMESTAMP",
    "UPDATE",
    "VALUES",
];

pub fn is_keyword(word: &str) -> bool {
    let up = word.to_ascii_uppercase();
    RESERVED.binary_search(&up.as_str()).is_ok()
        || matches!(
            up.as_str(),
            "SET" | "VALUES" | "OFFSET" | "DELETE" | "UPDATE" | "INSERT" | "RETURN"
        )
}

pub fn keywords() -> impl Iterator<Item = &'static str> {
    RESERVED.iter().chain(SOFT).copied()
}

/// A dotted name, quoted where it has to be.
pub fn quote_name(name: &str) -> String {
    name.split('.').map(quote_part).collect::<Vec<_>>().join(".")
}

pub fn quote_part(part: &str) -> String {
    let plain = part.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && part.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
        && RESERVED.binary_search(&part.to_ascii_uppercase().as_str()).is_err();
    if plain {
        part.to_string()
    } else {
        format!("`{}`", part.replace('\\', "\\\\").replace('`', "\\`"))
    }
}

/// Lays the text out: one clause per line, keywords in capitals. Tokens and comments stay as they are.
pub fn format(sql: &str) -> String {
    const CLAUSES: &[&str] = &[
        "SELECT",
        "FROM",
        "WHERE",
        "GROUP",
        "HAVING",
        "ORDER",
        "LIMIT",
        "UNION",
        "INTERSECT",
        "EXCEPT",
        "WITH",
        "SET",
        "VALUES",
        "THEN",
        "WINDOW",
        "INSERT",
        "UPDATE",
        "DELETE",
    ];
    const JOINS: &[&str] = &["JOIN", "LEFT", "RIGHT", "INNER", "FULL", "CROSS"];
    let all = tokens(sql);
    let mut out = String::new();
    let mut depth = 0usize;
    // For every open bracket, whether a query is inside it, and the CASE depth.
    let mut brackets: Vec<bool> = vec![];
    let mut cases = 0usize;
    let mut before: Option<&Token> = None;
    for (i, t) in all.iter().enumerate() {
        let text = t.text(sql);
        let after_dot = before.is_some_and(|b| b.is_punct(sql, "."));
        let before_dot = all.get(i + 1).is_some_and(|n| n.is_punct(sql, "."));
        let word = (t.kind == TokenKind::Word && !after_dot && !before_dot).then(|| text.to_ascii_uppercase());
        let is = |w: &str| word.as_deref() == Some(w);
        let prev_is = |w: &str| before.is_some_and(|b| b.is(sql, w));
        let in_call = brackets.last() == Some(&false);

        if is("END") {
            cases = cases.saturating_sub(1);
        }
        let closes_query = text == ")" && t.kind == TokenKind::Punct && brackets.last() == Some(&true);
        if closes_query {
            depth = depth.saturating_sub(1);
        }
        let statement_ended = before.is_some_and(|b| b.is_punct(sql, ";"));
        let own_line = |list: &[&str]| word.as_deref().is_some_and(|w| list.contains(&w));
        let mut clause = !in_call && cases == 0 && own_line(CLAUSES);
        // `DELETE FROM`, `INSERT OR UPDATE`, `UNION ALL SELECT` start one clause, not two.
        clause &= !(is("FROM") && (prev_is("DELETE") || prev_is("DISTINCT")));
        clause &= !(is("UPDATE") && prev_is("OR"));
        let join = !in_call && cases == 0 && own_line(JOINS) && !JOINS.iter().any(|j| prev_is(j)) && !prev_is("OUTER");
        let condition = !in_call && cases == 0 && (is("AND") || is("OR")) && !between(sql, &all[..i]);
        let line_comment = before.is_some_and(|b| b.kind == TokenKind::Comment && !b.text(sql).starts_with("/*"));
        let comment_on_own_line =
            t.kind == TokenKind::Comment && before.is_none_or(|b| sql[b.range.end..t.range.start].contains('\n'));

        if before.is_some() {
            if statement_ended && t.kind != TokenKind::Comment {
                out.push_str("\n\n");
            } else if clause || join || line_comment || comment_on_own_line || closes_query {
                out.push('\n');
                out.push_str(&"  ".repeat(depth));
            } else if condition {
                out.push('\n');
                out.push_str(&"  ".repeat(depth + 1));
            } else if needs_space(sql, before, t, i, &all) {
                out.push(' ');
            }
        }
        match &word {
            Some(w) if is_keyword(w) || own_line(CLAUSES) => out.push_str(w),
            _ => out.push_str(text),
        }
        if is("CASE") {
            cases += 1;
        }
        if t.kind == TokenKind::Punct {
            match text {
                "(" => {
                    let query = all.get(i + 1).is_some_and(|n| n.is(sql, "SELECT") || n.is(sql, "WITH"));
                    brackets.push(query);
                    depth += usize::from(query);
                }
                ")" => {
                    brackets.pop();
                }
                _ => {}
            }
        }
        before = Some(t);
    }
    out
}

/// True when the last open condition is a BETWEEN that still waits for its AND.
fn between(sql: &str, before: &[Token]) -> bool {
    for t in before.iter().rev().filter(|t| t.kind == TokenKind::Word) {
        if t.is(sql, "BETWEEN") {
            return true;
        }
        if t.is(sql, "AND") || t.is(sql, "OR") || t.is(sql, "WHERE") || t.is(sql, "ON") {
            return false;
        }
    }
    false
}

fn needs_space(sql: &str, before: Option<&Token>, t: &Token, i: usize, all: &[Token]) -> bool {
    let Some(b) = before else {
        return false;
    };
    let had = b.range.end < t.range.start;
    let punct = |t: &Token, list: &[&str]| t.kind == TokenKind::Punct && list.contains(&t.text(sql));
    if punct(t, &[",", ";", ")", "]", "."]) || punct(b, &["(", "[", ".", "@", "@@"]) {
        return false;
    }
    if punct(b, &[",", ";"]) {
        return true;
    }
    if punct(t, &["(", "[", "{"]) || punct(b, &["{"]) || punct(t, &["}"]) {
        // `COUNT(` and `IN (` both keep what the author wrote; `ARRAY<` and hints too.
        return had;
    }
    if punct(t, &["=", "<=", ">=", "!=", "<>", "||", "+", "/", "*"])
        || punct(b, &["=", "<=", ">=", "!=", "<>", "||", "/"])
    {
        // `ARRAY<INT64>` and `-1` are not comparisons, `COUNT(*)` was handled above.
        let in_hint = all[..i]
            .iter()
            .rev()
            .find(|t| punct(t, &["{", "}"]))
            .is_some_and(|t| t.text(sql) == "{");
        return !in_hint;
    }
    had
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(verb: Verb, table: &str, reach: Reach) -> Kind {
        Kind::Dml {
            verb,
            table: table.into(),
            reach,
            returns: false,
        }
    }

    #[test]
    fn the_rows_that_a_change_reaches_can_be_counted() {
        let count = |sql| count_reached(sql).unwrap_or_default();
        assert_eq!(count("DELETE FROM Payments"), "SELECT COUNT(*) FROM Payments");
        assert_eq!(
            count("-- old\nDELETE `a.b` AS x WHERE x.Id IN (SELECT 1 WHERE true) THEN RETURN x.Id"),
            "SELECT COUNT(*) FROM `a.b` AS x\nWHERE x.Id IN (SELECT 1 WHERE true)"
        );
        assert_eq!(
            count(
                "@{LOCK_SCANNED_RANGES=exclusive} UPDATE Orders o SET Note = (SELECT 'WHERE'), A = 1 WHERE o.Id = @id"
            ),
            "SELECT COUNT(*) FROM Orders o\nWHERE o.Id = @id"
        );
        for other in ["INSERT INTO T (A) VALUES (1)", "SELECT 1", "", "DELETE", "UPDATE T"] {
            assert_eq!(count(other), "", "{other}");
        }
    }

    #[test]
    fn statements_are_split_outside_strings_and_comments() {
        let sql = "SELECT ';' ; -- a; b\n # c;\n /* d; */ SELECT \"x;\\\"y\" , '''a'b;''' , r'\\;' ;;\n-- end";
        let found: Vec<&str> = statements(sql).into_iter().map(|r| &sql[r]).collect();
        assert_eq!(found, ["SELECT ';'", "SELECT \"x;\\\"y\" , '''a'b;''' , r'\\;'"]);
        assert!(statements("  -- nothing\n").is_empty());
        assert_eq!(statements("SELECT 'open").len(), 1);
    }

    #[test]
    fn the_statement_under_the_cursor_is_found() {
        let sql = "SELECT 1;\n\nSELECT 2;\nSELECT 3";
        let at = |c| &sql[statement_at(sql, c).unwrap()];
        assert_eq!(at(0), "SELECT 1");
        assert_eq!(at(9), "SELECT 1");
        assert_eq!(at(10), "SELECT 2");
        assert_eq!(at(20), "SELECT 2");
        assert_eq!(at(sql.len()), "SELECT 3");
        assert_eq!(statement_at("  ", 1), None);
    }

    #[test]
    fn statements_are_classified_by_what_they_do_and_not_by_their_first_word() {
        for q in [
            "SELECT 1",
            "-- DELETE FROM x\nSELECT 1",
            "/* UPDATE */ ( SELECT 1 )",
            "@{OPTIMIZER_VERSION=5} SELECT 'DELETE'",
            "WITH a AS (SELECT 1), b AS (SELECT 'INSERT INTO') SELECT * FROM a",
            "with x as (select 1) select * from x",
            "FROM t |> WHERE a = 1",
        ] {
            assert_eq!(classify(q), Kind::Query, "{q}");
        }
        assert_eq!(
            classify("# note\nINSERT INTO Orders (a) VALUES (1)"),
            change(Verb::Insert, "Orders", Reach::Some)
        );
        assert_eq!(
            classify("insert or update `sales`.`Order` (a) select 1"),
            change(Verb::Insert, "sales.Order", Reach::Some)
        );
        assert_eq!(
            classify("UPDATE T @{FORCE_INDEX=x} SET a = 1 WHERE b = 2"),
            change(Verb::Update, "T", Reach::Some)
        );
        assert_eq!(
            classify("@{PDML_MAX_PARALLELISM=2} DELETE T WHERE a = 1"),
            change(Verb::Delete, "T", Reach::Some)
        );
        assert_eq!(
            classify("CREATE TABLE a (b INT64) PRIMARY KEY (b)"),
            Kind::Ddl { drops: None }
        );
        assert_eq!(
            classify("DROP TABLE IF EXISTS `Orders`"),
            Kind::Ddl {
                drops: Some("Orders".into())
            }
        );
        assert_eq!(
            classify("ALTER TABLE Orders DROP COLUMN Note"),
            Kind::Ddl {
                drops: Some("Note".into())
            }
        );
        for o in ["CALL something()", "", "-- only", "123"] {
            assert_eq!(classify(o), Kind::Other, "{o}");
            assert!(classify(o).is_change());
        }
    }

    #[test]
    fn a_change_of_every_row_is_noticed() {
        for sql in [
            "DELETE FROM T",
            "DELETE FROM T WHERE TRUE",
            "DELETE FROM T WHERE (true)",
            "UPDATE T SET a = 1 WHERE 1 = 1",
            "UPDATE T SET a = 1 WHERE b = 2 OR 1=1",
            "UPDATE T SET a = 1 WHERE true AND 'x' = 'x' THEN RETURN a",
            "UPDATE T SET a = (SELECT b FROM c WHERE d = 1)",
        ] {
            assert!(
                matches!(
                    classify(sql),
                    Kind::Dml {
                        reach: Reach::Everything,
                        ..
                    }
                ),
                "{sql}"
            );
        }
        for sql in [
            "DELETE FROM T WHERE a = 1 -- WHERE TRUE",
            "DELETE FROM T WHERE a = @a",
            "DELETE FROM T WHERE 1 = 1 AND a = 2",
            "UPDATE T SET a = 1 WHERE b IN (SELECT 1 OR TRUE)",
        ] {
            assert!(matches!(classify(sql), Kind::Dml { reach: Reach::Some, .. }), "{sql}");
        }
    }

    #[test]
    fn changed_rows_are_asked_for_once() {
        assert_eq!(
            with_returned_rows("DELETE FROM T WHERE a = 1 -- x"),
            "DELETE FROM T WHERE a = 1 -- x\nTHEN RETURN *"
        );
        let own = "UPDATE T SET a = 1 WHERE b = 2 THEN RETURN a";
        assert_eq!(with_returned_rows(own), own);
        assert_eq!(with_returned_rows("SELECT 1"), "SELECT 1");
    }

    #[test]
    fn the_columns_that_are_set_are_found() {
        assert_eq!(
            columns_set("UPDATE Orders AS o SET o.Note = IF(a = 1, 'x', 'y'), `Order` = 3 WHERE Total = 1"),
            ["Note", "Order"]
        );
        assert!(columns_set("DELETE FROM Orders WHERE Note = 'x'").is_empty());
    }

    #[test]
    fn parameters_are_found_outside_strings_and_hints() {
        assert_eq!(
            params("SELECT @a, '@b', @a, @c_1 -- @d\n, @@sys, @{x=1} 2"),
            ["a", "c_1"]
        );
    }

    #[test]
    fn tables_and_their_aliases_are_found() {
        let found = tables_used("SELECT * FROM Orders AS o JOIN sales.`Line` l ON o.a = l.a, x WHERE 1 = 1");
        assert_eq!(
            found,
            [("Orders".into(), "o".into()), ("sales.Line".into(), "l".into())]
        );
        assert_eq!(
            tables_used("SELECT 1 FROM A, B b2 WHERE x"),
            [("A".into(), "A".into()), ("B".into(), "b2".into())]
        );
        assert_eq!(
            tables_used("UPDATE Orders SET a = 1"),
            [("Orders".into(), "Orders".into())]
        );
    }

    #[test]
    fn names_are_quoted_only_when_needed() {
        assert_eq!(quote_name("Orders"), "Orders");
        assert_eq!(quote_name("sales.Order"), "sales.`Order`");
        assert_eq!(quote_name("late refunds"), "`late refunds`");
        assert_eq!(quote_part("a`b"), "`a\\`b`");
        assert!(RESERVED.is_sorted());
    }

    #[test]
    fn formatting_keeps_every_token() {
        let cases = [
            "select a,b , count(*) from Orders o left join Lines l on o.id=l.id where a='x  y' and b between 1 and 5 or c in (1,2) group by a order by b desc limit 10",
            "with t as (select 1 as a from (select 2)) select * from t -- end\n; delete from X where a=1",
            "update T set a=case when b=1 and c=2 then 3 else -4 end where d=@d then return *",
            "SELECT ARRAY<INT64>[1,2], `select`, x.from, @{FORCE_INDEX=a} 1.5e-3 /* note */ # tail\nFROM t@{a=b}",
            "insert or update into T (a) values (1),(2)",
        ];
        for sql in cases {
            let out = format(sql);
            let texts = |s: &str| tokens(s).iter().map(|t| t.text(s).to_string()).collect::<Vec<_>>();
            let (a, b) = (texts(sql), texts(&out));
            assert_eq!(a.len(), b.len(), "{out}");
            for (x, y) in a.iter().zip(&b) {
                assert!(
                    x == y || (x.eq_ignore_ascii_case(y) && is_keyword(x)),
                    "{x} became {y} in {out}"
                );
            }
            assert_eq!(format(&out), out, "formatting twice changes nothing");
        }
        assert_eq!(
            format("select a, count(*) from T where a = 1 and b = 2"),
            "SELECT a, count(*)\nFROM T\nWHERE a = 1\n  AND b = 2"
        );
    }
}

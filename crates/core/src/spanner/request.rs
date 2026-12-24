//! What surrounds running a statement: its parameters, and the place an error points at.

use super::schema::Schema;
use super::sql::{TokenKind, tables_used, tokens};
use super::value::{Type, parse_input};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Google's message without the place, and the place as a byte offset in the statement.
pub fn explain(message: &str, sql: &str) -> (String, Option<usize>) {
    // A copy of the line with an arrow under it may follow. The editor shows that itself.
    let first = message.lines().next().unwrap_or_default().trim();
    let Some((text, rest)) = first.rsplit_once("[at ") else {
        return (first.to_string(), None);
    };
    let place = rest.split_once(']').and_then(|(p, _)| p.split_once(':'));
    let place = place.and_then(|(l, c)| Some((l.trim().parse::<usize>().ok()?, c.trim().parse::<usize>().ok()?)));
    let Some((line, column)) = place else {
        return (first.to_string(), None);
    };
    (text.trim().to_string(), Some(offset_of(sql, line, column)))
}

/// Lines and columns count from 1, columns in characters. A place outside becomes the nearest one inside.
fn offset_of(sql: &str, line: usize, column: usize) -> usize {
    let mut start = 0;
    for (i, l) in sql.split_inclusive('\n').enumerate() {
        if i + 1 == line {
            let text = l.trim_end_matches('\n');
            let at = text
                .char_indices()
                .nth(column.saturating_sub(1))
                .map_or(text.len(), |(at, _)| at);
            return start + at;
        }
        start += l.len();
    }
    sql.trim_end().len()
}

/// Line and column, from 1, for people.
pub fn line_and_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (before.matches('\n').count() + 1, before[start..].chars().count() + 1)
}

/// The word at a place, to mark it. At the end of the text, the last word.
pub fn word_at(sql: &str, offset: usize) -> std::ops::Range<usize> {
    let all = tokens(sql);
    let here = all.iter().find(|t| t.range.contains(&offset)).or(all.last());
    here.map_or(offset..offset, |t| t.range.clone())
}

/// One `@name` as the user filled it in.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Param {
    pub name: String,
    /// The chosen type, as Spanner writes it. Empty while it follows from the query.
    pub kind: String,
    pub text: String,
    pub null: bool,
}

impl Param {
    pub fn kind(&self, sql: &str, schema: Option<&Schema>) -> Type {
        match self.kind.is_empty() {
            true => param_type(sql, &self.name, schema),
            false => Type::parse(&self.kind),
        }
    }

    pub fn value(&self, kind: &Type) -> Result<Value, String> {
        match self.null {
            true => Ok(Value::Null),
            false if self.text.trim().is_empty() && *kind != Type::String => Err("Type a value, or choose NULL".into()),
            false => parse_input(kind, &self.text),
        }
    }
}

/// The type of a parameter, from the column it stands beside. Text when that says nothing.
pub fn param_type(sql: &str, name: &str, schema: Option<&Schema>) -> Type {
    let all: Vec<_> = tokens(sql)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    let used = tables_used(sql);
    let column = |at: usize| {
        let t = all.get(at)?;
        if !matches!(t.kind, TokenKind::Word | TokenKind::QuotedName) {
            return None;
        }
        let name = t.name(sql);
        used.iter()
            .filter_map(|(table, _)| schema?.table(table))
            .find_map(|t| t.column(&name))
            .map(|c| c.kind.clone())
    };
    let word = |at: usize| {
        all.get(at)
            .map(|t| t.text(sql).to_ascii_uppercase())
            .unwrap_or_default()
    };
    for (i, t) in all.iter().enumerate() {
        if t.kind != TokenKind::Param || &t.text(sql)[1..] != name {
            continue;
        }
        let before = i.checked_sub(1).map(word).unwrap_or_default();
        if matches!(before.as_str(), "LIMIT" | "OFFSET") {
            return Type::Int64;
        }
        // `Column = @p`, `Column >= @p`, `Column IN UNNEST(@p)`, and `@p = Column`.
        if before == "("
            && i >= 4
            && word(i - 2) == "UNNEST"
            && word(i - 3) == "IN"
            && let Some(k) = column(i - 4)
        {
            return Type::Array(Box::new(k));
        }
        let mut at = i;
        while at > 0
            && matches!(
                word(at - 1).as_str(),
                "=" | "<" | ">" | "!" | "<=" | ">=" | "!=" | "<>" | "LIKE" | "BETWEEN"
            )
        {
            at -= 1;
        }
        if at < i
            && at > 0
            && let Some(k) = column(at - 1)
        {
            return k;
        }
        let mut at = i + 1;
        while matches!(word(at).as_str(), "=" | "<" | ">" | "!" | "<=" | ">=" | "!=" | "<>") {
            at += 1;
        }
        if at > i + 1
            && let Some(k) = column(at)
        {
            return k;
        }
    }
    Type::String
}

#[cfg(test)]
mod tests {
    use super::super::schema::tests::shop;
    use super::*;
    use serde_json::json;

    #[test]
    fn an_error_points_into_the_statement() {
        let sql = "SELECT *\nFROM Ordrs\nWHERE 1 = 1";
        let (text, at) = explain("Table not found: Ordrs [at 2:6]\nFROM Ordrs\n     ^", sql);
        assert_eq!((text.as_str(), at), ("Table not found: Ordrs", Some(14)));
        assert_eq!(&sql[word_at(sql, 14)], "Ordrs");
        assert_eq!(line_and_column(sql, 14), (2, 6));
        assert_eq!(explain("No place at all", sql), ("No place at all".into(), None));
        assert_eq!(explain("Ends early [at 9:9]", sql).1, Some(sql.len()));
        assert_eq!(&sql[word_at(sql, sql.len())], "1");
        assert_eq!(explain("x [at 1:3]", "é@é").1, Some(3), "columns are characters");
    }

    #[test]
    fn a_parameter_has_the_type_of_its_column() {
        let s = shop();
        let kind = |sql: &str| param_type(sql, "p", Some(&s));
        assert_eq!(kind("SELECT * FROM Orders WHERE Id = @p"), Type::Int64);
        assert_eq!(kind("SELECT * FROM Orders WHERE @p >= Id"), Type::Int64);
        assert_eq!(
            kind("SELECT * FROM Orders WHERE Id IN UNNEST(@p)"),
            Type::Array(Box::new(Type::Int64))
        );
        assert_eq!(kind("SELECT 1 LIMIT @p"), Type::Int64);
        assert_eq!(kind("SELECT UPPER(@p)"), Type::String);
    }

    #[test]
    fn a_chosen_type_wins_over_the_one_of_the_column() {
        let s = shop();
        let sql = "SELECT * FROM Orders WHERE Id = @p";
        let mut p = Param {
            name: "p".into(),
            ..Default::default()
        };
        assert_eq!(p.kind(sql, Some(&s)), Type::Int64);
        p.kind = "STRING".into();
        assert_eq!(p.kind(sql, Some(&s)), Type::String);
    }

    #[test]
    fn nothing_typed_is_neither_null_nor_zero() {
        let mut p = Param::default();
        assert!(p.value(&Type::Int64).is_err());
        assert_eq!(p.value(&Type::String), Ok(json!("")), "empty text is a value");
        p.null = true;
        assert_eq!(p.value(&Type::Int64), Ok(Value::Null));
        p.null = false;
        p.text = "12".into();
        assert_eq!(p.value(&Type::Int64), Ok(json!("12")));
        p.text = "twelve".into();
        assert!(p.value(&Type::Int64).is_err());
    }
}

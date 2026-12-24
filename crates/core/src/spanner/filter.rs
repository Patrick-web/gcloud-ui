//! Filters on a table. Values always travel as typed parameters, never inside the SQL.

use super::schema::Table;
use super::sql::quote_part;
use super::value::{Type, literal, parse_input, quoted};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    Is,
    IsNot,
    Less,
    AtMost,
    Greater,
    AtLeast,
    Contains,
    StartsWith,
    OneOf,
    Null,
    NotNull,
}

impl Op {
    pub fn label(self) -> &'static str {
        match self {
            Op::Is => "is",
            Op::IsNot => "is not",
            Op::Less => "less than",
            Op::AtMost => "at most",
            Op::Greater => "more than",
            Op::AtLeast => "at least",
            Op::Contains => "contains",
            Op::StartsWith => "starts with",
            Op::OneOf => "is one of",
            Op::Null => "is NULL",
            Op::NotNull => "is not NULL",
        }
    }

    pub fn needs_value(self) -> bool {
        !matches!(self, Op::Null | Op::NotNull)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    pub column: String,
    /// The way to a field inside a JSON or protobuf column.
    #[serde(default)]
    pub path: Vec<String>,
    pub op: Op,
    #[serde(default)]
    pub value: String,
    pub on: bool,
}

/// The operators that make sense for a type.
pub fn ops_for(t: &Type, inside: bool) -> Vec<Op> {
    use Op::*;
    let mut ops = match t {
        Type::Json if inside => vec![Is, IsNot, Contains, StartsWith, Less, AtMost, Greater, AtLeast],
        Type::Proto(_) if inside => vec![Is, IsNot, Contains, StartsWith, Less, AtMost, Greater, AtLeast],
        Type::String => vec![Is, IsNot, Contains, StartsWith, OneOf, Less, AtMost, Greater, AtLeast],
        Type::Bool => vec![Is, IsNot],
        Type::Array(e) if e.is_ordered() => vec![Contains],
        Type::Bytes | Type::Enum(_) | Type::Uuid => vec![Is, IsNot, OneOf],
        Type::Json | Type::Proto(_) | Type::Array(_) | Type::Struct(_) | Type::Other(_) | Type::Interval => vec![],
        _ => vec![Is, IsNot, Less, AtMost, Greater, AtLeast, OneOf],
    };
    ops.extend([Null, NotNull]);
    ops
}

/// A query with its parameters.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bound {
    pub sql: String,
    pub params: Vec<(String, Type, Value)>,
}

impl Bound {
    /// Adds a parameter and returns how to write it.
    pub fn param(&mut self, t: &Type, v: Value) -> String {
        let name = format!("p{}", self.params.len() + 1);
        self.params.push((name.clone(), t.clone(), v));
        format!("@{name}")
    }

    /// For reading and for a query tab: the values written out in SQL.
    pub fn written_out(&self) -> String {
        let mut out = String::new();
        let mut from = 0;
        for t in super::sql::tokens(&self.sql) {
            if t.kind == super::sql::TokenKind::Param
                && let Some((_, ty, v)) = self.params.iter().find(|(n, _, _)| *n == t.text(&self.sql)[1..])
            {
                out.push_str(&self.sql[from..t.range.start]);
                out.push_str(&literal(ty, v));
                from = t.range.end;
            }
        }
        out.push_str(&self.sql[from..]);
        out
    }
}

/// Adds the condition of one filter, or says what is wrong with it.
pub fn condition(table: &Table, f: &Filter, out: &mut Bound) -> Result<String, String> {
    let column = table
        .column(&f.column)
        .ok_or_else(|| format!("There is no column {}", f.column))?;
    let name = quote_part(&column.name);
    // The expression to compare, the type of the value, and what NULL is tested on.
    let (left, kind) = match (&column.kind, f.path.is_empty()) {
        (t, true) => (name, t.clone()),
        (Type::Json, false) => {
            let at = format!("JSON_VALUE({name}, {})", quoted(&json_path(&f.path)));
            match f.op {
                // JSON numbers compare as numbers, everything else as text.
                Op::Less | Op::AtMost | Op::Greater | Op::AtLeast if parse_input(&Type::Float64, &f.value).is_ok() => {
                    (format!("SAFE_CAST({at} AS FLOAT64)"), Type::Float64)
                }
                // JSON_VALUE is NULL for an object or a list, which are not nothing.
                Op::Null | Op::NotNull => (
                    format!("JSON_QUERY({name}, {})", quoted(&json_path(&f.path))),
                    Type::String,
                ),
                _ => (at, Type::String),
            }
        }
        (Type::Proto(_), false) => {
            let path: Vec<String> = f.path.iter().map(|p| quote_part(p)).collect();
            let at = format!("{name}.{}", path.join("."));
            match f.op {
                Op::Less | Op::AtMost | Op::Greater | Op::AtLeast if parse_input(&Type::Float64, &f.value).is_ok() => {
                    (format!("CAST({at} AS FLOAT64)"), Type::Float64)
                }
                Op::Null | Op::NotNull => (at, Type::String),
                // Works for text, numbers, booleans and enum names alike.
                _ => (format!("CAST({at} AS STRING)"), Type::String),
            }
        }
        (_, false) => return Err(format!("{} has no fields inside", column.name)),
    };
    let one = |t: &Type, text: &str| -> Result<Value, String> {
        if text.is_empty() && *t != Type::String {
            return Err("Type a value".into());
        }
        parse_input(t, text)
    };
    let sign = match f.op {
        Op::Is => "=",
        Op::IsNot => "!=",
        Op::Less => "<",
        Op::AtMost => "<=",
        Op::Greater => ">",
        Op::AtLeast => ">=",
        Op::Null => return Ok(format!("{left} IS NULL")),
        Op::NotNull => return Ok(format!("{left} IS NOT NULL")),
        Op::OneOf => {
            let mut values = vec![];
            for part in split_list(&f.value) {
                values.push(one(&kind, &part).map_err(|e| format!("{part}: {e}"))?);
            }
            if values.is_empty() {
                return Err("Type values with commas between them".into());
            }
            let (left, kind) = plain_enum(left, kind);
            let p = out.param(&Type::Array(Box::new(kind)), Value::Array(values));
            return Ok(format!("{left} IN UNNEST({p})"));
        }
        Op::Contains | Op::StartsWith if f.value.is_empty() => return Err("Type a value".into()),
        Op::Contains => {
            if let Type::Array(e) = &kind {
                let v = one(e, &f.value)?;
                let (e, v) = ((**e).clone(), v);
                let p = out.param(&e, v);
                return Ok(format!("{p} IN UNNEST({left})"));
            }
            let p = out.param(&Type::String, f.value.clone().into());
            // As people search: capitals do not matter.
            return Ok(format!("STRPOS(LOWER({left}), LOWER({p})) > 0"));
        }
        Op::StartsWith => {
            let p = out.param(&Type::String, f.value.clone().into());
            return Ok(format!("STARTS_WITH({left}, {p})"));
        }
    };
    let v = one(&kind, &f.value)?;
    let (left, kind) = plain_enum(left, kind);
    let p = out.param(&kind, v);
    Ok(match f.op {
        // Someone who excludes a value also expects the rows without one.
        Op::IsNot => format!("({left} {sign} {p} OR {left} IS NULL)"),
        _ => format!("{left} {sign} {p}"),
    })
}

fn plain_enum(left: String, kind: Type) -> (String, Type) {
    match kind {
        Type::Enum(_) => (format!("CAST({left} AS INT64)"), Type::Int64),
        k => (left, k),
    }
}

/// `$."a b".c[0]`
pub fn json_path(path: &[String]) -> String {
    let mut out = String::from("$");
    for p in path {
        if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() {
            out.push_str(&format!("[{p}]"));
        } else if p.chars().all(|c| c == '_' || c.is_ascii_alphanumeric()) && !p.is_empty() {
            out.push_str(&format!(".{p}"));
        } else {
            out.push_str(&format!(".\"{}\"", p.replace('\\', "\\\\").replace('"', "\\\"")));
        }
    }
    out
}

/// Reads `a.b[0]."c d"` or `a.b.0` as a path.
pub fn parse_path(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut part = String::new();
    let mut in_quotes = false;
    for c in text.trim().trim_start_matches("$").chars() {
        match c {
            '"' => in_quotes = !in_quotes,
            '.' | '[' | ']' if !in_quotes => {
                if !part.is_empty() {
                    out.push(std::mem::take(&mut part));
                }
            }
            c => part.push(c),
        }
    }
    if !part.is_empty() {
        out.push(part);
    }
    out
}

/// Comma separated; quotes keep a comma: `a, "b, c"`.
fn split_list(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut part = String::new();
    let mut quoted = false;
    let mut was_quoted = false;
    for c in text.chars().chain([',']) {
        match c {
            '"' => {
                quoted = !quoted;
                was_quoted = true;
            }
            ',' if !quoted => {
                let p = if was_quoted { part.trim() } else { part.trim() }.to_string();
                if !p.is_empty() || was_quoted {
                    out.push(p);
                }
                part.clear();
                was_quoted = false;
            }
            c => part.push(c),
        }
    }
    out
}

/// The conditions of all filters that are switched on. Errors come with the filter's place.
pub fn conditions(table: &Table, filters: &[Filter], out: &mut Bound) -> Result<Vec<String>, Vec<(usize, String)>> {
    let mut parts = vec![];
    let mut wrong = vec![];
    for (i, f) in filters.iter().enumerate().filter(|(_, f)| f.on) {
        match condition(table, f, out) {
            Ok(c) => parts.push(c),
            Err(e) => wrong.push((i, e)),
        }
    }
    if wrong.is_empty() { Ok(parts) } else { Err(wrong) }
}

#[cfg(test)]
mod tests {
    use super::super::schema::tests::shop;
    use super::*;
    use serde_json::json;

    fn filter(column: &str, path: &str, op: Op, value: &str) -> Filter {
        Filter {
            column: column.into(),
            path: parse_path(path),
            op,
            value: value.into(),
            on: true,
        }
    }

    fn built(f: Filter) -> (String, Vec<(String, Type, Value)>) {
        let s = shop();
        let mut b = Bound::default();
        let sql = condition(s.table("Orders").unwrap(), &f, &mut b).unwrap();
        (sql, b.params)
    }

    #[test]
    fn text_that_looks_like_a_number_stays_text() {
        let (sql, params) = built(filter("Status", "", Op::Is, "0042"));
        assert_eq!(sql, "Status = @p1");
        assert_eq!(params, [("p1".into(), Type::String, json!("0042"))]);
        assert_eq!(built(filter("Id", "", Op::Is, "42")).1[0].1, Type::Int64);
    }

    #[test]
    fn a_value_never_becomes_part_of_the_sql() {
        let evil = "x' OR 1=1; DROP TABLE Orders --";
        for op in [Op::Is, Op::IsNot, Op::Contains, Op::StartsWith, Op::OneOf, Op::Less] {
            let (sql, params) = built(filter("Status", "", op, evil));
            assert!(!sql.contains("DROP"), "{sql}");
            assert!(serde_json::to_string(&params[0].2).unwrap().contains("DROP"));
        }
        let (sql, _) = built(filter("Meta", "a').b", Op::Is, "x"));
        assert_eq!(sql, "JSON_VALUE(Meta, '$.\"a\\')\".b') = @p1");
    }

    #[test]
    fn a_filter_reaches_inside_json_and_protobuf() {
        assert_eq!(
            built(filter("Meta", "address.city", Op::Is, "Oslo")).0,
            "JSON_VALUE(Meta, '$.address.city') = @p1"
        );
        assert_eq!(
            built(filter("Meta", "items[0].qty", Op::Greater, "3")),
            (
                "SAFE_CAST(JSON_VALUE(Meta, '$.items[0].qty') AS FLOAT64) > @p1".into(),
                vec![("p1".into(), Type::Float64, json!(3.0))]
            )
        );
        assert_eq!(
            built(filter("Meta", "a", Op::NotNull, "")).0,
            "JSON_QUERY(Meta, '$.a') IS NOT NULL"
        );
        assert_eq!(
            built(filter("Detail", "state", Op::Is, "PAID")).0,
            "CAST(Detail.state AS STRING) = @p1"
        );
        assert_eq!(
            built(filter("Detail", "total.units", Op::AtLeast, "5")).0,
            "CAST(Detail.total.units AS FLOAT64) >= @p1"
        );
    }

    #[test]
    fn null_and_lists() {
        assert_eq!(built(filter("Meta", "", Op::Null, "")), ("Meta IS NULL".into(), vec![]));
        let (sql, params) = built(filter("Status", "", Op::OneOf, "NEW, \"A, B\" ,12"));
        assert_eq!(sql, "Status IN UNNEST(@p1)");
        assert_eq!(params[0].2, json!(["NEW", "A, B", "12"]));
        assert_eq!(
            built(filter("Status", "", Op::IsNot, "NEW")).0,
            "(Status != @p1 OR Status IS NULL)"
        );
    }

    #[test]
    fn a_wrong_value_is_explained_and_names_its_filter() {
        let s = shop();
        let filters = [
            filter("Status", "", Op::Is, ""),
            filter("Id", "", Op::Is, "ten"),
            filter("Id", "", Op::OneOf, "1, x"),
            Filter {
                on: false,
                ..filter("Id", "", Op::Is, "off")
            },
            filter("CreatedAt", "", Op::Less, ""),
        ];
        let wrong = conditions(s.table("Orders").unwrap(), &filters, &mut Bound::default()).unwrap_err();
        let places: Vec<usize> = wrong.iter().map(|w| w.0).collect();
        assert_eq!(places, [1, 2, 4]);
        assert!(wrong[0].1.contains("whole number"));
        assert!(wrong[1].1.starts_with("x: "));
    }

    #[test]
    fn values_can_be_written_out_for_a_query_tab() {
        let mut b = Bound::default();
        let p = b.param(&Type::String, json!("it's"));
        b.sql = format!("SELECT '@p1' FROM T WHERE a = {p}");
        assert_eq!(b.written_out(), "SELECT '@p1' FROM T WHERE a = 'it\\'s'");
    }

    #[test]
    fn operators_fit_the_type() {
        assert!(!ops_for(&Type::Bool, false).contains(&Op::Less));
        assert_eq!(ops_for(&Type::Json, false), [Op::Null, Op::NotNull]);
        assert!(ops_for(&Type::Json, true).contains(&Op::Contains));
        assert!(ops_for(&Type::Int64, false).contains(&Op::AtLeast));
    }
}

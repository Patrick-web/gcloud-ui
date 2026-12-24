//! Turns the GoogleSQL that people and the app write into the SQL that SQLite runs.

use super::model::Model;
use cloud_core::spanner::sql::{Token, TokenKind, tokens};
use cloud_core::spanner::value::Type;

/// The text of a GoogleSQL string token.
pub fn unescape(token: &str) -> String {
    let start = token.find(['\'', '"']).unwrap_or(0);
    let raw = token[..start].to_ascii_lowercase().contains('r');
    let body = &token[start..];
    let quote = if body.starts_with("'''") || body.starts_with("\"\"\"") {
        3
    } else {
        1
    };
    let body = body.get(quote..body.len().saturating_sub(quote)).unwrap_or_default();
    if raw {
        return body.to_string();
    }
    let mut out = String::new();
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
            }
            Some(c) => out.push(c),
            None => {}
        }
    }
    out
}

pub fn quote_string(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

pub fn quote_name(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Times compare as text, so all have the same length.
pub fn full_time(text: &str) -> String {
    let base = text.trim_end_matches('Z');
    let (whole, part) = base.split_once('.').unwrap_or((base, ""));
    format!("{}.{part:0<9}Z", whole.replacen(' ', "T", 1))
}

pub fn short_time(text: &str) -> String {
    let base = text.trim_end_matches('Z').trim_end_matches('0').trim_end_matches('.');
    if base.contains('.') || base.len() >= 19 {
        format!("{base}Z")
    } else {
        text.replace(".000000000", "")
    }
}

pub fn to_sqlite(sql: &str, model: &Model) -> Result<String, String> {
    let mut t: Vec<Token> = tokens(sql)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    drop_hints(sql, &mut t);
    let up = |i: usize| -> String { t.get(i).map(|t| t.text(sql).to_ascii_uppercase()).unwrap_or_default() };
    let mut out: Vec<String> = t.iter().map(|x| x.text(sql).to_string()).collect();
    let schemas = ["INFORMATION_SCHEMA", "SPANNER_SYS", "sales"];
    for i in 0..t.len() {
        let next_open = up(i + 1) == "(";
        match t[i].kind {
            TokenKind::String => out[i] = quote_string(&unescape(t[i].text(sql))),
            TokenKind::QuotedName => out[i] = quote_name(&t[i].name(sql)),
            TokenKind::Punct if up(i) == "[" => out[i] = "json_array(".into(),
            TokenKind::Punct if up(i) == "]" => out[i] = ")".into(),
            TokenKind::Word => {
                let word = up(i);
                let after_dot = i > 0 && up(i - 1) == ".";
                match word.as_str() {
                    "TIMESTAMP" if t.get(i + 1).is_some_and(|n| n.kind == TokenKind::String) => {
                        out[i] = "full_time(".into();
                        // Closed after the string below.
                    }
                    "NUMERIC" | "DATE" | "JSON" if t.get(i + 1).is_some_and(|n| n.kind == TokenKind::String) => {
                        out[i].clear();
                    }
                    "THEN" if up(i + 1) == "RETURN" => {
                        out[i] = "RETURNING".into();
                        out[i + 1].clear();
                    }
                    "RETURN" if i > 0 && up(i - 1) == "THEN" => out[i].clear(),
                    "UPDATE" if i > 1 && up(i - 1) == "OR" && up(i - 2) == "INSERT" => out[i] = "REPLACE".into(),
                    "DELETE" if i == 0 && up(1) != "FROM" => out[i] = "DELETE FROM".into(),
                    "UNNEST" if next_open => out[i] = "(SELECT value FROM json_each".into(),
                    "CURRENT_TIMESTAMP" | "PENDING_COMMIT_TIMESTAMP" => {
                        out[i] = if next_open {
                            "now_time".into()
                        } else {
                            "now_time()".into()
                        };
                    }
                    "CAST" | "SAFE_CAST" if next_open => cast(sql, &t, i, &mut out)?,
                    "STRUCT" | "EXTRACT" | "GRAPH" if next_open => {
                        return Err(format!("{word} is not supported by the stand-in"));
                    }
                    _ if !after_dot => {
                        if let Some(end) = proto_path(sql, &t, i, model, &mut out) {
                            let _ = end;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if t[i].kind == TokenKind::String && i > 0 && up(i - 1) == "TIMESTAMP" {
            out[i].push(')');
        }
        // `(SELECT value FROM json_each(x)` needs one more bracket.
        if up(i) == "UNNEST" && next_open {
            let end = close_of(sql, &t, i + 1).ok_or("Syntax error: a bracket is not closed")?;
            out[end].push(')');
        }
        // `sales.Invoices` is one table in SQLite.
        if schemas.iter().any(|s| t[i].name(sql).eq_ignore_ascii_case(s)) && up(i + 1) == "." && i + 2 < t.len() {
            let schema = t[i].name(sql);
            let schema = if schema.eq_ignore_ascii_case("sales") {
                "sales".into()
            } else {
                schema.to_uppercase()
            };
            out[i] = quote_name(&format!("{schema}.{}", t[i + 2].name(sql)));
            out[i + 1].clear();
        }
    }
    // Only now, because the loop above writes the parts of such a name too.
    for i in 2..t.len() {
        if out[i - 1].is_empty()
            && up(i - 1) == "."
            && schemas.iter().any(|s| t[i - 2].name(sql).eq_ignore_ascii_case(s))
        {
            out[i].clear();
        }
    }
    out.retain(|p| !p.is_empty());
    Ok(out.join(" "))
}

fn drop_hints(sql: &str, t: &mut Vec<Token>) {
    while let Some(from) = t
        .windows(2)
        .position(|w| w[0].text(sql) == "@" && w[1].text(sql) == "{")
    {
        let end = t[from..]
            .iter()
            .position(|x| x.text(sql) == "}")
            .map_or(t.len(), |n| from + n + 1);
        t.drain(from..end);
    }
}

fn close_of(sql: &str, t: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, x) in t.iter().enumerate().skip(open) {
        match x.text(sql) {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `CAST(x AS T)` becomes `gcast(x, 'T')`.
fn cast(sql: &str, t: &[Token], at: usize, out: &mut [String]) -> Result<(), String> {
    let end = close_of(sql, t, at + 1).ok_or("Syntax error: a bracket is not closed")?;
    let mut depth = 0;
    let mut as_at = None;
    for (i, x) in t.iter().enumerate().take(end).skip(at + 1) {
        match x.text(sql).to_ascii_uppercase().as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            "AS" if depth == 1 => as_at = Some(i),
            _ => {}
        }
    }
    let as_at = as_at.ok_or("Syntax error: CAST needs AS")?;
    let kind: String = t[as_at + 1..end].iter().map(|x| x.name(sql)).collect();
    out[at] = if t[at].text(sql).eq_ignore_ascii_case("CAST") {
        "gcast"
    } else {
        "safe_gcast"
    }
    .into();
    out[as_at] = ",".into();
    out[as_at + 1..end].iter_mut().for_each(String::clear);
    out[as_at + 1] = quote_string(&kind);
    Ok(())
}

/// `Detail.total.units` on a protobuf column becomes a function call.
fn proto_path(sql: &str, t: &[Token], at: usize, model: &Model, out: &mut [String]) -> Option<usize> {
    let name = t[at].name(sql);
    let (i, t_name) = model
        .tables
        .iter()
        .flat_map(|x| &x.columns)
        .find_map(|c| match Type::parse(&c.written) {
            Type::Proto(p) if c.name == name => Some((at, p)),
            _ => None,
        })?;
    let mut path = vec![];
    let mut end = i;
    while t.get(end + 1).is_some_and(|d| d.text(sql) == ".") && t.get(end + 2).is_some() {
        path.push(t[end + 2].name(sql));
        end += 2;
    }
    if path.is_empty() {
        return None;
    }
    out[i] = format!(
        "proto_get({name}, {}, {})",
        quote_string(&t_name),
        quote_string(&path.join("."))
    );
    // Out of reach of the loop: these words are parts of the path now.
    out[i + 1..=end].iter_mut().for_each(String::clear);
    Some(end)
}

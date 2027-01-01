//! Google's query language for logs: read it, write it back, show a simple one as chips, and run it
//! against a line that was read before. A query pasted from Google must be read unchanged.
//!
//! Google decides what a query finds. Running it here is only for lines that are on this Mac
//! already, while Google can't be asked.

use regex::Regex;
use serde_json::Value;
use std::cell::OnceCell;
use std::net::IpAddr;
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;
use time::{Date, OffsetDateTime};

/// A mistake in a query, in plain words, with the place where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError {
    pub message: String,
    /// Counted in bytes from the start of the text.
    pub at: usize,
}

fn mistake<T>(message: impl Into<String>, at: usize) -> Result<T, QueryError> {
    Err(QueryError {
        message: message.into(),
        at,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    AtLeast,
    AtMost,
    IsNot,
    Matches,
    MatchesNot,
    Is,
    Has,
    Above,
    Below,
}

impl Op {
    /// A longer sign stands before the one it starts with.
    const ALL: [(&'static str, Op); 9] = [
        (">=", Op::AtLeast),
        ("<=", Op::AtMost),
        ("!=", Op::IsNot),
        ("=~", Op::Matches),
        ("!~", Op::MatchesNot),
        ("=", Op::Is),
        (":", Op::Has),
        (">", Op::Above),
        ("<", Op::Below),
    ];

    pub fn sign(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, op)| *op == self)
            .map_or("", |(sign, _)| sign)
    }

    pub fn of(sign: &str) -> Option<Self> {
        Self::ALL.iter().find(|(s, _)| *s == sign).map(|(_, op)| *op)
    }

    fn at(text: &str) -> Option<(&'static str, Self)> {
        Self::ALL.iter().copied().find(|(sign, _)| text.starts_with(sign))
    }

    /// True of a field that is not there.
    fn denies(self) -> bool {
        matches!(self, Op::IsNot | Op::MatchesNot)
    }

    fn orders(self, order: std::cmp::Ordering) -> bool {
        use std::cmp::Ordering::*;
        match self {
            Op::Is | Op::Has => order == Equal,
            Op::IsNot => order != Equal,
            Op::Above => order == Greater,
            Op::AtLeast => order != Less,
            Op::Below => order == Less,
            Op::AtMost => order != Greater,
            Op::Matches | Op::MatchesNot => false,
        }
    }
}

/// A query as it was written.
#[derive(Debug, Clone, PartialEq)]
pub enum Tree {
    /// Nothing was written: every line.
    All,
    And(Vec<Tree>),
    Or(Vec<Tree>),
    Not(Box<Tree>),
    /// What stands in brackets.
    Group(Box<Tree>),
    /// A word or a quoted text, searched in the whole line.
    Text {
        value: String,
        quoted: bool,
    },
    Compare {
        left: Left,
        op: Op,
        value: Want,
    },
    Call(Call),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Left {
    /// A field, as Google writes it: `resource.labels.service_name`.
    Field(String),
    Call(Call),
}

/// `log_id("stdout")`, `cast(timestamp, STRING)` and the like.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub args: Vec<Arg>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Call(Call),
    Value { value: String, quoted: bool },
}

/// What a field is compared with: one value, or several in brackets.
#[derive(Debug, Clone, PartialEq)]
pub enum Want {
    One { value: String, quoted: bool },
    Not(Box<Want>),
    Any(Vec<Want>),
    All(Vec<Want>),
}

impl Tree {
    /// A condition on one field. Names in capitals, such as `ERROR`, stay without quotes.
    pub fn is(field: &str, sign: &str, value: &str) -> Tree {
        let bare = !value.is_empty() && value.chars().all(|c| c.is_ascii_uppercase() || c == '_');
        Tree::Compare {
            left: Left::Field(field.into()),
            op: Op::of(sign).unwrap_or(Op::Is),
            value: Want::One {
                value: value.into(),
                quoted: !bare,
            },
        }
    }
}

impl Tree {
    /// A condition on a number, which stands without quotes.
    pub fn number(field: &str, sign: &str, value: u32) -> Tree {
        Tree::Compare {
            left: Left::Field(field.into()),
            op: Op::of(sign).unwrap_or(Op::Is),
            value: Want::One {
                value: value.to_string(),
                quoted: false,
            },
        }
    }
}

// ---- words ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Open,
    Close,
    Comma,
    Op(Op),
    And,
    Or,
    Not,
    Word,
    Quoted,
}

#[derive(Debug, Clone)]
struct Token {
    kind: Kind,
    /// The text of a word or of what stands in quotes; else how the token is named in a message.
    value: String,
    at: usize,
}

const UNCLOSED: &str = "A quote is opened here and never closed.";

fn ends_word(text: &str, at: usize) -> bool {
    let rest = &text[at..];
    let Some(c) = rest.chars().next() else {
        return true;
    };
    // An apostrophe inside a word, as in "couldn't", is part of the word.
    c.is_whitespace() || "(),\"".contains(c) || Op::at(rest).is_some()
}

fn word_end(text: &str, mut at: usize) -> usize {
    while !ends_word(text, at) {
        at += text[at..].chars().next().map_or(1, char::len_utf8);
    }
    at
}

fn tokens(text: &str) -> Result<Vec<Token>, QueryError> {
    let mut out: Vec<Token> = vec![];
    let mut i = 0;
    while let Some(c) = text[i..].chars().next() {
        let rest = &text[i..];
        let push = |out: &mut Vec<Token>, kind, value: &str| {
            out.push(Token {
                kind,
                value: value.into(),
                at: i,
            })
        };
        if c.is_whitespace() {
            i += c.len_utf8();
        } else if rest.starts_with("--") {
            i += rest.find('\n').unwrap_or(rest.len());
        } else if c == '(' {
            push(&mut out, Kind::Open, "(");
            i += 1;
        } else if c == ')' {
            push(&mut out, Kind::Close, ")");
            i += 1;
        } else if c == ',' {
            push(&mut out, Kind::Comma, ",");
            i += 1;
        } else if c == '"' || c == '\'' {
            let (value, end) = quoted(text, i, c)?;
            push(&mut out, Kind::Quoted, &value);
            i = end;
        } else if let Some((sign, op)) = Op::at(rest) {
            let after = &rest[sign.len()..];
            // Google's own samples break "=~" over two lines in places. It is read as it is meant.
            let split = match op {
                Op::Is => Some(Op::Matches),
                Op::IsNot => Some(Op::MatchesNot),
                _ => None,
            };
            let tilde = after.trim_start().strip_prefix('~').map(str::trim_start);
            match (split, tilde) {
                (Some(op), Some(value)) if after.starts_with(char::is_whitespace) && value.starts_with('"') => {
                    push(&mut out, Kind::Op(op), op.sign());
                    i = text.len() - value.len();
                }
                _ => {
                    push(&mut out, Kind::Op(op), sign);
                    i += sign.len();
                }
            }
        } else if c == '-'
            && rest[1..]
                .chars()
                .next()
                .is_some_and(|n| !n.is_whitespace() && !n.is_ascii_digit())
        {
            push(&mut out, Kind::Not, "not");
            i += 1;
        } else {
            let mut j = word_end(text, i);
            // A quoted part inside a name, as in labels."compute.googleapis.com/resource_name"
            while text[j..].starts_with('"') && text[..j].ends_with('.') {
                let mut close = j + 1;
                loop {
                    match text[close..].chars().next() {
                        None => return mistake(UNCLOSED, j),
                        Some('"') => break,
                        Some('\\') => close += 1 + text[close + 1..].chars().next().map_or(0, char::len_utf8),
                        Some(c) => close += c.len_utf8(),
                    }
                }
                j = word_end(text, close + 1);
            }
            if j == i {
                return mistake(format!("\"{c}\" can't stand here."), i);
            }
            let word = &text[i..j];
            let kind = match word {
                "AND" => Kind::And,
                "OR" => Kind::Or,
                "NOT" => Kind::Not,
                _ => Kind::Word,
            };
            push(&mut out, kind, word);
            i = j;
        }
    }
    Ok(out)
}

/// The text between quotes that open at `start`, and where it ends.
fn quoted(text: &str, start: usize, quote: char) -> Result<(String, usize), QueryError> {
    let mut value = String::new();
    let mut chars = text[start + 1..].char_indices();
    while let Some((at, c)) = chars.next() {
        if c == quote {
            return Ok((value, start + 1 + at + 1));
        }
        if c != '\\' {
            value.push(c);
            continue;
        }
        match chars.next() {
            Some((_, 'n')) => value.push('\n'),
            Some((_, 't')) => value.push('\t'),
            Some((_, e)) if e == '"' || e == '\'' || e == '\\' => value.push(e),
            Some((_, e)) => value.extend(['\\', e]),
            None => value.push('\\'),
        }
    }
    mistake(UNCLOSED, start)
}

// ---- structure -----------------------------------------------------------------------------------

const FUNCTIONS: [&str; 8] = [
    "search",
    "ip_in_net",
    "log_id",
    "source",
    "sample",
    "cast",
    "regexp_extract",
    "time_zone",
];

/// The fields of a log line that stand on their own, without a dot.
const FIELDS: [&str; 19] = [
    "apphub",
    "errorGroups",
    "httpRequest",
    "insertId",
    "jsonPayload",
    "labels",
    "logName",
    "operation",
    "protoPayload",
    "receiveTimestamp",
    "resource",
    "severity",
    "sourceLocation",
    "spanId",
    "split",
    "textPayload",
    "timestamp",
    "trace",
    "traceSampled",
];

/// Brackets inside each other, before the reader gives up. Nobody writes that many.
const DEEPEST: usize = 200;

struct Reader {
    tokens: Vec<Token>,
    next: usize,
    /// Where the text ends, for a mistake about something that is missing.
    end: usize,
    depth: usize,
}

/// Reads a query. In Google's language NOT binds first, then OR, then AND, and conditions side by
/// side mean AND.
pub fn parse(text: &str) -> Result<Tree, QueryError> {
    let tokens = tokens(text)?;
    if tokens.is_empty() {
        return Ok(Tree::All);
    }
    let mut reader = Reader {
        tokens,
        next: 0,
        end: text.len(),
        depth: 0,
    };
    let tree = reader.and()?;
    match reader.peek() {
        None => Ok(tree),
        Some(t) if t.kind == Kind::Close => mistake("This bracket closes nothing.", t.at),
        Some(t) => mistake(format!("\"{}\" can't stand here.", t.value), t.at),
    }
}

impl Reader {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.next)
    }

    fn is(&self, kind: Kind) -> bool {
        self.peek().is_some_and(|t| t.kind == kind)
    }

    fn take(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.next).cloned();
        self.next += 1;
        token
    }

    fn after(&mut self, word: &str) -> Result<(), QueryError> {
        self.next += 1;
        match self.peek() {
            Some(_) => Ok(()),
            None => mistake(format!("Something must follow {word}."), self.end),
        }
    }

    fn deeper(&mut self, at: usize) -> Result<(), QueryError> {
        self.depth += 1;
        match self.depth > DEEPEST {
            true => mistake("Too many brackets inside each other.", at),
            false => Ok(()),
        }
    }

    fn close(&mut self, opened: usize) -> Result<(), QueryError> {
        if !self.is(Kind::Close) {
            return mistake("This bracket is never closed.", opened);
        }
        self.next += 1;
        self.depth -= 1;
        Ok(())
    }

    fn and(&mut self) -> Result<Tree, QueryError> {
        let mut parts = vec![self.or()?];
        while self.peek().is_some() && !self.is(Kind::Close) && !self.is(Kind::Comma) {
            if self.is(Kind::And) {
                self.after("AND")?;
            }
            parts.push(self.or()?);
        }
        Ok(single(parts, Tree::And))
    }

    fn or(&mut self) -> Result<Tree, QueryError> {
        let mut parts = vec![self.unary()?];
        while self.is(Kind::Or) {
            self.after("OR")?;
            parts.push(self.unary()?);
        }
        Ok(single(parts, Tree::Or))
    }

    fn unary(&mut self) -> Result<Tree, QueryError> {
        let mut nots = 0;
        while self.is(Kind::Not) {
            self.after("NOT")?;
            nots += 1;
        }
        if self.peek().is_none() {
            return mistake("The query stops too early.", self.end);
        }
        let mut tree = self.primary()?;
        for _ in 0..nots {
            tree = Tree::Not(Box::new(tree));
        }
        Ok(tree)
    }

    fn primary(&mut self) -> Result<Tree, QueryError> {
        let Some(k) = self.take() else {
            return mistake("The query stops too early.", self.end);
        };
        match k.kind {
            Kind::Open => {
                self.deeper(k.at)?;
                let inner = self.and()?;
                self.close(k.at)?;
                Ok(Tree::Group(Box::new(inner)))
            }
            Kind::Word if self.is(Kind::Open) && FUNCTIONS.contains(&k.value.to_lowercase().as_str()) => {
                let call = self.call(&k)?;
                match self.peek().map(|t| t.kind.clone()) {
                    Some(Kind::Op(op)) => {
                        self.next += 1;
                        let value = self.value()?;
                        let left = Left::Call(call);
                        Ok(Tree::Compare { left, op, value })
                    }
                    _ => Ok(Tree::Call(call)),
                }
            }
            Kind::Word if self.is_label(&k) => {
                self.next += 1;
                Ok(Tree::Text {
                    value: format!("{}:", k.value),
                    quoted: true,
                })
            }
            Kind::Word | Kind::Quoted => match self.peek().map(|t| t.kind.clone()) {
                Some(Kind::Op(op)) if k.kind == Kind::Word => {
                    self.next += 1;
                    if self.peek().is_none() {
                        return mistake(format!("A value must follow {}{}", k.value, op.sign()), self.end);
                    }
                    let (left, value) = (Left::Field(k.value), self.value()?);
                    Ok(Tree::Compare { left, op, value })
                }
                // Google reads an apostrophe only between quotes.
                _ => Ok(Tree::Text {
                    quoted: k.kind == Kind::Quoted || k.value.contains('\''),
                    value: k.value,
                }),
            },
            Kind::Op(_) => mistake(format!("A field name must stand before \"{}\".", k.value), k.at),
            Kind::Close => mistake("This bracket closes nothing.", k.at),
            _ => mistake(format!("\"{}\" can't stand here.", k.value), k.at),
        }
    }

    /// "DeadlineExceeded: the provider" is a message that was pasted, not a field: the colon has a
    /// space after it and no log line has a field of that name.
    fn is_label(&self, word: &Token) -> bool {
        let Some(colon) = self.peek().filter(|t| t.kind == Kind::Op(Op::Has)) else {
            return false;
        };
        let spaced = self.tokens.get(self.next + 1).is_none_or(|t| t.at > colon.at + 1);
        let known = word.value.contains('.') || FIELDS.iter().any(|f| f.eq_ignore_ascii_case(&word.value));
        colon.at == word.at + word.value.len() && spaced && !known
    }

    /// What stands in the brackets of a function. The bracket is the next token.
    fn call(&mut self, name: &Token) -> Result<Call, QueryError> {
        self.deeper(name.at)?;
        self.next += 1;
        let mut args = vec![];
        loop {
            let Some(a) = self.take() else {
                return mistake(format!("{}( is never closed.", name.value), name.at);
            };
            match a.kind {
                Kind::Close => break,
                Kind::Comma => {}
                Kind::Word if self.is(Kind::Open) => args.push(Arg::Call(self.call(&a)?)),
                Kind::Word | Kind::Quoted => args.push(Arg::Value {
                    quoted: a.kind == Kind::Quoted,
                    value: a.value,
                }),
                _ => return mistake(format!("{}() takes names and quoted text.", name.value), a.at),
            }
        }
        self.depth -= 1;
        let name = name.value.clone();
        Ok(Call { name, args })
    }

    /// A value, or several in brackets: severity=(ERROR OR CRITICAL)
    fn value(&mut self) -> Result<Want, QueryError> {
        let Some(k) = self.take() else {
            return mistake("A value must stand here.", self.end);
        };
        match k.kind {
            Kind::Word | Kind::Quoted => Ok(Want::One {
                quoted: k.kind == Kind::Quoted,
                value: k.value,
            }),
            Kind::Not => {
                self.deeper(k.at)?;
                let value = self.value()?;
                self.depth -= 1;
                Ok(Want::Not(Box::new(value)))
            }
            Kind::Open => {
                self.deeper(k.at)?;
                let mut all = vec![self.value_or()?];
                while self.peek().is_some() && !self.is(Kind::Close) {
                    if self.is(Kind::And) {
                        self.next += 1;
                    }
                    all.push(self.value_or()?);
                }
                self.close(k.at)?;
                Ok(single(all, Want::All))
            }
            _ => mistake("A value must stand here.", k.at),
        }
    }

    fn value_or(&mut self) -> Result<Want, QueryError> {
        let mut any = vec![self.value_one()?];
        while self.is(Kind::Or) {
            self.next += 1;
            any.push(self.value_one()?);
        }
        Ok(single(any, Want::Any))
    }

    fn value_one(&mut self) -> Result<Want, QueryError> {
        if self.peek().is_none() {
            return mistake("A value must stand here.", self.end);
        }
        self.value()
    }
}

fn single<T>(mut parts: Vec<T>, many: fn(Vec<T>) -> T) -> T {
    match parts.len() {
        1 => parts.remove(0),
        _ => many(parts),
    }
}

// ---- writing it back -----------------------------------------------------------------------------

fn in_quotes(value: &str) -> String {
    let inner = value.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    format!("\"{inner}\"")
}

/// A value as it can stand in a query: with quotes only where it needs them.
pub fn quote(value: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_.-/:@%+".contains(c);
    match !value.is_empty() && value.chars().all(plain) {
        true => value.into(),
        false => in_quotes(value),
    }
}

fn want_text(want: &Want) -> String {
    let list = |wants: &[Want], with: &str| {
        let texts: Vec<_> = wants.iter().map(want_text).collect();
        format!("({})", texts.join(with))
    };
    match want {
        Want::One { value, quoted: true } => in_quotes(value),
        Want::One { value, .. } => value.clone(),
        Want::Not(inner) => format!("NOT {}", want_text(inner)),
        Want::Any(any) => list(any, " OR "),
        Want::All(all) => list(all, " AND "),
    }
}

fn call_text(call: &Call) -> String {
    let arg = |a: &Arg| match a {
        Arg::Call(inner) => call_text(inner),
        Arg::Value { value, quoted: true } => in_quotes(value),
        Arg::Value { value, .. } => value.clone(),
    };
    let args: Vec<_> = call.args.iter().map(arg).collect();
    format!("{}({})", call.name, args.join(", "))
}

/// The query as text that reads back as the same query. Conditions that all must hold stand on
/// lines of their own.
pub fn text(tree: &Tree) -> String {
    write(tree, "\n")
}

fn write(tree: &Tree, and: &str) -> String {
    let join = |parts: &[Tree], with: &str| {
        let texts: Vec<_> = parts.iter().map(|p| write(p, " AND ")).collect();
        texts.join(with)
    };
    match tree {
        Tree::All => String::new(),
        Tree::And(parts) => join(parts, and),
        Tree::Or(parts) => join(parts, " OR "),
        Tree::Not(part) => {
            let inner = write(part, " AND ");
            // A minus before a number is a number, and before a minus it starts a comment.
            let short = matches!(**part, Tree::Compare { .. } | Tree::Text { .. })
                && !inner.starts_with(|c: char| c.is_ascii_digit() || c == '-');
            match short {
                true => format!("-{inner}"),
                false => format!("NOT {inner}"),
            }
        }
        Tree::Group(part) => format!("({})", write(part, " AND ")),
        Tree::Text { value, quoted: true } => in_quotes(value),
        Tree::Text { value, .. } => value.clone(),
        Tree::Compare { left, op, value } => {
            let left = match left {
                Left::Field(path) => path.clone(),
                Left::Call(call) => call_text(call),
            };
            format!("{left}{}{}", op.sign(), want_text(value))
        }
        Tree::Call(call) => call_text(call),
    }
}

/// One condition of a query, to show as a chip.
#[derive(Debug, Clone, PartialEq)]
pub struct Chip {
    pub tree: Tree,
    pub text: String,
}

/// The most bare words that are shown as chips.
const WORDS: usize = 4;

/// A query that is only conditions joined by AND can be shown as chips. `None` for any other: it
/// stays text.
pub fn chips(tree: &Tree) -> Option<Vec<Chip>> {
    let leaf = |t: &Tree| matches!(t, Tree::Compare { .. } | Tree::Text { .. });
    // One condition, or a range of one field in brackets.
    let field = |t: &Tree| match t {
        Tree::Compare {
            left: Left::Field(path),
            ..
        } => Some(path.clone()),
        _ => None,
    };
    let range = |t: &Tree| {
        let Tree::Group(g) = t else { return false };
        let Tree::And(parts) = &**g else { return false };
        let first = parts.first().and_then(field);
        first.is_some() && parts.iter().all(|p| field(p) == first)
    };
    let either = |t: &Tree| leaf(t) || range(t);
    let leaves = |t: &Tree| matches!(t, Tree::Or(parts) if parts.iter().all(either));
    let simple = |t: &Tree| match t {
        Tree::Call(_) => true,
        Tree::Not(part) => leaf(part),
        Tree::Group(part) => leaves(part) || range(t),
        other => leaf(other) || leaves(other),
    };
    let parts = match tree {
        Tree::All => &[][..],
        Tree::And(parts) => &parts[..],
        one => std::slice::from_ref(one),
    };
    let chip = |tree: &Tree| Chip {
        tree: tree.clone(),
        text: text(tree),
    };
    // Many bare words are a pasted sentence: as chips they would fill the screen.
    let words = parts.iter().filter(|p| matches!(p, Tree::Text { .. })).count();
    (words <= WORDS && parts.iter().all(simple)).then(|| parts.iter().map(chip).collect())
}

/// The conditions of a query that all must hold.
fn parts(tree: Tree) -> Vec<Tree> {
    match tree {
        Tree::All => vec![],
        Tree::And(parts) => parts,
        one => vec![one],
    }
}

fn joined(mut parts: Vec<Tree>) -> Tree {
    match parts.len() {
        0 => Tree::All,
        1 => parts.remove(0),
        _ => Tree::And(parts),
    }
}

/// The value that a condition compares this field with in this way.
fn held<'a>(tree: &'a Tree, field: &str, with: Op) -> Option<&'a str> {
    match tree {
        Tree::Compare {
            left: Left::Field(path),
            op,
            value: Want::One { value, .. },
        } if path == field && *op == with => Some(value),
        _ => None,
    }
}

/// The severity that the query asks for at least, in capitals: the `ERROR` of `severity>=ERROR`.
pub fn floor(tree: &Tree) -> Option<String> {
    let parts = match tree {
        Tree::And(parts) => &parts[..],
        one => std::slice::from_ref(one),
    };
    let level = parts.iter().find_map(|p| held(p, "severity", Op::AtLeast))?;
    Some(level.to_uppercase())
}

/// The same query with this severity at least, or with any.
pub fn with_floor(tree: Tree, level: Option<&str>) -> Tree {
    let mut rest = parts(tree);
    rest.retain(|p| held(p, "severity", Op::AtLeast).is_none());
    if let Some(level) = level {
        rest.insert(0, Tree::is("severity", ">=", level));
    }
    joined(rest)
}

/// How a query treats one value of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// `field="value"`: only lines with it.
    Only,
    /// `-field="value"`: no line with it.
    Hidden,
}

fn keeps(part: &Tree, field: &str, value: &str) -> Option<Keep> {
    let is = |p: &Tree| held(p, field, Op::Is) == Some(value);
    match part {
        Tree::Not(inner) if is(inner) => Some(Keep::Hidden),
        part if is(part) => Some(Keep::Only),
        _ => None,
    }
}

/// Whether the query asks for only this value of the field, or leaves it out.
pub fn kept(tree: &Tree, field: &str, value: &str) -> Option<Keep> {
    let parts = match tree {
        Tree::And(parts) => &parts[..],
        one => std::slice::from_ref(one),
    };
    parts.iter().find_map(|p| keeps(p, field, value))
}

/// The same query with only this value of the field, without it, or with neither said.
pub fn keep(tree: Tree, field: &str, value: &str, way: Option<Keep>) -> Tree {
    let mut rest = parts(tree);
    rest.retain(|p| keeps(p, field, value).is_none());
    let is = Tree::is(field, "=", value);
    match way {
        Some(Keep::Only) => rest.push(is),
        Some(Keep::Hidden) => rest.push(Tree::Not(Box::new(is))),
        None => {}
    }
    joined(rest)
}

// ---- tick boxes ------------------------------------------------------------------------------------

/// A condition without the brackets around it.
fn bare(mut tree: &Tree) -> &Tree {
    while let Tree::Group(inner) = tree {
        tree = inner;
    }
    tree
}

/// What a condition allows, one by one: the sides of an OR, or the condition itself.
fn choices(part: &Tree) -> Vec<&Tree> {
    match bare(part) {
        Tree::Or(sides) => sides.iter().map(bare).collect(),
        one => vec![one],
    }
}

/// A condition as it is compared: quotes and brackets change nothing in what it asks.
fn same(tree: &Tree) -> Tree {
    match bare(tree) {
        Tree::And(parts) => Tree::And(parts.iter().map(same).collect()),
        Tree::Compare {
            left,
            op,
            value: Want::One { value, .. },
        } => Tree::Compare {
            left: left.clone(),
            op: *op,
            value: Want::One {
                value: value.clone(),
                quoted: false,
            },
        },
        other => other.clone(),
    }
}

/// Whether a condition says nothing but some of these options: then their tick boxes wrote it.
fn ticked(part: &Tree, options: &[Tree]) -> bool {
    choices(part).iter().all(|c| options.iter().any(|o| same(o) == same(c)))
}

/// Which of the options the query asks for, as its tick boxes show it.
pub fn picked(tree: &Tree, options: &[Tree]) -> Vec<bool> {
    let parts = match tree {
        Tree::And(parts) => &parts[..],
        one => std::slice::from_ref(one),
    };
    let on: Vec<_> = parts
        .iter()
        .filter(|p| ticked(p, options))
        .flat_map(choices)
        .map(same)
        .collect();
    options.iter().map(|o| on.contains(&same(o))).collect()
}

/// The same query asking for any of the ticked options, and for nothing else of them.
pub fn pick(tree: Tree, options: &[Tree], on: &[bool]) -> Tree {
    let mut rest = parts(tree);
    rest.retain(|p| !ticked(p, options));
    let mut chosen: Vec<_> = options
        .iter()
        .zip(on)
        .filter(|(_, on)| **on)
        .map(|(o, _)| o.clone())
        .collect();
    match chosen.len() {
        0 => {}
        1 => rest.append(&mut chosen),
        _ => rest.push(Tree::Group(Box::new(Tree::Or(chosen)))),
    }
    joined(rest)
}

// ---- reading a field -----------------------------------------------------------------------------

/// The steps of a path. A step in quotes can hold dots.
pub fn steps(path: &str) -> Vec<String> {
    let (mut out, mut step, mut quoted) = (vec![], String::new(), false);
    for c in path.chars() {
        match c {
            '"' => quoted = !quoted,
            '.' if !quoted => out.push(std::mem::take(&mut step)),
            _ => step.push(c),
        }
    }
    out.push(step);
    out
}

/// What stands at a path: one value, or one from each entry of a list on the way.
enum Got<'a> {
    One(&'a Value),
    Many(Vec<&'a Value>),
}

fn read<'a>(entry: &'a Value, steps: &[String]) -> Option<Got<'a>> {
    fn each<'a>(items: impl Iterator<Item = &'a Value>, step: &str) -> Option<Got<'a>> {
        let found: Vec<_> = items.filter_map(|item| item.as_object()?.get(step)).collect();
        (!found.is_empty()).then_some(Got::Many(found))
    }
    let mut got = Got::One(entry);
    for step in steps {
        got = match got {
            Got::One(Value::Object(fields)) => Got::One(fields.get(step)?),
            Got::One(Value::Array(items)) => each(items.iter(), step)?,
            Got::One(_) => return None,
            Got::Many(items) => each(items.into_iter(), step)?,
        };
    }
    Some(got)
}

/// A value as text, the way it is compared and searched.
fn shown(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0. && f.abs() < 1e15 => format!("{f:.0}"),
            _ => n.to_string(),
        },
        other => other.to_string(),
    }
}

const SEVERITIES: [(&str, u16); 9] = [
    ("DEFAULT", 0),
    ("DEBUG", 100),
    ("INFO", 200),
    ("NOTICE", 300),
    ("WARNING", 400),
    ("ERROR", 500),
    ("CRITICAL", 600),
    ("ALERT", 700),
    ("EMERGENCY", 800),
];

/// How bad a severity is, from its name in any letter case.
pub fn severity(name: &str) -> Option<u16> {
    let found = SEVERITIES.iter().find(|(known, _)| known.eq_ignore_ascii_case(name));
    found.map(|(_, level)| *level)
}

/// A number, or a time span such as `1.5s` or `200ms`, in seconds.
fn number(text: &str) -> Option<f64> {
    const UNITS: [(&str, f64); 6] = [
        ("ns", 1e-9),
        ("us", 1e-6),
        ("ms", 1e-3),
        ("s", 1.),
        ("m", 60.),
        ("h", 3600.),
    ];
    let unit = UNITS.iter().find(|(unit, _)| text.ends_with(unit));
    let (digits, times) = unit.map_or((text, 1.), |(unit, times)| (&text[..text.len() - unit.len()], *times));
    let plain = digits.strip_prefix('-').unwrap_or(digits);
    let fine = !plain.is_empty()
        && plain.chars().all(|c| c.is_ascii_digit() || c == '.')
        && plain.starts_with(|c: char| c.is_ascii_digit())
        && plain.ends_with(|c: char| c.is_ascii_digit())
        && plain.matches('.').count() < 2;
    fine.then(|| digits.parse::<f64>().ok()).flatten().map(|n| n * times)
}

fn number_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => number(s),
        _ => None,
    }
}

/// A moment, from a full time or from a day alone. In nanoseconds.
fn moment(text: &str) -> Option<i128> {
    let day = || Date::parse(text, format_description!("[year]-[month]-[day]")).ok();
    let full = OffsetDateTime::parse(text, &Rfc3339).ok();
    let at = full.or_else(|| Some(day()?.midnight().assume_utc()))?;
    Some(at.unix_timestamp_nanos())
}

fn in_net(address: &str, net: &str) -> bool {
    let (base, bits) = net
        .split_once('/')
        .map_or((net, None), |(base, bits)| (base, bits.parse::<u32>().ok()));
    let wide = |ip: IpAddr| match ip {
        IpAddr::V4(ip) => (u128::from(u32::from(ip)), 32),
        IpAddr::V6(ip) => (u128::from(ip), 128),
    };
    let (Ok(address), Ok(base)) = (address.trim().parse().map(wide), base.trim().parse().map(wide)) else {
        return false;
    };
    let bits = bits.unwrap_or(base.1).min(base.1);
    let cut = |n: u128| n.checked_shr(base.1 - bits).unwrap_or(0);
    address.1 == base.1 && cut(address.0) == cut(base.0)
}

// ---- running it ----------------------------------------------------------------------------------

/// One line of a log, as Google sent it, for a query to look at.
pub struct Entry<'a> {
    value: &'a Value,
    /// The whole line in small letters, made when a query first searches all of it.
    flat: OnceCell<String>,
}

impl<'a> Entry<'a> {
    pub fn new(value: &'a Value) -> Self {
        let flat = OnceCell::new();
        Self { value, flat }
    }

    fn flat(&self) -> &str {
        self.flat.get_or_init(|| self.value.to_string().to_lowercase())
    }
}

/// A query that is ready to run against lines.
#[derive(Debug)]
pub struct Query(Node);

impl Query {
    pub fn matches(&self, entry: &Entry) -> bool {
        self.0.holds(entry)
    }
}

#[derive(Debug)]
enum Node {
    Always,
    And(Vec<Node>),
    Or(Vec<Node>),
    Not(Box<Node>),
    /// In small letters.
    Text(String),
    Compare(Compare),
    /// A field, and text in small letters that it must hold.
    Within(Vec<String>, String),
    InNet(Vec<String>, String),
    LogId(String),
    Sample(Vec<String>, f64),
}

/// Something that gives a value to compare.
#[derive(Debug)]
enum Expr {
    Field(Vec<String>),
    Fixed(String),
    Cast(Box<Expr>, Cast),
    Extract(Box<Expr>, Regex),
    Nothing,
}

#[derive(Debug, Clone, Copy)]
enum Cast {
    Whole,
    Float,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sort {
    Severity,
    Time,
    Other,
}

#[derive(Debug)]
struct Compare {
    left: Expr,
    sort: Sort,
    op: Op,
    want: Goals,
}

#[derive(Debug)]
enum Goals {
    One(Box<Goal>),
    Not(Box<Goals>),
    Any(Vec<Goals>),
    All(Vec<Goals>),
}

/// One value to compare with, in every form that a comparison needs.
#[derive(Debug)]
struct Goal {
    raw: String,
    lower: String,
    /// `*` without quotes: the field only has to be there.
    any: bool,
    pattern: Option<Regex>,
    moment: Option<i128>,
    number: Option<f64>,
    severity: Option<u16>,
}

fn pattern(text: &str) -> Result<Regex, QueryError> {
    Regex::new(text).or_else(|_| mistake(format!("The pattern \"{text}\" is not valid."), 0))
}

/// Makes a query ready to run. A pattern that can't be read is a mistake.
pub fn compile(tree: &Tree) -> Result<Query, QueryError> {
    node(tree).map(Query)
}

fn node(tree: &Tree) -> Result<Node, QueryError> {
    let all = |parts: &[Tree]| parts.iter().map(node).collect::<Result<Vec<_>, _>>();
    Ok(match tree {
        Tree::All => Node::Always,
        Tree::And(parts) => Node::And(all(parts)?),
        Tree::Or(parts) => Node::Or(all(parts)?),
        Tree::Not(part) => Node::Not(Box::new(node(part)?)),
        Tree::Group(part) => node(part)?,
        Tree::Text { value, .. } => Node::Text(value.to_lowercase()),
        Tree::Compare { left, op, value } => {
            let (left, sort) = match left {
                Left::Field(path) if path == "severity" => (Expr::Field(steps(path)), Sort::Severity),
                Left::Field(path) if path == "timestamp" || path == "receiveTimestamp" => {
                    (Expr::Field(steps(path)), Sort::Time)
                }
                Left::Field(path) => (Expr::Field(steps(path)), Sort::Other),
                Left::Call(call) => (expr(call)?, Sort::Other),
            };
            let want = goals(value, *op)?;
            let op = *op;
            Node::Compare(Compare { left, sort, op, want })
        }
        Tree::Call(call) => function(call)?,
    })
}

fn goals(want: &Want, op: Op) -> Result<Goals, QueryError> {
    let all = |wants: &[Want]| wants.iter().map(|w| goals(w, op)).collect::<Result<Vec<_>, _>>();
    Ok(match want {
        Want::Not(inner) => Goals::Not(Box::new(goals(inner, op)?)),
        Want::Any(any) => Goals::Any(all(any)?),
        Want::All(every) => Goals::All(all(every)?),
        Want::One { value, quoted } => {
            let matching = matches!(op, Op::Matches | Op::MatchesNot);
            Goals::One(Box::new(Goal {
                raw: value.clone(),
                lower: value.to_lowercase(),
                any: value == "*" && !quoted,
                pattern: matching.then(|| pattern(value)).transpose()?,
                moment: moment(value),
                number: number(value),
                severity: severity(value),
            }))
        }
    })
}

/// The text of an argument that is no function.
fn word(call: &Call, at: usize) -> Result<&str, QueryError> {
    match call.args.get(at) {
        Some(Arg::Value { value, .. }) => Ok(value),
        _ => mistake(format!("{}() needs more in its brackets.", call.name), 0),
    }
}

fn function(call: &Call) -> Result<Node, QueryError> {
    Ok(match call.name.to_lowercase().as_str() {
        "search" if call.args.len() == 1 => Node::Text(word(call, 0)?.to_lowercase()),
        "search" => Node::Within(steps(word(call, 0)?), word(call, 1)?.to_lowercase()),
        "ip_in_net" => Node::InNet(steps(word(call, 0)?), word(call, 1)?.into()),
        "log_id" => Node::LogId(word(call, 0)?.into()),
        "sample" => {
            let share = call.args.get(1).map_or(Ok("1"), |_| word(call, 1))?;
            Node::Sample(steps(word(call, 0)?), share.parse().unwrap_or(f64::NAN))
        }
        // `source()` says where Google searches. Every line that is here came from there.
        _ => Node::Always,
    })
}

fn expr(call: &Call) -> Result<Expr, QueryError> {
    let arg = |at: usize| match call.args.get(at) {
        Some(Arg::Call(inner)) => expr(inner),
        Some(Arg::Value { value, quoted: true }) => Ok(Expr::Fixed(value.clone())),
        Some(Arg::Value { value, .. }) => Ok(Expr::Field(steps(value))),
        None => mistake(format!("{}() needs more in its brackets.", call.name), 0),
    };
    Ok(match call.name.to_lowercase().as_str() {
        "cast" => {
            let to = call.args.get(1).map_or(Ok("STRING"), |_| word(call, 1))?;
            let to = match to.to_uppercase().as_str() {
                "INT64" => Cast::Whole,
                "FLOAT64" => Cast::Float,
                // A time zone as the third part is not applied: times here are compared as Google
                // sent them, in UTC.
                _ => Cast::Text,
            };
            Expr::Cast(Box::new(arg(0)?), to)
        }
        "regexp_extract" => Expr::Extract(Box::new(arg(0)?), pattern(word(call, 1)?)?),
        _ => Expr::Nothing,
    })
}

impl Expr {
    fn value(&self, entry: &Value) -> Option<Value> {
        match self {
            Expr::Field(steps) => Some(match read(entry, steps)? {
                Got::One(value) => value.clone(),
                Got::Many(values) => Value::Array(values.into_iter().cloned().collect()),
            }),
            Expr::Fixed(text) => Some(Value::String(text.clone())),
            Expr::Cast(inner, to) => {
                let value = inner.value(entry)?;
                let number = || match &value {
                    Value::Number(n) => n.as_f64(),
                    Value::Bool(b) => Some(f64::from(u8::from(*b))),
                    Value::String(s) => s.trim().parse::<f64>().ok(),
                    _ => None,
                };
                match to {
                    Cast::Whole => Some(Value::from(number()?.trunc())),
                    Cast::Float => Some(Value::from(number()?)),
                    Cast::Text => Some(Value::String(shown(&value))),
                }
            }
            Expr::Extract(inner, pattern) => {
                let text = shown(&inner.value(entry)?);
                let found = pattern.captures(&text)?;
                let part = found.get(1).or_else(|| found.get(0))?;
                Some(Value::String(part.as_str().into()))
            }
            Expr::Nothing => None,
        }
    }
}

impl Node {
    fn holds(&self, entry: &Entry) -> bool {
        let text = |steps: &[String]| {
            Some(match read(entry.value, steps)? {
                Got::One(value) => shown(value),
                Got::Many(values) => values.into_iter().map(shown).collect::<Vec<_>>().join(","),
            })
        };
        match self {
            Node::Always => true,
            Node::And(parts) => parts.iter().all(|p| p.holds(entry)),
            Node::Or(parts) => parts.iter().any(|p| p.holds(entry)),
            Node::Not(part) => !part.holds(entry),
            Node::Text(needle) => entry.flat().contains(needle.as_str()),
            Node::Compare(compare) => compare.holds(entry.value),
            Node::Within(steps, needle) => text(steps).is_some_and(|t| t.to_lowercase().contains(needle.as_str())),
            Node::InNet(steps, net) => text(steps).is_some_and(|address| in_net(&address, net)),
            Node::LogId(id) => {
                let name = entry.value.get("logName").and_then(Value::as_str).unwrap_or_default();
                name.split_once("/logs/")
                    .is_some_and(|(_, log)| crate::console::decode(log) == *id)
            }
            Node::Sample(steps, share) => {
                // The same lines every time, as at Google: the share is taken from the value.
                let text = text(steps).unwrap_or_else(|| "undefined".into());
                let hash = text
                    .encode_utf16()
                    .fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c.into()));
                f64::from(hash) / 4_294_967_296. < *share
            }
        }
    }
}

impl Compare {
    fn holds(&self, entry: &Value) -> bool {
        match &self.left {
            Expr::Field(steps) => match read(entry, steps) {
                None => self.every(&[], &self.want),
                Some(Got::One(value)) => self.field(value, &self.want),
                Some(Got::Many(values)) => self.every(&values, &self.want),
            },
            other => match other.value(entry) {
                None => self.every(&[], &self.want),
                Some(value) => self.field(&value, &self.want),
            },
        }
    }

    /// A list holds when one of its values does. What says "not" must hold for all of them, and so
    /// for a field that is not there.
    fn every(&self, values: &[&Value], want: &Goals) -> bool {
        match want {
            Goals::Not(inner) => !self.every(values, inner),
            Goals::Any(any) => any.iter().any(|w| self.every(values, w)),
            Goals::All(all) => all.iter().all(|w| self.every(values, w)),
            Goals::One(_) if self.op.denies() => values.iter().all(|v| self.field(v, want)),
            Goals::One(_) => values.iter().any(|v| self.field(v, want)),
        }
    }

    fn field(&self, value: &Value, want: &Goals) -> bool {
        match (want, value) {
            (Goals::Not(inner), _) => !self.field(value, inner),
            (Goals::Any(any), _) => any.iter().any(|w| self.field(value, w)),
            (Goals::All(all), _) => all.iter().all(|w| self.field(value, w)),
            (Goals::One(_), Value::Null) => self.op.denies(),
            (Goals::One(_), Value::Array(items)) => self.every(&items.iter().collect::<Vec<_>>(), want),
            (Goals::One(goal), _) => self.one(value, goal),
        }
    }

    fn one(&self, value: &Value, goal: &Goal) -> bool {
        let op = self.op;
        if op == Op::Has && goal.any {
            return true;
        }
        let text = shown(value);
        if let (Sort::Severity, Some(is), Some(wanted)) = (self.sort, severity(&text), goal.severity) {
            return op.orders(is.cmp(&wanted));
        }
        if value.is_object() {
            return match op {
                Op::Has => text.to_lowercase().contains(&goal.lower),
                _ => op == Op::IsNot,
            };
        }
        if let Some(pattern) = &goal.pattern {
            return pattern.is_match(&text) == (op == Op::Matches);
        }
        if op == Op::Has {
            return text.to_lowercase().contains(&goal.lower);
        }
        if let (Sort::Time, Some(wanted)) = (self.sort, goal.moment) {
            // A time that can't be read is no time: only "is not" holds.
            return moment(&text).map_or(op == Op::IsNot, |is| op.orders(is.cmp(&wanted)));
        }
        let numbers = number_of(value).zip(goal.number);
        if matches!(op, Op::Is | Op::IsNot) {
            let same = match value {
                Value::Number(_) | Value::Bool(_) => text == goal.raw || numbers.is_some_and(|(a, b)| a == b),
                _ => text.to_lowercase() == goal.lower,
            };
            return same == (op == Op::Is);
        }
        match numbers.and_then(|(a, b)| a.partial_cmp(&b)) {
            Some(order) => op.orders(order),
            None => op.orders(text.as_str().cmp(goal.raw.as_str())),
        }
    }
}

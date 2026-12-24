//! A database schema, read from its DDL. The information schema is written from it.

use cloud_core::spanner::sql::{Token, TokenKind, tokens};
use cloud_core::spanner::value::Type;

#[derive(Debug, Clone, Default)]
pub struct Column {
    pub name: String,
    pub written: String,
    pub not_null: bool,
    pub default: Option<String>,
    pub generated: Option<String>,
    pub options: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    pub key: Vec<(String, bool)>,
    pub parent: Option<(String, String)>,
    pub row_deletion: Option<String>,
    pub foreign_keys: Vec<(String, Vec<String>, String, Vec<String>)>,
    pub checks: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct Index {
    pub name: String,
    pub table: String,
    pub unique: bool,
    pub null_filtered: bool,
    pub columns: Vec<(String, bool)>,
    pub stored: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Model {
    pub tables: Vec<Table>,
    pub indexes: Vec<Index>,
    pub views: Vec<(String, String)>,
    pub ddl: Vec<String>,
    /// Every column type; SQLite columns name theirs by its place here.
    pub types: Vec<Type>,
}

/// What a statement means for SQLite.
pub enum Change {
    CreateTable(Table),
    CreateIndex(Index),
    CreateView(String, String),
    AddColumn(String, Column),
    DropColumn(String, String),
    Drop(&'static str, String),
    Nothing,
}

struct Reader<'a> {
    sql: &'a str,
    t: Vec<Token>,
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> String {
        self.t
            .get(self.at)
            .map(|t| t.text(self.sql).to_ascii_uppercase())
            .unwrap_or_default()
    }

    fn eat(&mut self, word: &str) -> bool {
        let yes = self.peek() == word;
        self.at += usize::from(yes);
        yes
    }

    fn need(&mut self, word: &str) -> Result<(), String> {
        if self.eat(word) {
            return Ok(());
        }
        Err(format!(
            "Syntax error on line {}: Expecting '{word}' but found '{}'",
            self.line(),
            self.peek()
        ))
    }

    fn line(&self) -> usize {
        let end = self.t.get(self.at).map_or(self.sql.len(), |t| t.range.start);
        self.sql[..end].matches('\n').count() + 1
    }

    fn part(&mut self) -> Result<String, String> {
        match self.t.get(self.at) {
            Some(t) if matches!(t.kind, TokenKind::Word | TokenKind::QuotedName) => {
                self.at += 1;
                Ok(t.name(self.sql))
            }
            _ => Err(format!(
                "Syntax error on line {}: Expecting a name but found '{}'",
                self.line(),
                self.peek()
            )),
        }
    }

    fn name(&mut self) -> Result<String, String> {
        let mut n = self.part()?;
        while self.eat(".") {
            n = format!("{n}.{}", self.part()?);
        }
        Ok(n)
    }

    fn if_exists(&mut self) {
        if self.eat("IF") {
            self.eat("NOT");
            self.eat("EXISTS");
        }
    }

    /// The text up to the bracket that closes the one at the cursor, without both.
    fn bracket(&mut self) -> Result<String, String> {
        self.need("(")?;
        let start = self.t.get(self.at).map_or(self.sql.len(), |t| t.range.start);
        let mut depth = 1;
        while let Some(t) = self.t.get(self.at) {
            match t.text(self.sql) {
                "(" => depth += 1,
                ")" => depth -= 1,
                _ => {}
            }
            self.at += 1;
            if depth == 0 {
                return Ok(self.sql[start..t.range.start].trim().to_string());
            }
        }
        Err("Syntax error: a bracket is not closed".into())
    }

    fn names(&mut self) -> Result<Vec<(String, bool)>, String> {
        self.need("(")?;
        let mut out = vec![];
        while !self.eat(")") {
            let n = self.part()?;
            let desc = self.eat("DESC");
            self.eat("ASC");
            out.push((n, desc));
            if !self.eat(",") && self.peek() != ")" {
                return Err(format!("Syntax error on line {}: Expecting ',' or ')'", self.line()));
            }
        }
        Ok(out)
    }

    fn kind(&mut self) -> Result<String, String> {
        let from = self.t.get(self.at).map_or(0, |t| t.range.start);
        self.name()?;
        if self.eat("<") {
            self.kind()?;
            if self.peek() == ">>" {
                // `ARRAY<PROTO<x>>` ends in one token that closes two.
                let t = &mut self.t[self.at];
                t.range.start += 1;
                let end = t.range.start;
                return Ok(self.sql[from..end].to_string());
            }
            self.need(">")?;
        }
        if self.peek() == "(" {
            self.bracket()?;
        }
        Ok(self.sql[from..self.t[self.at - 1].range.end].to_string())
    }

    fn column(&mut self) -> Result<Column, String> {
        let mut c = Column {
            name: self.part()?,
            written: self.kind()?,
            ..Default::default()
        };
        loop {
            if self.eat("NOT") {
                self.need("NULL")?;
                c.not_null = true;
            } else if self.eat("DEFAULT") {
                c.default = Some(self.bracket()?);
            } else if self.eat("AS") {
                c.generated = Some(self.bracket()?);
                self.eat("STORED");
            } else if self.eat("OPTIONS") {
                let all = self.bracket()?;
                let pairs = all.split(',').filter_map(|o| o.split_once('='));
                c.options = pairs.map(|(k, v)| (k.trim().into(), v.trim().to_uppercase())).collect();
            } else {
                return Ok(c);
            }
        }
    }
}

/// Reads one DDL statement.
pub fn read(sql: &str) -> Result<Change, String> {
    let t = tokens(sql)
        .into_iter()
        .filter(|t| t.kind != TokenKind::Comment)
        .collect();
    let mut r = Reader { sql, t, at: 0 };
    if r.eat("DROP") {
        let what = match r.peek().as_str() {
            "TABLE" => "TABLE",
            "INDEX" => "INDEX",
            "VIEW" => "VIEW",
            _ => return Ok(Change::Nothing),
        };
        r.at += 1;
        r.if_exists();
        return Ok(Change::Drop(what, r.name()?));
    }
    if r.eat("ALTER") {
        if !r.eat("TABLE") {
            return Ok(Change::Nothing);
        }
        let table = r.name()?;
        if r.eat("ADD") && r.eat("COLUMN") {
            r.if_exists();
            return Ok(Change::AddColumn(table, r.column()?));
        }
        if r.eat("DROP") && r.eat("COLUMN") {
            return Ok(Change::DropColumn(table, r.part()?));
        }
        return Ok(Change::Nothing);
    }
    r.need("CREATE")?;
    r.eat("OR");
    r.eat("REPLACE");
    let unique = r.eat("UNIQUE");
    let null_filtered = r.eat("NULL_FILTERED");
    if r.eat("INDEX") {
        r.if_exists();
        let name = r.name()?;
        r.need("ON")?;
        let (table, columns) = (r.name()?, r.names()?);
        let stored = if r.eat("STORING") {
            r.names()?.into_iter().map(|n| n.0).collect()
        } else {
            vec![]
        };
        return Ok(Change::CreateIndex(Index {
            name,
            table,
            unique,
            null_filtered,
            columns,
            stored,
        }));
    }
    if r.eat("VIEW") {
        let name = r.name()?;
        let from =
            r.t.iter()
                .position(|t| t.text(sql).eq_ignore_ascii_case("AS"))
                .ok_or("Expecting 'AS'")?;
        return Ok(Change::CreateView(name, sql[r.t[from].range.end..].trim().to_string()));
    }
    if !r.eat("TABLE") {
        return Ok(Change::Nothing);
    }
    r.if_exists();
    let mut table = Table {
        name: r.name()?,
        ..Default::default()
    };
    r.need("(")?;
    while !r.eat(")") {
        let named = if r.eat("CONSTRAINT") { Some(r.part()?) } else { None };
        if r.peek() == "FOREIGN" {
            r.at += 1;
            r.need("KEY")?;
            let from = r.names()?.into_iter().map(|n| n.0).collect();
            r.need("REFERENCES")?;
            let (to, columns) = (r.name()?, r.names()?.into_iter().map(|n| n.0).collect());
            let name = named.unwrap_or_else(|| format!("FK_{}_{to}", table.name));
            table.foreign_keys.push((name, from, to, columns));
        } else if named.is_some() || r.peek() == "CHECK" {
            r.need("CHECK")?;
            table
                .checks
                .push((named.unwrap_or_else(|| format!("CK_{}", table.name)), r.bracket()?));
        } else {
            table.columns.push(r.column()?);
        }
        if !r.eat(",") && r.peek() != ")" {
            return Err(format!("Syntax error on line {}: Expecting ',' or ')'", r.line()));
        }
    }
    r.need("PRIMARY")?;
    r.need("KEY")?;
    table.key = r.names()?;
    while r.eat(",") {
        if r.eat("INTERLEAVE") {
            r.need("IN")?;
            r.need("PARENT")?;
            let parent = r.name()?;
            let mut rule = "NO ACTION";
            if r.eat("ON") {
                r.need("DELETE")?;
                rule = if r.eat("CASCADE") { "CASCADE" } else { "NO ACTION" };
            }
            table.parent = Some((parent, rule.into()));
        } else if r.eat("ROW") {
            r.need("DELETION")?;
            r.need("POLICY")?;
            table.row_deletion = Some(r.bracket()?);
        }
    }
    Ok(Change::CreateTable(table))
}

impl Model {
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name.eq_ignore_ascii_case(name))
    }

    pub fn type_place(&mut self, t: Type) -> usize {
        self.types.iter().position(|x| *x == t).unwrap_or_else(|| {
            self.types.push(t);
            self.types.len() - 1
        })
    }
}

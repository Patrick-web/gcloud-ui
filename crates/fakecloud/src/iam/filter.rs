//! The part of Google's filter language for logs that is used here. Anything else is refused, as
//! Google does, so that a mistake never looks like "nothing was found".

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Open,
    Close,
    /// `:`, `=`, `<` and so on.
    Sign(String),
    Word(String),
    Text(String),
}

fn tokens(filter: &str) -> Result<Vec<Token>, String> {
    let (mut all, mut rest) = (vec![], filter.chars().peekable());
    while let Some(c) = rest.next() {
        match c {
            _ if c.is_whitespace() => {}
            '(' => all.push(Token::Open),
            ')' => all.push(Token::Close),
            '"' => {
                let mut text = String::new();
                loop {
                    match rest.next() {
                        Some('"') => break,
                        Some('\\') => text.extend(rest.next()),
                        Some(c) => text.push(c),
                        None => return Err("a text without an end".into()),
                    }
                }
                all.push(Token::Text(text));
            }
            ':' | '=' | '<' | '>' => {
                let mut sign = c.to_string();
                sign.extend(rest.next_if_eq(&'='));
                all.push(Token::Sign(sign));
            }
            _ => {
                let mut word = c.to_string();
                while let Some(c) = rest.next_if(|c| c.is_alphanumeric() || "._-".contains(*c)) {
                    word.push(c);
                }
                all.push(Token::Word(word));
            }
        }
    }
    Ok(all)
}

/// Says whether an entry is asked for.
pub enum Filter {
    All(Vec<Filter>),
    Any(Vec<Filter>),
    Not(Box<Filter>),
    Is(&'static str, String, String),
    Has(String),
}

const KNOWN: [(&str, &str); 6] = [
    ("logName", "/logName"),
    ("timestamp", "/timestamp"),
    ("protoPayload.serviceName", "/protoPayload/serviceName"),
    ("protoPayload.methodName", "/protoPayload/methodName"),
    (
        "protoPayload.requestMetadata.callerIp",
        "/protoPayload/requestMetadata/callerIp",
    ),
    (
        "protoPayload.authenticationInfo.principalEmail",
        "/protoPayload/authenticationInfo/principalEmail",
    ),
];

struct Reader {
    tokens: Vec<Token>,
    at: usize,
}

impl Reader {
    fn next(&mut self) -> Option<Token> {
        self.at += 1;
        self.tokens.get(self.at - 1).cloned()
    }

    fn word(&mut self, word: &str) -> bool {
        let here = self.tokens.get(self.at) == Some(&Token::Word(word.into()));
        self.at += usize::from(here);
        here
    }

    /// Two parts without a word between them are both wanted.
    fn all(&mut self) -> Result<Filter, String> {
        let mut parts = vec![];
        while !matches!(self.tokens.get(self.at), None | Some(Token::Close)) {
            parts.push(self.any()?);
            self.word("AND");
        }
        Ok(Filter::All(parts))
    }

    /// Google binds OR closer than AND.
    fn any(&mut self) -> Result<Filter, String> {
        let mut parts = vec![self.one()?];
        while self.word("OR") {
            parts.push(self.one()?);
        }
        Ok(Filter::Any(parts))
    }

    fn one(&mut self) -> Result<Filter, String> {
        if self.word("NOT") {
            return Ok(Filter::Not(Box::new(self.one()?)));
        }
        match self.next() {
            Some(Token::Open) => {
                let inside = self.all()?;
                match self.next() {
                    Some(Token::Close) => Ok(inside),
                    _ => Err("a bracket without an end".into()),
                }
            }
            Some(Token::Text(text)) => Ok(Filter::Has(text.to_lowercase())),
            Some(Token::Word(name)) => {
                let known = KNOWN.iter().find(|(n, _)| *n == name);
                let (_, path) = known.ok_or(format!("the field {name}"))?;
                match (self.next(), self.next()) {
                    (Some(Token::Sign(sign)), Some(Token::Text(value))) => Ok(Filter::Is(path, sign, value)),
                    _ => Err(format!("what follows {name}")),
                }
            }
            other => Err(format!("{other:?}")),
        }
    }
}

impl Filter {
    pub fn read(filter: &str) -> Result<Self, String> {
        let mut reader = Reader {
            tokens: tokens(filter)?,
            at: 0,
        };
        let all = reader.all()?;
        match reader.next() {
            None => Ok(all),
            Some(_) => Err("a bracket without a start".into()),
        }
    }

    pub fn wants(&self, entry: &Value) -> bool {
        match self {
            Filter::All(parts) => parts.iter().all(|p| p.wants(entry)),
            Filter::Any(parts) => parts.iter().any(|p| p.wants(entry)),
            Filter::Not(part) => !part.wants(entry),
            Filter::Has(text) => has(entry, text),
            Filter::Is(path, sign, value) => {
                let found = entry.pointer(path).and_then(Value::as_str).unwrap_or_default();
                match sign.as_str() {
                    ":" => found.to_lowercase().contains(&value.to_lowercase()),
                    "=" => found == value,
                    ">=" => found >= value.as_str(),
                    "<" => found < value.as_str(),
                    _ => false,
                }
            }
        }
    }

    /// The oldest time that is asked for.
    pub fn from(&self) -> Option<&str> {
        match self {
            Filter::All(parts) | Filter::Any(parts) => parts.iter().find_map(Self::from),
            Filter::Is("/timestamp", sign, value) if sign == ">=" => Some(value),
            _ => None,
        }
    }
}

fn has(value: &Value, text: &str) -> bool {
    match value {
        Value::String(s) => s.to_lowercase().contains(text),
        Value::Array(all) => all.iter().any(|v| has(v, text)),
        Value::Object(all) => all.values().any(|v| has(v, text)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn wants(filter: &str) -> bool {
        let entry = json!({"timestamp": "2026-12-24T02:14:00Z", "protoPayload": {
            "serviceName": "iam.googleapis.com", "methodName": "google.iam.admin.v1.CreateServiceAccountKey",
        }});
        Filter::read(filter).unwrap().wants(&entry)
    }

    #[test]
    fn a_filter_is_followed_word_by_word() {
        assert!(wants(
            r#"protoPayload.methodName:"serviceaccount" timestamp>="2026-12-24""#
        ));
        assert!(!wants(
            r#"protoPayload.methodName:"ServiceAccount" AND NOT protoPayload.methodName:"ServiceAccountKey""#
        ));
        assert!(wants(
            r#"(protoPayload.serviceName="x" OR protoPayload.methodName:"Key") "v1.create""#
        ));
        assert!(!wants(r#"protoPayload.methodName="CreateServiceAccountKey""#));
    }

    #[test]
    fn what_is_not_known_is_refused() {
        for filter in [
            r#"severity="ERROR""#,
            r#"(logName:"x""#,
            r#"logName:"x"#,
            r#"logName:"x")"#,
        ] {
            assert!(Filter::read(filter).is_err(), "{filter}");
        }
    }
}

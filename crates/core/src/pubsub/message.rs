use std::collections::BTreeMap;
use std::fmt;

/// The most that the data of one message, and one publish request, may hold.
pub const MAX_BYTES: usize = 10_000_000;
const MAX_ATTRIBUTES: usize = 100;
const MAX_KEY: usize = 256;
const MAX_VALUE: usize = 1024;

/// A received message. Its contents are never printed, so that they can't reach a log.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    pub data: Vec<u8>,
    pub attributes: BTreeMap<String, String>,
    pub published: String,
    pub ordering_key: String,
    /// How often it was delivered. Counted only where there is a dead-letter rule.
    pub deliveries: Option<u32>,
}

impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Message {{ id: {:?}, bytes: {}, .. }}", self.id, self.data.len())
    }
}

/// A message to be published.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Outgoing {
    pub data: Vec<u8>,
    pub attributes: BTreeMap<String, String>,
    pub ordering_key: String,
}

impl fmt::Debug for Outgoing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Outgoing {{ bytes: {}, .. }}", self.data.len())
    }
}

impl Outgoing {
    /// Why Google would refuse it.
    pub fn check(&self) -> Result<(), String> {
        let refuse = |why: &str| Err(why.to_string());
        if self.data.is_empty() && self.attributes.is_empty() {
            return refuse("A message needs data or an attribute.");
        }
        if self.attributes.len() > MAX_ATTRIBUTES {
            return refuse("A message can have at most 100 attributes.");
        }
        for (key, value) in &self.attributes {
            if key.is_empty() {
                return refuse("Every attribute needs a name.");
            }
            if key.starts_with("goog") {
                return refuse("Attribute names that start with \"goog\" are kept for Google.");
            }
            if key.len() > MAX_KEY {
                return refuse("An attribute name can be at most 256 bytes.");
            }
            if value.len() > MAX_VALUE {
                return refuse("An attribute value can be at most 1,024 bytes.");
            }
        }
        if self.ordering_key.len() > MAX_VALUE {
            return refuse("An ordering key can be at most 1,024 bytes.");
        }
        let attributes: usize = self.attributes.iter().map(|(k, v)| k.len() + v.len()).sum();
        // Data travels as base64, and the limit is on the message as Google counts it.
        if self.data.len() + attributes + self.ordering_key.len() > MAX_BYTES {
            return refuse("A message can be at most 10 MB.");
        }
        Ok(())
    }
}

/// What the data of a message is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// Formatted with two spaces.
    Json(String),
    Text(String),
    /// Not text, with its size in bytes.
    Binary(usize),
}

impl Body {
    pub fn of(data: &[u8]) -> Self {
        let text = std::str::from_utf8(data)
            .ok()
            .filter(|t| !t.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')));
        let Some(text) = text else {
            return Self::Binary(data.len());
        };
        let json = serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .filter(|v| v.is_object() || v.is_array())
            .and_then(|v| serde_json::to_string_pretty(&v).ok());
        json.map_or_else(|| Self::Text(text.to_string()), Self::Json)
    }
}

/// The start of a text that fits in so many bytes, and how many bytes are left out.
pub fn cut(text: &str, most: usize) -> (&str, usize) {
    if text.len() <= most {
        return (text, 0);
    }
    let end = (0..=most).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
    (&text[..end], text.len() - end)
}

#[cfg(test)]
mod limits {
    use super::*;

    #[test]
    fn too_much_data_or_too_many_attributes_are_refused_with_the_limit() {
        let big = Outgoing {
            data: vec![b'x'; MAX_BYTES + 1],
            ..Outgoing::default()
        };
        assert_eq!(big.check().unwrap_err(), "A message can be at most 10 MB.");
        let many = Outgoing {
            attributes: (0..101).map(|n| (format!("a{n}"), String::new())).collect(),
            ..Outgoing::default()
        };
        assert_eq!(many.check().unwrap_err(), "A message can have at most 100 attributes.");
    }
}

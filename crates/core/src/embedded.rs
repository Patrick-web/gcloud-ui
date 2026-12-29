//! JSON that a program wrote into a text, such as a message that ends with the answer it got.

use serde_json::Value;

/// A text around the first JSON object or list in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Found<'a> {
    pub before: &'a str,
    pub value: Value,
    pub after: &'a str,
}

impl Found<'_> {
    /// The text with its JSON laid out over lines of its own.
    pub fn laid_out(&self) -> String {
        let value = serde_json::to_string_pretty(&self.value).unwrap_or_default();
        let parts = [self.before, value.as_str(), self.after];
        let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
        parts.join("\n")
    }
}

/// So many brackets are tried: a text full of them that are not JSON must not take long.
const TRIES: usize = 64;

/// An object with something in it, or a list that holds objects or lists. "[1]" and "{}" are how
/// people write, and stay as they are. JSON that was cut short can't be read.
fn worth(value: &Value) -> bool {
    match value {
        Value::Object(all) => !all.is_empty(),
        Value::Array(all) => all.iter().any(|v| v.is_object() || v.is_array()),
        _ => false,
    }
}

pub fn find(text: &str) -> Option<Found<'_>> {
    let starts = text.match_indices(['{', '[']).take(TRIES);
    starts.map(|(at, _)| at).find_map(|at| {
        let mut read = serde_json::Deserializer::from_str(&text[at..]).into_iter::<Value>();
        let value = read.next()?.ok().filter(worth)?;
        Some(Found {
            before: text[..at].trim(),
            value,
            after: text[at + read.byte_offset()..].trim(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_first_complete_object_or_list_is_found_with_the_words_around_it() {
        let found = find(r#"Call failed [attempt 2]: {"code":504,"body":"{\"a\":1}"} giving up"#).unwrap();
        assert_eq!(found.before, "Call failed [attempt 2]:");
        assert_eq!(found.value, json!({"code": 504, "body": "{\"a\":1}"}));
        assert_eq!(found.after, "giving up");
        // What is inside is found the same way.
        assert_eq!(
            find(found.value["body"].as_str().unwrap()).unwrap().value,
            json!({"a": 1})
        );
        assert_eq!(find(r#"[{"id":1}]"#).unwrap().before, "");
    }

    #[test]
    fn plain_words_with_brackets_and_json_cut_short_stay_as_they_are() {
        for text in [
            "",
            "plain",
            "[INFO] started",
            "item [3] of {}",
            r#"got {"code":504,"bo"#,
        ] {
            assert_eq!(find(text), None, "{text}");
        }
    }
}

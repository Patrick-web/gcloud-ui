//! Reads a streamed answer: JSON objects one after another, and values split over several of them.

use cloud_core::spanner::value::Type;
use serde_json::Value;

/// Cuts a stream of bytes into its top-level objects. It accepts a JSON array and objects on
/// lines of their own, because the format of streamed REST answers is not promised anywhere.
#[derive(Default)]
pub struct Objects {
    kept: Vec<u8>,
    seen: usize,
    depth: usize,
    start: usize,
    in_text: bool,
    escaped: bool,
}

impl Objects {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Value> {
        self.kept.extend_from_slice(bytes);
        let mut out = vec![];
        while self.seen < self.kept.len() {
            let b = self.kept[self.seen];
            self.seen += 1;
            if self.in_text {
                match b {
                    _ if self.escaped => self.escaped = false,
                    b'\\' => self.escaped = true,
                    b'"' => self.in_text = false,
                    _ => {}
                }
                continue;
            }
            match b {
                b'"' if self.depth > 0 => self.in_text = true,
                b'{' => {
                    if self.depth == 0 {
                        self.start = self.seen - 1;
                    }
                    self.depth += 1;
                }
                b'}' if self.depth > 0 => {
                    self.depth -= 1;
                    if self.depth == 0 {
                        out.extend(serde_json::from_slice(&self.kept[self.start..self.seen]).ok());
                    }
                }
                _ => {}
            }
        }
        if self.depth == 0 {
            self.kept.clear();
            self.seen = 0;
        } else if self.start > 0 {
            self.kept.drain(..self.start);
            self.seen -= self.start;
            self.start = 0;
        }
        out
    }

    /// True when nothing is left half read.
    pub fn is_whole(&self) -> bool {
        self.depth == 0
    }
}

/// Puts values together into rows.
#[derive(Default)]
pub struct Rows {
    pub fields: Vec<(String, Type)>,
    row: Vec<Value>,
    open: Option<Value>,
}

impl Rows {
    /// The rows that are complete after this part.
    pub fn add(&mut self, part: &mut Value) -> Vec<Vec<Value>> {
        if let Some(fields) = part["metadata"]["rowType"]["fields"].as_array() {
            self.fields = fields
                .iter()
                .map(|f| {
                    (
                        f["name"].as_str().unwrap_or_default().to_string(),
                        Type::from_wire(&f["type"]),
                    )
                })
                .collect();
        }
        let Value::Array(mut values) = part["values"].take() else {
            return vec![];
        };
        if let (Some(before), false) = (self.open.take(), values.is_empty()) {
            let after = values[0].take();
            values[0] = join(before, after);
        }
        if part["chunkedValue"] == true {
            self.open = values.pop();
        }
        let width = self.fields.len().max(1);
        let mut out = vec![];
        for v in values {
            self.row.push(v);
            if self.row.len() == width {
                out.push(std::mem::replace(&mut self.row, Vec::with_capacity(width)));
            }
        }
        out
    }

    pub fn is_whole(&self) -> bool {
        self.open.is_none() && self.row.is_empty()
    }
}

/// Joins the halves of a split value, as the documentation of `chunkedValue` describes.
fn join(before: Value, after: Value) -> Value {
    match (before, after) {
        (Value::String(a), Value::String(b)) => Value::String(a + &b),
        (Value::Array(mut a), Value::Array(b)) => {
            let mut b = b.into_iter();
            let splits = |v: &Value| matches!(v, Value::String(_) | Value::Array(_) | Value::Object(_));
            if a.last().is_some_and(splits)
                && let Some(first) = b.next()
            {
                let last = a.pop().expect("just seen");
                if splits(&first) {
                    a.push(join(last, first));
                } else {
                    a.extend([last, first]);
                }
            }
            a.extend(b);
            Value::Array(a)
        }
        (Value::Object(mut a), Value::Object(b)) => {
            for (k, v) in b {
                let v = match a.remove(&k) {
                    Some(old) => join(old, v),
                    None => v,
                };
                a.insert(k, v);
            }
            Value::Object(a)
        }
        (_, after) => after,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn objects_are_found_wherever_the_bytes_are_cut() {
        let text = "[{\"a\":\"}{\\\"\"},\r\n{\"b\":[{\"c\":1}]}]";
        for size in 1..text.len() {
            let mut o = Objects::default();
            let found: Vec<Value> = text.as_bytes().chunks(size).flat_map(|c| o.feed(c)).collect();
            assert_eq!(found, [json!({"a": "}{\""}), json!({"b": [{"c": 1}]})], "cut at {size}");
            assert!(o.is_whole());
        }
        let mut o = Objects::default();
        assert_eq!(
            o.feed(b"{\"a\":1}\n{\"a\":2}\n{\"a\""),
            [json!({"a": 1}), json!({"a": 2})]
        );
        assert!(!o.is_whole());
    }

    fn rows(parts: Vec<Value>) -> Vec<Vec<Value>> {
        let mut r = Rows::default();
        let out = parts.into_iter().flat_map(|mut p| r.add(&mut p)).collect();
        assert!(r.is_whole());
        out
    }

    #[test]
    fn split_values_are_joined_and_rows_may_span_parts() {
        let meta = json!({"rowType": {"fields": [{"name": "a", "type": {"code": "STRING"}}, {"name": "b", "type": {"code": "STRING"}}]}});
        assert_eq!(
            rows(vec![
                json!({"metadata": meta, "values": ["1", "Hel"], "chunkedValue": true}),
                json!({"values": ["lo", "2"]}),
                json!({"values": [null]}),
            ]),
            [[json!("1"), json!("Hello")], [json!("2"), Value::Null]]
        );
    }

    #[test]
    fn lists_are_joined_as_documented() {
        assert_eq!(join(json!([2, 3]), json!([4])), json!([2, 3, 4]));
        assert_eq!(join(json!(["a", "b"]), json!(["c", "d"])), json!(["a", "bc", "d"]));
        assert_eq!(
            join(json!(["a", ["b", "c"]]), json!([["d"], "e"])),
            json!(["a", ["b", "cd"], "e"])
        );
        assert_eq!(join(json!({"a": "1"}), json!({"b": "2"})), json!({"a": "1", "b": "2"}));
        assert_eq!(
            join(json!({"a": ["1"]}), json!({"a": ["2"], "b": "2"})),
            json!({"a": ["12"], "b": "2"})
        );
    }
}

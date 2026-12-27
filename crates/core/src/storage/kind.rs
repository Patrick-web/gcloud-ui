//! What a file is, and so how it can be shown.

use super::place::leaf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Json,
    Csv,
    Text,
    Pdf,
    Audio,
    Video,
    Other,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Image => "Image",
            Kind::Json => "JSON",
            Kind::Csv => "CSV table",
            Kind::Text => "Text",
            Kind::Pdf => "PDF",
            Kind::Audio => "Audio",
            Kind::Video => "Video",
            Kind::Other => "File",
        }
    }

    /// The largest file that is loaded as a whole to show it. Text is read in parts instead.
    pub fn limit(self) -> Option<u64> {
        const MB: u64 = 1024 * 1024;
        match self {
            Kind::Image => Some(30 * MB),
            Kind::Pdf => Some(50 * MB),
            Kind::Audio | Kind::Video => Some(200 * MB),
            Kind::Json | Kind::Csv | Kind::Text => None,
            Kind::Other => Some(0),
        }
    }

    pub fn is_text(self) -> bool {
        matches!(self, Kind::Json | Kind::Csv | Kind::Text)
    }
}

/// The end of the name in small letters, without the one that says it is packed.
pub fn extension(name: &str) -> String {
    let leaf = leaf(name).to_lowercase();
    let leaf = leaf.strip_suffix(".gz").unwrap_or(&leaf);
    leaf.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default()
}

/// The content type decides. When it says nothing, the name does.
pub fn kind(content_type: &str, name: &str) -> Kind {
    let mime = content_type.split(';').next().unwrap_or_default().trim().to_lowercase();
    let known = match mime.as_str() {
        "application/json" | "application/ld+json" | "application/geo+json" => Kind::Json,
        "text/csv" | "text/tab-separated-values" => Kind::Csv,
        "application/pdf" => Kind::Pdf,
        "application/xml"
        | "application/yaml"
        | "application/x-yaml"
        | "application/javascript"
        | "application/x-sh"
        | "application/sql"
        | "application/toml"
        | "application/x-ndjson"
        | "application/x-www-form-urlencoded" => Kind::Text,
        m if m.starts_with("image/") => Kind::Image,
        m if m.starts_with("audio/") => Kind::Audio,
        m if m.starts_with("video/") => Kind::Video,
        // "text/plain" is also what tools write when they did not look.
        "text/plain" => match by_name(name) {
            k if k.is_text() => k,
            _ => Kind::Text,
        },
        m if m.starts_with("text/") || m.ends_with("+json") || m.ends_with("+xml") => Kind::Text,
        _ => by_name(name),
    };
    match known {
        Kind::Image if !drawable(&mime, name) => Kind::Other,
        k => k,
    }
}

fn drawable(mime: &str, name: &str) -> bool {
    let all = [
        "png", "jpeg", "jpg", "gif", "webp", "svg+xml", "svg", "bmp", "tiff", "tif", "x-icon", "ico", "heic", "heif",
        "avif",
    ];
    match mime.strip_prefix("image/") {
        Some(sub) => all.contains(&sub),
        None => all.contains(&extension(name).as_str()),
    }
}

fn by_name(name: &str) -> Kind {
    match extension(name).as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "tif" | "tiff" | "ico" | "heic" | "heif" | "avif" => {
            Kind::Image
        }
        "json" | "geojson" | "webmanifest" => Kind::Json,
        "csv" | "tsv" => Kind::Csv,
        "pdf" => Kind::Pdf,
        "mp3" | "wav" | "m4a" | "aac" | "flac" | "aiff" => Kind::Audio,
        "mp4" | "mov" | "m4v" => Kind::Video,
        "txt" | "log" | "md" | "ndjson" | "jsonl" | "yaml" | "yml" | "toml" | "ini" | "env" | "xml" | "html"
        | "htm" | "css" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "vue" | "go" | "rs" | "py" | "rb" | "java" | "kt"
        | "swift" | "c" | "h" | "cpp" | "sh" | "sql" | "proto" | "tf" | "conf" | "cfg" | "properties" | "srt"
        | "vtt" | "diff" | "patch" => Kind::Text,
        _ => Kind::Other,
    }
}

/// The type to give an uploaded file.
pub fn content_type(name: &str) -> &'static str {
    match extension(name).as_str() {
        _ if name.to_lowercase().ends_with(".gz") => "application/gzip",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "ico" => "image/x-icon",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "json" | "webmanifest" => "application/json",
        "ndjson" | "jsonl" => "application/x-ndjson",
        "csv" => "text/csv",
        "tsv" => "text/tab-separated-values",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/mp4",
        "flac" => "audio/flac",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "xml" => "application/xml",
        "yaml" | "yml" => "application/yaml",
        "md" => "text/markdown",
        "zip" => "application/zip",
        "wasm" => "application/wasm",
        "woff2" => "font/woff2",
        _ if by_name(name).is_text() => "text/plain",
        _ => "application/octet-stream",
    }
}

/// Text from the start of a file, or nothing when it is not text. `whole` says that no more follows:
/// otherwise a letter may be cut at the end, which is left out.
pub fn read_text(bytes: &[u8], whole: bool) -> Option<String> {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) if !whole && e.error_len().is_none() => std::str::from_utf8(&bytes[..e.valid_up_to()]).ok()?,
        Err(_) => return utf16(bytes),
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let odd = text
        .chars()
        .take(4000)
        .filter(|c| c.is_control() && !"\n\r\t\u{1b}\u{c}".contains(*c));
    (odd.count() == 0).then(|| text.replace("\r\n", "\n"))
}

fn utf16(bytes: &[u8]) -> Option<String> {
    let read: fn([u8; 2]) -> u16 = match bytes.get(..2)? {
        [0xFF, 0xFE] => u16::from_le_bytes,
        [0xFE, 0xFF] => u16::from_be_bytes,
        _ => return None,
    };
    let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|p| read(*p)).collect();
    String::from_utf16(&units).ok()
}

/// JSON with a line for each value, and every value written exactly as it was: reading numbers and
/// writing them again would change some. A text that goes on is indented as far as it goes.
/// Nothing when it is all there and is not JSON.
pub fn indent(text: &str, whole: bool) -> Option<String> {
    if whole {
        serde_json::from_str::<serde::de::IgnoredAny>(text).ok()?;
    } else if !text.trim_start().starts_with(['{', '[']) {
        return None;
    }
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0usize;
    let line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth.min(100)));
    };
    let mut signs = text.chars().peekable();
    while let Some(c) = signs.next() {
        match c {
            '"' => {
                out.push(c);
                while let Some(c) = signs.next() {
                    out.push(c);
                    match c {
                        '\\' => out.extend(signs.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '{' | '[' => {
                out.push(c);
                while signs.next_if(|c| c.is_ascii_whitespace()).is_some() {}
                if let Some(end) = signs.next_if(|e| (c, *e) == ('{', '}') || (c, *e) == ('[', ']')) {
                    out.push(end);
                } else {
                    depth += 1;
                    line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                line(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_ascii_whitespace() => {}
            c => out.push(c),
        }
    }
    Some(out)
}

/// The fields of a CSV text, with quotes and line breaks inside them. Stops after `most` rows.
pub fn table(text: &str, most: usize) -> Vec<Vec<String>> {
    let first = text.lines().next().unwrap_or_default();
    let separator = [',', ';', '\t', '|']
        .into_iter()
        .max_by_key(|s| (first.matches(*s).count(), *s == ','))
        .unwrap_or(',');
    let (mut rows, mut row, mut field) = (vec![], vec![], String::new());
    let mut quoted = false;
    let mut signs = text.chars().peekable();
    while let Some(c) = signs.next() {
        match c {
            '"' if quoted && signs.peek() == Some(&'"') => {
                signs.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            c if quoted => field.push(c),
            c if c == separator => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                if rows.len() == most {
                    return rows;
                }
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_of_a_name_is_read_without_its_packing() {
        assert_eq!(extension("a/load.PY"), "py");
        assert_eq!(extension("rows.sql.gz"), "sql");
        assert_eq!(extension("v1.2/Makefile"), "");
    }

    #[test]
    fn the_type_decides_and_the_name_helps_out() {
        assert_eq!(kind("image/png", "x"), Kind::Image);
        assert_eq!(kind("application/json; charset=utf-8", "x"), Kind::Json);
        assert_eq!(kind("application/octet-stream", "a/photo.JPG"), Kind::Image);
        assert_eq!(kind("", "events.json.gz"), Kind::Json);
        assert_eq!(kind("text/plain", "rows.csv"), Kind::Csv);
        assert_eq!(kind("text/plain", "photo.png"), Kind::Text);
        assert_eq!(kind("image/x-canon-cr2", "a.cr2"), Kind::Other);
        for name in ["a.heic", "a.HEIF", "a.avif"] {
            assert_eq!(kind(content_type(name), name), Kind::Image, "{name}");
            assert_eq!(kind("application/octet-stream", name), Kind::Image, "{name}");
            assert!(content_type(name).starts_with("image/"), "{name}");
        }
        assert_eq!(kind("application/vnd.api+json", "x"), Kind::Text);
        assert_eq!(kind("application/zip", "a.zip"), Kind::Other);
        assert_eq!(kind("", "v1.2/data"), Kind::Other);
    }

    #[test]
    fn json_is_indented_without_changing_a_value() {
        let text = r#"{"id":9007199254740993,"price":1.10,"tags":["a, b",{"x":[]}],"no":{ },"say":"\"{hi}\""}"#;
        assert_eq!(
            indent(text, true).unwrap(),
            "{\n  \"id\": 9007199254740993,\n  \"price\": 1.10,\n  \"tags\": [\n    \"a, b\",\n    {\n      \"x\": []\n    }\n  ],\n  \"no\": {},\n  \"say\": \"\\\"{hi}\\\"\"\n}"
        );
        assert_eq!(indent("{\"half\": [1, 2,", true), None);
        assert_eq!(
            indent("{\"half\":[1,2", false).unwrap(),
            "{\n  \"half\": [\n    1,\n    2"
        );
        assert_eq!(indent("not json", false), None);
        assert!(indent(&"[".repeat(100_000), false).unwrap().len() < 30_000_000);
    }

    #[test]
    fn uploads_get_a_type_from_their_name() {
        assert_eq!(content_type("a.PNG"), "image/png");
        assert_eq!(content_type("notes.rs"), "text/plain");
        assert_eq!(content_type("a.json.gz"), "application/gzip");
        assert_eq!(content_type("README"), "application/octet-stream");
    }

    #[test]
    fn a_cut_letter_is_left_out_and_noise_is_not_text() {
        let all = "Göteborg".as_bytes();
        assert_eq!(read_text(&all[..2], false).unwrap(), "G");
        assert_eq!(read_text(&all[..2], true), None);
        assert_eq!(read_text(b"PK\x03\x04", true), None);
        assert_eq!(read_text(&[0xFF, 0xFE, b'h', 0, b'i', 0], true).unwrap(), "hi");
        assert_eq!(read_text(b"\xEF\xBB\xBFa\r\nb", true).unwrap(), "a\nb");
    }

    #[test]
    fn csv_with_quotes_line_breaks_and_other_separators() {
        let rows = table("a,b\n\"x, \"\"y\"\"\",\"1\n2\"\n,\n", 10);
        assert_eq!(rows, [vec!["a", "b"], vec!["x, \"y\"", "1\n2"], vec!["", ""]]);
        assert_eq!(table("a;b;c\n1;2,5;3", 10)[1], ["1", "2,5", "3"]);
        assert_eq!(table("a\nb\nc", 2).len(), 2);
    }
}

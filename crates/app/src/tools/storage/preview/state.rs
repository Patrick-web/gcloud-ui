//! What a preview does with a file, before anything is loaded.

use cloud_core::format::bytes;
use cloud_core::storage::Object;
use cloud_core::storage::kind::{Kind, content_type, kind};

/// Text is read in parts of this size.
pub const PART: u64 = 256 * 1024;

/// Text longer than this belongs in another app.
pub const MOST_TEXT: u64 = 8 * 1024 * 1024;

/// Rows of a CSV file that are shown as a table.
pub const MOST_ROWS: usize = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Show(Kind),
    /// Nothing says what it is, so its first bytes are asked.
    Look,
    Not(Why),
}

/// Why there is no preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Empty,
    Unknown,
    TooLarge(Kind),
    Deleted,
    Damaged(Kind),
    TooManyPixels,
    Password,
}

pub fn plan(o: &Object) -> Plan {
    if !o.soft_delete_time.is_empty() {
        return Plan::Not(Why::Deleted);
    }
    if o.size == 0 {
        return Plan::Not(Why::Empty);
    }
    let kind = kind(&o.content_type, &o.name);
    if kind == Kind::Other {
        let silent = matches!(
            o.content_type.as_str(),
            "" | "application/octet-stream" | "binary/octet-stream"
        );
        // The name of an archive or a program says enough.
        return match silent && content_type(&o.name) == "application/octet-stream" && !known_binary(&o.name) {
            true => Plan::Look,
            false => Plan::Not(Why::Unknown),
        };
    }
    match kind.limit() {
        Some(limit) if o.size > limit => Plan::Not(Why::TooLarge(kind)),
        _ => Plan::Show(kind),
    }
}

fn known_binary(name: &str) -> bool {
    let end = name.rsplit('.').next().unwrap_or_default().to_lowercase();
    let all = [
        "parquet", "bin", "avro", "orc", "tar", "7z", "rar", "bz2", "xz", "zst", "exe", "dmg", "iso", "so", "dylib",
        "jar", "class", "db", "sqlite", "pb", "npy", "pt", "onnx", "ttf", "otf", "woff", "heic", "psd", "doc", "docx",
        "xls", "xlsx", "ppt", "pptx",
    ];
    all.contains(&end.as_str())
}

impl Why {
    /// What is said, and what can be done about it.
    pub fn words(self) -> (String, String) {
        let open = "Download it, or open it with another app.".to_string();
        match self {
            Why::Empty => ("This file is empty".into(), "It has a name, but no content.".into()),
            Why::Unknown => ("No preview for this kind of file".into(), open),
            Why::TooLarge(kind) => (
                "Too large for a preview".into(),
                format!(
                    "{} is shown here up to {}. {open}",
                    match kind {
                        Kind::Image => "A picture",
                        Kind::Pdf => "A PDF file",
                        Kind::Audio => "A sound",
                        Kind::Video => "A film",
                        _ => "This kind",
                    },
                    bytes(kind.limit().unwrap_or_default())
                ),
            ),
            Why::Deleted => (
                "This file was deleted".into(),
                "Restore it to look at its content.".into(),
            ),
            Why::Damaged(kind) => (
                match kind {
                    Kind::Image => "This is not a picture that can be shown",
                    Kind::Pdf => "This is not a PDF that can be read",
                    Kind::Audio | Kind::Video => "macOS cannot play this file",
                    _ => "This is not text",
                }
                .into(),
                format!("It may be damaged, or its type is wrong. {open}"),
            ),
            Why::TooManyPixels => ("This picture has too many pixels for a preview".into(), open),
            Why::Password => ("This PDF is protected with a password".into(), open),
        }
    }
}

/// The colours that fit the name.
pub fn language(kind: Kind, name: &str) -> &'static str {
    let name = name.strip_suffix(".gz").unwrap_or(name);
    match (kind, name.rsplit('.').next().unwrap_or_default()) {
        (Kind::Json, _) => "json",
        (_, "sql") => "sql",
        (_, "yaml" | "yml") => "yaml",
        _ => "text",
    }
}

/// 65 seconds are "1:05".
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    match s / 3600 {
        0 => format!("{}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(name: &str, kind: &str, size: u64) -> Object {
        Object {
            name: name.into(),
            content_type: kind.into(),
            size,
            ..Object::default()
        }
    }

    #[test]
    fn only_what_can_be_shown_is_loaded() {
        const MB: u64 = 1024 * 1024;
        assert_eq!(plan(&object("a.png", "image/png", MB)), Plan::Show(Kind::Image));
        assert_eq!(
            plan(&object("a.png", "image/png", 31 * MB)),
            Plan::Not(Why::TooLarge(Kind::Image))
        );
        // A log can be as large as it wants: only its start is read.
        assert_eq!(plan(&object("a.log", "", 9000 * MB)), Plan::Show(Kind::Text));
        assert_eq!(plan(&object("a.txt", "text/plain", 0)), Plan::Not(Why::Empty));
        assert_eq!(plan(&object("a.zip", "application/zip", 5)), Plan::Not(Why::Unknown));
        assert_eq!(plan(&object("a.parquet", "", 5)), Plan::Not(Why::Unknown));
        assert_eq!(plan(&object("Dockerfile", "application/octet-stream", 5)), Plan::Look);
        let deleted = Object {
            soft_delete_time: "2026-12-01T00:00:00Z".into(),
            ..object("a.txt", "", 5)
        };
        assert_eq!(plan(&deleted), Plan::Not(Why::Deleted));
    }

    #[test]
    fn a_position_is_written_as_a_time() {
        assert_eq!(clock(4.9), "0:04");
        assert_eq!(clock(65.), "1:05");
        assert_eq!(clock(3725.), "1:02:05");
    }
}

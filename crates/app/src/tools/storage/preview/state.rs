//! What a preview does with a file, before anything is loaded.

use cloud_core::format::bytes;
use cloud_core::storage::Object;
use cloud_core::storage::kind::{Kind, content_type, extension, kind};
use cloud_core::storage::place::leaf;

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

/// The colours that fit the name, as the toolkit calls them.
pub fn language(kind: Kind, name: &str) -> &'static str {
    if kind == Kind::Json {
        return "json";
    }
    match extension(name).as_str() {
        "ndjson" | "jsonl" => "json",
        "sql" => "sql",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "sh" | "env" => "bash",
        "py" => "python",
        "go" => "go",
        "rs" => "rust",
        "js" | "mjs" | "jsx" => "javascript",
        "ts" => "typescript",
        "tsx" => "tsx",
        "html" | "htm" | "vue" => "html",
        "css" => "css",
        "md" => "markdown",
        "proto" => "proto",
        "java" => "java",
        "kt" => "kotlin",
        "swift" => "swift",
        "rb" => "ruby",
        "c" | "h" => "c",
        "cpp" => "cpp",
        "diff" | "patch" => "diff",
        "" if leaf(name) == "Makefile" => "make",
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
    use gpui_kit::TestAppContext;
    use gpui_kit::component::ActiveTheme as _;
    use gpui_kit::component::highlighter::SyntaxHighlighter;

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

    #[gpui_kit::test]
    fn code_has_colours_by_its_name(cx: &mut TestAppContext) {
        let theme = cx.update(|cx| {
            gpui_kit::component::init(cx);
            crate::theme::init(cx);
            cx.theme().highlight_theme.clone()
        });
        // The name, the words, the language, and a part that must stand out from plain text.
        let all = [
            ("load.py", "import os\ndef go():\n    return 1\n", "python", "import"),
            ("deploy.sh", "if true; then echo \"hi\"; fi\n", "bash", "\"hi\""),
            (".env", "export PORT=\"80\"\n", "bash", "\"80\""),
            ("main.go", "package main\nfunc main() { return }\n", "go", "return"),
            ("lib.rs", "fn main() { let a = 1; }\n", "rust", "let"),
            ("a.c", "int main(void) { return 0; }\n", "c", "return"),
            ("a.h", "int main(void);\n", "c", "int"),
            ("a.cpp", "class A { int b; };\n", "cpp", "class"),
            ("a.css", "a { color: #ff0000; }\n", "css", "a"),
            ("a.patch", "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n", "diff", "+new"),
            ("a.patch", "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n", "diff", "-old"),
            ("a.htm", "<p class=\"a\">b</p>\n", "html", "p"),
            ("a.vue", "<p class=\"a\">b</p>\n", "html", "class"),
            ("A.java", "class A { int b = 1; }\n", "java", "class"),
            ("a.mjs", "const a = \"b\";\n", "javascript", "const"),
            ("a.jsx", "const a = \"b\";\n", "javascript", "const"),
            ("a.kt", "fun main() { val a = 1 }\n", "kotlin", "fun"),
            ("build/Makefile", "# Builds\nall: a\n\techo b\n", "make", "# Builds"),
            ("a.md", "# Title\n\ntext\n", "markdown", "Title"),
            ("a.md", "Some **bold** words\n", "markdown", "bold"),
            (
                "a.md",
                "See [the book](https://example.com).\n",
                "markdown",
                "https://example.com",
            ),
            ("a.md", "Run `go` now\n", "markdown", "go"),
            (
                "a.proto",
                "syntax = \"proto3\";\nmessage A { string b = 1; }\n",
                "proto",
                "message",
            ),
            ("a.rb", "def a\n  \"b\"\nend\n", "ruby", "def"),
            ("a.swift", "func a() { let b = 1 }\n", "swift", "func"),
            ("a.toml", "[a]\nb = \"c\"\n", "toml", "\"c\""),
            ("a.ts", "const a: string = \"b\";\n", "typescript", "const"),
            ("a.tsx", "const a: string = \"b\";\n", "tsx", "const"),
            ("a.jsonl", "{\"a\": 1}\n{\"a\": 2}\n", "json", "2"),
            ("LOAD.PY", "import os\n", "python", "import"),
            ("a.sql.gz", "SELECT 1\n", "sql", "SELECT"),
            ("a.yml", "a: \"b\"\n", "yaml", "\"b\""),
        ];
        let plain = theme.style("variable").and_then(|s| s.color);
        let mut without = Vec::new();
        for (name, words, wanted, part) in all {
            assert_eq!(language(Kind::Text, name), wanted, "{name}");
            let mut colours = SyntaxHighlighter::new(wanted);
            colours.update(None, &words.into(), None);
            assert_eq!(colours.language().as_ref(), wanted, "{name}");
            let at = words.find(part).unwrap();
            let found = colours.styles(&(0..words.len()), &*theme);
            let colour = found.iter().find(|(r, _)| r.contains(&at)).and_then(|(_, s)| s.color);
            if colour.is_none() || colour == plain {
                without.push((name, part));
            }
        }
        assert!(without.is_empty(), "without a colour: {without:?}");
        for name in ["access.log", "a.xml", "app.ini", "main.tf", "notes", "go"] {
            assert_eq!(language(Kind::Text, name), "text", "{name}");
        }
        assert_eq!(language(Kind::Json, "export"), "json");
    }
}

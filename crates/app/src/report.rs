//! What is kept of a crash, and the report that a person can send. The app sends nothing itself:
//! it opens an issue on GitHub, filled in, for the person to read before sending it.

use std::path::{Path, PathBuf};

pub const REPOSITORY: &str = "https://github.com/Patrick-web/gcloud-ui";

const CRASH: &str = "crash.log";
/// Where a crash goes once the app has told about it.
const TOLD: &str = "crash.told.log";

/// From now on a crash leaves a note in `data_dir`.
pub fn keep_crashes(data_dir: PathBuf) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(at) = info.location() {
            record(&data_dir, at.file(), at.line());
        }
        before(info);
    }));
}

/// The version, the system and the line of code. Never the message of the crash: it can hold a name
/// of a project, a row of a table or an account.
pub fn record(data_dir: &Path, file: &str, line: u32) {
    let note = format!("{}\nAt {}:{line}\n", running(), place(file));
    std::fs::create_dir_all(data_dir).ok();
    std::fs::write(data_dir.join(CRASH), note).ok();
}

fn running() -> String {
    let (version, os, arch) = (env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
    format!("GCloud UI {version}, {os} {arch}")
}

/// The file without the folders above its package, which name the person who built it.
fn place(file: &str) -> String {
    let parts: Vec<&str> = file.split(['/', '\\']).collect();
    let src = parts.iter().rposition(|p| *p == "src");
    let from = src.map_or(parts.len().saturating_sub(1), |at| at.saturating_sub(1));
    parts[from..].join("/")
}

/// The note of a crash that has not been told about yet. It is told once.
pub fn new_crash(data_dir: &Path) -> Option<String> {
    let note = std::fs::read_to_string(data_dir.join(CRASH)).ok()?;
    std::fs::rename(data_dir.join(CRASH), data_dir.join(TOLD)).ok();
    Some(note)
}

fn last_crash(data_dir: &Path) -> Option<String> {
    let read = |name| std::fs::read_to_string(data_dir.join(name)).ok();
    read(CRASH).or_else(|| read(TOLD))
}

/// What a report starts with: what helps to find the fault, and room to say what happened.
pub fn text(data_dir: &Path) -> String {
    let mut body = format!("**What happened**\n\n\n**What you expected**\n\n\n---\n{}\n", running());
    if let Some(crash) = last_crash(data_dir) {
        body.push_str(&format!("\nThe last crash:\n```\n{crash}```\n"));
    }
    body
}

/// A new issue on GitHub with that text filled in.
pub fn issue(text: &str) -> String {
    format!("{REPOSITORY}/issues/new?body={}", encoded(text))
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_in_the_code_names_no_folder_of_the_builder() {
        let at = |file| place(file);
        assert_eq!(
            at("/Users/somebody/code/crates/app/src/shell/view.rs"),
            "app/src/shell/view.rs"
        );
        assert_eq!(
            at(r"C:\Users\somebody\.cargo\registry\src\index\gpui-1.0\src\app.rs"),
            "gpui-1.0/src/app.rs"
        );
        assert_eq!(at("src/main.rs"), "src/main.rs");
        assert_eq!(at("/Users/somebody/one.rs"), "one.rs");
    }
}

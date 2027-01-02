//! Every interaction test of the app as one program: one copy of the app on disk and one link, not one per tool.
//! Each tool keeps its own file, and its tests are named `<tool>::<test>`.
mod about;
mod bigquery;
mod cards;
mod components;
mod copies;
mod iam;
mod learn;
mod logging;
mod messages;
mod passing;
mod pubsub;
mod random;
mod registry;
mod reuse;
mod run;
mod scheduler;
mod secrets;
mod shell;
mod spanner;
mod storage;
mod support;
mod updates;
mod welcome;

/// A file that is not named above would never run, and nobody would notice.
#[test]
fn every_test_file_is_part_of_this_program() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let this = std::fs::read_to_string(dir.join("all.rs")).unwrap();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.extension().is_some_and(|e| e == "rs") && name != "all" && name != "quiet" {
            let line = format!("mod {name};");
            assert!(
                this.contains(&line),
                "tests/{name}.rs is not run: add `{line}` to tests/all.rs"
            );
        }
    }
}

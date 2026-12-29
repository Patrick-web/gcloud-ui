//! What the interface is made of is written once, in `ui/`. This reads the source of the shell and of
//! the tools, and fails when one of them draws its own version again.

use std::path::{Path, PathBuf};

/// Never outside `ui/`, and what to use instead.
const NEVER: [(&str, &[&str]); 13] = [
    ("`segments` or `views`", &[".segmented()", ".underline()"]),
    ("`search_field`", &["Icon::new(IconName::Search)"]),
    ("`Row` or `RowStates`", &["list_hover", "list_active", ".ring)"]),
    ("`badge` or `production`", &["Tag::"]),
    (
        "`Frame::framed`",
        &["to_pixels(window.rem_size())", ".on_ok(|_, _, _| false)"],
    ),
    (
        "a style of `TextStyle`",
        &[".text_xs()", ".text_sm()", ".text_base()", ".text_lg()", ".text_xl()"],
    ),
    (
        "a style of `TextStyle`, which has its weight",
        &["FontWeight::", ".font_medium()", ".font_semibold()", ".font_bold()"],
    ),
    (
        "a colour of the theme or of `roles`",
        &["rgb(", "rgba(", "hsla(", "oklch("],
    ),
    ("`table`", &["DataTable::new"]),
    ("`Split`", &["h_resizable", "v_resizable"]),
    ("a role, or `dimmed` for what is old", &[".opacity("]),
    ("`popup`", &["anchored()"]),
    ("a token of `space`", &[]),
];

/// What the toolkit offers in fixed steps, which don't belong to our scale.
const STEPS: [&str; 16] = [
    "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt", "mb", "ml", "mr", "gap", "gap_x",
];

/// A picture of the user's file has the colours it has, and the Components screen shows ours by name.
const EXEMPT: [(&str, &str); 2] = [
    ("tools/storage/preview/picture.rs", "rgb"),
    ("shell/components.rs", "list_"),
];

fn sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            match path.is_dir() {
                true => walk(&path, out),
                false if path.extension().is_some_and(|e| e == "rs") => out.push(path),
                _ => {}
            }
        }
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = vec![];
    walk(&src.join("shell"), &mut all);
    walk(&src.join("tools"), &mut all);
    all.sort();
    let read = |p: PathBuf| {
        let text = std::fs::read_to_string(&p).unwrap();
        // Tests at the end of a file draw nothing.
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        let lines = code
            .lines()
            .map(|l| if l.trim_start().starts_with("//") { "" } else { l });
        let name = p.strip_prefix(&src).unwrap().to_string_lossy().to_string();
        (name, lines.collect::<Vec<_>>().join("\n"))
    };
    all.into_iter().map(read).collect()
}

/// `.px_3()`, but not `.px(space::MD)`.
fn has_step(line: &str) -> bool {
    STEPS.iter().any(|name| {
        let start = format!(".{name}_");
        line.match_indices(&start).any(|(i, _)| {
            let rest = &line[i + start.len()..];
            // Nothing at all is no distance.
            !rest.starts_with("0()") && (rest.starts_with("px()") || rest.starts_with(|c: char| c.is_ascii_digit()))
        })
    })
}

/// `rems(12.)` and `.w_64()`: a size that has no name.
fn has_size(line: &str) -> bool {
    // This gives it a name.
    if line.starts_with("const ") {
        return false;
    }
    let number = |start: &str| {
        line.match_indices(start)
            .any(|(i, _)| line[i + start.len()..].starts_with(|c: char| c.is_ascii_digit()))
    };
    let sides = ["w", "h", "min_w", "min_h", "max_w", "max_h", "size"];
    // Nothing at all is no size.
    let zero = ["_0()", "(px(0.)"].iter().any(|z| line.contains(z));
    number("rems(") || number("px(") && !zero || sides.iter().any(|s| number(&format!(".{s}_"))) && !zero
}

#[test]
fn no_tool_draws_its_own_version_of_a_shared_piece() {
    let mut found = vec![];
    for (file, text) in sources() {
        for (n, line) in text.lines().enumerate() {
            for (instead, never) in NEVER {
                let own = never.iter().any(|w| {
                    let exempt = EXEMPT.iter().any(|(f, what)| *f == file && w.starts_with(what));
                    line.contains(w) && !exempt
                });
                if own || (never.is_empty() && has_step(line)) {
                    found.push(format!("{file}:{} use {instead}: {}", n + 1, line.trim()));
                }
            }
        }
    }
    assert!(found.is_empty(), "{} own versions:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_size_in_a_view_has_a_name() {
    let mut found = vec![];
    for (file, text) in sources() {
        for (n, line) in text.lines().enumerate().filter(|(_, l)| has_size(l)) {
            found.push(format!("{file}:{} {}", n + 1, line.trim()));
        }
    }
    assert!(
        found.is_empty(),
        "Use a token, or a constant at the top of the file:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_check_itself_finds_what_it_should() {
    assert!(has_step("div().px_3()") && has_step("x.gap_1p5()") && has_step("x.p_px()"));
    assert!(!has_step("div().p_0()"));
    assert!(!has_step("div().px(space::MD)") && !has_step("x.step_3()"));
    assert!(has_size(".w(rems(12.))") && has_size(".h_12()") && has_size("rounded(px(6.))"));
    assert!(has_size("    .w(rems(8.))") && !has_size("const BAR: Rems = rems(8.);"));
    assert!(!has_size(".min_w_0()") && !has_size(".w(width::TEXT)") && !has_size("space::XXL * 2."));
    assert!(sources().len() > 40, "it reads the whole interface");
}

/// Cloud Storage and IAM call the same account the same: the words come from `Member::word`.
#[test]
fn the_words_for_kinds_of_accounts_are_written_once() {
    let words = [
        "\"Person\"",
        "\"Service account\"",
        "Google's service account",
        "Everybody in the domain",
        "Workload identity",
        "Deleted account\"",
    ];
    let mut own = vec![];
    for (path, text) in sources().iter().filter(|(path, _)| path.contains("tools/")) {
        // What a test expects is written out.
        let code = text.split("#[cfg(test)]").next().unwrap();
        own.extend(
            words
                .iter()
                .filter(|w| code.contains(**w))
                .map(|w| format!("{path}: {w}")),
        );
    }
    // The name of a box to write in, and the kind of a new link's signer.
    own.retain(|o| !o.contains("storage/link.rs"));
    assert!(own.is_empty(), "use `Member::word`: {own:#?}");
}

#[test]
fn every_label_the_app_names_itself_has_an_explanation() {
    let files = [
        "storage/facts.rs",
        "storage/about.rs",
        "storage/details.rs",
        "iam/about.rs",
        "iam/dossier.rs",
        "iam/entry.rs",
        "iam/found.rs",
        "logging/entry.rs",
    ];
    let calls = [
        "plain(\"",
        "when(\"",
        "line(\"",
        "fact(\"",
        "unknown(\"",
        "command(\"",
        "name: \"",
    ];
    let mut without = vec![];
    for file in files {
        let text = std::fs::read_to_string(format!("{}/src/tools/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        // A call that `cargo fmt` broke after the bracket is one call still.
        let code: Vec<&str> = code.lines().map(str::trim).collect();
        let code = code.join("").replace("( \"", "(\"");
        for call in calls {
            for (at, _) in code.match_indices(call) {
                let name = code[at + call.len()..].split('"').next().unwrap_or_default();
                if cloud_core::explain::of(name).is_none() {
                    without.push(format!("{file}: {name}"));
                }
            }
        }
    }
    assert!(without.is_empty(), "{without:#?}");
}

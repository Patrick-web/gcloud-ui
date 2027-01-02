//! Cloud Storage used in random order, with a few promises checked after the moves.
//! The plan and the rules (R1 to R6) are in `docs/tools/random-testing-plan.md`.
//! `RANDOM_SEED=<n> zsh scripts/test.sh --test random` runs one seed again; `zsh scripts/random.sh <from> <to>` runs many.

use crate::support::{Ui, settings_for};

use fakecloud::{FakeCloud, Fault, FaultKind, PROD};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use serde_json::json;

const BUCKET: &str = "northwind-media-assets";
const OTHERS: [&str; 4] = [
    BUCKET,
    "northwind-invoices-eu",
    "northwind-web-logs",
    "northwind-new-and-empty",
];
/// Lists of files.
const LIST: &str = "/o?";
const MOVES: usize = 150;

/// The same numbers for the same seed, on every computer (SplitMix64).
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((x ^ (x >> 31)) % n as u64) as usize
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

#[derive(Debug, Clone, Copy)]
enum Move {
    Key(&'static str),
    /// A click on one of the rows, which also brings the keyboard back to the list.
    Click,
    /// A click and Enter, which is how one gets deeper.
    Open,
    SwitchBucket,
    Search(&'static str),
    Trouble,
    Heal,
    DeleteAsk,
    ThereAndBack,
}

/// Keys come up more than once where they move around more.
const DECK: &[Move] = &[
    Move::Key("down"),
    Move::Key("down"),
    Move::Key("down"),
    Move::Key("up"),
    Move::Key("end"),
    Move::Key("home"),
    Move::Key("enter"),
    Move::Key("enter"),
    Move::Key("enter"),
    Move::Key("backspace"),
    Move::Key("cmd-["),
    Move::Key("cmd-]"),
    Move::Key("space"),
    Move::Key("cmd-y"),
    Move::Key("escape"),
    Move::Key("escape"),
    Move::Click,
    Move::Click,
    Move::Click,
    Move::Click,
    Move::Open,
    Move::Open,
    Move::Open,
    Move::Open,
    Move::Open,
    Move::SwitchBucket,
    Move::SwitchBucket,
    Move::SwitchBucket,
    Move::Search("cmd-f"),
    Move::Search("cmd-shift-f"),
    Move::Trouble,
    Move::Trouble,
    Move::Heal,
    Move::DeleteAsk,
    Move::ThereAndBack,
];

/// What was done, printed when the run fails, also when the app itself panics.
struct Trail {
    seed: u64,
    moves: Vec<String>,
}

impl Drop for Trail {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("random run with seed {} failed after:", self.seed);
            for (i, line) in self.moves.iter().enumerate() {
                eprintln!("  {:>2}. {line}", i + 1);
            }
        }
    }
}

fn run(seed: u64, cx: &mut TestAppContext) {
    let mut s = settings_for(PROD);
    s.last_tool = Some("storage".into());
    // Never into the real Downloads folder.
    s.download_folder = Some(tempfile::tempdir().unwrap().keep().display().to_string());
    let spot = json!({"place": {"bucket": BUCKET, "folder": ""}});
    s.set_tool_state(PROD, "storage", json!({"spot": spot, "list": true}));
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    // So that the question before a delete can open.
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    calm(&mut ui);

    let mut rng = Rng(seed);
    let mut trail = Trail { seed, moves: vec![] };
    for _ in 0..MOVES {
        let next = rng.one(DECK);
        // One move in four doesn't wait for the answers of the one before it.
        let hurried = rng.below(4) == 0;
        trail
            .moves
            .push(format!("{next:?}{}", if hurried { ", not waiting" } else { "" }));
        act(&mut ui, &mut rng, next);
        nothing_was_changed(&ui);
        if !hurried {
            calm(&mut ui);
            trail
                .moves
                .last_mut()
                .unwrap()
                .push_str(&format!("  at {}", address(&mut ui).unwrap_or_default()));
            files_belong_here(&mut ui);
            empty_means_empty(&mut ui);
        }
    }
    ui.fake.clear_faults();
    calm(&mut ui);
    files_belong_here(&mut ui);
    empty_means_empty(&mut ui);
    if std::env::var("RANDOM_SHOW").is_ok() {
        for m in &trail.moves {
            eprintln!("{m}");
        }
        let mut seen: Vec<_> = trail
            .moves
            .iter()
            .filter_map(|m| m.split_once("  at ").map(|p| p.1))
            .collect();
        seen.sort();
        seen.dedup();
        eprintln!("{} requests, places: {seen:?}", ui.fake.requests().len());
    }
}

fn act(ui: &mut Ui, rng: &mut Rng, next: Move) {
    match next {
        Move::Key(key) => ui.press(key),
        Move::Open => {
            act(ui, rng, Move::Click);
            ui.press("enter");
        }
        Move::Click => {
            // Nothing may lie over the rows: a preview has buttons that open Finder.
            ui.press("escape");
            ui.press("escape");
            let rows = ui.labels_of(Role::Row);
            match rows.len() {
                // Most buckets hold a file or two: there is little to do in them.
                0 | 1 => act(ui, rng, Move::SwitchBucket),
                n => ui.click_role(Role::Row, &rows[rng.below(n)]),
            }
        }
        Move::SwitchBucket => {
            ui.press("cmd-o");
            ui.input(rng.one(&OTHERS));
            ui.press("enter");
        }
        Move::Search(key) => {
            ui.press(key);
            ui.input(rng.one(&["a", "in", "20", "zzz"]));
            ui.press("enter");
        }
        Move::Trouble => {
            let kind = match rng.below(3) {
                0 => FaultKind::Slow(150),
                1 => FaultKind::Forbidden,
                _ => FaultKind::Unavailable,
            };
            ui.fake.fault(Fault::new(LIST, kind).times(1 + rng.below(3) as u32));
            // Half of the time something is opened at once, so that the trouble meets a new folder.
            if rng.below(2) == 0 {
                act(ui, rng, Move::Open);
            }
        }
        Move::Heal => ui.fake.clear_faults(),
        // Never confirmed: the question is left with Escape.
        Move::DeleteAsk => {
            ui.press("cmd-backspace");
            calm(ui);
            ui.press("escape");
        }
        // R6: the folder above, then Back, is where one was.
        Move::ThereAndBack => {
            ui.fake.clear_faults();
            calm(ui);
            let Some(from) = address(ui) else { return };
            ui.press("backspace");
            calm(ui);
            if address(ui).as_ref() != Some(&from) {
                ui.press("cmd-[");
                calm(ui);
                assert_eq!(address(ui), Some(from), "R6: Back after the folder above");
            }
        }
    }
}

/// R1 and R5: the app answers, and loading ends. `until` gives up after ten seconds.
fn calm(ui: &mut Ui) {
    ui.until("loading to end (R5)", |w, _| {
        let foot = w.try_find("files-loaded").and_then(|e| e.label().map(str::to_string));
        w.try_find("refreshing").is_none() && !foot.is_some_and(|f| f.starts_with("Searching"))
    });
}

/// R2: the run confirms nothing, so nothing may be written.
fn nothing_was_changed(ui: &Ui) {
    let writes: Vec<_> = ui.fake.requests();
    let writes: Vec<_> = writes
        .iter()
        .filter(|r| r.contains("storage.googleapis.com") && !r.starts_with("GET "))
        .collect();
    assert!(writes.is_empty(), "R2: something was changed: {writes:?}");
}

/// The address of the folder on screen.
fn address(ui: &mut Ui) -> Option<String> {
    ui.find("way").and_then(|e| e.label().map(str::to_string))
}

/// The bucket and the folder on screen.
fn place(ui: &mut Ui) -> Option<(String, String)> {
    let address = address(ui)?;
    let (bucket, folder) = address.strip_prefix("gs://")?.split_once('/')?;
    Some((bucket.to_string(), folder.to_string()))
}

/// R3: every row is a file or a folder of the address shown.
fn files_belong_here(ui: &mut Ui) {
    let Some((bucket, folder)) = place(ui) else { return };
    let there = ui.fake.names(&bucket, &folder);
    for row in file_rows(ui) {
        if row.is_empty() {
            continue;
        }
        let found = there.iter().any(|name| {
            let rest = &name[folder.len()..];
            rest == row || (row.ends_with('/') && rest.starts_with(&row))
        });
        assert!(found, "R3: {row:?} is shown, but is not in gs://{bucket}/{folder}");
    }
}

/// The names in the list of files. A preview of a table has rows too, beside it.
fn file_rows(ui: &mut Ui) -> Vec<String> {
    ui.with(|w, _| {
        let lists = w.find_all_by_role(Role::Grid);
        let Some(files) = lists.iter().find(|g| g.visible() && g.label() == Some("Files")) else {
            return vec![];
        };
        let rows = w.find_all_by_role(Role::Row);
        let inside = rows
            .iter()
            .filter(|r| r.visible() && files.bounds().contains(&r.bounds().center()));
        inside.filter_map(|r| r.label().map(str::to_string)).collect()
    })
}

/// R4: a folder is only called empty when it is.
fn empty_means_empty(ui: &mut Ui) {
    let Some((bucket, folder)) = place(ui) else { return };
    if ui.shows("This folder is empty") {
        let there = ui.fake.names(&bucket, &folder);
        assert!(
            there.is_empty(),
            "R4: gs://{bucket}/{folder} is called empty, and holds {there:?}"
        );
    }
}

fn chosen_seed(or: u64) -> u64 {
    std::env::var("RANDOM_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(or)
}

#[gpui_kit::test]
fn one_order(cx: &mut TestAppContext) {
    run(chosen_seed(1), cx);
}

#[gpui_kit::test]
fn another_order(cx: &mut TestAppContext) {
    run(chosen_seed(2), cx);
}

#[gpui_kit::test]
fn a_third_order(cx: &mut TestAppContext) {
    run(chosen_seed(3), cx);
}

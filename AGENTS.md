# Working on gcloud-ui

A native macOS app in Rust with GPUI Kit: a fast interface for Google Cloud. You continue work that was started by another agent. `docs/BRIEF.md` is the source of truth. This file is the short version of its rules, plus what was learned while building.

## At the start, and again whenever your context was cut or summarised

1. Read `docs/BRIEF.md` in full.
2. Read `docs/HANDOVER.md`, `docs/PROGRESS.md` and `docs/ORCHESTRATOR.md`. Act on every note in the last one that has no "Done:" under it.
3. Read `docs/tools/<tool>.md` for the tool you work on, and run `python3 scripts/behaviours.py open <tool>`.
4. Run `git status` and `git log --oneline | head`. Compare the notes with what is really there.

## Never

- Never use the user's Google login or call real Google Cloud. No `gcloud auth login`, no reading `~/.config/gcloud` or `~/.gsutil`, no change to `CLOUDSDK_CONFIG`. Before the first command, check that `echo $CLOUDSDK_CONFIG` names the empty folder from `docs/RUN.md`. If it doesn't, run no gcloud command at all. Everything works against `fakecloud`.
- The repository is public (the user's decision, 30 December 2026): push checked work; publish nothing that names real people, companies or projects. Work only in this folder. Don't change global tools or settings.
- Never touch Docker containers of other projects (they are named in `AGENTS.local.md`). `scripts/emulator-test.sh` starts its own on 19020 and 19021.
- Never weaken or delete a test or a behaviour to get finished. Never set `passes` without evidence. If a test proves only part of a behaviour, the behaviour stays open.
- Never press "Show in Finder", "Open with another app", "How to install gcloud", or a console link in a driver script: they open the user's real Finder or browser.
- Never put real names in code, documents, fixtures or photos. Only invented ones, like `northwind-prod-4481`.
- Never stop to ask. Choose the sensible option and write it in `docs/PROGRESS.md` under "Decisions for the user to check".
- The folder `alis-hub` that the brief names is read-only.

## The loop for every small group of behaviours

1. Write the interaction test first, in `crates/app/tests/<tool>.rs`. Run it and see it fail for the right reason.
2. Write the smallest code that passes, then tidy.
3. Break the code for a moment, or add a break to `scripts/mutants/<tool>.toml`, and see the test fail.
4. Run the tests of what you touched, and the lint. Run all app tests only when the user asks, or after a large change to code that many tools share (the user's decision, 2 January 2027). Photos (step 5) only for a visible change, of that screen.
5. Drive the real app, take photos, **open every photo and look at it**: cut text, crowding, contrast, alignment, at both sizes and in dark. Fix what you see and take them again. Tests can't see these things, and photos found a fault in almost every group so far.
6. The photos in `docs/screens` stay on this Mac and out of Git (the user's decision): never `git add -f` them. Record the evidence with `scripts/behaviours.py pass`, update `docs/PROGRESS.md`, and commit all of it together. Small commits, in plain words.

A tool then needs an independent review: a fresh agent that has not seen your reasoning, given only `docs/reviews/README.md`, the brief, the tool's document and the photos. If you can't start one yourself, write that in `docs/PROGRESS.md` as the next action, and let the user start a new session for it. **Never write the review of your own work yourself.** Every score must be 4 or higher; after 4 rounds, record what is open.

## Commands

| What | Command |
|---|---|
| App tests, short report | `zsh scripts/test.sh` |
| Some of them | `zsh scripts/test.sh --test storage -- part_of_a_name` |
| Tests of the client | `cargo test -p cloud-gcp --test storage` |
| Lint | `cargo fmt --all && cargo clippy --workspace --all-targets --features gcloud-ui/driver -q -- -D warnings` |
| Photos | `zsh scripts/build-drive.sh && python3 scripts/drive.py scripts/drive/<name>.txt` |
| Photos side by side | `zsh scripts/sheet.sh storage target/sheet.png <name> <name>` |
| What is open | `python3 scripts/behaviours.py open storage` |
| Record proof | `python3 scripts/behaviours.py pass storage C060 test:<name> screen:docs/screens/storage/<file>.png` |
| Do the tests notice faults? | `python3 scripts/mutate.py scripts/mutants/storage.toml [part of a test name]` |
| The icon of the app, from a drawing | `zsh scripts/icon.sh drawing.svg` |
| The app with its icon, in `target/` | `zsh scripts/bundle.sh` |
| The gate | `zsh scripts/check.sh` |

- The interaction tests are one program, `all` (`crates/app/tests/all.rs`), with one module per tool. A new test file needs a `mod <tool>;` line there; a test fails when it is missing. `scripts/test.sh --test <tool>` picks that module. Tests and the app for the photos are built with the same feature (`driver`), so the app is compiled once for both: keep that in every new script.
- Never run two test runs at the same time, and no build during a review or during `mutate.py`.
- `a_hundred_thousand_rows_scroll_without_waiting` can fail when the machine is very busy. Run it again when it is calm; never raise its limit.
- The Mac sleeps on battery. A command that seems to hang for an hour is usually that.

## Code rules

- Crates: `core` (pure logic, no I/O, no GPUI), `gcp` (the client), `fakecloud` (the stand-in), `app`.
- One module per tool. `state.rs` has no drawing code and is tested alone; views only draw and forward events. A new tool doesn't edit another tool.
- Every remote value is a `Remote<T>`, loaded through `load::{start, start_with, place}`. A failure never looks like "nothing here". Old data stays visible during a refresh.
- The interface thread never waits. `Runtime::run` gives a `Call<T>`; dropping it stops the work.
- **Reuse everywhere** (the user's decision): first a component of the toolkit, then a shared piece in `crates/app/src/ui/`, then the tool. What is drawn in two places becomes a shared piece, also inside one tool. `crates/app/tests/reuse.rs` fails when a tool draws its own version.
- At most 7 function arguments, no unused code, no warnings.

## Look and words

- **All interface text is Google Sans Flex** (the user's decision). Code and SQL stay monospaced. The font has no italic.
- **Tokens only** (the user's decision): distances, heights, widths and text styles from `crates/app/src/ui/tokens.rs`, colours from the theme and `ui::roles`. No `.px_3()`, `.text_sm()`, fixed colours or pixels in a view.
- Every shared component is designed first, has tests of its own (`crates/app/tests/components.rs`) and stands on the Components screen (Cmd+K, "Components") in every state.
- Body text at least 14px.
- `docs/DESIGN.md` holds the look, the placement and the behaviour (Supabase style, the user's decision). Read it before any screen.
- One primary action per screen. Cards only on pages with a list of things or settings, never around data and never in each other. Banners only for problems.
- Tables sort, resize and copy. Numbers are right-aligned with tabular digits and units. A status is icon, word and colour together.
- Every interactive element has an id and an accessible label. The tests and the driver find things by them.
- Plain English. Name the object and the verb: "Delete 12 files?" with "Delete", never "Are you sure?" with "OK".
- A dangerous question has Cancel focused, says exactly what will happen, and in a production project asks for the name to be typed.

## GPUI facts that cost time

Look an API up before using it: the source is in `~/.cargo/registry/src/*/gpui-kit-1.1.0`, `gpui-component-1.1.0`, `gpui-base-1.1.0` and `gpui-pre-0.3.16`; the documents at https://gpui-kit.com/llms.txt (each page also as `.md`); the coding and design guides in `~/.claude/plugins/cache/gpui-kit/gpui-kit/*/skills/`, which are plain Markdown and worth reading before any screen.

- Reading an entity while it is being updated panics. Use `cx.defer` or `window.defer`.
- An entity made inside a dialog is dropped before its event arrives. Use a callback.
- `window.open_dialog` closes on Enter unless `.on_ok(|_, _, _| false)`. Dialogs render beside the shell, so actions from them need `App::on_action`.
- Single-line inputs swallow keys unless the key is bound to `"<Context> > Input"`. An open Select list has the context `List`.
- `.id(("name", i))` can't be found as `name-i`. Use `ui::id(format!(…))`.
- `InputState::set_value` sends no Change event.
- An `img` must be absolutely positioned inside an absolute parent, or tall pictures overflow.
- In tests, `cx.reveal_path` is not implemented: never click "Show in Finder" there. File dialogs are answered with `simulate_path_prompt_response`.
- `cargo fmt` rewraps lines, so an edit script that looks for several exact lines can miss without a word. Check that each replacement happened.

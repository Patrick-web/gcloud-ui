# Notes from the orchestrator

Newest last. Each note is open until the builder writes "Done: ..." under it.

## 1. 2026-12-24 08:28: commit now, and small from here on

Nothing is committed after 22 minutes, and there are about 5,500 lines. The laptop is on battery, so this is at risk. Commit what compiles now, then after every green behaviour or small group (brief, section 3, step 4).

Done: committed; from here a commit after every green group.

## 2. 2026-12-24 08:28: write the interaction test before the screen

The shell's views (`shell/view.rs`, 718 lines, the switcher, palette and settings) were written before any test of them. Finish testing what exists. For everything after this, starting with Spanner, write the failing test first. Before setting `passes` on a behaviour whose code came first, break that code briefly to see its test fail.

Done: `scripts/mutate.py` breaks the code behind each shell behaviour in a copy and expects its test to fail (`scripts/mutants/foundation.toml`). One of 29 breaks went unnoticed and led to a real fix ("No projects" was wrong during a refresh). Spanner starts test-first, with the same check at the end.

## 3. 2026-12-24 08:28: invented names only

`docs/tools/foundation.md` uses `sample-prod` in its sketch. Use made-up names, as in the seeded data, in every document, fixture and screenshot.

Done: renamed in the sketch and in one test.

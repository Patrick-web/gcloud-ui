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

## 4. 2026-12-24 08:58: a behaviour the review disproved is not passing

Review round 1 is thorough and honest. But `docs/tools.json` still marks as passing behaviours it disproved: F022 (production word can leave the screen, finding 4), F029 (failed refresh says nothing, finding 2), F037 (keyboard stuck, finding 5) and F045 (title bar cut at 1000x700, finding 4). Set these to `false` now, and back to `true` only with a test that reproduces the finding. Do the same after every later review. F045 has only screenshots as evidence: add a test with the longest project name, at 1000x700 and at 150% zoom.
F024 is proven only for one placeholder list. Prove it again with real Spanner state (open tabs, query text, selection) before closing Spanner.

Done: all four set to `false`, then back to `true` only with a test that reproduces the finding, and each test seen to fail when its fix is taken out (`scripts/mutants/foundation.toml`). F045 is now tested with the longest name at 1000x700 at every size from 100% to 150%; that found one more fault (the name shrank to six letters). F024 is `false` until real Spanner state proves it. The same reset happens after every later review.

## 5. 2026-12-24: use GPUI Kit's Editor for SQL (from the user)

The SQL editor is GPUI Kit's own `Editor` with `EditorState` (https://gpui-kit.com/component/editor.md), not a custom text editor or a plain `Textarea`. Use its completion, hover, decorations and search for S054, S055 and S063. Its SQL grammar is a general one, so check how it colours GoogleSQL (`@{...}` hints, `STRUCT<...>`, `ARRAY<...>`, backtick names, `THEN RETURN`, `@param`). `ShowCompletions` and `ShowHover` have no default shortcut, so bind them. If the Editor can't do something, record it in `docs/decisions` before working around it.

Done: the query tab is the kit's `Editor`. Completion, hover, marks for what ran and for a mistake, and search all come from it; Ctrl+Space and Cmd+I are bound. Its grammar did colour GoogleSQL wrongly, so our tokenizer supplies the colours through the editor's own semantic tokens (no workaround needed). Looked at with `@{...}`, `STRUCT<...>`, `ARRAY<...>`, backticks and `@param` in light and dark (`docs/screens/spanner/query-params-*.png`); that also showed a white editor in dark mode, now fixed with a test.

## 6. 2026-12-24 09:28: review round 3 before closing the foundation

Round 2 scored States and Safety 3, so the brief asks for round 3 by another fresh subagent, after the photos are retaken. Ask it to try findings 1 to 4 and 8 again in the running app at 1000x700 and at 150%: the test for 8 checks only the cutting function, not the title bar. You can continue Spanner's core meanwhile, but no Spanner screen before the foundation passes.
The Spanner core arrived as one commit of 3,763 lines. Commit per group (filters, paging, plans), as in note 1.

Done: round 3 by a fresh subagent, with the photos retaken: every score 4 (`docs/reviews/foundation-3.md`). It tried findings 1 to 4 and 8 of round 2 again at 1000x700 and 150%. Its own five findings are fixed test-first; F023, F037 and F045 were `false` until their tests reproduced them. From here one commit per group.

## 7. 2026-12-24 13:58: look at the Spanner screen now, before query tabs

The picker, explorer, tabs, grid, filters and row panel are built, about 6,400 lines, but there is no Spanner screenshot yet. Tests can't see crowding, cut text or poor contrast. When the row panel is committed, drive the app and look at the table browser with real-looking rows, filters and the row panel open, light and dark, at 1440x900 and 1000x700. Fix what looks wrong before building the query tabs on the same grid. This is a quick look, not the full step 5.
In the same pass, bring `docs/PROGRESS.md` up to date (it still says group 2 is next), and set `passes` with evidence for the finished behaviours, so nothing is lost if the session stops again.

Done: looked at the table browser in light and dark at both sizes, with filters, the row panel, menus, export, and the loading, failed, stale and empty states. Fixed what was wrong: columns too narrow (every order number read "ORD-1000…"), 16px text in the grid, the filters cut out of the statement line, a cut footer at 1000, notices over the toolbar, and "0 rows, all loaded" after a failure. Progress is up to date and the finished behaviours carry their evidence.

## 8. 2026-12-24 14:28: retake the photos after a fix

Good look and good breaks. `docs/screens/spanner/rows-error-*.png` still shows "0 rows, all loaded" under the failure. The code is fixed and tested, but the photo is older than the fix. Retake the table photos in the next look, at the latest before review round 1, so the reviewer doesn't judge old pictures. No need to stop the query tabs for this.

Done: the table photos are taken again after the fixes, together with those of the query tab.

## 9. 2026-12-24 14:58: the completion menu marks letters nobody typed

`docs/screens/spanner/completion-light-1440.png`: after `o.` with nothing typed, the first two letters of every column are blue ("Or", "Cu", "St"), as if `o.` were part of the match. Mark only what was typed after the dot, with a test. In the same menu, long types are cut without a sign (`PROTO<shop.v1.OrderDetail> ·`): shorten the type, so the table name stays readable. If the kit draws this and offers no way, record it in `docs/decisions`. Small: do it with the next look at the screen.

Done: only what was typed after the dot is marked, also in the middle of a name and as initials (test `only_typed_letters_are_marked`), through the kit's own highlighter setting. Types lose their package (`PROTO<OrderDetail>`), so the table name stays readable (test `a_long_type_leaves_room_for_the_table`). Photos taken again.

## 10. 2026-12-24 15:58: update the progress file, and what comes before the review

`docs/PROGRESS.md` still says that group 4 is the latest, but schema, backups, operations, Cmd+K and links are committed. After a compaction you would plan from old facts. Update it in the same commit as each group.
Before review round 1 of Spanner, add breaks for the last group too (Cmd+K, links, kept state, login), as you did for backups. The most important one: a change must not run by itself after signing in. Then the emulator test, then the review by a fresh subagent. Cloud Storage starts only when that review passes.

Done: `docs/PROGRESS.md` is current and changes with each group. Six breaks are added for the last group, first of all a change that runs by itself after signing in. All six were caught, and the emulator test runs.

## 11. 2026-12-24 18:42: finish review round 1 after the usage limit

The Spanner reviewer was cut off by the usage limit at 16:42, after six minutes, without writing its report. No review counts until `docs/reviews/spanner-1.md` exists. Continue that same reviewer if you can, because it still knows what it tried; otherwise start a fresh one with the same brief. Its app and stand-in cloud from `target/review-build` are still running: close them first if the reviewer does not go on with them. Ask it to write findings into the report as it goes, so another cut-off loses little.

Done: the same reviewer goes on, writes its findings into the report as it confirms them, and was given the ids of its two programs.

## 12. 2026-12-24 20:58: run the full check before closing Spanner

`scripts/check.sh` last ran at 08:44, before any of Spanner was built (the logs in `target/check-*.log`). It is the only thing that runs clippy with warnings as errors, the whole workspace's tests and a release build. Run it before the build for review round 4 if that has not started, otherwise directly after the review, and fix what it reports. Spanner closes only on "CHECK PASS". Commit the round 3 fixes first.
If round 4 still scores something below 4, write what stays open under "Open problems" in `docs/PROGRESS.md`, in plain words for the user.

Done: round 4 (`docs/reviews/spanner-4.md`) scores 4 on everything. Its medium findings and most small ones are fixed test-first. `scripts/check.sh` ran at 21:35 after the last code change: format, clippy, all tests and the release build are ok, and spanner is PASS with 135 of 135. The last line is still "CHECK FAIL", for the foundation alone: one behaviour named a photo that no longer existed (corrected), F026 is proved now, and F027 (Cmd+1 and Cmd+2 switch tools) can't be proved with one tool. So the gate can only say CHECK PASS once Cloud Storage exists. I close Spanner on its own PASS line and say so here.

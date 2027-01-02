# Plan: random-order testing, a trial on Cloud Storage

## TL;DR

- The idea: let a test use the app in random order, and check after every move that a few promises still hold.
- It comes from a tool called Bombadil, which only handles web pages (and possibly terminals), so we build our own small version.
- The trial covers Cloud Storage only, against the stand-in cloud. It never touches real Google Cloud.
- We keep it if it finds a real bug or notices faults we plant on purpose. Otherwise we delete it.
- Result: kept. It found one real bug, now fixed (section 10). For you: nothing to do.

## 1. Why

The interaction tests follow orders somebody thought of. They do not try, for example, Back while a folder is still loading after a refresh failed. Random order does.

Source of the idea: [Bombadil](https://antithesishq.github.io/bombadil/index.html). Its pages describe browser testing, and its menu also names a terminal driver (not read). Nothing there covers native apps.

## 2. What gets built

One new module, `crates/app/tests/random.rs`, with `mod random;` in `tests/all.rs`. It uses the existing `Ui` helper and `FakeCloud`. No new dependency: a few lines of seeded random numbers are enough.

One run: start in a bucket, then repeat 60 times: pick a move that is possible now, do it, check the rules.

## 3. The moves

| Group | Moves |
|---|---|
| Getting around | Open the chosen row (Enter), folder above (Backspace), back and forward (Cmd+[ and Cmd+]), switch bucket (Cmd+O) |
| Looking | Choose a row, show details (Space), preview (Cmd+Y), search (Cmd+F and Cmd+Shift+F), Escape |
| Trouble | Make the next list request slow, forbidden, unavailable or empty; remove all faults |
| Near danger | Open the delete question (Cmd+Backspace), then leave with Escape |
| Impatience | Do the next move without waiting for the screen to settle |

The runner never confirms a question, so no run may change anything in the stand-in.

Switching project is left for the second step, after the rules work inside one project.

## 4. The rules

| # | Rule | Checked | How |
|---|---|---|---|
| R1 | The app does not crash or hang | Every move | A panic fails the run; `Ui::until` gives up after 10 seconds |
| R2 | Nothing in the stand-in changes | Every move | Compare the names per bucket with the start, and look for write requests |
| R3 | Every file on screen belongs to the address shown | After settling | Row names against `FakeCloud::names` for the address in `way` |
| R4 | A failed load never looks like an empty folder | After settling | If the last list request failed, an error with "Try again" or the old rows are on screen |
| R5 | Loading always ends | After removing faults | No `refreshing` mark and a finished `files-loaded` line |
| R6 | Backspace, then Back, returns to the same address | Now and then | Compare `way` before and after |

Each rule restates a promise in `docs/tools/storage.md`. A rule that fails because it is wrong is corrected and noted; it is never loosened only to get a pass.

## 5. Repeating a failure

1. Every run has a seed number. On failure the test prints the seed and the list of moves, also when the app panics.
2. `RANDOM_SEED=<n> zsh scripts/test.sh --test random` runs that one again.
3. A real bug gets a short ordinary test in `crates/app/tests/storage.rs`, then the fix.

The same seed gives the same moves. It may not give the same timing, because the stand-in answers over a real local connection. If replays turn out unreliable, that is a result of the trial and gets written down.

Shortening a failing list of moves automatically is left out.

## 6. How long it runs

- In the normal test run: 3 fixed seeds, with a target of under 30 seconds in total.
- On request: as many seeds as wanted, through `RANDOM_RUNS=<n>`, marked `#[ignore]`.

## 7. Steps

1. The runner with three moves and R1, R2. Make it fail on purpose once.
2. R3 and R5, then the moves for getting around and looking.
3. The trouble and impatience moves, then R4 and R6.
4. Plant faults in `scripts/mutants/storage.toml` (old rows kept after changing folder, a failure shown as empty) and see that the random run notices them.
5. Run 200 seeds, sort the findings into real bugs and wrong rules, and write the result in `docs/PROGRESS.md`.

## 8. Keep or delete

Keep it, and extend it to the other tools, if step 4 notices both planted faults and replaying a seed works in most tries. A real bug found in step 5 is a clear yes. If it does neither, delete the module.

## 9. Risks

| Risk | What we do |
|---|---|
| Random failures that cannot be repeated | Print seed and moves; note how often a replay works |
| The normal test run gets slower | Only 3 short runs in it |
| A move opens Finder or the browser on this Mac | Only the listed keys and rows are used; no click on "Show in Finder", "Open with another app" or a console link, and no Download |

## 10. Result (2 January 2027): keep it

- Built as `crates/app/tests/random.rs`; `zsh scripts/random.sh 1 200` runs many seeds.
- One real bug found: a search that failed in a folder with files on screen said "Searching" with a spinner for ever. Fixed, test `a_search_that_failed_is_not_still_searching`.
- Both planted faults are noticed by the three seeds of the normal run (`scripts/mutants/storage.toml`). 200 of 200 seeds pass after the fix.
- One wrong rule: R3 read the rows of a file preview as file names. It now reads the list of files only.
- What differs from the plan above: 150 moves in a run, not 60; no "empty answer" trouble, because R4 compares with what the stand-in holds; `scripts/random.sh` instead of `RANDOM_RUNS`; "called empty" (R4) is checked against the stand-in, not against the last request.
- The first version mostly sat in buckets with one file and caught nothing. Check with `RANDOM_SHOW=1` which places a run reaches before trusting a new tool's moves.
- Not done: switching project, and the other tools.

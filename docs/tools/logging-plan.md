# Plan: the Logging tool

## TL;DR

- This is how Logging gets built faster than IAM, with the same tests, photos and independent reviews.
- Most of IAM's lost time was repair: known data vanished from the screen when something failed, in every review round. For Logging those failures are tested before a reviewer sees anything.
- What every page has in common (search, side panel, warnings, export) first becomes one shared piece, so Logging mostly adds its own data.
- A fresh reviewer looks after the first page, not only at the end.
- You agreed to this way of working on 28 December 2026. What the screens look like is not designed yet: that is step 3, and you will see it before it is built.

## 1. What it must do

From the brief: a query builder and a raw query that stay in step, a histogram of the volume, a live tail, the whole entry in a readable form, a filter from any field, a jump to a trace, and saved queries.

The app only reads. A wrong "nothing here" is the worst mistake, as in IAM. Google may answer with no entries and still have more, and allows about 60 log reads a minute.

## 2. The order

**Note, 28 Dec 2026:** the user asked for the research and a clickable prototype first, so a part of step 3 was done before steps 1 and 2: `docs/tools/logging-research.md`, `docs/prototypes/logging/`. The user chose layout C; `docs/tools/logging.md` and the behaviours are written. Steps 1 and 2 come next, then the failure tests (step 4).

1. **Time the steps.** Measure for one ordinary change how long the build, the linking and the tests take, and how long one fault takes. Write the numbers below. They decide section 5.
2. **Make the shared page.** Move what is not about IAM out of `tools/iam/frame.rs` to `crates/app/src/ui/`: the search, the list with its panel and keys, the one bar about missing or old data, the "Read 3 minutes ago" line, the count and the export button. Look at `timeline.rs` and `known.rs` too: going on after an empty answer, and keeping what was known, are needed again. IAM uses the shared page from then on, with all its tests unchanged. The new pieces get tests of their own and stand on the Components screen.
3. **Design.** `docs/tools/logging.md` with the ranked jobs, the states and the layout, and the behaviours in `docs/tools.json`. Show the user the layouts to choose from, as with IAM.
4. **Write the failure tests** of section 3, before the first page.
5. **Build the first page:** the search, the list of entries and the panel with one entry.
6. **Early review** of that page, section 4. Fix what it finds.
7. **Build the rest:** the histogram, the builder, the live tail, traces and saved queries.
8. **Full review**, by the rules in `docs/reviews/README.md`.

## 3. The failure tests

One test that goes through a table, so that a new page or action is one more line in it. Every combination is tried:

| Page | What goes wrong | What the user then does |
|---|---|---|
| The list | No permission | Refresh |
| One entry | Login expired | Search for something else |
| The histogram | Limit on requests | Add or remove a filter |
| The live tail | Google has a problem | Choose another time |
| Saved queries | Offline | Open an entry, and go back |
| | A slow answer | Switch the project and return |
| | Only a part of the answer | Export |

Each is tried twice: the failure is there from the start, and it comes after everything was read. After every step these must hold:

1. What was known and still matches is on screen.
2. Anything old says from when it is. Anything missing is named, with the reason and the permission.
3. "Nothing", "No entries" or a zero never stands beside a failure or an unfinished search.
4. A count says "at least" when something is missing.
5. There is one bar with one button, and no sentence twice.
6. An exported file says that it is not complete.

## 4. The early review

A fresh agent that has not seen the work reviews the first page as in `docs/reviews/README.md`. Its report is `docs/reviews/logging-early.md`. It gives findings and scores, but it does not count as one of the four rounds and can't pass the tool. The full review stays as strict as it was.

## 5. Shorter waiting

- **Faults:** during the work, only those in files that were touched. All of them once at the end of the tool, because on 28 December a weak test showed up through a fault in a file that nobody had changed.
- **Small fixes together:** all app tests, photos and commit once for a group, not for each fix.
- **A fresh session for each step** of section 2. `docs/PROGRESS.md` must be enough to go on from.
- **To choose after step 1, by the numbers:** faults in several copies at once, or all faults in one build and switched on one by one, or one package for each tool. Copies need free disk space. Tests of speed always run alone, because a busy Mac makes them fail and a fault then looks caught.
- **Not cut:** the test that fails first, looking at every photo, and the independent review.

## 6. Measured times

Measured on 28 December 2026, on this Mac, build for development, with a load of 3 at the start and 10 at the end. Each number is one run.

| What | Time |
|---|---|
| Nothing changed, build the tests again | 0.3 s |
| One file of the app changed: compile the app's library | 10.7 s |
| Then link the app itself | 1.1 s |
| Then build and link all 8 test programs | 6.7 s |
| Only a test file changed: compile and link it | 1.1 s |
| A file of `core` changed: build all test programs of the app | 6.9 s (less than the app's library alone took before, so one of the two is off; not looked into) |
| The tests of `core`, built and run | 5.4 s |
| Lint after a change to the app | 3.3 s |
| Run the 180 tests of IAM | 55.5 s |
| Run all tests of the app, side by side (`scripts/test.sh`) | 86.2 s |
| One fault, first time (copy, build, one test) | 63.3 s |
| One fault, again | 36.8 s |

What follows from it:

1. Building and linking are not the wait: about 18 s from a change to tests that can run. The wait is running the tests: 55 s for one tool, 86 s for all.
2. So during the work, run the tests by name (a few seconds), the tool's own file before photos, and everything once for a group.
3. A fault costs about 37 s, of which about 18 s is the build. All faults in one build would save that half, but needs every fault rewritten as a switch. Chosen instead: several copies at once for the run at the end of the tool, when the disk has room (30 GB were free). Tests of speed run alone.
4. A package for each tool would save little: the app's library compiles in 11 s.

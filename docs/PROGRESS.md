# Progress

**Random orders on Storage, 2 January 2027:** `crates/app/tests/random.rs` uses Cloud Storage in random order and checks a few promises after the moves (`docs/tools/random-testing-plan.md`). It found that a failed search said "Searching" for ever; fixed, with a test and a photo (`scripts/drive/storage-search-failed.txt`). 200 seeds pass (`zsh scripts/random.sh 1 200`). Next, if wanted: the other tools, and switching project.

**Now (2 January 2027):** Pub/Sub and BigQuery are built (`docs/build-bigquery-pubsub.md`). The user decided on 2 January 2027 that independent reviews wait until the tools are built: what waits is listed in `docs/HANDOVER.md`, and no review is to be started now. Where a note below says a review is next, it means once the tools are built.

**CI on macOS, 2 January 2027:** five tests failed only there. The runner is set to UTC (a test expected the chart never to name UTC) and is slow. Fixed: the stand-in's made-up log lines now start with each stand-in, not with the whole test run, which had pushed them out of "the last hour"; tests that wait for the app's own timers move the test clock instead of waiting; and typing in "Who has access" no longer makes thousands of rows again when the same grants stay (40 ms to 22 ms a letter here).

**Earlier:** the IAM tool, on the branch `supabase-style`, because of a security incident. The plan is `docs/tools/iam-plan.md` (parts 1 to 7), the design is `docs/tools/iam.md`. Before it, the interface was rebuilt in the Supabase style; its notes stand below.

**Logging, where it goes on (28 December, committed on the user's word; features first, one review at the end, decision 162):**

- Done, 29 December: review 1 (`docs/reviews/logging-1.md`) did not pass (Clarity, States, Look 3; Keyboard 2). Its findings are fixed, except that wrapped rows stay equally high (decision 216). Full suite 905 tests and lint pass, not committed. Now: review 2.

- Step 2 of 9 is built, not committed (the user commits on request): the search as chips and as text, the severity buttons, the source menu, suggestions under the empty field (`logging/offers.rs`, shared `offer_list` in `ui/controls.rs`), saved searches with the star, the place of a mistake selected in the field, and the column of filters with a "View" menu (`counts` in `logging/state.rs`). 29 tests in `crates/app/tests/logging.rs`, 15 unit tests, 77 faults in `scripts/mutants/logging.toml`. Photos: `scripts/drive/logging-search.txt`. 
- Step 3 of 9 is built, not committed: the time as one of six buttons, a typed span or a from and a to ("Other time" menu), one step back, dragging over the chart, the chart itself (`logging/chart.rs`, `chart` in `logging/state.rs`, 60 stretches, stacked by severity, hatched where nothing was read), UTC in the "View" menu, and what pointing at a time shows. `Ask` now holds a `Time` (`core/logging/read.rs`). 33 tests in `crates/app/tests/logging.rs`, 19 unit tests, 88 faults. Photos: `scripts/drive/logging-time.txt`. Next: step 4, the panel (L039 to L049).
- Step 4 of 9 is built, not committed: the panel of a line (`logging/panel.rs`, with the pure part in `logging/entry.rs`). Fields in groups with a menu on each (Show only, Hide, Add as column, Copy), the JSON that folds and draws only what is in sight, "This request" with the time between its lines, "Around it" for the same source or all sources, and the strip that says a line is gone from the list. Photos: `scripts/drive/logging-panel.txt`.
- Step 5 of 9 is built, not committed: Live (`logging/live.rs` in the app, `core/logging/live.rs` for the pure part, `LoggingApi::tail` in the client). New lines at the top, a button with their number while the list is scrolled away, a line for what Google left out, reading every 5 seconds when the stream is refused, and stopping that names the time. The stand-in streams `entries:tail` (`FakeCloud::write_log`, `leave_out`, faults `cut` and `left_out`). Photos: `scripts/drive/logging-live.txt`. Next: step 6, copy, share and export (L055 to L061).
- Step 6 of 9 is built, not committed: copying, links, the gcloud command and files (`logging/share.rs` and `logging/export.rs` in the app, `core/logging/share.rs` for the pure part). A Share menu and an Export button stand beside the search; Cmd+E opens the question about a file. Seven interaction tests, 21 fault checks, photos `share-*` and `export-*`. L055 to L061 are recorded.
- Step 7 of 9 is built, not committed: columns, wrapped and closer rows, marked words, the row menu, J and K, the keys and 100,000 lines (project `northwind-loadtest-7730` of the stand-in). Photos: `scripts/drive/logging-list.txt`. The full suite passed on 29 December. L030 to L032, L034 to L038, L072 and L073 are recorded; L074 (light and dark) waits for the failure screens of step 8. Next: step 8, every failure on every page (L062 to L071, L075).
- Step 8 of 9 is built, not committed: every failure says what is missing, in one bar. Repeated lines are dropped, Stop shows after 2 seconds, a part is named from when to when, a reading limit is waited out, hidden Data Access lines are named, and the chart hatches what was not read. Photos: `scripts/drive/logging-failures.txt`. The full suite passed on 29 December (892 app tests). L062 to L067, L069 to L071, L074 and L075 are recorded. One layout test of the panel failed once under load and passed after it was told to wait for the screen. Still open: L001, L002, L004 and L010, to close before the review (step 9).
- Done, 29 December: L001, L002, L004 and L010 are proven (four tests in `crates/app/tests/logging.rs`, photos `scripts/drive/logging-language.txt`), so all 75 behaviours have proof. Cmd+Enter did nothing in the search field; it runs the search now. Full suite and lint passed; not committed. **Now: step 9**, review round 1 (`docs/reviews/logging-1.md`); no build or test run while it goes.
- Decision for the user to check: a pasted query is read and sent to Google written again by the app (brackets around it, lines joined with AND, comments left out), and simple conditions stand as chips on one line. The meaning is the same; it is not sent character for character.
- The way of working from step 3 on (the user found the pace slow, 28 December): a whole step is built in one go, and lint, the touched tests, the fault checks and the photos run once for the step, not after every part.
- Another session works on faster builds and waits for this commit before it changes `Cargo.toml`, `scripts/test.sh` and `crates/app/tests`.

- Done, steps 1, 2 and 4 of `docs/tools/logging-plan.md` section 2: the times are in section 6 of the plan; the shared page is `crates/app/src/ui/desk.rs` and `ui/export.rs`, and IAM uses it with its tests unchanged; the query reader is `crates/core/src/logging/query.rs` with Google's 317 samples as tests; the reading (what is asked, what stays, every sentence) is `core/src/logging/read.rs`; the client is `gcp/src/logging.rs`; the stand-in is `fakecloud/src/logging.rs`.
- Done: the first page, `crates/app/src/tools/logging/` (`mod`, `actions`, `state`, `panel`, `page`). 20 tests in `crates/app/tests/logging.rs`, 12 of them the failure tests of plan section 3. 30 faults in `scripts/mutants/logging.toml`, all caught. Lint clean. All app tests pass (three speed tests only on a calm machine). Photos: `scripts/drive/logging.txt`, 7 screens, all looked at.
- Proof recorded for L003, L005, L023 to L027, L029, L033, L068. The other 65 are open: `python3 scripts/behaviours.py open logging`.
- Seen in the photos and still open: (a) in the panel "Error" has the triangle of the shared fact list, in the list the circle with a cross; (b) after a search that can't be read the foot says "At least 36 lines" for a list that was read to its end; (c) a message of several lines does not show the number of further lines in the row (L031); (d) Stop is offered at once, not after 2 seconds (L063); (e) no photo yet of a refusal from the start (L066), of a line that left the list (L048) and of the slow states.
- **Next action:** an early review of the first page by a fresh agent (`docs/reviews/README.md`, the brief, `docs/tools/logging.md`, the photos in `docs/screens/logging`). Then (a) to (e), then the next group of `docs/tools/logging-plan.md`. `zsh scripts/check.sh` is green on format, lint, tests and release build (28 Dec). Still to do: run the whole `scripts/mutants/iam.toml` (all 174 still find their line, none was run after the move to the shared page), and fix `scripts/drive/components.txt`: the photo `components/12-more` shows the States section and not the new shared pieces, so those were not looked at on the Components screen.

**IAM, part by part:**

1. Done: the design, 86 behaviours (all open), the invented company with its break-in in `fakecloud`, and the two open facts about Google's API. A clickable prototype of both layouts stands on Bridge (item `iam-tool-of-gcloud-ui`); layout A is being built unless the user picks B.
2. Done: the Access page, with filters, panel, copying and CSV (I001 to I036).
3. Done: the page Service accounts (`accounts.rs`, `keys.rs`, `roster.rs`, `dossier.rs`), with keys, last use, who can act as an account, and commands to copy (I037 to I053). What every page shares moved to `frame.rs`.
4. Done: the page Changes (I054 to I067). `timeline.rs` searches the log of the project, its folders and the organisation, each on its own, and only shows what is certain; `entry.rs` puts a change in words; `changes.rs` is the page. The stand-in reads the filter of a log request for real (`fakecloud/src/iam/filter.rs`).
5. Done: the page of one account (I068 to I075). `survey.rs` reads the roles of every project, six at a time, and each folder and organisation once; `found.rs` finds the account in them; `reach.rs`, `credentials.rs` and `changes.rs` are the parts Roles, Keys and Changes; `one.rs` holds them together.
6. Being built. Done: a role in the panel, with what it is for, who has it here and every permission (I076 to I078; `permissions.rs`, `about.rs`, `core/src/iam/role.rs`), and Cmd+K, which finds accounts, service accounts and roles and says what it could not read (I079; `offers.rs`); the keyboard, the memory and late answers (I080 to I082; `Memory` in `state.rs`). Speed with 5,000 roles, long names, the console and only reading (I083 to I086). Part 6 is done.
7. Four review rounds by fresh agents are done (`docs/reviews/iam-1.md` to `iam-4.md`). The last one did not pass, see below.

**IAM, where it goes on (27 December):**

- Decided by the user: layout A. The app only reads. Go through the parts of `docs/tools/iam-plan.md` without asking.
- **Part 2 is done:** copying, Export to CSV, column widths, version 3 on every level, and the same words for kinds of accounts in both tools.
- **Now: part 7.** Review round 1 (`docs/reviews/iam-1.md`) did not pass: States, Keyboard and Look got 3. Its 12 findings are being fixed, then a fresh agent reviews again. All 12 are fixed. Round 2 (`docs/reviews/iam-2.md`) did not pass either: only States got 3. All 8 findings are fixed. Round 3 (`docs/reviews/iam-3.md`) did not pass: States got 3 once more, the rest 4 or 5. Its 5 findings are fixed. Round 4 (`docs/reviews/iam-4.md`), the last one that the rules allow, **did not pass**: States got 3, the rest 4 or 5. Its 3 findings are fixed, each with a test that failed first and faults that the tests notice. **No reviewer has seen those last fixes.** Next: Logging, by `docs/tools/logging-plan.md` (the user agreed on 28 December to work this way: shared page first, failure tests before the first page, an early review), or first another review of IAM if the user wants one more round.
- To save time: `scripts/drive.py` runs can go side by side, each has its own folder and port. `scripts/mutate.py` breaks a copy in the temporary folder, not this one. A fault in `core` runs only the tests of `core`, unless the entry has `package = "gcloud-ui"`. A photo script can't switch the project halfway: use a second script.
- `echo $CLOUDSDK_CONFIG` was empty (decision 76), so no gcloud command was run.
- The disk of this Mac is nearly full. `cargo clean -p gcloud-ui --profile dev` gives back about 11 GB of old builds.
- The prototype is on Bridge, item `iam-tool-of-gcloud-ui` (`bridge resume iam-tool-of-gcloud-ui`).

**Just finished:** the last small review of the new look (`docs/reviews/foundation-5.md`, `spanner-6.md`, `storage-5.md`), and the fixes for all but one part of what it found. Cloud Storage passed, with 4 everywhere. Foundation and Spanner had Clarity 3 and 4 or more for the rest. Both causes are fixed: the name of the open database that disappeared, and the path that named another database than the rows on screen. No reviewer has seen these fixes. Every fix has a test, and most have a break in `scripts/mutants/` that the test catches.

**Next action, in this order:**

1. Done on 26 December: all changed photos were looked at. What they showed is fixed, each with a test that failed first:
   - Every question had twice as much room below its buttons as beside them (Spanner's review, finding 10).
   - The open tab was cut after the window got smaller (finding 9). It now stays whole, also when it gets "not saved".
   - The line below a partly sorted result took three lines in a small window, with "Local time" alone on the last.
   - The settings form of a bucket hid Save and Cancel in a small window, when it asked for the bucket's name.
   - A note above the list "Choose a database" had square corners on a round card.
   - "open for 1 s" was broken between the number and its unit.
2. Done: those photos were taken again, looked at and committed.
3. Done: the full check passes, apart from the scores of the reviews, which were given before the fixes.
4. Done: the small review, and its fixes. There is no further round, as the rule says. What is open stands below.
5. Done: the last round on Bridge. The user then decided for the Phosphor two-tone icons, and all icons were switched. App tests and lint passed; the full check (`scripts/check.sh`) was skipped after this change, as the user asked.
6. Done: five parts that the user chose on Bridge from the Supabase ideas. Each has its own commit. The independent reviews come after all five, by a fresh agent.
   - Done: the messages in the corner form a deck.
   - Done: Restore after deleting files, in the strip and in the message.
   - Done: every part in the header is a name that goes there and a button that switches.
   - Done: second pages in the command palette, for tables, databases, buckets and projects.
   - Done: a picture of the schema.
7. Next: the independent reviews of these five parts, by a fresh agent (`docs/reviews/README.md`): the messages, the path and the palette for foundation, Restore for storage, the picture for spanner. None was started.
8. Done: every question has the new look that the user chose on Bridge (27 December). It is in one commit of its own. The photos are made by `questions` and the older scripts; how a question is built stands in `docs/DESIGN.md`, "Questions". Its independent review belongs with the five of point 7: `ui/dialog.rs`, `ui/facts.rs`, `ui/files.rs` and `ui/prompt.rs` for foundation, and the questions of each tool for that tool. A reviewer should also look at the empty line that a form keeps below its explanation, so that the window does not jump when the text gets longer.
9. More kinds of files in the preview, in the order that the user chose (27 December). Their independent review belongs with point 7, for storage.
   - Done: code files have colours. An 8 MB file never holds up the interface: colouring gets 16 ms, and the rest is finished in the background (measured: 0.5 to 1.3 seconds for the whole file, in a build for development).
   - Done: HEIC and AVIF pictures, through ImageIO. Files of a camera (RAW) and PSD are not included. macOS gets only HEIC, AVIF and TIFF, whatever a file says it is, because it would open many more kinds.
   - Not built: the first page of Office files (27 December). A test with an invented Word, Excel and PowerPoint file showed that Quick Look draws them well, in 0.2 to 1.1 seconds, away from the interface thread. But it keeps the drawn page: two minutes after the file was removed from its folder, another program still got it from the store (0.01 seconds, against 0.2 for a new copy). The app promises that private files leave nothing behind, macOS offers no way to switch the store off, and the app may not look into it. One limit of the test: a second link kept the file itself on the disk, so it does not show what happens when the last copy is gone. These files keep "No preview" with "Open with another app".
10. The reviews of points 7 to 9 are paused by the user (27 December); no review was written. IAM comes first because of a security incident, see the top. The paused reviews (foundation 6, spanner 7, storage 6) come after IAM. Logging comes after it (the order in `docs/BRIEF.md` is changed).

## State of the tools

| Tool | Step |
|---|---|
| logging | all features built and every behaviour proven; reviews 1 and 2 did not pass, their findings are fixed (216, 228 left open); review 3 is next |
| iam | parts 1 to 6 of 7 done, every behaviour has proof; round 5 did not pass (States 3), its five findings are fixed with tests, no independent review saw the fixes |
| foundation | new look finished, findings of round 5 fixed, no further review |
| spanner | new look finished, findings of round 6 fixed, no further review |
| storage | new look finished, passed round 5, its findings fixed but one part |
| registry | built, every behaviour proven, passed review 4 |
| pubsub | built (stages 2 and 3 of `docs/build-bigquery-pubsub.md`): lists, pages, Access, Peek, Publish and sending dead letters again; not reviewed |
| bigquery | explorer, table page, editor, running, export, job history and Cmd+K (stages 6 to 8 of `docs/build-bigquery-pubsub.md`, Q001-Q073); not reviewed |
| scheduler | built, every behaviour proven, passed review 3, its two medium findings fixed since |

## Artifact Registry (2026-12-30)

Built: repositories of all locations, packages, settings, versions, the version panel with pull and install commands, and the problem states. All 24 behaviours in `docs/tools.json` have a test and photos. The tool only reads. Next: the independent review, then Cloud Scheduler and Cloud Tasks.

Also changed for every tool: a column of numbers is now measured with all digits at one width, so a size is no longer cut.

### After review 1 (docs/reviews/registry-1.md)

Fixed, each with a test: ⌘E exports; Cmd+K offers this tool's export first, finds the images, packages and tags that were read, and copies the command or digest of the open version; a copy says what was copied; ↑↓ work after the panel was used; the menu of a version copies its command and digest; "newest first" goes once a column sorts; made-up Go versions start with "v".

Not changed: finding 8 (the slow message appears after 10 seconds, the reviewer waited 9); finding 9 (did not reproduce: `leaving_a_slow_page_stops_its_read`); finding 10 (offline is said by the top banner and the page: shared by every tool).

### After review 2 (docs/reviews/registry-2.md)

Scores were 4 everywhere but States (3). Fixed, each with a test: a remembered page that can't be read says why, with its usual button, instead of "could not be found"; Cmd+K finds digests, keeps the tags and digests that were read in this session, and copies the command of the selected row.

Open after this review: the two points below about saying a problem twice and "Refreshing".

### After review 3 (docs/reviews/registry-3.md)

Scores were 4 or 5 except States (3). Fixed, each with a test: a page with nothing to show says a failure once, with one button, and its first load is not called a refresh; a failed refresh of packages shows one bar, without a second one about counts and sizes.

Open: opening a list again while reads are slow shows grey rows, not the rows that were just read (finding 3).

### After review 4 (docs/reviews/registry-4.md)

Every score is 4: the tool has passed its review. Small findings left open: a list opened again starts with grey rows; the bar about counts and sizes can stand above old counts and sizes; the offline bar gives no age; the first Escape during a first load only cancels.

## Secret Manager (2026-12-31)

Built: the list of secrets with filter, export and ⌘K, and one secret with its facts, its versions and a panel for one of them. A value can be revealed, copied and, when it is not text, saved to a file. A version can be disabled, enabled and destroyed, a new version added from text or a file, and a new secret created. Every behaviour passes, the Access view (V070 to V076) included. Full suite, lint and core, client and stand-in tests passed. - (Secret Manager, Access) Who cannot be judged says "May be outside". "Manage" also counts who can change access on the project, a folder or the organisation above, since they can give themselves the rest (found by the automated security review).

- (Columns) In a small window the search field of a page header now narrows before the page's name is cut. This is the shared header, so it holds for every tool.
- (Columns) A column that leads on scrolls its picked line back into sight when its height changes. Shared, like the above.
- (Columns) In the Access view the "Who" column gets a little less room than elsewhere, so the note stays in sight at 1000 points.

Fault checks: all 50 breaks were caught. The checks with a real login are written in `docs/VERIFY_WITH_REAL_GCP.md`. Next: the independent review (`docs/reviews/secrets-1.md`).

## Scheduler and Tasks (2026-12-30)

### After review 1 (docs/reviews/scheduler-1.md)

- Fixed: a slow run says it is being sent; a first load can be stopped at once; the path leads back to the queues; hour ranges are said in words; a paused queue has no next try; counts name their locations; new notices replace old ones; wording; times name their zone and a job also shows its own clock; secrets in a task body are covered until asked for; Cmd+K no longer leads with other tools' pages and says why a task isn't found; the sidebar shows the full name.
- Not reproduced: focus going to "Find a job" after a question. By keyboard it returns to "Run now" (a test now holds that).

### After review 2 (docs/reviews/scheduler-2.md)

Scores were 4 everywhere but Safety (3).

- Fixed, each with a test: shown secrets have "Hide secrets" and hide again after 30 seconds; a shown body keeps its layout; a body whose secret is a field name is hidden whole (found by the commit's security check); Cmd+K starts with this tool's own entries and goes between jobs and queues; Enter after typing in a find box opens the first match.
288. (Scheduler) Unlike the mock-up, the queue's settings are behind "Details" and no read-only sentence is written on the page (your request).
- Fixed, seen in photos: why a run or a task failed is read in full at 1000 wide. A very long schedule in words is still cut there; the panel has it whole.
- Not changed: finding 2, messages that stay and follow to other pages. That is the shared design (they wait while the window is not in front, and a change's result is said wherever you are). Finding 7, focus in the find box after a click: the mouse does not move the focus.

### After the user saw the queue page

Too much text above the tasks. The queue's settings are behind "Details", the count is just "3 tasks", and the read-only sentence is a tip on the buttons that are off (also in the job and task panels), because the top bar already says "Read-only".

### After review 3 (docs/reviews/scheduler-3.md)

**Passed: every score is 4.** Fixed after it, each with a test: Tab no longer leaves the "Details" box stuck open; a paused queue with no tasks says it is paused.

Open (small): after "Run now" is confirmed with the mouse the focus is in "Find a job"; long schedules and descriptions are cut at 1000 wide or beside a panel; Tab skips buttons that are off, so their reason can only be read by pointing at them.

## Learn, lesson 1 (2026-12-30)

Built from the approved plan `docs/tools/learn-plan.md`: the Learn place in the rail and Cmd+K, the course list, "Sam can’t open a file" in six steps, and "Learn the basics" on the sign-in page and the welcome. All 15 behaviours (L001 to L015) are recorded. Five deliberate faults in `scripts/mutants/learn.toml` are all caught.

Fixed on the way: the welcome step about the look had no icon ("Palette" was never added to `scripts/phosphor.py`). `the_shell_works_without_a_mouse` presses Tab 13 times, not 12, because the rail has one more button.

Review round 1 (`docs/reviews/learn-1.md`) did not pass: Depth, Clarity, Keyboard and Look were 3. Fixed since: Sam's role stands over Sam, the gate is a door with a name, the bigger role shows that it can list too, wrong answers are explained, Back and Next stay put, the last step ends with "Done", and the arrow and Escape keys are named on the lesson.

Review round 2 (`docs/reviews/learn-2.md`) did not pass: Keyboard and Look were 3. Fixed since: keys Sam lacks are grey in a dashed frame, a held role is joined to Sam by a line, an empty place says "Sam has no role yet", the BigQuery role is replaced by "Storage Object Creator", the chosen answer has a tick, the hint says how to choose, the list says how many steps, and there are photos of keyboard focus, of "Learn" in Cmd+K and of the lesson pieces on the Components screen.

Still open from round 2: the disabled "Next" is hard to read in dark (the toolkit's own style), and the end of the lesson offers no way to the IAM tool.

Review round 3 (`docs/reviews/learn-3.md`) did not pass: Depth was 3, the rest 4. Fixed since: a seventh step asks about a second bucket ("on which thing"), Storage Admin shows that it can add files, step 4 shows Storage Admin so step 5 does not give its answer away, the chosen answer carries a right or wrong mark, "bucket" is explained, "role" is not used before step 4, and "Read again" is no longer the main button.

Review round 4 (`docs/reviews/learn-4.md`) passed: every score is 4. Small faults left open: the buttons on step 6 sit 18px higher than elsewhere, a wrong guess on step 2 turns "Next" on, "Done" in the list is grey text and the tick in "Read again" looks like a selection, the disabled "Next" is faint in dark, the last table shows only the "yes" case, and the hint does not say that Escape goes back to the list first.

## Mock-up: a second lesson (2026-12-31)

`docs/mocks/learn-spanner/` holds a clickable mock-up, "What is Spanner?", and what was agreed on it.

## Learn, lesson 2: What is Spanner? (2026-12-31)

Built from that mock-up, at the user's request. Lessons are now files in `crates/core/lessons/`, lesson 1 included, and one player runs both. L015 to L024 are recorded. The faults in `scripts/mutants/learn.toml` are all caught. The tests of lesson 2 were written after its code, so those faults are what shows that they notice.

Review round 5 (`docs/reviews/learn-5.md`) did not pass: Keyboard was 3, the rest 4. The serious fault is that keyboard focus is lost after "Continue" or after an answer. Next: fix that first, then the other findings in the review.

## Approved mock-ups: Artifact Registry, Scheduler and Tasks

The user approved `docs/prototypes/registry.html` and `schedule.html` on 29 December 2026, with these choices: in production, Run now, Pause and Resume ask for the project name; no delete task or purge queue; a job shows only its last run, with a button to Logs. Still to check in Google's documents: that Scheduler keeps no run history, and which API gives the count of waiting tasks. Not built yet: next is `docs/tools/<tool>.md` and the behaviours.

## Learn: written lessons (2026-12-31)

The click-through player is replaced by one scrolling page per lesson, read from `docs/courses/`. All eight courses are in. New lessons are picked up at the next build from `docs/courses/README.md`. Text, tables, code and "Your turn" work; all 71 diagrams are drawn and stand in the text (L033), with the course on the left and "On this page" on the right (L034 to L036), after a mock-up the user approved. L001 to L008, L014 and L016 to L024 described the player and are now marked as not passing, with that reason. Six deliberate faults are all caught. Search lists lessons only once something is typed, or about 90 of them would hide everything else. Not independently reviewed yet.

## Cloud Run (2027-01-01)

The first version is built from `docs/tools/cloudrun-plan.md`, read only: services and jobs of every region, a service page (Overview with four graphs, Revisions with a comparison, Settings, Access) and a job page (Runs with their tasks, Settings). Tests are in `crates/app/tests/run.rs`, faults in `scripts/mutants/run.toml`, photos from `scripts/drive/run.txt`. **Not reviewed yet:** the user wants to see it first. Next: show it, then an independent review by a fresh agent.

## Filters side panel (1 January 2027)

The log filters now stand in a panel at the left. Done and photographed. Next: independent reviews of Logs and Cloud Run.

## Pub/Sub, messages (2 January 2027)

The Messages tab (peek), Publish on a topic and "Send again" for dead letters are built, with tests and breaks in `scripts/mutants/pubsub.toml`. All behaviours P001 to P070 pass. Some Pub/Sub tests older than this stage were never run against a break of their own. Copying anything out of a message no longer saves it: a list column can be private, and that holds for a cell, a whole row, the keyboard and the menu. **Not reviewed yet;** the review waits until the tools are built. The checks with a real login are in `docs/VERIFY_WITH_REAL_GCP.md`.

## BigQuery (2 January 2027)

Built, read only: explorer, table page with schema and preview, editor with an estimate and a limit, running with Stop, results with sort, copy and export, job history with cancel, Cmd+K and console links. Tests in `crates/app/tests/bigquery.rs`, faults in `scripts/mutants/bigquery.toml`, photos from `scripts/drive/bigquery.txt`.

Waits for an independent review (later, on the user's word). The checks with a real login are in `docs/VERIFY_WITH_REAL_GCP.md`. The mock-up `docs/prototypes/bigquery.html` was not approved by the user yet.

Stop pressed while the job is still starting is tested, also when the answer to the start is lost: that case left the job running, and is fixed (355). The tests of the running group and of the history were written after the code, so that they notice faults rests on the mutants.

## Decisions for the user to check

- **Words for the first release** (2 January 2027): the welcome shows the ten tools in two columns. The website and README have a picture per tool (the BigQuery picture has its own driver script, `scripts/drive/site-bigquery.txt`) and say that Cloud Run, Pub/Sub and BigQuery are not tried against the real Google Cloud. The app did not build on Windows (`ui/disk.rs`); there a revealed secret saved to a file now relies on the rights of the user's own folder.
- **BigQuery explorer and editor** (2 January 2027): BigQuery has no number key; it is opened from the rail or Cmd+K. The editor has no Run button, estimate or History view until they work (stage 8), so Q023 stays open. The column choice of the preview is not remembered. With the added tool, a small window with large text no longer holds the whole rail: the tools now scroll and Learn and Settings stay. The tabs and the named parameters are now shared with Spanner (`core::tabs`, `ui::doc_tabs`, `ui::params`). The stand-in has a table named `order`, to show quoting.
- **Two choices in the BigQuery client** (2 January 2027): a limit of zero is sent as one byte, because Google reads zero as no limit; the job history holds queries only, not loads, copies or exports.
- **BigQuery design and mock-up were not approved by you** (2 January 2027): `docs/tools/bigquery.md` and `docs/prototypes/bigquery.html`. Chosen: explorer and tabs like Spanner, History as a second view, bytes only, 100 GB limit (1 GB = 1024 MB, as the app shows sizes), above the limit a question that in production wants the project name typed. The client sends the largest possible limit with a dry run (which costs nothing), so that the estimate always shows. A dry run before every run is what keeps it read only; a SELECT that calls a remote function is not detected. Array and struct parameters are left out.
- **The export question, the query screen and the history with saved queries are shared** (2 January 2027, BigQuery plan A4 to A6): `ui::rows_file`, `ui::query`, `ui::queries`. No behaviour change. Saved queries and history of another tool go under a new `queries` key of the settings, by tool; Spanner's stay where they were, so old settings files load unchanged. Run, Save and Format moved to `ui::actions`. On the Components screen the query editor shows only after "Show a query", because it keeps Tab.
- **Four Spanner faults are not caught** (2 January 2027), the same before and after A5: focus after rows go (`shell/view.rs`, `table_doc.rs`), the small window with large text (`ui/query.rs`), `PickDatabase` (`spanner/view.rs`). Open.
- **Secret and private values of the grid are no longer kept in Copies** (2 January 2027, a small change of behaviour). The row panel kept the values of secret-named columns. It now uses the same rule as the listing: the column's name or any name on the way to a nested value. `ui::grid::Head` has `private` for a column whose values are never saved; Spanner has none.
- **The results grid and row panel are shared** (2 January 2027, BigQuery plan A1 to A3): `ui::grid::Grid<D>` and `ui::row_panel`. A tool implements `ui::grid::Data` (values, texts, menu entries, links) and `Arrangement` (which columns show); no flag per product. The grid's keys and actions moved to `ui::actions` with it. The Components screen shows it with invented rows (`shell/sample_grid.rs`). Its test of the tick box now looks inside each row, because the grid numbers rows too.
- **Logs review 7** (1 January 2027), past the limit of four rounds, so no further one. Fixed: the raw view has a line under the keys (arrows, Enter, Cmd+C), and long values are shortened so that a line fits the panel (1, 2). The menus of the fields already worked by keyboard: Enter on the line, then Enter.
- **Logs review 7, still open**: a refused refresh removes "Read older lines" and "read back to" while the old lines stay (3); after an unreadable search the foot still counts lines (4); a pasted error message is split into chips or refused (5); ticking a box blanks other counts and reorders the sources (6); two "shop-front" sources are cut short (7); the time button cuts off a chosen range (8); after clicking a column heading, E and L do nothing until Escape (9); at 1000x700 zoomed an open line hides the list (10); the time buttons and the "…" menu do not match the tool document (11).
- **The test of sideways scrolling in the JSON** now uses a very narrow window, because at the usual sizes every line fits.
- **Cloud Run review 2** (1 January 2027). Fixed: a failed refresh is said above the old data, Cmd+C copies the clicked setting, Compare works with no revision chosen, Cmd+K offers what the open service or job can do, "Variables" in the comparison. The permission named for a refused job list comes from the stand-in: it asks for the regions first and answers with the service permission (5).
- **Cloud Run review 2, still open**: graphs have no axis values and no way from a spike to the logs (6); a range change blanks the graphs (7); sorting takes the keyboard from the filter (8); "Open logs" is cut when zoomed (9); copying gives no message (10); an empty list of revisions says "No revision matches" (11); job settings show service rows (12); a single revision shows no percentage and "failed" finds nothing (13); the slow first load shows no Cancel at once (14).
- **Logs review 6, not changed on purpose** (1 January 2027): search words from a pasted message already have a "Search for this text" button (3); long JSON values scroll sideways (8); an unknown count stays blank rather than 0 (9); zooming in hides every line but the open one (12).
- **Cloud Run review 1** (1 January 2027). Fixed: graph errors, keyboard on Settings and Overview, logs of one task, logs from a failed deploy, the web console link now opens the service or job, the permission of a refused list, the "Variables" heading. By design: a slow first load offers Cancel once it has taken long (6).
- **Cloud Run review 1, still open**: graphs have no axis values and a bar does not open logs (7); "Open logs" can be cut off when zoomed (9); Cmd+C gives no message and the row menu lacks "Copy address" and "Open logs" (10); sorting takes the keyboard from the filter (11); job settings may list service fields (12); changing the graph range blanks the graphs (13); the Traffic column shows no "100%" (14); status words do not filter (15).
- **Cloud Run review 3** (1 January 2027). Fixed: a tag's address is copied from the overview or Cmd+K; going back keeps the search and the open row; the logs of a run and of a task show lines in the stand-in; job settings no longer list service fields; copying an address says so; a revealed value is covered after a look at another tool; the row menu has "Open logs" and "Copy address". Also fixed on the way: a log name with "%2F" in it is shown with "/".
- **Cloud Run review 3, still open**: one column takes most of the width, and a task's reason for failing is cut at 1000 wide (9).
- **Cloud Run review 4** (1 January 2027), the last round. Did not pass: States 3, all others 4. Fixed afterwards, so **no reviewer has seen the fix**: a region that stops answering keeps what was read of it, in the lists, Cmd+K and the open page, and says it was read earlier (1, 2). The banner has tests but no photo.
- **Cloud Run review 4, still open**: a refused job list names the services permission, which comes from the stand-in (3); Enter does nothing on "Reveal", Space does (4); the task page does not name the run or its status (5); 300 revisions show only a spinner for seconds (6); Enter on a revision always compares, with no way to see one older revision's settings (7); the chosen revision is lost after a comparison (8); Settings has a focus ring and a row highlight (9); the row menu covers its row (10); a slow first load has no visible stop at once (11).
- **Failing and flaky tests, fixed on 2 January 2027.** No limit was raised and nothing was retried.
  - The two Cloud Run tests: the patterns that find secrets were compiled again for every setting of every revision, so a service with 300 revisions took 5 to 10 seconds to open. Each is compiled once now.
  - `only_who_knows_the_secret_is_answered`: the test sent its request in pieces, and the refusal closed the connection under the later pieces (769 of 3,000 runs failed under load, 0 after).
  - `an_export_of_results_can_be_stopped`: the stand-in ignores "drip" for BigQuery, so nothing held the export back and it could finish before the click. The second page is held back now.
  - `the_place_in_a_lesson_is_kept`: tests began before the sign-in was checked, when there is no rail yet. The harness waits for it. A second kind of failure, seen in one full run (the place read "Not started"), did not come back in thousands of runs, and its cause is not known.
  - `changes_are_exported_with_who_what_and_from_where` expected the year 2026, and failed from 2 January 2027 on.

- **Logs filter panel now follows Supabase** (your picture, 1 January 2027): plain group names with the arrow at the end, bordered lists, square tick boxes, and one time button. The six quick times moved into the card that button opens. A count that is not known stays blank rather than 0.

- Logs (2027-01-01): the panel of filters is open at first, and hiding it is remembered for each project.
- Logs: the source menu and its "Only this" are gone. Ticking one source does the same; several ticks mean any of them.
- Logs: the severity buttons became four tick boxes. "Warnings and worse" is now ticking "Error and worse" and "Warning".
- Cloud Run: a value is covered when its name says it is a secret (including names ending in "key"), when it looks like one, or when it is a flag that carries a password. Some harmless values are covered too.
- Cloud Run: "Can" on the Access page says "Call" or "Change". Group members, deny rules and network limits are not shown.
- Cloud Run: the "who can" page of Secret Manager became a shared piece (`ui/who_can.rs`), so that tool's code changed too. It has no entry on the Components screen; the tests of both tools cover it.
- Cloud Run: a service whose sign-in check is switched off is warned about like one open to everybody.
- Lesson page (2026-12-31): the "This lesson" block (questions answered, time left) is removed, as asked. The line under the title ("IAM, level 1, lesson 3 · 3 minute read") is gone, because the green line above the title now says the same and the reading time.
- The larger text sizes are for lessons only; the rest of the app keeps 14px. Long lesson names in the tree wrap instead of ending in "…".

- Learn: the drawings are built from boxes, frames, tables and lines in a small text format, not pictures.
- Learn: with the diagrams in the text, "Hide diagrams" is gone (and its saved setting).
- Learn: a long lesson name in the list on the left is cut with "…" ("Rules that say no, and access that ends").
- Learn: I changed words in a few drawings so nothing is covered ("asks", "copied" and "deleted" are gone from lines; "internet" is "online", "one by one" is "later"), and one caption that gave away the answer.
- Learn: the planned "Speed" course is gone, because nothing is written for it.
- Learn: only IAM, Spanner and Logs have a cover picture. The names and one-line texts of From zero, Cloud Storage, BigQuery, Artifact Registry and Scheduler are mine.
- Learn: your place is remembered by part, the part at the top of the window. Progress from the old player is dropped.
- Learn: the old player and its pictures were deleted. They stay in Git history.

- 2026-12-31, Learn after review 6 (docs/reviews/learn-6.md, Keyboard 2 and States 3): fixed findings 1, 4 and 5 (a ring on the course line that has the keyboard; Learn opens on the course of the lesson under way; search finds courses and lessons as "Learn: …"). Findings 2, 3, 6 and 9 belong to the click-through player, which the user decided to replace with written lessons; open until then, with 7, 8 and 10 to 13. Not reviewed again yet.
- 2026-12-31: the written courses in docs/courses/ are committed but not pushed until the user has read some of them.

- Learn: the course page shows planned lessons as "Not written yet", and Cloud Storage, Speed and BigQuery as "Coming soon". Their names are placeholders.
- Learn: the lines in the course pictures do not move, so that the app does not draw all the time.
- Learn: the edges of the boxes in the course pictures are white in the dark theme and dark in the light one; white would not show on white.

- Learn: lesson 1 keeps its look. Lesson 2 follows the app's theme and font (the mock-up was dark with the system font).
- Learn: Space does not go on, because it presses the focused button. Arrows move and R plays the move again.
- Learn: in lesson 2 a wrong guess says "Not quite" and is not marked as a fault.
- Learn: a speech bubble has a pointer only when it points straight at whoever speaks; otherwise the name in it says who.
- Learn: three names in the last table of lesson 2 are shorter than in the mock-up, and one note moved.
- Learn: downloading lessons is only planned (`docs/tools/learn.md`), with GitHub as the one source. No network code.
- Learn: the first lesson has seven steps, not the planned six. The extra one practises "on which thing". On step 2 any guess goes on, on purpose; steps 5 and 6 wait for the right answer.

- Learn: the lesson is one column with no card around it, and the picture stays in the same place on every step.
- Learn: any guess on step 2 lets you go on. Step 5 goes on only with the right role.
- Learn: "Learn the basics" on the last welcome step ends the welcome and opens the course list.
- Scheduler and Task queues open in columns (jobs, or queues then tasks, then the details filling the rest). One click drills in. The list, with sorting and export, is one click away in the header, and the choice is kept for each project.
- The header never takes a second line now: in a small window the search moves off the middle and gives way.
- On pages with tabs the count stands below the list, not under a title. In Cloud Storage the path and "In subfolders" and "Deleted" stay on a second line. Names used as titles keep their own case.
- Artifact Registry opens in columns too (repositories, packages, versions, then the version filling the rest), with the list one click away. In a small window the columns scroll sideways, as in Cloud Storage.
1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.
5. After signing in again, a query that only reads runs again by itself. A change never does: you run it yourself.
6. An open transaction does not stop you from opening another project. The title bar then says "Not saved" and leads back to it.
7. A signed link works for one hour unless another time is chosen, and is signed by the first service account of the project unless another is chosen.
8. The public address of a file can be copied also when the file is not public. The app then says that it opens only for people with access. Where the bucket prevents public access, it is not offered.
9. Restoring an older version never overwrites a live file that changed after you were asked: it stops and says so.
10. In a folder with more than 5,000 versions below it, the list of deleted files says that folders "may hold deleted files", because looking into all of them would take too long.
11. A new lifecycle rule first counts what it would delete or move now, in at most 20,000 files. Rules that delete need the bucket's name typed in a production project.
12. The Access page shows the roles given on the bucket itself. Roles given on the whole project are only mentioned, not listed.
13. After "Switch editing on" the app goes on with the action you asked for. A delete or an overwrite still has its own question. Commit in Spanner is the exception: you press it once more, because often no question would follow.
14. Replacing a file in a bucket always asks first. Replacing a file on this Mac asks too, since the fourth review: it goes for good.
15. In production you type the name of the folder you delete, not of its bucket. For several rows at once it is the folder they are in.
16. After a delete the next row is selected, so that you can go on with the keyboard. Nothing happens to it without a new question.
17. Making a project read-only while a change is still running asks whether to stop it, starting on "Stop it". The change waits while the question is open, and closing the question means "Stop it". "Let it finish" is there too, because stopping half way can be worse.
18. Replacing and restoring only take the file that the question showed. If it changed meanwhile, it is left alone and you are asked again.
19. Trying a failed delete again asks no second question, unless the project was read-only in between, or is a production project.
20. Copying, moving or renaming a folder to a name that a folder has already is allowed, after a warning and a second press. If the app can't find out whether the folder exists, it goes on without the warning; files are still never replaced without a question.
21. Cmd+Shift+R restores the selected deleted files.
22. Green is the theme at the start. The others are in the settings.
23. The column with buckets goes, and Cmd+B in Cloud Storage with it. Cmd+O finds a bucket.
24. The status bar goes. The account and work that runs move to the top right.
25. Closing a query tab still doesn't ask, although Supabase asks: Cmd+Shift+T brings it back with its text.
26. Spanner gets no "Delete row" or "Duplicate row", which Supabase has. That would be a new way to change data, and needs your own decision.
27. Sizes and distances are tokens in rem, not the toolkit's own pixel scale, because that one doesn't follow Cmd +.
28. With little room the project shows only its id, then the instance is cut, then it goes. The project, the production mark and the editing switch stay last.
29. Who is signed in shows as an icon with a tip. The words appear when something is wrong with the login.
30. In a narrow window the tab "Protobuf types" is called "Types", so that all tabs fit. A screen reader still says the whole name.
31. A selection of rows starts at two. One selected row keeps the normal toolbar, because every click selects one.
32. Exporting selected rows writes only those rows; the question doesn't offer the whole table there.
33. The path of Cloud Storage has a step "Buckets" that leads to the page with all of them. Inside a bucket, its first folder step is an icon, because its name stands right above it.
34. Whether a bucket is public is asked for the buckets on screen, and for all of them only when one sorts by it: each needs a request of its own.
35. A tick box shows under the pointer, in the place of the icon. One ticked file is a selection already, unlike one that was only clicked.
36. The word "Public" stands once, in the path at the top, instead of a second time above the files.
37. Names in lists are plain text and underlined under the pointer, because 42 green underlined names were hard to read. Links in other columns keep the colour.
38. A line of data is 32px high in every table, as the design rules say. It was 28px before, so slightly fewer lines fit on the screen.
39. The width of the row panel in Spanner and the height of the SQL follow the size of the text, like the other panels did already.
40. Switching editing on for a statement also runs it. The question shows the statement, and its button says "Switch on and run". Nothing is saved until you commit.
41. A new order or a new filter starts a table at its first row, with nothing selected. A refresh keeps the place and the selected rows.
42. What failed because something changed meanwhile is listed, but not offered under "Try again": it would only fail again.
43. Turning off the last protection of a bucket (soft delete without versions, or versions without soft delete) asks for the bucket's name in a production project.
44. Cmd+J goes from the table list to the rows and back, as it does between the SQL and its rows.
45. When you choose another database, the open tab stays and says which database it belongs to. As soon as you click in it, the path and the table list go back to its database.
46. A question about several statements names their number on its button, and its box scrolls with the keyboard. Enter in that box answers nothing.
47. Replacing a file on this Mac only takes the file that the question showed, as in a bucket. A folder with that name is never offered for replacing.
48. In a small window with large text, the icon of the project goes first, so that the name of the database or bucket can stay.
49. Up and Down go to the next file while a preview covers the list. Beside the list they belong to what has the keyboard, and Option+Up and Option+Down always work.
50. The app has the icon that the user chose on 26 December: a green cloud with a command line in it ("Console" in the colours "Green"). The page `docs/icon/index.html` keeps the other marks.
51. All icons are Phosphor in two tones, as the user decided. Download, Upload, arrows and signs are plain lines, because the tint looked like a grey block there.
52. The photos in `docs/screens` are no longer in Git, as the user decided: every new set added about 118 MB. They stay on this Mac. A fresh clone has none, so run the photo scripts there first. Older commits still hold the old ones.
53. The messages are a list of our own instead of the one of the toolkit, because that one tells nobody its order, its count or whether it is open. The deck, the count and the keyboard need all three.
54. Only the same message without a button counts up ("2 times"). Two with a button stay apart, or one of the two buttons would be lost.
55. An open menu lies above the messages, so that a menu in the corner can be clicked. A dialog lies below them.
56. Restore after a delete stands in the strip of Cloud Storage. The message in the corner has it only when another screen is open, so the same button is never on the screen twice.
57. When a Restore is cancelled half-way, the rest is no longer offered in the strip. Those files are in the Deleted view, as before.
58. A click on the name of the project goes to where the open tool starts: all databases, or all buckets. The open tabs stay as they are, and Enter in the list of databases leads back to the open one.
59. The arrows beside an instance list only instances. The page of another instance shows no database in the path, because the open one is not in it.
60. "Buckets" in the path has no arrows, since there is only one list of buckets.
61. The palette has four pages: tables, databases, buckets and projects. A page lists everything of its kind, and the first page still finds a table by its name, as before.
62. Cmd+O and Cmd+P keep their own lists. The palette does not replace them.
63. In the picture of the schema, F finds a table. Cmd+F still goes to the side column, as everywhere in Spanner.
64. A schema that would be too small to read opens on the table with the most links, not whole. "Show everything" or 0 shows all of it.
65. The picture shows the first columns of a wide table and how many more there are. The Schema page of the table has all of them.
66. The made-up warehouse database now has links between its tables, so that a large picture could be tried. In "Show everything" with 313 tables the boxes have no names, and lines run behind other boxes. Choosing a table makes its own lines stand out.
67. Smaller Supabase ideas that you did not choose were not built: Connect in the header, the nearest table name after a mistake in a query, a note when the query's own LIMIT cut the list, favourites, Copy as SQL, a palette of a fixed size with a line of key hints and its lists that failed to load, and the date in the question before a delete. Say which ones you want.
68. Every question has the new look that you chose on Bridge: a title over a line, facts beside their names, large pictures, and buttons over the whole width. Copy, move and rename show no picture, as agreed. Replacing shows none either, because the file that is there now is mostly not loaded.
69. A question about deleting a cloud file shows its picture only when the preview has loaded it already. It never loads one only for the question.
70. The side room of a question is the same above and below its lines, and the title has the size of the toolkit's titles. Both differ a little from the prototype.
71. A picture that moves plays only when all its frames together stay under 100 million pixels (400 MB). A longer one shows its first moment and stands still. Questions always show the first moment. A GIF with a frame far larger than the picture itself is refused as too large.
72. Colours for 21 more languages make the app 24 MB larger: 97 MB instead of 73 MB. Taking a language out again is one line in `crates/app/Cargo.toml` and one in `language()`.
73. A HEIC or AVIF that was not uploaded completely is refused. macOS calls such a photo complete and draws it with a part missing, so the app checks the lengths that stand in the file itself.
74. Word, Excel and PowerPoint files have no preview, because macOS keeps a picture of their first page. See point 9 of what is next.
75. IAM opens on the full list with the findings as filters above it, not on a page of findings. Both can be tried in the prototype on Bridge.
76. `CLOUDSDK_CONFIG` was not set in the session that built IAM, so no gcloud command was run in it. The tests and the photos use the stand-in for gcloud in `scripts/fake-gcloud`.
77. In IAM, Google's service accounts that work for one project (builds, for example), workload identities and "Owners of the project" count as outside when their project is not one of yours. Which projects are yours: see 83. A member that the app doesn't know is counted as "can't be judged". Google's service accounts with Owner or Editor are in that filter too, so many projects show at least one.
78. In every table that uses the shared list (`ui/listing.rs`), the widest columns now give room so that all columns are in sight. Below 10 rem each the table scrolls sideways, and a width chosen by hand stays.
79. A login at gmail.com gives no own domain, so everybody counts as outside until you write your domains in Settings. Otherwise every stranger with a Gmail address would look like one of yours, and gmail.com can't be added either.
80. A filter in IAM is not remembered when the app closes, because a list that opens narrowed down would hide the rest. Search, then filter, then loading: that is the order in which Esc gives them back.
81. The filters count roles, also when the table shows accounts. A "+" means that something could not be read or judged, and the reason stands above the table.
82. Only public access and Owner for somebody outside your domains are red in IAM. An ended role is not.
83. A project counts as your own in IAM only when it is the one you look at, or when it stands directly in a folder or organisation above it. A project that you can only open is "not known", because anybody can give you a role in a project of theirs. This also holds for projects of your company in other folders. Reading the folders of the company could settle those later.
84. A public mail provider, such as gmail.com, can't be the own domain. That list can never be complete, so the own domains stand in Settings to be checked.
85. When somebody else signs in, the list of projects of the one before is dropped, so that it is never used to judge who is outside.
86. The user decided on layout A on 27 December: IAM opens on the full list.
87. In IAM the arrow keys alone don't open the panel; Enter, Space or a click on the name does. Once it is open, it follows the rows. A role opens in the same panel. What a role allows comes there with part 6, and "Open the account" with part 5.
88. In a small window the panel covers the list, and Esc gives the list back.
89. Export in IAM is Cmd+Shift+S. Cmd+Shift+E, from the design, already switches editing on everywhere.
90. Export in IAM saves straight to the download folder without asking for a place, and never writes over a file. An empty list can't be exported.
91. A file that misses something has "not complete" in its name, the reason in its last line, and a warning on screen. That also holds while the levels above are still loading. The note about groups and deny rules stands only on screen, not in the file.
92. The page Service accounts has no export to CSV. Cmd+Shift+C copies the address of the selected account.
93. A key that is on but missing from Google's answer about last use is "Not known", never "No recorded use": Google does not promise an entry for each key. A key that is off says "Not told".
94. An account whose keys can't be read has the state "On, keys not known", with a warning, because an exposed key would show in that place. An empty list says "No match in what was read" as long as something is missing or still loading.
95. Last use comes from Google's Policy Analyzer, whose part for this is a preview and can change. When it is switched off, the page says so and links to the place that switches it on.
96. Changes searches again at Google when you type, after a pause of about half a second, because the list holds only a part of the log. The way of looking (time and kind) is not remembered when the app closes.
97. Changes shows only what is certain: when one log was read further back than another, the older lines wait until the other has caught up. The bar above says how far the search has come.
98. A change to access by several lines is one line for each role that somebody got or lost, but the number above the list counts changes, not lines.
99. The way from a change to its key is only offered when the account belongs to the project on screen.
100. The page of an account searches changes only in the log of the open project and of what is above it, not in the logs of all other projects: Google allows few log requests a minute. The page says so.
101. What was read in all projects serves the page of every account until you refresh. After a refresh on another page it is read anew.
102. An address that was typed is called "Person or group" as long as no role names it: nothing in an address tells which of the two it is.
103. An expired login stops the reading of all projects, instead of asking each of them in vain.
104. Projects that could not be read stand in the list as lines with "Not known", after the roles of the account itself and before access that it has through everybody or its domain.
105. A role that is opened from an account, a change or a key opens over the panel, with "Back to …", and the list behind it stays. An account that is opened from a role goes to the page of that account.
106. "Who has it" in the panel of a role is about one project and what stands above it, and the title names the project when it isn't plain. When a level could not be read, it says "Not known" and never "Nobody".
107. A role for which Google names no permissions says "No permissions are named", and that this is no proof that it allows nothing.
108. A fact that leads somewhere always shows its arrow; only the copy button waits for the pointer. A list with one column fills the panel.
109. Before anything is typed, Cmd+K shows up to 12 lines of the tool on screen and 4 of each other tool. With three tools the projects had fallen off the end of the list.
110. In Cmd+K an account opens its page. What stands for many (the public, a whole domain) has no page, so it opens beside the list of who has access. "No role of its own" is only said when every level could be read.
111. After a restart a list comes back with its search and its filter, because I081 asks for it. That can't look like "nothing here": the filter is lit, the search shows its text, and the count says "16 of 26 roles". The page of one account always starts with all its changes.
112. When a refresh fails, the old roles stay, and every place that could say "no role" (Cmd+K, the panel, the page of an account, an empty list) says from when they are and that something new can be missing.
113. A cell of a list that is cut shows its whole text when it is pointed at, in every tool. Long addresses and roles go on at the next line after an "@" or a dot, and not in the middle of a word. What is copied stays exactly as Google writes it.
114. The stand-in for Google now keeps the times of its events. They moved along with every request before, which made a test fail now and then, and hid that one event stood exactly on the edge of 30 days.
115. A refresh that fails for a part (one project, one folder, the keys of one account) keeps what was known of that part. A bar says once what is older, from when, and which permissions are missing. The panel of a row says it only for what that row comes from. An account of which nothing could be read has "Roles not known", never "No roles".
116. In a window narrower than about 1150 pixels the panel covers the list instead of standing beside it. Beside it, names were cut and the columns "Last used" and "Given on" were off the screen. The arrows in the panel go to the next row.
117. A panel closes when the search or a filter leaves out what it shows. When something is gone from the project instead, the panel stays and says so. What Cmd+K opens ends a search that would hide it.
118. The number of a service account finds it only when it is written whole. Every number begins alike, so a part of it found everything.
119. While your own domains are not set, the filter "Outside your domains" says which domain counts as yours, and opens Settings.
120. Every page of IAM exports what is on screen, in that order. Service accounts have one line for each key, and an account without keys has a line that says so. A key that could not be read says "Not known" and why. A file that misses something says it in its name, in its last line and on screen.
121. Every page of IAM says at the bottom right when it was read ("Read 3 minutes ago"), with the age of its oldest part. It does not read again by itself when you come back: a search of the changes and the reading of all projects cost much of the quota that everybody shares. Cmd+R reads again.
122. In a file, an apostrophe also stands before a formula sign that follows a semicolon, a tab or a line break. In countries with a decimal comma a spreadsheet starts a new cell there.
123. When several things could not be read, IAM says them in one bar with one Try again, not in a stack of bars. Every cause is still named in it.
124. In a tight list the account keeps the most room, and a column that is almost empty gives way first. In Changes, "Who" and "What" keep more than the rest.
125. In IAM the menu of a row says "Show details" for the panel, and "Open the account" for the page, because these are two places.
126. When the login expires, a page of IAM that has data stays on screen with the message above it.
127. In the panel, "To check" stands before the roles, with a key that got out as its first line.
128. When a role could not be read again, what it allowed before stays on screen. Whatever follows from it (who can act as an account, an exported file, a filter that finds nothing) then says that it can have changed, and never "Nobody".
129. Changes that were read once stay on screen when a log can't be read again, or while another time is searched, with a bar that says so. A count in a narrowed list says "matching changes", and "No changes" is only said about time that was really read.
130. Every page of IAM has at most one bar about what is missing or old. It names each thing. With one gap its button reads that part again, with several "Try again" reads everything again.
131. What stands above a list keeps the full width when the panel opens, so the filters and the table stay where they are.
132. The panel under Access names a key that Google found in public as the first line of "To check", but only once Service accounts was read. Until then it says nothing about it, because nobody asked. A deleted account with the same address never gets that line.
133. A search, a kind or another time under Changes first shows what was read before and matches, with a bar that says from when it is. For a kind or an IP address the app can tell for certain what matches. For other text Google can find more than the app, so such a list is never called complete.
134. The page of an account starts with what Access already read of the open project, with the time of that reading, and reads it again.
135. In a small window the panel covers the list. Shift+F10 then opens the menu of the row on the panel.
136. IAM did not pass its fourth and last review round. The three findings were fixed afterwards, but by the rules no fifth round was started. You can ask for one.
137. Round 5 of IAM did not pass either (States 3, `docs/reviews/iam-5.md`). On your word ("fix all of them here") the reviewer of round 5 fixed its five findings in the same session. So nobody independent has checked these fixes: the tests, the lint and a drive of the real app did. You can ask for a short check by a fresh session.
138. A search under Changes of several words finds entries that hold every word, in any order. When the words are the title of a role that was read ("Cloud Run Developer"), the log is also asked for the exact name of that role, for at most 100 roles. It can find a little more than wanted, because a word like "logs" stands in every entry, but never less. A role that nobody has now is only found by its exact name, and an empty search says so. The words "Gave" and "Took" are not searched.
139. The count above Changes and in the message of an export is of lines, not of entries of the log: one entry that gave two roles is two lines.
140. A click on a row of Changes still only selects. A line below every list now says "Enter or a double click shows the details" while a row is selected and no panel is open.
141. Only the newest export has a message; the one before it goes away when the next export is done.
142. On the page of an account, the roles in one project stand together (first the projects where the account itself was given something), and the projects that could not be read come last. The bar above still names them.
143. When the Changes page is empty and its bar says what is missing, the middle of the page points to the bar instead of saying it again.
144. Logging: the design (research and a clickable prototype in `docs/prototypes/logging/`) was made before the plan's steps 1 and 2, because the user asked for it first.
145. Logging: a bare word in the search finds the text anywhere in a line; Google's console searches whole words. A pasted query keeps Google's meaning. Open in `docs/tools/logging-research.md`, section 7.
146. Logging: the query reader accepts `=` followed by `~` on the next line as `=~`, because one of Google's own samples is written so.
147. Logging: the research notes are kept in `docs/tools/logging-research/`; the photos of the two real tools show real names and stay in the scratch folder, out of the project.
148. Logging: the study left 13 test queries in the "Recent" list of the user's Google project (they go after 28 days) and overwrote the clipboard. Nothing was saved or downloaded.
149. Logging: the user chose layout C, "Lines first" (28 Dec 2026). The design is `docs/tools/logging.md`, with 75 behaviours in `docs/tools.json`.
150. Logging, confirmed by the user on 28 Dec 2026 (together with the bare word that finds text anywhere in a line): "Errors" means errors and worse everywhere; Enter runs the search also in query text; rows are 32 high with "Closer lines" at 26.
151. Logging: `CLOUDSDK_CONFIG` was empty in the session of 28 Dec, so no gcloud command was run at all; tests and photos use `scripts/fake-gcloud`.
152. Logging: the query reader in `core` needs the crate `regex` (for `=~`). It differs from the prototype only where Google's samples showed the prototype wrong.
153. Logging: export and the actions of a list (find, export, show panel, row above and below) moved out of IAM into `ui/export.rs` and `ui/actions.rs`. The timeline of IAM was not lifted: Logging reads differently (pages on request).
154. Logging: the stand-in has one log handler that understands Google's query language; `fakecloud/src/iam/filter.rs` is gone and IAM's changes use the same handler. It honours `orderBy`, and has a new fault "not yet" (an empty page with a token).
155. Logging: "Logs" is in the rail (Cmd+4) before the tool is finished, so that it can be driven and photographed.
156. Logging: on the first page the search field is the only filter. Enter runs the search, so the Down key moves from the field into the list, and Enter or a double click on a line opens it. Esc stops a reading.
157. Logging: the page has its own foot ("At least 1,000 lines · read back to 13:52", "Read older lines") and no "Read … ago" line.
158. Logging: a new search first shows the lines read before that match, also lines that an earlier, narrower search had hidden.
159. Logging: with a login that ran out before anything was read, the window shows its sign-in screen in the place of the page (as for every tool).
160. Logging: the icons are from the app's set: a page for the tool, a terminal for Debug, a barred circle for Critical and worse.
161. Logging: the Message column is as wide as its longest message (the shared list does that), not the rest of the window.
162. Logging: the user chose on 28 December to build all features first and review once at the end, to save tokens. The early review of `docs/tools/logging-plan.md` step 6 is dropped; a started one was stopped and left no report.
163. Builds keep no debug details beside the programs (`split-debuginfo = "off"`, and none at all for outside libraries). The build folder is 4.3 GB instead of 9.2 GB and no longer grows with every change. The price: a crash trace shows function names without file and line for our own code; the "panicked at file:line" message stays.
164. The interaction tests are one program (`crates/app/tests/all.rs`) with one file per tool, and tests and the app for the photos are built with the same feature. `scripts/test.sh` without arguments now also runs the Logging tests, which it left out before.
165. The 22 syntax languages stay: the file preview uses them on purpose, and outside libraries are a small part of the build folder.
166. The tests of the touched areas run after each group, the full suite at the end of each step (agreed with the user on 28 December). From step 3 of Logging on, a whole step is built before its checks and photos run, because the user found the pace slow.
167. Logging: the search stands in the toolkit's framed group, with the icon in front and its buttons (the star, "as text") inside the frame.
168. Logging: the suggestions open on a click into the empty field, and while a field name or `field=` / `field:` is being written. With them open, Down goes into them and Escape closes them first; then Down goes to the lines as before. A field that was taken waits for its value.
169. Logging: a search is remembered as recent only when it can be read. The star is pressed in when the search is saved, and a click then removes it. The name offered is the labels of the chips, joined by ", ".
170. Logging: the place of a mistake is shown by selecting that word in the search field, so that typing replaces it.
171. Logging: the column of filters counts the lines that were read (it asks Google nothing). A row asks for only that value, a second click takes it back, and another row of the same group takes its place. A log shows only the end of its long name. Whether the column is open is kept for each project.
172. Logging: the six time buttons stay. Beside them an "Other time" button opens a menu with three fields: "The last" (2h, 90 min, 3 days; at most 30 days), "From" and "To" (a day and a time, or a time alone for today; an empty "To" is now). Enter in a field, or "Show this time", chooses it. The button then reads the time ("Last 90 minutes", "07:16 to 07:40") and none of the six is pressed in.
173. Logging: every change of the time is kept, up to 20, and an arrow beside the time goes one step back. It says where it goes ("Back to the time before: Last hour") and is gone when there is nothing before.
174. Logging: the chart always has 60 stretches of the time that is looked at. A stretch is stacked from the bottom: errors and worse, warnings, the rest. The line below it says how long a stretch is and, when not all was read, "Not read yet before 07:36". A stretch says its own time and counts when pointed at.
175. Logging: UTC is an entry of the "View" menu and is kept for each project. It changes the list, the chart, the typed from and to, and the export. Pointing at a time always shows local and UTC.
176. Logging: a from and a to are sent to Google as `timestamp>=` and `timestamp<=`. The foot then says "in the chosen time".
177. Logging: with the chart the panel has less room, so its test now scrolls to each field that it asks for. Every field is still asked for.
178. The shared row of buttons (`segments`) presses in none when the chosen value is none of them. Before, it pressed in the first.
179. Logging: "Copy message", "Copy JSON" and "This request: N lines" stand under the title of the panel on every tab. Opening a line asks for the lines of its request at once, so that the tab and the link can say their number.
180. Logging: a click anywhere on a line opens it (the shared list now says which row the pointer was pressed on, `ListingEvent::Clicked`). Other lists ignore it.
181. Logging: the request id is asked for in both forms in one search (`trace="projects/P/traces/ID" OR trace="ID"`), within one hour around the line. The client can ask for the oldest lines first (`Step.oldest_first`), which "Around it" uses for what came after a line.
182. Logging: "Around it" shows the 20 lines before and the 20 after, from the hour before and the ten minutes after, whatever is in the search. The open line is brought to the middle. These lines and those of a request are drawn as a list of which only the part in sight is built.
183. Logging: a message of several lines has the whole width of the panel, with its name above it. A field has one menu (three dots, shown when the field is pointed at or chosen) in place of the copy button. "Add as column" names the column by Google's path and is kept for the project.
184. Logging: a part of the JSON over 2,000 characters starts folded and says its size. An object counts as large only when none of its own parts is, so that the fold is at the part that is large.
185. The stand-in writes every second service line with the bare request id, one line of a nightly job with 600 orders (the very large entry) and no request id, as real programs do.
186. Live: the stream (`entries:tail` over REST) could not be tried against real Google, only against the stand-in. When it is refused or ends, Live reads the log again every 5 seconds and stays that way until Live is started again.
187. Live: a search that can't be read ends Live, and the button is switched off with the reason while the search has a mistake. A new search while Live is on starts the stream again for that search.
188. Live: the button "3 new lines" stands in the toolbar beside "Stop live", not as a strip over the list, so that the list does not move while it is read.
189. Live: on "Stop live", lines that still waited behind the button are dropped, and the time that is named ends before them.
190. Live: a "Left out" line is no log line. It is not counted, not in the chart, can't be opened, and a new search clears it.
191. Live: the list holds at most 100,000 lines. The foot then says how many older lines were let go.
192. Live from a fixed time looks from its start, at most an hour back, to now.
193. The key L starts and stops Live only while the list has the keys. In the search field it is the letter.
194. The stand-in writes a shop-front line every 2 seconds, and only after Live was asked for once, so that the other photos stay the same.
195. Live reading every 5 seconds asks for the lines since 10 seconds before the newest one. A Mac clock far ahead of Google's could still make it miss lines.
196. A link is `gcloud-ui://logs?project=…&time=…&q=…`. It is opened by pasting it into the search field. The address is not registered with macOS, so a click in another app does not open it yet.
197. A link to another project says which project it is for and changes nothing. It does not switch the project.
198. Cmd+E asks which lines and which form. Cmd+Shift+S stays the quick CSV file of the list, as in the other tools.
199. The question about a file is the Logs tool's own. The database tool has a similar one; making one shared piece of both is left for the review.
200. A file of everything reads the first 30 pages as fast as they come, then one a second, to stay under the 60 reads a minute that Google allows.
201. Closing the question lets a running export go on; the Export button says "Exporting…" and opens the question again. Only "Stop" stops it.
202. A file of the lines read, of a list that was not read to its end, also has "not complete" in its name.
203. Only a CSV file says in its last line why it is not complete. JSON and JSON Lines stay readable by a program and say it in the name alone.
204. The shared list now confirms every copy with a short note ("Copied the row"), in all tools.
205. "Copy link" in the panel is an icon beside "Copy JSON": a fourth word made the buttons take two rows.
206. The gcloud command is only copied. A fixed time is written into its filter, since gcloud has no other way to say it.
207. An export writes a line once when Google repeats it on the next page.
208. With "Wrap long lines" every row of the logs is three lines high, also a short one: the list draws rows of one height, which is what keeps 100,000 lines quick.
209. When Google limits reading and does not say for how long, Logs waits 60 seconds and goes on by itself.
210. Logs asks Google whether this account may read Data Access lines, and names the permission when it may not. The answer never changes the sign-in or connection notice. When the question itself fails, nothing is said.
211. After a failed or stopped re-read, the chart hatches the time before the oldest line shown, also when an earlier read had reached the start.
212. Logs, review 1: Escape no longer clears the search. It closes the entry or stops the reading.
213. Logs: Enter in the search field moves to the list.
214. Logs: the severity buttons read "Info+", "Warnings+" and "Errors+", so a count is plainly "this level and worse".
215. Logs: the source menu shows no count for a source the lines read did not ask for, and closes after a choice.
216. Logs: a wrapped row is at most three lines high and every row is equally high. The toolkit's table has one row height; unequal rows would need our own table.
217. Logs: the panel stays beside the list down to about 900 points wide.
218. Logs: the Message column takes the width left over.
219. Field lists (the Logs panel and the settings in Storage) put the cursor on the first line when the keyboard reaches them. One Storage test was changed to match: it no longer presses Down before copying.
220. The test `iam::the_tool_only_asks_and_never_changes_anything` timed out twice in a full run on a busy Mac. It passed alone, with its module, and in the last full run. Its limit was not raised. It timed out once more on 29 December and passed in the next full run.
221. Logs, review 2: words of the search do not mark the cells of a `resource.` field, such as the source: that filter is already named above the list. One test was changed to match.
222. Logs: in a small window the Filters column makes room while a line is open.
223. Logs: more than four bare words stay text and are not cut into one chip each.
224. Logs: while a search is written, a source with no lines found shows no count. The Filters column shows no zero either, except for severity.
225. Logs: beside an open line the Message column takes what is left. When very little is left, it keeps a readable width and the list scrolls sideways.
226. Logs: the View menu names a column as "Revision name · resource.labels.revision_name". The header of the column keeps the path.
227. Logs: "new lines" floats over the top of the list instead of pushing the toolbar.
228. Logs, review 2, left open: wrapped rows are all equally high (216), a small window with enlarged text shows about 7 lines, and "This request" stands twice in the panel, as `docs/tools/logging.md` asks.
229. Logs: a word with an apostrophe, and a `word:` before a space that names no field, are searched as text, so a pasted message works.
230. Logs: Escape in the search field also takes back what was written and never searched.
231. Logs: View > Filters in a small window with a line open closes the line and shows the filters. It is not ticked while the line has their place.
232. Logs: the fields of a line are reached with Tab and the arrows, and Enter opens what can be done. This already worked; the key list now says it.
233. Logs, review 3, left open: wrapped rows are all equally high (216). With wrap on, a line open and a 1000x700 window the message is about 120px wide: columns are not hidden on their own. In that window "Around it" can open with the chosen line near the bottom. With enlarged text the panel takes the place of the list, as in the other tools.
234. After review 4: "Search for this text" puts the whole search in quotes. It stands on the warning about a search that can't be read, and on "No lines" when the search has spaces. The severity, time, back and Live buttons give the list the keys again.

235. The five mock-ups in `docs/prototypes/` were approved on 2026-12-29 and are being built on `main`, as `docs/ui-improvements-plan.md` says.
236. Section headings in a details panel have more room above them, so the last rows of a long panel are now below the fold. Two tests scroll to them.
237. A cut value in the JSON tab opens its whole text instead of the menu of actions. The same actions stay on the Fields tab.
238. With 12 hours a time reads "3:09 pm". The box where a time is typed stays in 24 hours until the new time picker replaces it.
239. Spanner column names have no explanation: they are your own. In the other tools, the app's sentence is chosen by the name of the field.
240. Rows are copied as CSV with the column names, also where the plan did not say: the lists of every tool. A list of one column copies the bare value. Spanner keeps "Copy the row as text" (tabs) in its menu. The CSV guard now leaves a number below zero as it is.
241. The first complete JSON in a text of a log line is opened out in the JSON tab, and laid out in the box with all of a text. Copy gives the text as it was. Lists of plain values such as "[1]" are left alone. What was read out of a text has no search actions.
243. (Step 6) What could not be read is one line, and each place and permission is in "Details". A reason that is not a permission is said in the line only when it is the one reason for everything.
244. (Step 6) The message for an admin leaves out places that were refused for another reason than a permission.
245. (Step 6) The shared pieces are used by IAM. The other tools have no warning that names several places: their failures are about one thing at a time, so they stay as they are.
246. (Step 6) The message for an admin is not yet recorded in Copies: that comes with step 7.
247. (Step 7) Copies keeps at most 200 copies of 256 KB each. Signed links, keys, tokens, addresses with a password and fields named like a password or secret are never written. A secret that looks like ordinary text can not be recognised.
248. (Step 7) "Copies" is always in Cmd+K, so the empty page can be reached; the side bar icon shows only when there are copies.
249. (Step 7) "Clear all" asks first and deletes pinned copies too. Deleting one copy does not ask.
250. (Step 7) A copy leads to its tool and project ("Open Logs"), not to the exact line or file with it marked, as the mock-up showed. That needs a way into each tool.
251. (Step 7) Cmd+C on selected text is kept. "Copy" chosen from the Edit menu with the mouse is not.
252. (Step 7) The message for an admin ("Request") is recorded like any other copy.
253. (Step 8) One "?" stands after a row of tabs, for the tab that is shown. The mock-up had one beside each tab.
254. (Step 8) "Main headings" was read as the tabs of the tools and the lines "Severity" and "Principal". Section headings keep their hover sentences.
255. (Step 8) The example from your own data is one line, "On screen now: …", on fields only.
256. (Step 8) "What is this?" answers to tabs and "?" marks, not to every part of the screen.
257. (Step 8) "Show me" opens the tool. When the tab needs an open table, file or line, it is shown once one is open.
258. (Step 8) On a line of a list the "?" stands at the end, so that Enter still goes to what can be done with the line.
259. (Step 8) Names you may want to change: "Trace" (suggested "Across services"), "Labels" ("Tags added by the program"), "Insert ID" ("Line's own number"), "Resource" ("Where it ran"). Only "Around it" became "Same time".
260. (Step 9) The toolkit has no single setting for the size of controls, so `ui::controls::Fitted` sizes them: `.fitted()` in a bar, `.in_form()` in a dialog. Never `.small()` on a button or field.
261. (Step 9) Comfortable adds 4 pixels to a row or field, Spacious 8. The top bar, the small icons and the text keep their size.
262. (Step 9) Tabs, segmented choices and switches keep their height.
242. The access test "only asks and never changes anything" now counts `testIamPermissions` as a read: the Logs tool sends it, at a moment that varies.
263. (Step 10) The calendar of the time picker is our own grid, so that days can be dragged over and old days noted.
264. (Step 10) Typed words: a time alone such as "13:00" is not accepted, "since" means up to now, and the button says "Show this time".
265. (Step 10) The limit on how many times Tab may be pressed to get round the Logs screen in its test went from 80 to 140, because of the days of the calendar.
266. The copy buttons of an open log line, "This request" included, are now in one ⋯ menu at the right of the tabs. A full value opened in a window offers the same actions as a short one. The "Same time" card is worded more simply.
267. Choices between two or three (segmented) are now 32 high, 36 when Spacious, with more room inside. This replaces 262 for them.
268. (Step 11) Columns are the default view of files, which replaces the earlier rejection of columns. A sort is dropped on going to Columns. A column beside the current one shows its first page only.
269. (Step 11) A folder with an empty name (a name starting with a slash) is shown as "/" in a column.
270. (Review fixes) "Open <tool>" on a copy goes back to the place in the tool, and names the project when it is another one. A pinned copy is deleted only after a question.
271. (Review fixes) The view switch of Storage uses two icons. In Copies, Up and Down choose a card and Enter opens it. A change to an opened copy is kept until the app closes.
272. (Review fixes) Left open on purpose. Logs, review 5: finding 5 (calendar days by keyboard), 6 (a pasted error message is not searched as text by itself, because that would change how the search reads; "Search for this text" does it), 9, 10, 12 to 15. Storage, review 6: findings 6, 7, 8, 10, and 4 is only partly checked (switching from the list to columns). Copies, review 1: finding 7 in part (text typed in the app's own boxes says "Selected text"), 11 (no count in the side bar), 12 (photos of every state).
273. (Review fixes) Some older entries in `scripts/mutants/` for undo, frame, components, foundation, Spanner and Logs no longer match the code and need updating.
274. (Secrets in Copies) Secrets are found by their look and by the names of fields and columns. That is a best effort: a bare password selected as text is still kept. A stricter choice would be never to keep table rows, or to keep nothing until Copies is switched on.
275. (Artifact Registry) Google does not document asking all locations at once, so the app asks for the list of locations and then each location's repositories, a few at a time. A location that fails is named on the page.
276. (Artifact Registry) The repository column is called "Updated", not "Last push": Google only says when the repository changed.
277. (Artifact Registry) Google gives no count or size per image. For Docker they are added up from the list of all images; layers that images share count each time. Other formats show neither.
278. (Artifact Registry) For formats without a certain install command (Maven, apt and others) the panel copies the name of the version and guesses no command.
279. (Scheduler and Tasks) The number of waiting tasks and the oldest one come from Google's preview version of the Tasks API (v2beta3); the stable one does not give them. Everything else uses the stable one.
280. (Build) `CLOUDSDK_CONFIG` was empty in this session, against `docs/RUN.md`. No gcloud command was run; tests and photos use a made-up token.
281. (Artifact Registry) Install commands name your repository (`--registry`, `--index-url`, `GOPROXY`), which the mock-up does not. Without that, npm and pip look in the public registry, where anybody can publish a package with the same name. A side effect for pip, Go and npm packages without a scope: what they depend on must be reachable through the repository too (a virtual repository does that).

284. (Scheduler) "Show secrets" in a task body is new and not in the mock-up. "Copy body" still copies the real body.
285. (Scheduler) A tool with no pages of its own in Cmd+K (this one) lists its own "Task queues" or "Scheduled jobs" first, and then "Switch project".
286. (Scheduler) Shown secrets hide again after 30 seconds.
287. (Lists) In the job and queue lists, Enter in the find box opens the first match.
289. (Welcome) It shows only to somebody new: no settings yet and no project ever opened. People who already use the app don't get it after an update.
290. (Welcome) "Try with sample data" restarts the app with `--sample-data`. It runs the stand-in cloud inside the app, keeps its settings apart in `sample-data/`, and never reads your Google login. So the stand-in (`fakecloud`) now ships inside the app.
291. (Welcome) Version 0.0.1 opens with five steps. Skip leaves from any step but the last, whose button opens the app, and it never comes back.
292. (Reports) A crash leaves a note with the version, the system and the place in the code, never the message, which could hold data. "Report a problem" opens a filled-in GitHub issue in the browser; nothing is sent by the app.
293. (What's new) After an update the notes of the new version show once, from `docs/releases/v<version>.md`. A first start shows none.
294. (Sample data) The stand-in inside the app answers only requests with a random secret of that run, keeps its seed files in a private folder, and its database can open no other file. An automated security review found the gap.
295. (Licence) MIT, copyright "Patrick-web". Notices are in `docs/NOTICES.md`.
296. (Publishing) The history was rewritten to take real names out. The old repository is kept, private, as `gcloud-ui-private`; `gcloud-ui` is new and public. A backup copy is in `../gcloud-ui-backup.git`. Delete both when you are sure.
297. (Signing) A new update key is in `~/.config/gcloud-ui-release/minisign.key`, without a password. Back it up. Without it, installed copies can't be updated.
298. (Signing) `rsign2` 0.6.3 signs releases, because newer signing tools write signatures the app can't read. The same may be true for Tuesday; not checked.
299. (Updates) A release is never marked as a pre-release, although it is an alpha: the app looks for the latest release, which leaves those out.
300. (Updates) Updates have their own section at the bottom of Settings.
301. (Windows) The Windows program is not signed, so Windows warns before the first start. Copied gcloud commands are quoted for Mac and Linux shells only (open problem 12).
302. (Website) The website and README show the Mac app with invented data, taken by `scripts/site-shots.sh`. Downloads link to the latest release page.
303. (Reports) The problem report starts on "Cancel", so one Enter never opens the browser.
304. (Sample data) Switching to it or back restarts the app, so it asks first when something is not saved or still running, as quitting does.
305. (Search) Two or more words from inside a command's name put that command first.
306. (Sample data) It takes the look, the text size and how updates come from your own settings, each time it starts. A change of those made inside sample data is not carried back.

307. (Secret Manager) The Access view shows only roles that let somebody read, add to or manage the secret. A role that could not be read is kept and says "Unknown". The IAM sentence about which domains count as yours is shown there too.
308. (Secret Manager) Destroying in production asks for the name of the secret, not of the project: it names the thing that is lost.
309. (Secret Manager) Return on a version moves the keyboard into it, so R and Cmd+C act at once. The arrows then step through versions. A click needs no move: the keys work from the list too.
310. (Secret Manager) In a narrow window the secrets no longer stand beside: below 72 text widths on Access, below 55 on Versions. The Access table drops "Secret Manager" from role names; the search still finds the full name.
311. (Secret Manager) The review asked for a plainer word than "Outside" on a grant. It stays, because the IAM tool uses the same rule and word, and a second word would read as a second rule.
312. (Secret Manager) Not changed: the column of secrets keeps its set width, so long names are cut there. The whole name shows when pointed at.
313. (All tools) A column that holds the keyboard has a thin ring around it. Without it the Tab key passed through two places that showed nothing.
314. (Secret Manager) Coming back from Access, or from another tool, the keyboard goes to the versions or the open version, not to the search. ⌘Return goes on from the value of a new version. A newly created, empty secret still gets the search, as every page with nothing chosen does.
315. (Secret Manager) The search everywhere names the secret in every action on a version, and offers those only while Secret Manager is on screen. "Who has access to this secret" is now "Access to this secret", so typing "access" finds it before the IAM tool's pages.
316. (Secret Manager) Picking the open secret again in the column of secrets closes the open version.
317. (Secret Manager) Where the middle of an empty page offers to create or add, or nothing could be listed, the button in the header is left out. ⌘N still works.
318. (Secret Manager) Not built: disabling several versions at once, which the second review asked for. It is a new feature, not a fix. A message at the bottom right can still cover the buttons of a version for a few seconds in a small window.
319. (Secret Manager) The column of secrets says "2 locations" instead of cutting the names, and is dropped whole below 60 text widths. The Who column of Access gets more of the room. Still open: after three zoom steps in a small window the secret's name in the header is cut, and at 1000 wide the Access table is tight.
320. In Secret Manager's Access view, Google's own accounts show without `.gserviceaccount.com` (copy, tooltip, search and export keep the whole address), and "Given on" says "Organisation" without its name, so nothing is cut at 1000 wide.
321. A low window shows less of a secret value, so the message after copying leaves Disable and Destroy free.
322. Left open from the third review: choosing several versions at once, a stated order and sorting for the column of secrets, icons on access warnings.
323. (Secret Manager) Passed review 4, every score 4. Also left open: the Disable and Destroy questions do not say that programs reading `latest` will fail; no focus ring on Cancel shows in the question photos; a small window shows the project id during a refresh; the Cmd+K placeholder does not name secrets; offline was never photographed (the script answers "unavailable", which is a server error).
324. (Pub/Sub) ⌘9 opens the tool; Cloud Run has ⌘8.
325. (Pub/Sub) Topics and subscriptions open as tables, not as columns like Storage.
326. (Pub/Sub) The 54 behaviours keep the number ranges of the plan, so the numbers have gaps.
327. (Pub/Sub) Google's dead-letter attributes do not name the first topic. Replay finds it through the subscription they name, only when that subscription's rule sends failed messages to the topic being replayed (anyone who can publish can write those attributes), and refuses when it cannot tell.
328. (Pub/Sub) A message sent again loses the `goog…` and dead-letter attributes.
329. (Pub/Sub) Replay receives the messages again, keeps the picked ones for 10 minutes, and acknowledges each only after Google accepted its copy.
330. (Pub/Sub) The question before a look at messages is asked once in a session, but every time where a look can move messages to dead letters or hold up ordered ones. Replay is off while editing is off.
331. (Pub/Sub) A topic's number of subscriptions counts those of this project. Other projects are asked only for a topic that has none here.
332. (Pub/Sub) The graphs on a subscription always show the last 6 hours.
333. (Pub/Sub) Settings on the two pages have a wider column for their names (`Facts::wide`, also on the Components screen).
355. (BigQuery) Stop while a job is starting, with the answer to the start lost: the app cancels the job by the ID it chose. With an automatic location the app takes the location from the estimate before it sends, so the cancel finds a job in any region (fixed after a security finding: a regional job was shown as stopped while it kept running and billing). "Stopped" for a job that is not found is said only when a location was known; otherwise the app says the job may still be running and offers to cancel again.
356. (Foundation) F068 ("the name of the project leads to where the open tool starts") stays open: the present design does not do it, and `docs/DESIGN.md` does not allow building it back ("The project opens the list of projects"). No test can prove the words as they stand. The tool's name does what they ask (`the_name_of_the_tool_leads_to_where_the_tool_starts`, with its mutant in `scripts/mutants/header.toml`). Should the behaviour be reworded to say "the name of the tool"?
334. (Pub/Sub) ⌘9 was the last free number key, so the shell test "a number without a tool does nothing" now says that ⌘9 opens Pub/Sub. BigQuery, the next tool, has no number key left.
335. (Pub/Sub) The test that reaches the shell with Tab presses it 16 times, not 15, because the rail has one more tool.
336. (Pub/Sub) A subscription of another project is listed on the topic page with its project, and does not open.
346. (BigQuery) The limit for one query is a menu next to the location: 1 GB, 10 GB, 100 GB or 1 TB, for every project, 100 GB at first.
347. (BigQuery) Stop stops only the query of the tab in front. Closing a tab or quitting leaves the job running in Google Cloud; it shows in the history.
348. (BigQuery) One statement runs at a time. With several selected, nothing runs and the reason is said.
349. (BigQuery) Sorting results sorts only the rows held here, and the line above says so. No results are saved on this Mac.
350. (BigQuery) The history filters (text and state) look only at the jobs loaded so far, and the count says how many that is.
351. (BigQuery) The history opens with cmd+Y or its tab. Which of Data and History was shown is not remembered.
352. (BigQuery) Cancelling a job asks first, and in a production project asks for the project name, also for your own job.
353. (BigQuery) Cmd+K reads the first page of tables of up to 50 datasets when it opens, so tables of unopened datasets are found. Listing costs nothing.
354. (BigQuery) The facts of a table and of a job say what they mean when pointed at. Column headers of the history carry the same names and have no explanation of their own. BigQuery has no Learn links: no BigQuery lesson is in the app.

## Review of the release additions

Four rounds (`docs/reviews/release-1.md` to `release-4.md`). Round 4, the last allowed, gave 4 on every score but Safety, which got 3: sample data reset the update and look settings, and it did not ask while a new version was downloading. Those and its three small findings are fixed, with tests. **No independent review has seen these last fixes**, so Safety stays open until one does.

Not checked by any round: the real updater against a published release, the signed Mac app, the Mac menu bar, and Windows and Linux by hand.

## Open problems

- Windows: a secret value saved to a file (`write_private` in `crates/app/src/ui/disk.rs`) gets the rights of its folder; there is no owner-only rule as on macOS and Linux, so in a shared folder others may read it. Fix: create the file with a protected DACL; needs testing on Windows.

Logs, after review 4, the last (`docs/reviews/logging-4.md`). It did not pass: Clarity 3, Keyboard 3, Look 3; the other four 4. Its three worst findings were fixed afterwards, with tests, and not reviewed again (decision 234).

- Wrap: text runs under the open line at 1000x700, and one-line rows are as tall as the others (216, 233).
- Enlarged text at 1000x700 with a line open hides the list (233).
- View > Filters was reported as doing nothing at 1000x700 with a line open. Decision 231 changed this and has a test; check it in the app.
- "The lines are from the search before it" can show with no lines on screen.
- After a field's menu the focus ring goes and Tab leaves the open line.
- Logs opens with the search box focused, so E is typed as text.
- With a severity filter, "All 36" reads like the total.
- "Around it" at 1000x700 can put the chosen line on the bottom edge.
- Cmd+K lists other tools before the actions of Logs.


- Logging, JSON tab: a value longer than the panel is cut at its edge (a long message, for example). The whole text is on the Fields tab and in "Copy JSON". To settle with wrapping in step 7.

None of them loses data:

1. At 1000x700 with the text at 150%, a query tab with unsaved changes has little room: its name and "not saved" are cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.
3. While a preview covers the list, Tab doesn't start inside it but at the tools on the left, and nothing shows that the preview has the keyboard (part of finding 1 of `storage-5.md`).
4. For a quarter of a second after a dialog closes, the toolkit still catches clicks in the whole window. This was so before the new messages, too.
5. Two breaks in `scripts/mutants/spanner.toml` are no longer noticed by their tests, so the tests need another look: `None => this.focus_tool(window, cx)` in `shell/view.rs` (probably because a second way brings the shortcuts back now), and the smaller heights of a low window in `query_doc.rs`. A third one, `to_picker.update(cx, |v, cx| v.pick_database(window, cx)).ok();` (there and in `frame.toml`), names a line that is no longer in the code and has to be pointed at the new one. The drop, cancel, close and quit questions have tests but no photos yet.
6. On a very busy Mac (load above 20, seen on 27 December) `a_change_does_not_run_by_itself_after_signing_in` can fail, because the stand-in for gcloud needs more than 10 seconds to start, and so can the two tests with a hundred thousand rows. Alone they passed every time (6 of 6 and 3 of 3). The last full run of all tests had only the two speed tests failing. No limit was raised.
7. Solved on 28 December: `the_palette_offers_sign_in_when_the_session_expired` failed now and then. Signing in did stand first in the palette; the test also counted the lines of the page behind it. It now looks inside the palette only.
8. The export of query results in Spanner does not yet put an apostrophe before a formula sign that follows a semicolon, a tab or a line break inside a cell, as IAM does now (decision 122). See `cell` in `crates/core/src/iam/file.rs` and `crates/core/src/spanner/export.rs`.
9. IAM did not pass review round 4 (States 3), so `scripts/check.sh` keeps failing for it. What was found is fixed, but nobody independent has checked that.
10. Solved on 29 December: the warning on the page of an account named each thing and took up to five lines. It is one line with "Details" now.
282. (Palette) With nothing typed it now shows up to 100 rows, not 60. With Artifact Registry open, 60 cut the last projects off the list.
283. (Scheduler) Google gives only a status code for the last run of a job, not the HTTP line or how long it took as the mock-up shows. The app says "Succeeded" or "Failed: <name of the status>".
284. (Tables) A cell of the shared table can now have a quiet second line, used for the description of a job, its cron line and the target of a task.
11. The app does not yet read the "Reduce motion" setting of the Mac. The animations obey the switch inside the toolkit, but nothing sets it, so they always move.
12. The `gcloud` commands that the app offers to copy are quoted for a POSIX shell. On Windows a name with a quote in it is not quoted correctly for PowerShell or cmd.
290. (Secret Manager) Built before Cloud Run, with the defaults of section 11 of the plan: a value shows for 30 seconds and stays on the clipboard for 45; a whole secret can't be deleted; secrets can be created; production does not ask before each reveal.
291. (Secret Manager) Its key is ⌘7. It opens in columns (asked for on 1 January 2027), with the list one click away. The Access view stands beside the secrets column, over the room of the other two.
292. (Secret Manager) The clipboard is also emptied of a copied value when the app quits, and Copies keeps only a fingerprint of what it must refuse.
293. (Secret Manager) "Copy value" without revealing reads the value, puts it on the clipboard and keeps nothing in the app.
294. (Secret Manager) A value that is not text is saved to a file you pick, readable only by your account.
295. (Secret Manager) A long value scrolls in a box of fixed height. R reveals and ⌘C copies; while the keyboard is in the search field R types a letter.
296. (Secret Manager) Leaving the version, the page, the tool, the project or closing the window drops a shown value. Esc first hides it, then closes the panel.
297. Disable, enable and destroy are buttons under the value. In a read-only project they ask to switch editing on. Only destroy asks for the project name in production. While a change is on its way the buttons are greyed out. An etag refusal is read as "changed in the meantime", and the question comes again with the new facts.

298. (Secret Manager) ⌘N creates a secret on the list and adds a version on an open secret.
299. (Secret Manager) Adding and creating are two dialogs: the form, then a question that says what will happen. The typed value is dropped when the dialog closes. A complaint under a field goes away when you type.
300. (Secret Manager) Locations are one field, separated by commas or spaces; empty means Google chooses.
301. (Secret Manager) The bar above a table has a new place for the page's main button, after Export. Other tools leave it empty.
302. (Secret Manager) The list has 51 behaviours, numbered V001 to V076 with gaps, as the plan numbers them.
303. (Secret Manager) The piece that shows a value for a while is not on the Components screen.
304. (Secret Manager) The stand-in cloud gives pages of 250. A button that can't be used for a version shows a crossed circle. A linked cell in a narrow column shows the end of the name.
305. (Secret Manager) The shell's Tab test now allows more stops, for the new tool in the sidebar.
306. (Cloud Run) The shell's Tab test allows one more stop again, for Cloud Run in the sidebar. "Never ran" is shown with a dash icon.
307. (Header) One line, as picked on Bridge: project / tool / page / item, search and the safety signs at the right, the icon rail as before. An earlier design with a second path row was dropped before it was committed.
308. (Header) The project has no arrows. A click on it opens the list of projects; before, it led to where the tool starts, which the tool's name does now.
309. (Header) A path too long for the bar folds its first steps into "…" before a name is cut. A step in the menu has a second line, "Switch …", where it has others of its kind.
310. (Header) The production mark in the bar reads "Prod" with a warning sign, and is still called "Production project". Lists and dialogs keep "PRODUCTION".
311. (Header) The page header has no gray of its own in any tool: it has the colour of the page and the line under it.
312. (All tools) Loading is a spinner in the middle, not placeholder rows; empty states have an icon. Both picked on mock-ups.
313. (All tools) A load is said to take long after 30 seconds, not 10.
314. (Columns) Only the first column lost its second line. A paused queue or a failed job is still marked in the list view and on its page.
315. (Spanner) The page of a database lost its title strip (the user asked). Retention and drop protection still show in the list of databases on the instance page; the day it was made shows nowhere. The instance page keeps its strip.
316. (All tools) No page repeats the name that the path already says. Buckets, secrets, queues, repositories and the other lists say their count below the list; the page of an instance says its region, size and state there. The shared named header is gone, with its component test.
337. (Pub/Sub) Peek is ⌘Enter: ⌘P already has another use.
338. (Pub/Sub) What is copied out of a message (ordering key, text, a whole line, the Copy button) is never kept in Copies.
339. (Pub/Sub) Exporting the messages writes the ID, the time, the size and the delivery count, never what they hold.
340. (Pub/Sub) Cancel closes the publish form and keeps what was typed; a published message empties it.
341. (Pub/Sub) The width of the message panel is not remembered.
342. (Pub/Sub) Dead letters are ticked with a box or the space key. One send goes to one topic; a message whose topic can't be told is left out and the reason is said.
343. (Pub/Sub) After "Send again" the received messages are cleared, because some of them are gone. Peek shows what is left.
344. (Pub/Sub) "Send again" names the subscriptions of every project, asked when the question opens. The publish question names only those of this project.
345. (Pub/Sub) The limit of 100 messages for one send is proven by a test of the client: a look receives at most 10, so the screen can't reach it.

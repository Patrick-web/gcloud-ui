# Handover

## TL;DR

- The app now has two more tools, Pub/Sub (messages) and BigQuery (data and queries). Both are built, tested and pushed.
- Several tools still wait for a second pair of eyes. The user decided on 2 January 2027 that these independent reviews wait until the tools are built.
- Nothing has been tried against real Google Cloud, only against a stand-in on this Mac.
- For you: look at the BigQuery sketch (`docs/prototypes/bigquery.html`), the new choices in `docs/PROGRESS.md`, and the checks with a real login (`docs/VERIFY_WITH_REAL_GCP.md`).
- The next agent starts with `AGENTS.md`, then this page.

## Waiting for independent review

Not to be started now: the user decided on 2 January 2027 that reviews wait until the tools are built.

- **Never reviewed:** Pub/Sub, BigQuery, the five ideas from Supabase (messages deck, Restore, path, palette, schema picture), and the written lessons.
- **Fixed after a review that did not pass, no reviewer has seen the fixes:** Cloud Run (`run-4.md`), IAM (`iam-5.md`), Foundation (`foundation-5.md`), Spanner (`spanner-6.md`), Logs (`logging-7.md`), Learn (`learn-6.md`), Copies (`copies-1.md`), Cloud Storage (`storage-6.md`). What is left open of each is in the review and in `docs/PROGRESS.md`.

## Where things are, in more words

- The whole interface has a new look, after the design of Supabase, in four colour themes, light and dark. It is built from shared pieces that are all on one screen of the app: press Cmd+K and type "Components".
- Everything the app could do before, it still does. The app shell, Spanner and Cloud Storage passed their independent reviews in the old look. In the new look, Cloud Storage passed its last review. The app shell and Spanner each had one score just below the pass mark. The causes are fixed and tested since, but no reviewer has looked again.
- IAM is new: who has access and where it comes from, service accounts with their keys, and who changed what. It only reads. Its fourth and last review did not pass, by one score of seven. What it found is fixed since, but nobody independent has seen those fixes.
- Cloud Storage does everything with files: finding, looking, downloading, uploading, copying, moving, deleting, links, older versions and bringing deleted files back, and it shows and changes the settings of a bucket. Every listed behaviour is proven.
- Five ideas from Supabase that the user chose are built: messages that form a deck, Restore after a delete, a path where every name can be opened and switched, a palette with second pages, and a picture of the schema. Nobody has reviewed them yet.
- Pub/Sub is new: topics, subscriptions, looking at messages, publishing and sending dead letters again.
- BigQuery is new, read only: tables, a query editor with a cost estimate and a limit, results, export and job history. Fixed on 2 January 2027 (decision 355): with an automatic location, Stop after a lost answer could say "stopped" while a regional job kept running and billing.
- Logs is new and all its features are built: the list, search, time and chart, one line in a side panel, following new lines, copying and export, columns and keys, and clear messages when something cannot be read. It only reads. Every listed behaviour is proven. Its independent reviews did not pass (see above).
- Artifact Registry is new: repositories, packages, versions and the commands to pull or install them. It only reads. It passed its fourth review.
- Secret Manager is new: secrets and their versions, showing or copying a value, adding, disabling and destroying, and who can read it. Every listed behaviour is proven. It passed its fourth independent review. What the reviews left open is in `docs/reviews/secrets-4.md` and the decisions in `docs/PROGRESS.md`.
- Cloud Scheduler and Cloud Tasks are new: jobs and queues, with run, pause and resume. Editing is off until you switch it on, and production asks for the project name. They passed their third review.
- Cloud Run is new: services and jobs, their revisions, runs, settings, who can call them, and four graphs. It only reads. Every listed behaviour is proven by a test. Its fourth review did not pass by one score (States); what it found is fixed since.
- No agent has tried anything against real Google Cloud, only against a stand-in. The short checks to do with a real login are listed in a separate document.
- Version 0.0.1 is being prepared for release: Mac, Windows and Linux builds, updates, a welcome, sample data and a website. The release itself waits for `scripts/release-secrets.sh` (only you can run it) and then the tag `v0.0.1`: see `docs/releasing.md`.

## Next: the approved plan

`docs/ui-improvements-plan.md` is built, committed on `main` and checked. Logs, Storage and Copies were each reviewed again and none passed: `docs/reviews/logging-5.md`, `storage-6.md` and `copies-1.md`. Their serious findings and most medium ones are fixed and tested since, but no reviewer has seen the fixes. What is left open is decision 272 in `docs/PROGRESS.md`. Commit as you work (the user's decision, 29 December 2026); the repository is now public and checked work is pushed (30 December 2026).

## How to run it

- See the app with made-up data and no login: `zsh scripts/build-drive.sh`, then `python3 scripts/drive.py --socket`.
- Start the real app with your own login: `cargo run --release -p gcloud-ui`. Only you do this, never an agent.
- The icon: open `docs/icon/index.html` in a browser, choose, press "Download SVG", then run `zsh scripts/icon.sh ~/Downloads/gcloud-ui-icon.svg` and build again. `zsh scripts/bundle.sh` makes "GCloud UI.app" in `target/`.
- The full check: `zsh scripts/check.sh`. On 2 January 2027 format, clippy and the release build passed, and it ended with "CHECK FAIL" for review scores and missing reviews, and for two Cloud Run tests (`hundreds_of_revisions_are_all_counted`, `a_service_with_the_sign_in_check_off_is_said_to_be_open`): they run out of their 10 seconds in the full suite and pass when the Cloud Run tests run alone. `only_who_knows_the_secret_is_answered` (fakecloud) and `the_place_in_a_lesson_is_kept` failed once in the full suite and passed alone.

## Where each tool stands

The photos are only on this Mac, not in Git. In a fresh clone, make them with the scripts in `scripts/drive/`.

| Tool | State | Latest review | Photo |
|---|---|---|---|
| Foundation | New look, findings fixed, not reviewed again | `docs/reviews/foundation-5.md`: Clarity 3 before the fixes, the rest 4 or more | `docs/screens/foundation/production-light-1440.png` |
| Spanner | New look, findings fixed, not reviewed again | `docs/reviews/spanner-6.md`: Clarity 3 before the fixes, the rest 4 | `docs/screens/spanner/query-result-light-1440.png` |
| IAM | All parts built, last findings fixed, not reviewed again | `docs/reviews/iam-4.md`: States 3 before the fixes, the rest 4 or 5 | `docs/screens/iam/access-light-1440.png` |
| Logs | All features built and proven, review round 3 is next | `docs/reviews/logging-2.md`: Keyboard 3, Look 3 before the fixes | `docs/screens/logging/` |
| Artifact Registry | New, passed; small findings open | `docs/reviews/registry-4.md`: 4 or more | `docs/screens/registry/` |
| Scheduler and Tasks | New, passed; its medium findings fixed since | `docs/reviews/scheduler-3.md`: 4 everywhere | `docs/screens/scheduler/` |
| Pub/Sub | New, not reviewed | none yet | `docs/screens/pubsub/` |
| BigQuery | New, not reviewed | none yet | `docs/screens/bigquery/` |
| Secret Manager | New, passed | `docs/reviews/secrets-4.md`: 4 everywhere | `docs/screens/secrets/` |
| Cloud Run | New, last findings fixed, not reviewed again | `docs/reviews/run-4.md`: States 3 before the fixes, the rest 4 | `docs/screens/run/` |
| Cloud Storage | New look, passed, small findings fixed since | `docs/reviews/storage-5.md`: 4 everywhere | `docs/screens/storage/toolbar-light-1440.png` |

The fixes were made after those reviews. Tests and breaks cover them, and all new photos were looked at, but no reviewer has seen the fixes. The rule was four rounds, so there is no further one, and the full check therefore still ends with "CHECK FAIL" for the three old scores. `docs/PROGRESS.md` has the next steps in order. Its rules are in `docs/DESIGN.md`, and the work is on the branch `supabase-style`, which was never pushed.

## What to build next

BigQuery is built (2 January 2027) from `docs/tools/bigquery-plan.md`, with its design in `docs/tools/bigquery.md` and behaviours Q001 to Q073. Not reviewed.

Secret Manager is built (1 January 2027), in columns, with its design in `docs/tools/secrets.md` and behaviours V001 to V080. It passed its fourth review. The checks with a real login are in `docs/VERIFY_WITH_REAL_GCP.md`.

Cloud Run is built (1 January 2027) from `docs/tools/cloudrun-plan.md`, read only, with behaviours R001 to R085 recorded. Four reviews ran, see above.

Pub/Sub is built (2 January 2027) from `docs/tools/pubsub-plan.md`, with its design in `docs/tools/pubsub.md` and behaviours P001 to P070. Not reviewed.

Finish Logs (stage 2 in `docs/BRIEF.md`). The design is `docs/tools/logging.md`, the behaviours are L001 to L075.

1. Step 9 of 9 is done: four reviews, none passed. No fifth round. What is open is under "Open problems" in `docs/PROGRESS.md`, and in decisions 216, 228 and 233. Its three worst findings were fixed afterwards (decision 234), and everything is committed.

The user decided on one review at the end of the whole tool (decision 162), one full step at a time (decision 166), and to commit as the work goes on. After each group run only the touched tests, and the full suite at the end of a step.

The reviews of the newest parts of the other tools are still postponed by the user. `docs/PROGRESS.md` says which part belongs to which tool.

Small things seen in Logs and not fixed:

- After stopping and starting Live, the "Other time" button shows "Last hour".
- After stopping a re-read that had every line, the chart says "Not read yet before" the start of the time range.
- Times under the chart bars drop the seconds for ranges of hours.
- A note can cover the menu button of a field in the panel.
- `scripts/mutants/iam.toml` has not been run in full since the stand-in changed how IAM answers `testIamPermissions`.

## Known small problems

1. At 1000x700 with the text at 150%, the name of a query tab with unsaved changes is cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.
3. While a preview covers the list of files, Tab starts at the tools on the left instead of inside the preview.

## For the user

- Decisions to check are in `docs/PROGRESS.md`.
- The checks with a real login are in `docs/VERIFY_WITH_REAL_GCP.md`.
- During one review, up to two browser tabs may have opened (help for installing gcloud, and the console for an invented project). The reviews may also have replaced what was on your clipboard.
- **The rule "never call real Google Cloud" was broken twice.** During the third review of Cloud Storage, a helper script of the reviewer sent two upload requests to the real `storage.googleapis.com`. They held an invented bucket and file name, a dummy token and a few made-up characters, and no login of yours. Google answered "not found" both times and stored nothing. The cause was that the stand-in handed out real Google upload addresses. It now hands out only addresses on this Mac, and a test checks that.

## Every behaviour that is not passing

Written by `python3 scripts/handover.py`. Run it again after recording proof.

<!-- open -->

### Foundation: 81 of 82 recorded as passing

- F068 The name of the project leads to where the open tool starts, and Enter leads back

### Spanner: 151 of 151 recorded as passing

Nothing open.

### Cloud Storage: 156 of 156 recorded as passing

Nothing open.

### IAM: 90 of 90 recorded as passing

Nothing open.

### Logging: 84 of 84 recorded as passing

Nothing open.

### Copies: 10 of 10 recorded as passing

Nothing open.

### Cards: 8 of 8 recorded as passing

Nothing open.

### Shell: 1 of 1 recorded as passing

Nothing open.

### Artifact Registry: 24 of 24 recorded as passing

Nothing open.

### Scheduler and Tasks: 31 of 31 recorded as passing

Nothing open.

### Learn: 18 of 36 recorded as passing

- L001 The course list names the course and its one lesson, and says where you are in it
- L002 A lesson opens on step 1 of 6 and shows the progress
- L003 Next and Back move one step, and the first step has no way back
- L004 The right and left arrows move between steps, and the right arrow waits when Next does
- L005 Step 2 keeps Next off until one of the three guesses is picked, and every guess is answered
- L006 Step 5 goes on only with the smallest role that works, and each other role says why not
- L007 A wrong pick can be changed as often as you like
- L008 The last step answers who, can do what, on which thing, as a table, and Start again returns to step 1
- L014 The picture says in words what it shows, for each step
- L016 The course list has a second course about Spanner, with its own place
- L017 A step of the Spanner lesson is seen one move at a time, with a bubble naming who says it
- L018 A question's answer shows after its moves have been seen
- L019 A guess that misses is not marked as a fault, and what nobody says stands above the picture
- L020 With two zones off, Next waits for the right answer
- L021 The picture says in words what is on it, also which zone is off
- L022 A move can be played again by button or the R key
- L023 The last step is a table, and each lesson remembers its own place
- L024 No speech bubble covers a piece of its picture

### Secret Manager: 55 of 55 recorded as passing

Nothing open.

### Cloud Run: 49 of 49 recorded as passing

Nothing open.

### Pub/Sub: 54 of 54 recorded as passing

Nothing open.

### BigQuery: 47 of 47 recorded as passing

Nothing open.

<!-- /open -->

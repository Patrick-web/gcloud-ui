# Handover

## TL;DR

- The app shell and the Spanner tool are finished and passed their independent reviews.
- Cloud Storage is about half done: finding, looking at, downloading and uploading files work. Copying, moving, renaming, deleting, links, older versions and bucket settings are not built yet.
- Nothing was ever tried against real Google Cloud, only against a stand-in. The short checks to do with a real login are listed in a separate document.
- The next agent starts with `AGENTS.md`, then this page.

## How to run it

- See the app with made-up data and no login: `zsh scripts/build-drive.sh`, then `python3 scripts/drive.py --socket`.
- Start the real app with your own login: `cargo run --release -p gcloud-ui`. Only you do this, never an agent.
- The full check: `zsh scripts/check.sh`. It ends in CHECK FAIL until Cloud Storage is finished and reviewed.

## Where each tool stands

| Tool | State | Latest review | Photo |
|---|---|---|---|
| Foundation | Finished | `docs/reviews/foundation-3.md`, all seven scores 4 | `docs/screens/foundation/` |
| Spanner | Finished | `docs/reviews/spanner-4.md`, all seven scores 4 | `docs/screens/spanner/` |
| Cloud Storage | Step 4 of 7, building | none yet | `docs/screens/storage/toolbar-light-1440.png` |

## Next steps for Cloud Storage, in order

The design is `docs/tools/storage.md`. The keys below are already bound in `actions.rs`, but the ones for the parts that are not built do nothing yet.

Done: 1 (copy, move, rename, delete, class), 2 (metadata) and 3 (links and public marks). C071 stays open until every changing action exists.

### 4. Versions and deleted files (C084 to C087)

### 5. Bucket settings and access (C088 to C095), and the size of a folder (C096)

### 6. The rest of the open list
Several of these are partly done; the missing proof is what is left:

- C023: resizing a column has no test. Copying rows has one.
- C039: check that the panel offers Download and another app, and record it.
- C053: the test has no proof of the upload's progress.
- C072: proven for another tool, not yet for another folder or project.
- C074: the time left and clearing are tested, not that the strip shows the speed.
- When the list of buckets fails, the middle still says "Choose a bucket". It should offer to open one by its address.

### 7. Look, review, close
Take the older browse photos again, because the tool rail and the toolbar changed. Fill `scripts/mutants/storage.toml`. Then review rounds by fresh agents, fix, and close.

### 8. The whole app
A session on consistency between the tools: remove duplication, compare photos side by side, fix drift. Take the foundation and Spanner photos again, since the rail now shows two tools. Add to `docs/VERIFY_WITH_REAL_GCP.md` what only the real service can prove: search in subfolders, listing deleted files, `signBlob`, `rewrite`, stopping an upload, and buckets that charge the reader.

## Known small problems

1. At 1000x700 with the text at 150%, the name of a query tab with unsaved changes is cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.
3. Under heavy load `a_transaction_that_could_not_be_released_is_released_after_signing_in` failed once: a click on Commit had no effect within 10 seconds. The cause is not proven.

## For the user

- Decisions to check are in `docs/PROGRESS.md`.
- The checks with a real login are in `docs/VERIFY_WITH_REAL_GCP.md`.
- During one review, up to two browser tabs may have opened (help for installing gcloud, and the console for an invented project). The reviews may also have replaced what was on your clipboard.

## Every behaviour that is not passing

Written by `python3 scripts/handover.py`. Run it again after recording proof.

<!-- open -->

### Foundation: 46 of 46 recorded as passing

Nothing open.

### Spanner: 135 of 135 recorded as passing

Nothing open.

### Cloud Storage: 80 of 105 recorded as passing

- C023 Columns can be resized, and rows copied as text
- C039 A file that is not shown says what it is and offers Download and another app
- C053 Files and folders are uploaded with progress, keeping their folders
- C071 Every action that changes something needs editing to be on, and says so
- C072 Transfers go on while another folder, project or tool is on screen
- C074 The strip shows speed or count and the time left, and finished jobs can be cleared
- C084 Every version of a file is listed with date and size, and the live one is marked
- C085 An older version can be previewed, downloaded and restored
- C086 A version can be deleted for good, after a question that says so
- C087 Deleted files of a folder can be shown and restored
- C088 The settings of a bucket are shown in words, with units
- C089 Lifecycle rules are written as sentences
- C090 Versioning can be switched on and off, after a question with the consequence
- C091 The default class, soft delete time, public access prevention and labels can be edited, with old and new shown
- C092 A lifecycle rule can be added and removed, after a question that says what it will delete
- C093 Settings that changed meanwhile are not overwritten
- C094 Access lists who has which role, grouped by role, and marks public access
- C095 Missing permission for settings, access or versions is told in that place only
- C096 The size of a folder can be counted, with progress
- C097 Cmd+K finds every bucket, recent folders and every action of this screen
- C098 Every action can be reached with the keyboard, and focus is always visible
- C099 Every action on a row is in its menu, by mouse and by key
- C102 The console link opens the same bucket, folder or file
- C103 Everything fits at 1000x700 and with large text
- C104 Long names are shortened in the middle, so that the end can be read, and shown in full in the details

<!-- /open -->

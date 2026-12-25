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

### 1. The question before copy, move, rename and delete (C060 to C069, C071, C078)

A new file `crates/app/src/tools/storage/ask.rs`, one dialog for all of them. The design that was chosen:

- It counts everything first, folders included, with progress ("1,204 files, 3.2 GB"). The action stays off until the count is done. A failed count says why and offers Try again.
- **Only what was counted is changed.** A file that arrives later stays.
- Delete says whether the files can come back (`words::after_delete`, load the bucket's details first when they are unknown) and warns about held files (`words::held`). In a production project the name must be typed: the file's name for one, the bucket's name for several.
- Copy and move take a `gs://` address, with a list of buckets. An address that ends in "/" is a folder to put things in; otherwise it is the new name of a single file. Refuse the same place, and a folder into itself.
- Rename takes a name without a slash. For a folder it replaces the prefix.
- Put the mapping from old to new names in a pure function `aims(kind, objects, picked, base, to)` and test it alone.
- Move is copy, then delete with a condition on the generation, so a file that changed in between is kept.
- Changing the storage class rewrites a file onto itself. Add a field to `Target` (`over: Option<u64>`) that sends `ifGenerationMatch=<generation>` in `rewrite`, in `crates/gcp/src/storage/mod.rs`, so that a newer version is never overwritten. The question shows `words::class_costs`.
- Reuse `transfers.rs`: new entries in `jobs::Verb`, and a flag in `Order` for replacing.
- Every deed is offered in the menu of a row, in Cmd+K and by key, asks for editing to be switched on, and never applies to deleted files.

### 2. Metadata (C075 to C077)
Edit the fields with old and new shown first. Save with a condition on the metageneration; when it changed meanwhile, show the new values and overwrite nothing.

### 3. Links and public marks (C079 to C083)
Signed links through `signBlob`, one hour by default, never stored or logged. A missing permission names the permission and the account.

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
3. The Spanner test `a_corrected_list_asks_before_it_repeats_a_change` failed once under heavy load (it waited 10 seconds for "2 rows in Orders"), then passed ten times alone and in the next full check. The cause is not proven: either the busy machine, or a run that is asked for while the one before it is still ending gets lost. If it fails again, look for the second.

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

### Cloud Storage: 61 of 105 recorded as passing

- C023 Columns can be resized, and rows copied as text
- C039 A file that is not shown says what it is and offers Download and another app
- C053 Files and folders are uploaded with progress, keeping their folders
- C060 Files and folders can be copied to another folder or bucket
- C061 Copying to the same place asks for another name
- C062 A large copy that needs several steps shows its progress
- C063 A move removes a file only after its copy is complete
- C064 A move keeps a file that changed after it was copied
- C065 A file and a folder can be renamed
- C066 Deleting counts the files and their size first, folders included
- C067 Deleting says whether the files can come back, from versioning and soft delete
- C068 In a production project the name has to be typed before a delete
- C069 Only what was counted is deleted; a file that arrived later stays
- C071 Every action that changes something needs editing to be on, and says so
- C072 Transfers go on while another folder, project or tool is on screen
- C074 The strip shows speed or count and the time left, and finished jobs can be cleared
- C075 Metadata can be edited: type, caching, disposition, encoding, language and own fields
- C076 Saving metadata shows old and new values first
- C077 Metadata that changed meanwhile is not overwritten, and the new values are shown
- C078 The storage class of a file can be changed, with what that means for its price
- C079 A signed link is made for a chosen time and service account, and copied
- C080 A signed link shows until when it works, and is not written to the settings or the log
- C081 When signing is not allowed, the missing permission and the account are named
- C082 A public file or bucket is marked
- C083 The gs:// address and the public address can be copied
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

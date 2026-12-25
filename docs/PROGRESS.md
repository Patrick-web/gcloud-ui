# Progress

**Now:** stage 1, Cloud Storage, step 4 "Build test-first".

**Just finished:** copy, move, rename, delete and storage class (`ask.rs`), editing metadata (`edit.rs`), signed links and the public mark (`link.rs`, `details.rs`). All committed, with all app tests and the lint passing.

**Next action:** step 4 of "Next steps for Cloud Storage" in `docs/HANDOVER.md`: older versions and deleted files.

`scripts/check.sh` ends in CHECK FAIL until Cloud Storage is finished.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3, F027 waits for Cloud Storage |
| spanner | closed, review passed in round 4 |
| storage | 4 of 7 |

## Decisions for the user to check

1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.
5. After signing in again, a query that only reads runs again by itself. A change never does: you run it yourself.
6. An open transaction does not stop you from opening another project. The title bar then says "Not saved" and leads back to it.
7. A signed link works for one hour unless another time is chosen, and is signed by the first service account of the project unless another is chosen.
8. The public address of a file can be copied also when the file is not public. The app then says that it opens only for people with access.

## Open problems

Small leftovers of Spanner's last review, none of them loses data:

1. At 1000x700 with the text at 150%, a tab with unsaved changes has little room: its name and "not saved" are cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.
3. Under heavy load `a_transaction_that_could_not_be_released_is_released_after_signing_in` failed once: a click on Commit had no effect within 10 seconds. It passed in every other run. The cause is not proven.

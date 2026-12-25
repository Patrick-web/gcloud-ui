# Progress

**Now:** stage 1, Cloud Storage, step 4 "Build test-first".

**Just finished:** the client with its file jobs, the stand-in data, browsing and searching, the details panel with every preview, and transfers (download, upload, dropping files, the strip, the question on quitting). All committed, with all app tests and the lint passing.

**Next action:** step 1 of "Next steps for Cloud Storage" in `docs/HANDOVER.md`: the question before copy, move, rename and delete (`ask.rs`).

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

## Open problems

Small leftovers of Spanner's last review, none of them loses data:

1. At 1000x700 with the text at 150%, a tab with unsaved changes has little room: its name and "not saved" are cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.
3. The Spanner test `a_corrected_list_asks_before_it_repeats_a_change` failed once under heavy load (it waited 10 seconds for "2 rows in Orders"), then passed ten times alone and in the next full check. The cause is not proven: either the busy machine, or a run that is asked for while the one before it is still ending gets lost. If it fails again, look for the second.

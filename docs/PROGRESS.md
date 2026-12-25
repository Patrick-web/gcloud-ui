# Progress

**Now:** stage 1, Cloud Storage, step 4 "Build test-first".

**Just finished:** the client with its file jobs, the stand-in data, browsing and searching, the details panel with every preview, and transfers (download, upload, dropping files, the strip, the question on quitting). The transfers are written but NOT committed yet: the last full test and lint run was stopped halfway.

**Next action:** run all app tests and the lint, take the transfer photos again (`scripts/drive/storage-transfers.txt`; reasons of a failure wrap now), record the evidence for C024, C025, C039, C046 to C059, C072 to C074, and commit. Then the question before copy, move, rename and delete (a new file `ask.rs`: counts first, checks the target, asks for the name in production; changing a storage class needs a condition on the generation in `rewrite`), then metadata, links, versions and bucket settings. The plan is `docs/tools/storage.md`.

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

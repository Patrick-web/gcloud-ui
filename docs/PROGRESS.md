# Progress

**Now:** stage 1, Cloud Storage, step 6 "Get an independent review".

**Just finished:** the size of a folder (`size.rs`), the last open behaviours of Cloud Storage, and a fault in Cmd+K: opened while the login was still being checked, it never listed databases and buckets. All photos are taken again.

**Next action:** review round 1 of Cloud Storage by a fresh agent, into `docs/reviews/storage-1.md`.

`scripts/check.sh` ends in CHECK FAIL until Cloud Storage is finished.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3, F027 waits for Cloud Storage |
| spanner | closed, review passed in round 4 |
| storage | 6 of 7, review round 1 is next |

## Decisions for the user to check

1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.
5. After signing in again, a query that only reads runs again by itself. A change never does: you run it yourself.
6. An open transaction does not stop you from opening another project. The title bar then says "Not saved" and leads back to it.
7. A signed link works for one hour unless another time is chosen, and is signed by the first service account of the project unless another is chosen.
8. The public address of a file can be copied also when the file is not public. The app then says that it opens only for people with access.
9. Restoring an older version never overwrites a live file that changed after you were asked: it stops and says so.
10. In a folder with more than 5,000 versions below it, the list of deleted files says that folders "may hold deleted files", because looking into all of them would take too long.
11. A new lifecycle rule first counts what it would delete or move now, in at most 20,000 files. Rules that delete need the bucket's name typed in a production project.
12. The Access page shows the roles given on the bucket itself. Roles given on the whole project are only mentioned, not listed.

## Open problems

Small leftovers of Spanner's last review, none of them loses data:

1. At 1000x700 with the text at 150%, a tab with unsaved changes has little room: its name and "not saved" are cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.
3. Under heavy load `a_transaction_that_could_not_be_released_is_released_after_signing_in` failed once: a click on Commit had no effect within 10 seconds. It passed in every other run. The cause is not proven; 250 more runs under load did not show it again.

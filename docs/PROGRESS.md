# Progress

**Now:** stage 1, Cloud Storage, step 6 "Get an independent review".

**Just finished:** review round 2 of Cloud Storage (`docs/reviews/storage-2.md`): States 3, Safety 3, everything else 4. All 14 findings are answered in code, each with a test and a break that the test notices.

**Next action:** review round 3 of Cloud Storage by a fresh agent, into `docs/reviews/storage-3.md`. After that the consistency session over the whole app, which also brings 10 outdated breaks in `scripts/mutants/foundation.toml` and `spanner.toml` up to date.

`scripts/check.sh` ends in CHECK FAIL until Cloud Storage is finished.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3, F027 waits for Cloud Storage |
| spanner | closed, review passed in round 4 |
| storage | 6 of 7, review round 3 is next |

## Decisions for the user to check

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
13. After "Switch editing on" the app goes on with the action you asked for. A delete or an overwrite still has its own question.
14. Replacing a file in a bucket always asks first. Replacing a file in your Downloads folder does not: the strip names the file and you press Replace.
15. In production you type the name of the folder you delete, not of its bucket. For several rows at once it is the folder they are in.
16. After a delete the next row is selected, so that you can go on with the keyboard. Nothing happens to it without a new question.
17. Making a project read-only while a change is still running asks whether to stop it, starting on "Stop it". "Let it finish" is there too, because stopping half way can be worse.
18. Replacing and restoring only take the file that the question showed. If it changed meanwhile, it is left alone and you are asked again.
19. Trying a failed delete again asks no second question, unless the project was read-only in between.

## Open problems

Small leftovers of Spanner's last review, none of them loses data:

1. At 1000x700 with the text at 150%, a tab with unsaved changes has little room: its name and "not saved" are cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.
3. Under heavy load `a_transaction_that_could_not_be_released_is_released_after_signing_in` failed once: a click on Commit had no effect within 10 seconds. It passed in every other run. The cause is not proven; 250 more runs under load did not show it again.

# Progress

**Now:** stage 1, Cloud Storage passed its review. Next is the consistency session over the whole app.

**Just finished:** review round 3 of Cloud Storage (`docs/reviews/storage-3.md`): every score 4. Its seven findings are fixed too, each with a test and a break that the test notices. The stand-in no longer hands out real Google addresses.

**Next action:** compare the two tools side by side, fix what drifted, take the foundation and Spanner photos again, then run `scripts/check.sh`.

`scripts/check.sh` ends in CHECK FAIL until Cloud Storage is finished.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3, F027 waits for Cloud Storage |
| spanner | closed, review passed in round 4 |
| storage | 7 of 7, review passed in round 3 |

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
13. After "Switch editing on" the app goes on with the action you asked for. A delete or an overwrite still has its own question. Commit in Spanner is the exception: you press it once more, because often no question would follow.
14. Replacing a file in a bucket always asks first. Replacing a file in your Downloads folder does not: the strip names the file and you press Replace.
15. In production you type the name of the folder you delete, not of its bucket. For several rows at once it is the folder they are in.
16. After a delete the next row is selected, so that you can go on with the keyboard. Nothing happens to it without a new question.
17. Making a project read-only while a change is still running asks whether to stop it, starting on "Stop it". The change waits while the question is open, and closing the question means "Stop it". "Let it finish" is there too, because stopping half way can be worse.
18. Replacing and restoring only take the file that the question showed. If it changed meanwhile, it is left alone and you are asked again.
19. Trying a failed delete again asks no second question, unless the project was read-only in between.
20. Copying, moving or renaming a folder to a name that a folder has already is allowed, after a warning and a second press. If the app can't find out whether the folder exists, it goes on without the warning; files are still never replaced without a question.
21. Cmd+Shift+R restores the selected deleted files.

## Open problems

Small leftovers of Spanner's last review, none of them loses data:

1. At 1000x700 with the text at 150%, a tab with unsaved changes has little room: its name and "not saved" are cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.

# Cloud Storage, review 2

## TL;DR

- Both serious problems of round 1 are fixed: with editing off, the buttons in the strip change nothing, and replacing a file for good now asks for its name.
- **The tool does not pass yet: safety and states score 3.** I found no serious problem, but four medium ones about safety and two about failures half way.
- Switching to "Read-only" does not stop a delete or a move that is already running, and nothing says so. One of them went on to its end.
- "Replace" can wipe out a newer file that somebody else saved while the question was open. Some failures say that a file no longer exists while it is still there.
- Of the 17 findings of round 1, 16 no longer happen. One is only half solved: some search results still look the same.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Read logs, tables and pictures in place, uploaded with clashes, moved and deleted folders, restored a version, made a link, added a lifecycle rule with its count. Held back by search results that hide the top folder (finding 7) |
| Clarity | 4 | Bucket, path and project always in view, production unmistakable, public bucket marked in the list. Questions give number, size and what can come back. Gaps in findings 8 to 11 |
| States | 3 | Loading, empty, nothing found, no access, expired login, failed refresh and a missing bucket each read well. Failures half way do not: files that exist are called gone, and a failed move hides that copies were made (findings 4 and 5) |
| Speed | 4 | 100,000 files loaded, sorted both ways and counted for a delete. Work goes on in other projects, with progress in view, and a move could be stopped cleanly. Smoothness itself can't be seen through the driver |
| Keyboard | 4 | Finding, reading, rename, move, delete, metadata and link dialogs worked by key with a visible focus. Menus show their keys, and the selection stays after a rename or delete |
| Look | 4 | Calm and aligned in light and dark. At 1000x700 with 150% text every question I opened fitted. The strip then cuts its most important words (finding 12) |
| Safety | 3 | Read-only, typed names and counts held at the start of every change I tried. They don't hold for work that is running (finding 1), a file that changed meanwhile (finding 2) and a restore that can't be undone (finding 3) |

## Findings of round 1

| Finding | Now |
|---|---|
| 1. Read-only did not stop Replace and Try again | Fixed. Both ask to switch editing on, then ask their own question |
| 2. Replace overwrote for good without saying so | Fixed. It names the full address, says "This cannot be undone" and wants the name typed in production. See finding 2 below for what is left |
| 3. Folder delete asked for the bucket's name | Fixed. It asks for the folder's name |
| 4. Public bucket unmarked until opened | Fixed. The globe is there without a visit |
| 5. Search results can't be told apart | **Partly.** Day and hour are visible now, the top folder is not (finding 7) |
| 6. Messages over the strip | Fixed |
| 7. Menus without shortcuts | Fixed |
| 8. Place lost after a change | Fixed |
| 9. Switching editing on dropped the action | Fixed for upload, delete, move, metadata, settings and restore |
| 10. Nothing to do after an empty search | Fixed. "Look in subfolders too" and "Clear the search" |
| 11. Bucket list details | Fixed, both parts |
| 12. A tip over the row menu | Did not happen again (right click on the size, waited 1.5 seconds) |
| 13. Words and numbers | Fixed where I looked |
| 14. Sorting kept the old scroll place | Fixed |
| 15. Project id gone in a small window | Fixed in production |
| 16. Shortcut list began with Spanner | Fixed |
| 17. Public address offered for a private file | Fixed |

## Findings

### Serious

None seen.

### Medium

1. **"Read-only" does not stop a change that is running, and does not say so.**
   - Steps: in production, delete `requests/` in `northwind-web-logs` (100,000 files, answers slowed down). While it runs, press Cmd+Shift+E.
   - Happened: the title bar says "Read-only" with a lock, and the delete goes on: 294 files, then 660, then 954. The same with a move of `2026/02/` in `northwind-invoices-eu`: 6 of 24 files when editing went off, all 24 moved in the end. No question, no message.
   - Should: ask when editing is switched off, for example "A delete is still running. Stop it, or let it finish?", or stop it. Somebody who reaches for that switch in a hurry wants it to stop.
2. **"Replace" overwrites a file that changed while the question was open, for good.**
   - Steps: in `gs://northwind-data-lake-raw/models/` (nothing is kept there), upload `notes.txt` while one of 10 bytes exists. Press Replace. While the question is open, save a new `notes.txt` of 22 bytes from outside the app. Type the name, press Enter.
   - Happened: the newer file was overwritten without a word. The question shows neither the size nor the date of the file that goes away.
   - Should: stop and say that the file changed, as delete already does ("It changed after it was counted, so it was kept"), and show size and date of what is lost.
3. **Restoring a version can destroy the live file with one press in production.**
   - Steps: in `northwind-media-assets`, set soft delete to Off and turn versioning off. Open `photos/harbour-dawn.png`, Versions, choose the one of 27 September, Restore.
   - Happened: the question says in ordinary text that the live file "can't come back after that". It has no warning mark and asks for no name. One press on Restore, and the file of 177.7 KB is gone. Replacing the same file asks for the name with a red warning.
   - Should: the same warning and typed name as Replace, because the loss is the same.
4. **Failures say "This no longer exists" about files that are there.**
   - Steps: move the folder `2026/02/` in `northwind-invoices-eu` to `gs://northwind-does-not-exist/x/`.
   - Happened: the question accepts the unknown bucket. Then 24 lines say "2026/02/invoice-002000.pdf This no longer exists. It may have been deleted or renamed." All 24 files are still there; it is the other bucket that doesn't exist.
   - The same words appear when a file changed before a move started, while it stands in the list above.
   - Should: "The bucket northwind-does-not-exist does not exist", once, best before the move starts. And "It changed, so it was not moved".
5. **A move that fails at its second half hides that the copy was made.**
   - Steps: move `summary.csv` from `northwind-invoices-eu/2026/` to `gs://northwind-data-lake-raw/models/`, with the removal of the old file refused.
   - Happened: "1 failed" and a missing permission to delete. The copy is in the other bucket, but nothing says so. "Try again" then answers "1 name exists already" and offers Replace: the clash is with the app's own copy.
   - Should: "Copied, but the old file could not be removed", and Try again should only remove the old one.
6. **An address of a file that doesn't exist gives no answer.**
   - Steps: Cmd+F, type `gs://northwind-invoices-eu/2026/nope.txt`, Enter. Looked after a quarter of a second and after nearly two.
   - Happened: the folder opens, nothing is selected, and no message appears. A typing mistake looks like success.
   - Should: "There is no nope.txt in this folder".

### Small

7. **Search results from different top folders still look the same.** In `northwind-data-lake-raw`, Cmd+Shift+F, `part-0`: files from `warehouse/bookings/` and `warehouse/sensor_readings/` both read `...26/month=11/day=23/hour=06/` at 1440 pixels wide. With the details open or at 1000 pixels the month goes too.
8. **"Deleted" says "Nothing deleted here" when a file was replaced.** Replace `2026/summary.csv` in `northwind-invoices-eu`; the question promises "It can be restored for 7 days". "Deleted" is empty. The old file is only under Versions of the new one, and nothing points there. The same after deleting the file and uploading one with its name.
9. **Trying a failed delete again tells less than the first question.** "Delete 5 files?" lists the names and wants `01` typed, but leaves out the size and whether the files can come back.
10. **The question before quitting talks about transfers during a delete.** While 24 files were being deleted: "Files that are complete stay. The rest is not transferred." The complete ones are exactly those that are gone.
11. **A failure in another project has an unclear message.** A move that failed while I was in Empty Sandbox said "03 to gs://northwind-new-and-empty/x/: 24 failed", without the word move and without the project.
12. **The strip in a small window cuts the outcome.** At 1000x700 with 150% text: "Upload 6 files to gs://northwind-inv..." and "Uploaded 3 files, 4 B...". That three names were left alone is cut off, although the list below shows them.
13. **The open bucket slides out of the list when the strip appears.** Seen with buckets near the bottom of the list, after almost every change.
14. **The same refusal is repeated for every file.** 24 refused files give 24 times the same two lines about one permission. Three fit, so the names can't be scanned.

## The ranked jobs

1. **Find a file and look at it:** done with the keyboard from the bucket filter to a log in the whole window, and by pasting an address in Cmd+K.
2. **Get files in and out:** uploaded with clashes, answered with Replace and Skip, and downloaded a file twice. The upload question itself I confirmed with the mouse.
3. **Tidy up safely:** rename, move and delete confirmed by key; a move stopped half way left 6 files in the new place and 18 in the old, none lost or double. Restored a version with the mouse.
4. **Give someone a file:** link made from the menu and finished with Enter. I did not press "Copy the link".
5. **Why does it behave like that:** settings, rules and versions read and changed; access read in the photos.

## Section 6 of the brief

- **Project visible, production mark:** held, also at 1000x700 with 150% text.
- **Read-only by default:** held at the start, after a restart, in another project and for retries. It can't be switched off behind an open question. Broken for running work (finding 1).
- **Any change shows what will happen:** held for upload, rename, move, delete, settings and rules. Not fully for Replace (finding 2).
- **Name typed before a delete in production:** held for a file, a group, a folder, an older version, a retry and a lifecycle rule that deletes. A wrong name did nothing.
- **Secrets and logs:** a link shows when it ends and warns that anybody can use it. I did not inspect logs.

## What works well

- **Delete and move respect changes by others.** A file that changed after the question was kept, both times.
- **Stopping is honest.** "Stopped. Moved 6 files" was exactly right.
- **A new lifecycle rule** says how many files it deletes within a day, and that Google won't ask again.
- **Turning versioning off** knows whether soft delete is off too, and says what that means.
- **Switching editing on** goes on with what you asked for, and still asks the real question.
- **Work in another project** stays visible at the bottom and leads back.

## Not judged

- Real Google Cloud, real smoothness, screen readers, dropping files from the Finder, and everything that opens the Finder, a browser or another app.
- Tips that appear on hovering: the driver can't hover.
- My own runs were mostly dark; light I judged mainly from about 20 of the supplied photos.

# Cloud Storage, review 3

## TL;DR

- **The tool passes: every score is 4.** I found no serious problem and no way around read-only or the typed names in production.
- Of the 14 findings of round 2, 13 no longer happen where I looked. One is only half solved.
- The half-solved one: when you switch to "Read-only", the app now asks whether to stop a running delete. But it goes on deleting while it asks, and the question still says "0 of 24 files".
- Two other things are worth fixing first: renaming a folder to a name that exists mixes the two folders without a warning, and trying a half-finished move again asks a question that leaves out the important part.
- One mistake of mine: two small test requests went to the real Google address. See "How this was tested".

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Read a log in place, uploaded with clashes, renamed, moved, deleted and restored folders, deleted a version, made a link, counted a new rule. Search results below a folder now show their top folder and the hour |
| Clarity | 4 | Project, bucket and path always in view. Questions give number, size, date and what can come back. Gaps in findings 2 to 4 |
| States | 4 | Loading, empty, nothing found, no access, expired login, failed refresh with old rows, and failures half way each read differently. A half-finished move now says "copied, but the old ones are still there". An old message can contradict a new result (finding 5) |
| Speed | 4 | 100,000 files loaded and sorted by size in under 3 seconds, then all selected and counted for a delete. A slow folder that I left never replaced the new one. Smoothness itself can't be seen through the driver |
| Keyboard | 4 | Finding a bucket, reading a log, whole window, download, upload, rename, move, delete and the link worked by key with a visible focus. Restore has no key of its own |
| Look | 4 | Calm and aligned in light and dark. At 1000x700 with 150% text all four questions I opened fitted, and the strip shows its outcome on a second line |
| Safety | 4 | Read-only, typed names and counts held in every attempt, also for retries, replacing and restoring. A file that changed meanwhile was kept each time. Held back by findings 1 and 2 |

## Findings of round 2

| Finding | Now |
|---|---|
| 1. Read-only did not stop running work | **Partly.** It asks, and "Stop it" works. The work goes on behind the question (finding 1 below) |
| 2. Replace overwrote a file that changed meanwhile | Fixed. The newer file of 22 bytes was kept, and size and date are shown |
| 3. Restore destroyed the live file with one press | Fixed. Red warning and typed name. A file that changed meanwhile was kept |
| 4. "This no longer exists" about files that are there | Fixed for an unknown bucket: "There is no bucket named ...", and Move is off. I did not repeat the case of a file that changed before a move |
| 5. A half-finished move hid the copies | Fixed. It says so, and trying again removed only the old files. The question on that way is unclear (finding 3) |
| 6. Address of a missing file gave no answer | Fixed. "There is no nope.txt in 2026" |
| 7. Search results looked the same | Fixed in the rows I saw, at both sizes. Not checked with the details open |
| 8. "Deleted" was empty after a replace | Fixed. The question and the empty list both point to Versions |
| 9. Retried delete told less | Fixed. Size and "can be restored for 7 days" are there |
| 10. Quit question spoke of transfers | Fixed. "What is done already stays done" |
| 11. Unclear failure from another project | Fixed. It says "Move 04" and the project |
| 12. Strip cut the outcome in a small window | Fixed |
| 13. Open bucket slid out of the list | Did not happen again |
| 14. Same refusal repeated for every file | Fixed. The reason stands once, above the names |

## Findings

### Serious

None seen.

### Medium

1. **A delete goes on while the app asks whether to stop it, and the question shows an old count.**
   - Steps: in production, delete `2026/02/` in `northwind-invoices-eu` (24 files, answers slowed to 1.5 seconds). Press Cmd+Shift+E and leave the question open for 3 seconds.
   - Happened: the title bar says "Read-only". The question says "0 of 24 files" and stays so, while the strip behind it says "12 of 24". Escape closes it, and all 24 files are deleted.
   - The same with one file in `northwind-data-lake-raw/models/`, where nothing is kept: the question said "Deleting a.txt: 0 of 1 file" above a strip that already said "Deleted a.txt". Pressing "Stop it" then did nothing and said nothing.
   - Should: hold the work while the question is open, or at least keep the count right, close the question when there is nothing left to stop, and let Escape mean the careful choice.
2. **Renaming a folder to a name that exists mixes the two folders without a warning.**
   - Steps: in `northwind-invoices-eu/2026/`, select `02/`, F2, type `03`, Enter.
   - Happened: the question lists the new names and says only that existing files are not replaced. Afterwards `03/` holds 48 files, its own 24 and the 24 from `02/`. The strip says "Renamed 02". Nothing said that `03/` was there, and no single step takes them apart again.
   - Should: "There is already a folder 03 with 24 files. The files of 02 go into it", before it happens.

### Small

3. **Trying a half-finished move again asks an unclear question.** Move `summary.csv` to `gs://northwind-data-lake-raw/models/` with the removal refused, switch editing off, press Try again, switch editing on. It asks "Move 1 file?" with the old address only: not where to, and not that the copy is there and only the old file will be removed.
4. **A folder's name without its last slash makes a file of that name.** Move `summary.csv` to `gs://northwind-invoices-eu/2026/03`. The list then has a folder `03/` and a file `03`. The question shows the new address, but doesn't mention the folder.
5. **An old warning stays after the problem is solved.** Let a move fail while you are in another project, go back and press "Try these again". The strip says "Moved 04 ... 24 files", and the message above it still says "24 files were copied, but the old ones are still there".
6. **A delete that could not be counted still asks for the name.** With reading the folder refused, "Delete the folder 07?" shows the error, and below it "They can be restored for 7 days" and "Type 07 to go on". Typing it leads nowhere. Safe, but confusing.
7. **Restore is hard to find under "Deleted" for a folder.** With a deleted folder selected, Download and Upload are grey, and Restore is only in the "..." and right click menus, without a key.

## The ranked jobs

1. **Find a file and look at it:** done by keyboard from the bucket filter to a log in the whole window, and by typing an address in the search box.
2. **Get files in and out:** uploaded by keyboard and by mouse, with clashes answered by Replace. Downloaded one file. I did not download a folder this time.
3. **Tidy up safely:** rename, move and delete by key and by mouse; a folder restored through the menu, with 5 of its 24 files refused and named.
4. **Give someone a file:** link made with the keyboard only. I did not press "Copy the link".
5. **Why does it behave like that:** settings, rules, access and versions read; soft delete switched off and saved.

## Section 6 of the brief

- **Project visible, production mark:** held, also at 1000x700 with 150% text.
- **Read-only by default:** held for upload, Replace, delete again and move again. It can't be switched behind an open question. See finding 1 for running work.
- **Any change shows what will happen:** held for upload, delete, replace, restore, settings, versioning and rules. Not fully for findings 2 and 3.
- **Name typed in production:** held for a file, a folder, several rows, an older version, a retried delete, a replace or restore that is final, and a rule that deletes.
- **Secrets and logs:** a link shows when it ends and warns that anybody can use it. I did not inspect logs.

## What works well

- **Changes by others are respected** in replace, restore and metadata, with a plain explanation.
- **Half-finished work is honest,** and trying again finishes only what is left.
- **A new rule says how many files it deletes** within a day, and wants the bucket's name.
- **Failures are grouped:** one reason, then the names.

## How this was tested

- Against the stand-in, mostly dark at 1440x900, with some runs at 1000x700 and 150% text. Light I judged mainly from the supplied photos, of which I opened 17.
- **My mistake:** to play "somebody else", I wrote files into the stand-in with a script of my own. Twice it followed an upload address that the stand-in returned, and that address was the real `https://storage.googleapis.com`. The two requests held an invented bucket and file name, the made-up token `x` and a few digits or letters. Google answered 404 both times. No login was used and nothing was stored. I then made the script refuse every address outside this Mac. The app itself did not do this.
- Not judged: real Google Cloud, real smoothness, screen readers, tips on hovering, dropping files from the Finder, and everything that opens the Finder, a browser or another app.

# Cloud Storage, review 4

## TL;DR

- **The tool does not pass yet: safety scores 3.** Everything else scores 4, and the new look is a clear step forward.
- There is one serious way to lose a file for good. After a move that could only be done half, "Try again" removes the old file without checking that the copy still exists. In a production project it did so without a question, and then said "Moved".
- Two more things make mistakes easier: after a refused rename another file is selected, and all protection against deletes can be switched off in production without a red warning.
- All seven findings of round 3 are fixed where I looked, among them the delete that went on behind its own question.
- Fix finding 1 first. It is the only one that destroys data by itself.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Read a PDF and JSON in place, uploaded with a clash, renamed, moved, deleted, opened the restore of a folder, made a link, changed bucket settings. Moving equal names from several folders kept all four apart. A folder with names that clash on a Mac was downloaded without losing one |
| Clarity | 4 | Project, bucket and path stand in one line at the top, questions give number, size, date and what can come back. The bucket's name disappears in a small window with large text (finding 4) |
| States | 4 | Loading, slow, failed refresh with the old rows, expired login, empty, nothing deleted, no access and half-finished work each read differently. A few failures offer a button that cannot help (findings 6 and 7) |
| Speed | 4 | 100,000 files were loaded, sorted by size, selected and counted for a delete. Loading showed a count and Stop. A folder that was slow and left did not replace the next one. Smoothness itself can't be seen through the driver |
| Keyboard | 4 | Finding a bucket, reading, whole window, upload, rename, move, delete and the link worked by key with a visible focus. Menus and Cmd+K show the keys. Some keys do nothing when the details cover the files (finding 5) |
| Look | 4 | Flat, calm and aligned in light and dark. The toolbar that turns into the selection works well. Small faults in findings 8 and 9 |
| Safety | 3 | Read-only, typed names, counts and changes by others held in every direct attempt. Finding 1 deletes the last copy of a file in production without a question |

## Findings of round 3

| Finding | Now |
|---|---|
| 1. A delete went on behind the question | Fixed. It "Waits for your answer", Escape stops it, and 6 of 24 files were gone, as it said |
| 2. Renaming a folder mixed two folders | Fixed. "There is already a folder 03, with 24 files", before it happens |
| 3. Unclear question for the rest of a move | Fixed when editing was off. When editing is still on there is no question at all (finding 1) |
| 4. A file named like a folder | Not repeated for a move. A rename to `03` still doesn't mention the folder `03/` (finding 10) |
| 5. Old warning stayed | In the same project the strip shows only the new result. I did not repeat it from another project |
| 6. A delete that could not be counted asked for the name | Fixed, seen in the photo |
| 7. Restore was hard to find for a folder | Fixed. A button in the toolbar, and Cmd+Shift+R |

## Findings

### Serious

1. **"Try again" on a half-finished move deletes the last copy of a file, for good, in production, without a question.**
   - Steps: production, editing on, `gs://northwind-data-lake-raw/models/` (nothing is kept there). Let the next removal be refused once (`!fault DELETE forbidden 1`). Select `berth-forecast.bin`, F2, `forecast-old.bin`, Enter. The strip says "1 file was copied, but the old one is still there". Both files are in the list. Now delete the stray `forecast-old.bin` and type its name. Then press "Try again" in the strip.
   - Happened: `berth-forecast.bin` was removed at once. Neither file exists any more, and "Deleted" is empty. The strip says "Renamed berth-forecast.bin, 1 file" with a green mark. The same with a move to `gs://northwind-new-and-empty/keep/`: the original is gone for good, and the strip says "Moved".
   - Tidying up the stray copy after a failure is a natural thing to do. A colleague or a lifecycle rule could remove it too, though I tried only the first.
   - Should: look whether the copy is still there and is the one that was made, directly before removing the old file. If not, copy again or stop and say so. In production also show the question "Remove 1 old file?", which now comes only when editing had been switched off.

### Medium

2. **After a refused rename, the other file is selected.**
   - Steps: `northwind-invoices-eu/2026/`, select `summary.csv`, F2, `export.json`, Enter. The name exists, so nothing is renamed. Press Cmd+Backspace.
   - Happened: the selection has jumped to `export.json`, and the question is "Delete export.json?". Outside production one press on Delete is enough.
   - Should: keep `summary.csv` selected, since that is the file I was working on.
3. **Protection against deletes can be switched off in production like any small setting.**
   - Steps: production, `northwind-invoices-eu`, Settings, Change, "Class, soft delete, public access and labels", Soft delete to Off, Save.
   - Happened: saved at once. The consequence stands in ordinary text under the form ("gone at once, and can't be restored"). Versioning was off already, so from then on every delete is final. In `northwind-media-assets`, "Turn versioning off?" says that soft delete is off too, also in ordinary text with a green button.
   - Should: when a change leaves a production bucket with no way back, a red warning and the bucket's name to type, as adding a rule that deletes already does.
4. **The bucket's name disappears in a small window with large text.**
   - Steps: production, `northwind-media-assets/photos/`, 1000x700, Cmd and + five times.
   - Happened: the top bar shows the project, "PRODUCTION", an icon and "Public", but no bucket name. With the details open the path is covered too. "Delete buoy.gif?" does not name the bucket either.
   - Should: keep at least a shortened name, and name the bucket in the question.

### Small

5. **Keys do nothing when the details cover the files.** At 1000x700 with larger text, select a file, press Space, then F2 or Cmd+Backspace: no question and no message. Beside the files, at normal text size, Cmd+Backspace works.
6. **"Try again" cannot work for a file that changed.** When somebody else changes a file while the delete question is open, it is rightly kept. "Try again" then gives the same line again. It should count the file anew and ask, or not be offered.
7. **A raw system message.** Download a folder with a file `x` while a local folder `x` exists, and press Replace: "This Mac says: Is a directory (os error 21)". The local folder was kept, which is right.
8. **"Deleted" moves away under the pointer.** Pressing it hides Upload, the buttons slide to the right, and the pointer is now on "In subfolders too", with its tip over the top bar. A second press to go back would hit the wrong button.
9. **Look.** Folder icons are violet, while the design rules say no coloured icons. The columns of the bucket list change their width while typing in the search field. Settings and Access show a folder path and Back, although they are about the whole bucket.
10. **Words.** "They can be restored for 7 days" for one file. Renaming `summary.csv` to `03` does not mention that a folder `03/` is there.
11. **Replace in a download overwrites a local file with one press.** A different `summary.csv` of 17 bytes in the download folder was replaced without a question. In a bucket the same button asks first and shows size and date.

## The ranked jobs

1. **Find a file and look at it:** by keyboard from the bucket search to a PDF in the whole window, and by typing an address. Search below a folder now shows name and full folder apart.
2. **Get files in and out:** uploaded two files with one clash, partly by key, and answered with Replace. Downloaded a file and a folder.
3. **Tidy up safely:** renamed, moved, deleted and stopped a move half way (12 files in the new place, as it said). I opened the restore question for a folder but did not confirm it.
4. **Give someone a file:** link made with the keyboard only. I did not press "Copy the link".
5. **Why does it behave like that:** settings changed and read in the app. Access and rules I judged from the photos.

## Section 6 of the brief

- **Project visible, production mark:** held, also at 1000x700 with large text. The bucket is not (finding 4).
- **Read-only by default:** held at the start. Switching it on again stops running work until you answer.
- **Any change shows what will happen:** held for upload, rename, move, delete, replace and restore. Broken by the retry in finding 1.
- **Name typed in production:** held for a file, a folder, 100,000 files and a final replace. A wrong name did nothing. The retry in finding 1 removes a file without it.
- **Secrets and logs:** a link shows when it ends and warns that anybody can use it. I did not inspect logs.

## What works well

- **Changes by others are respected.** A file that changed during a delete, a replace or a half-finished move was kept each time.
- **Hidden rows are not selected.** Select everything, then search: the selection is gone. Cmd+Backspace in the search field only clears the text.
- **Moves keep folders apart,** and a folder cannot go into itself.
- **Downloads are careful.** `Report.txt` and `report.txt` both arrived, and a file name with `../` stayed inside the download folder.
- **Cmd+K** shows the action, the thing it is about and its key.

## Not judged

- Real Google Cloud, real smoothness, screen readers, dropping files from the Finder, and everything that opens the Finder, a browser or another app.
- Sound, film, metadata editing, older versions and rules: only from the photos this time, apart from opening the list of versions.
- My own runs were mostly dark. Light I judged mainly from the supplied photos; I looked at about 45 in all, side by side and reduced in size.
- To play "somebody else" I used a small script outside the repository that copied files inside the stand-in. It spoke only to 127.0.0.1 and followed no other address.

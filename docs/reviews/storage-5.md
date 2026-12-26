# Cloud Storage, review 5

## TL;DR

- **Every score is 4, so the tool passes.** Safety went from 3 to 4.
- The one way to lose a file for good is closed. "Try again" on a half-finished move now checks the copy first, and keeps the old file when the copy is gone or is another file.
- Of the 11 old findings, 9 are fixed and 2 are partly fixed: the bucket's name still disappears in one case, and the arrow keys do nothing while a file covers the list.
- Nothing serious is new. There is one medium finding (the arrow keys) and four small ones.
- This was a small round: only the old findings and what lies next to them were tested.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Renamed, moved several files, finished half-done moves, deleted, downloaded over existing files and changed bucket settings, all to the end. The other jobs were not repeated; nothing I saw contradicts the 4 of round 4 |
| Clarity | 4 | Questions now name the bucket and the folder ("In gs://northwind-media-assets/photos/"). Settings and Access no longer show a folder path. In a small window with very large text a public bucket still has no name in the top bar (finding 2) |
| States | 4 | Seen in light: a slow folder with placeholder rows, and a failed refresh that keeps the old rows and says so. A file that changed is kept and no useless "Try again" is offered. A finished retry shows a wrong size (finding 3) |
| Speed | 4 | A folder made 3 seconds slow drew its page at once, showed that it was loading and could be stopped. The 100,000 files were not repeated, so this rests on round 4. Smoothness can't be seen through the driver |
| Keyboard | 4 | F2, Cmd+Backspace, copy and move now work while the details cover the files, and focus returns to the list after Escape. Up and Down do nothing there and no focus is visible (finding 1). Escape, Down, Space is a way around it, so nothing is out of reach, but this is the weakest 4 |
| Look | 4 | Folder icons are grey, "Deleted" and the columns of the bucket list stay in place, warnings are red only where something is lost. Looked at in light and dark |
| Safety | 4 | The lost-copy case was tried with one and with three files, in and outside production, with the copy gone, replaced by another file, and removed while the question was open. No old file was lost. Switching off the last protection in production needs the bucket's name |

## Findings of round 4

| Finding | Now |
|---|---|
| 1. "Try again" deleted the last copy | **Fixed.** Production asks "Remove 1 old file?" with the full address. With the copy gone or replaced: "The copy is no longer there, so this file was kept". The next "Try again" copies anew, or says that the name exists. With three files only the one without a copy stayed |
| 2. Another file selected after a refused rename | **Fixed.** `summary.csv` stays selected, and Cmd+Backspace asks "Delete summary.csv?" |
| 3. All protection switched off without a warning | **Fixed.** Red warning and the bucket's name to type, both for soft delete and for versioning when the other one is off. A wrong name and Enter did nothing |
| 4. The bucket's name disappears | **Partly.** The question names the bucket. The top bar shortens the name, but for a public bucket it is gone at the fourth and fifth step of larger text (finding 2) |
| 5. Keys do nothing when the details cover the files | **Partly.** F2, Cmd+Backspace, copy and move work. Up and Down don't (finding 1) |
| 6. "Try again" for a file that changed | **Fixed.** "It changed after it was counted, so it was kept", without the button |
| 7. A raw system message | **Fixed.** "A folder on this Mac has this name. It was kept." The question before it is wrong, though (finding 4) |
| 8. "Deleted" moves under the pointer | **Fixed.** It stays in place; Upload is greyed out |
| 9. Look | **Fixed.** Grey folder icons, equal column widths before and during a search, no folder path in Settings or Access |
| 10. Words | **Fixed.** "It can be restored for 7 days." Renaming to `03` says "There is a folder named 03. This makes a file of that name beside it." It comes after the first Enter |
| 11. Replace overwrites a local file with one press | **Fixed.** It asks, with size, date and path, and Cancel has the focus. Also for two files at once |

## Findings

1. **Medium: Up and Down do nothing while a file covers the list, and no focus is visible.**
   - Steps: `northwind-media-assets/photos/`, select `buoy.gif`, Cmd+Y (whole window, 1440x900, normal text), Down. The same with Space at 1000x700 after pressing Cmd and + twice.
   - Happened: `buoy.gif` stays. Nothing on screen has the focus, and Tab starts at "Spanner" in the side bar. The arrow buttons at the top do work with the mouse.
   - Should: go to the next file, as it does when the details stand beside the list and as the tool's document says. Tab should start inside the details.
2. **Small: a public bucket has no name in the top bar with very large text.**
   - Steps: production, `northwind-media-assets/photos/`, editing on, 1000x700, Cmd and + four or five times.
   - Happened: an icon and "Public", without a name. After three steps it still reads "nort...ssets", and `northwind-invoices-eu` keeps a short name at all five.
   - Should: keep a short name here too, for example by leaving out the word "Editing on" first.
3. **Small: wrong size after a retried move.**
   - Steps: `northwind-data-lake-raw/models/`, `!fault DELETE forbidden 2`, move all three files to `gs://northwind-new-and-empty/keep/`, "Try these again", Remove.
   - Happened: "Moved 3 files", 3.2 GB. That is only the file from the first try; the three together are about 3.3 GB. With five small photos it said 9.3 KB instead of about 205 KB.
   - Should: the size of all files, or no size.
4. **Small: the question about a local folder says the wrong thing.**
   - Steps: have a folder `export.json` in the download folder, download the file `export.json`, press Replace.
   - Happened: "Replace export.json on this Mac? The file on this Mac goes for good." It is a folder, and after Replace it is kept.
   - Should: say straight away that a folder has this name, and offer only "Keep both" and "Skip".
5. **Small: a local file that changes while the question is open is still replaced.**
   - Steps: download over an existing `summary.csv`, press Replace, let another program write to the local file, then confirm.
   - Happened: the new content is gone, although the question showed the older size. In a bucket the same case is noticed.
   - Should: look again just before replacing, and ask anew when it changed.

## What works well

- **A half-finished move is now safe to repeat.** The check happens at the moment of removal, not only when the question opens.
- **Warnings fit the loss.** Switching versioning off with soft delete still on is an ordinary question; without it, it is red and wants the name.
- **Selection follows the work.** After a rename the renamed file is selected, and after a refusal the old one.

## Not judged

- Uploads, links, rules, versions, sound and film, 100,000 files, expired login and access refusals were not repeated.
- Real Google Cloud, real smoothness, screen readers, and everything that opens the Finder, a browser or another app.
- "Somebody else" was a small script of my own that changed files in the stand-in, only at 127.0.0.1.

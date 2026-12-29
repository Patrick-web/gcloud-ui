# Cloud Storage, review 6

## TL;DR

- The everyday jobs work, the safety questions are good, and four of the five faults from the last review are fixed (the fifth was not checked).
- The new side-by-side folder view has one serious fault: opening a file's details often covers the file you picked and the folder it is in.
- The buttons for the two views can show the wrong one, and you can lose sight of what you had selected.
- Clarity and Look score 3, so the tool does not pass yet.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Found, previewed, downloaded a file and a folder, asked to replace, made a signed link, copied an address, deleted and restored a folder, moved files with a failure and a retry, read Settings and Access, in both file views |
| Clarity | 3 | The view buttons show columns while a table is on screen; a clicked folder looks chosen but is not; "In subfolders too" stays on after the search is gone |
| States | 4 | No buckets, no permission, slow, unavailable, session expired and half-failed move all say what happened and what to do |
| Speed | 4 | 1,000 of 100,000 files appear first; sorting loaded them all quickly; slow folders never froze the window |
| Keyboard | 4 | Arrows, Space, range select, Cmd+Y then Down, delete and rename all work; Left at the first column leaves the bucket |
| Look | 3 | In the default view the details panel lies over the folders in use, at both sizes; which view button is on is faint in dark |
| Safety | 4 | Read-only first, exact files listed, name typed in production, Cancel focused, restore offered; the "To" box of Move makes it easy to build a wrong address |

## Findings

1. **Serious. The details panel covers the file you picked.** Open `northwind-data-lake-raw`, press Down four times, Right six times, then Space. What happened: at 1440x900 the panel covers the whole column with the file and most of the one before; at 1000x700 it covers four columns. The columns do not move aside, so Up and Down would change a choice you cannot see. The photo `columns-file-light-1000.png` shows a milder case. Should: scroll the columns so the current one stays visible beside the panel.
2. **Medium. The view buttons say "columns" while a table is shown.** In columns view, press Cmd+F, search for `pier` with "In subfolders too" (or press "Deleted"). What happened: a table appears, the columns button stays highlighted, and clicking it does nothing and says nothing. Should: highlight the list button, or disable columns and say why.
3. **Medium. Left at the first column throws you out of the bucket.** Open `northwind-data-lake-raw` and press Left, or press Left twice from a file in `inspections`. What happened: the list of buckets appears. Cmd+[ comes back. Should: do nothing, as in Finder. Cmd+Up is already there for going up.
4. **Medium. The selected file goes off screen and the view does not follow.** (a) In `northwind-web-logs/requests/`, switch to the list, press Down 60 times, then click the columns button. The column shows files 000000 to 000025 with nothing highlighted; only the next Down jumps to 000061. (b) Go deep in `northwind-data-lake-raw` at 1440x900, then make the window 1000x700. The current column and file are off to the right. Should: scroll to the selection after a view change and after a resize.
5. **Medium. Pasting an address into "Move" glues it to the old one.** Select three files in `models/`, press Cmd+Option+M, and type or paste `gs://northwind-new-and-empty/keep/`. What happened: the box already holds `gs://northwind-data-lake-raw/models/` with the cursor at the end, so the address became `.../models/gs://northwind-new-and-empty/keep/`. Move stayed enabled, and it made folders called `gs:` inside `models/`. The preview shows it, but it is easy to miss. Should: select the whole address when the question opens, and refuse a second `gs://` inside a name.
6. **Small. Clicking a folder in a column does not select it.** Click `audio` in `northwind-media-assets`. What happened: the folder opens and looks highlighted, but Download and "…" are greyed out, and Cmd+Backspace says to select something first. Right-click, Cmd-click and the arrow keys do select it. Should: a click selects the folder as the arrows do.
7. **Small. Selecting files hides the view buttons, the path, search and Upload.** Press Right into a folder, then Shift+Down twice. The selection bar replaces the whole toolbar, so the view cannot be changed with the mouse until the selection is cleared. Should: keep the path and view buttons.
8. **Small. The right-click menu stays open over a question.** Right-click the folder `photos` while read-only, then press Cmd+Backspace, the shortcut the menu shows. The "Switch editing on" question opens and the menu stays drawn beside it. Should: close the menu.
9. **Small. "In subfolders too" stays pressed after Escape.** Search with it on, then press Escape. The columns come back with the button still lit and nothing to search. Should: switch it off with the search.
10. **Small. A loading column is only the word "Loading".** With a slow answer there is no spinner, placeholder rows or way to stop, unlike the list.

## The findings of review 5

| Finding | Now |
|---|---|
| 1 Up and Down dead while a file covers the list | Fixed: Down moved to the next file in the whole-window view |
| 2 Bucket name disappears at very large text | Fixed: it shows shortened |
| 3 Wrong total after "Try these again" | Fixed: 3.3 GB |
| 4 Wrong words when replacing a folder | Fixed: it names seven files and lists them |
| 5 A local file changed while the Replace question is open | Not checked |

## What works well

Names are cut in the middle, so endings stay readable. Selection carries between the two views, the chosen view survives a restart, and a folder you may not read says which permission is missing inside its own column. Delete and replace questions list exactly what goes, and Restore brought a folder of seven files back.

## Not judged

"Load more" inside a side column with the mouse, uploading a whole folder, dragging files in or out, changing lifecycle rules or versioning, older versions, playing sound or film, an expired login in the middle of a transfer, and anything that needs Finder, another app or the web console.

# Cloud Storage, review 1

## TL;DR

- All five jobs can be done from start to finish, with the mouse and with the keyboard, and most are clearly quicker than in the web console.
- **The tool does not pass: safety scores 2.** After editing is switched off, two buttons in the strip at the bottom still overwrite and delete files in a production project.
- "Replace" also overwrites a file for good, in production, without a warning. Deleting the same file asks for its name to be typed.
- Everything else scores 4. Fix findings 1 and 2 first, then the five medium ones.
- The app was used only against the stand-in for Google Cloud. Smoothness on a real display was not judged.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Did all five jobs: read a log without a download, uploaded with a clash, downloaded a folder of 291 files, deleted 100,000 files after a count, made a link, read rules and access in words. Held back by search results that look the same (finding 5) |
| Clarity | 4 | Bucket, path and project are always in view, and questions say how many files, how large and whether they can come back. The transfer strip is less clear (findings 2, 6 and 13), and a public bucket is unmarked until it is opened (finding 4) |
| States | 4 | Saw loading, empty, no buckets, no access, API off, expired login, failed refresh with the old rows, cancelled loading, missing bucket, nothing found and a partly failed delete. Each reads differently. Small gaps in findings 10 and 11 |
| Speed | 4 | 100,000 files loaded, sorted by size, all selected and deleted without a failure. A slow folder that I left never replaced the new one. Loading and downloads could be stopped. Smoothness itself could not be seen through the driver |
| Keyboard | 4 | Upload, Replace, rename, move, delete, preview, settings and the row menu (Shift+F10) all worked by key, with a visible focus. Menus show no shortcuts (finding 7), and the selection is lost after a rename or delete (finding 8) |
| Look | 4 | Calm, aligned and consistent in light and dark. At 1000x700 with 150% text everything stayed usable. Messages and tips lie over buttons (findings 6 and 12) |
| Safety | 2 | Read-only can be got around for an overwrite and for a delete in production (finding 1), and an overwrite that cannot be undone has no warning (finding 2). The other checks held |

## Findings

### Serious

1. **Read-only does not stop "Replace" and "Try again" in the transfer strip.** Both seen in a project marked as production, with "Read-only" in the title bar.
   - Overwrite: switch editing on, upload four files to `gs://northwind-media-assets/docs/`, one of them `berth-prices.pdf`, which exists. Wait for the strip. Switch editing off with Cmd+Shift+E. Press Replace.
   - Happened: the file was overwritten at once (5.5 KB became 4 B). No question.
   - Delete: with editing on, delete both files in `docs/` while one of them is refused. Switch editing off. Press Try again.
   - Happened: the remaining file was deleted. No question.
   - Should: both ask to switch editing on, like every other change.
2. **"Replace" overwrites for good, in production, without saying so.**
   - Steps: in `northwind-build-cache-01` (versioning off), set soft delete to Off. Upload a `cache.txt`, which exists there. Press Replace.
   - Happened: one press and the old file is gone. Neither the upload question nor the strip says that nothing is kept. `northwind-data-lake-raw` has both protections off from the start.
   - A clash after a copy is less clear still: the strip says "berth-prices.pdf, 1 name exists already" and "x/berth-prices.pdf", without the word copy and without the name of the other bucket.
   - Should: say what is lost and where before replacing, as the delete question does. When it cannot come back in production, ask for the name.

### Medium

3. **Deleting a folder in production asks for the name of the bucket, not of the folder.**
   - Steps: delete `docs/` in `northwind-media-assets`, or `requests/` (100,000 files) in `northwind-web-logs`.
   - Happened: "Delete the folder docs?" wants `northwind-media-assets`. The word is the same for every folder and every group of files in that bucket, so it doesn't prove that the right folder was chosen.
   - Should: ask for the folder's name.
4. **A public bucket has no mark in the list until it has been opened.**
   - Steps: start the app and scroll to `northwind-media-assets`, or open another bucket first.
   - Happened: the usual grey icon. The orange globe appears only after a visit. The tool's document names an unnoticed public bucket as a risk.
   - Should: mark it without a visit, or show that it has not been checked.
5. **Results of a search in subfolders can't be told apart.**
   - Steps: in `northwind-data-lake-raw`, Cmd+Shift+F, type `part-0`.
   - Happened: 336 results. Every row in view reads `warehouse/bookings/year=2026/m...-00000-7f3a.c000.snappy.parquet`. The day and hour, the only difference, are what is cut out.
   - Should: keep the part that differs in view, for example with the folder in its own column.
6. **Messages lie over the buttons of the transfer strip.**
   - Steps: save the settings of a bucket, then upload a file that exists within a few seconds.
   - Happened: "Saved the settings of ..." covers most of Replace and Skip. "Select what to change first" also covers "2 files, 5.5 KB selected" (press F2 with nothing selected, then Cmd+A).
   - Should: messages stay clear of the strip and the line above it.
7. **Menus don't show their shortcuts.**
   - Steps: right click a file, press Shift+F10, or open "More actions".
   - Happened: Download, Rename, Delete, Copy to and the rest are listed without keys, although Cmd+D, F2, Cmd+Backspace and Option+Cmd+C work. The brief wants shortcuts shown where they apply.
   - Should: show the key beside each action.

### Small

8. **The place is lost after a change.** A renamed file is no longer selected, and after a delete no row is.
9. **Switching editing on drops what you asked for.** Press Cmd+U while read-only and confirm "Switch editing on": no upload question follows, and Cmd+U has to be pressed again.
10. **A search without a result offers nothing to do.** The tool's document promises "Clear the search". There is only the small cross in the box, and no hint to try "In subfolders too".
11. **Bucket list details.**
    - After a restart, the open bucket is not scrolled into view.
    - A failed refresh squeezes its message into four short lines beside "Try again".
12. **A tip covers the row menu.** Right click on the size of a file: "25,165,824 bytes" lies over the first entry, Open.
13. **Words and numbers in the strip and questions.**
    - "Uploaded 4 files to ... Uploaded 4 files, 31 B" and "Deleted 2 files, Deleted 2 files" say it twice.
    - "and 99992 more" stands under "100,000 files".
    - A download that exists already shows its path cut at the end, so the file name can't be read (seen with the long test folder).
14. **Sorting keeps the old scroll place.** With row 1,045 selected, sort 100,000 files by size: the list shows neither its start nor the selected row.
15. **The project id disappears in a small window.** In production at 1000x700 with 150% text, only "Northwind Production" is left in the title bar, without `northwind-prod-4481`.
16. **The shortcut list starts with another tool.** Cmd+/ in Cloud Storage shows all of Spanner first; Cloud Storage is below the fold.
17. **"Copy the public address" is offered for a private file.** Seen on a file in `northwind-data-lake-raw`, where public access is prevented, so the address can't work for anybody.

## The ranked jobs

1. **Find a file and look at it:** done with both. With the keyboard: "web", Enter, down to `access-today.log`, Space, then Cmd+Y for the whole window. With the mouse: bucket filter, double click, search.
2. **Get files in and out:** done. The clash was answered by keyboard with Tab and Enter. The folder download and the refused download were started by key; Cancel was clicked.
3. **Tidy up safely:** rename, move, copy and delete done by keyboard; delete stopped at a wrong name. With the mouse I opened the menus and questions, but did not finish each change. I opened the question for restoring a version and did not confirm it.
4. **Give someone a file:** done with the mouse up to the finished link, opened with the keyboard. I did not press "Copy the link".
5. **Why does it behave like that:** done. Settings, rules and access are in plain sentences.

## Section 6 of the brief

- **Project always visible, production mark:** held, apart from finding 15.
- **Read-only by default:** held at the start, after a restart and in another project. Upload, delete and rename were refused. Broken by finding 1.
- **Any change shows what will happen:** held for upload, rename, move, delete, metadata, settings and rules. Broken by finding 2.
- **Name typed before a delete in production:** held for files, folders, a single version and (in the photo) a rule that deletes. A wrong name did nothing. See finding 3.
- **Secrets and logs:** a link shows its end time and warns that anybody can use it. I did not inspect logs or saved files.

## What works well

- **Conflicts.** When I changed a file's metadata or a bucket's labels behind the app's back, nothing was saved, the new values appeared, and my own change was kept for a second look.
- **Only what was counted is deleted.** A file that arrived while the question was open stayed.
- **Honest questions.** "They can be restored for 7 days", "This cannot be undone", and a new rule that says how many files it will delete within a day.
- **Large folders.** 100,000 files could be sorted, selected and deleted, with a count while loading.
- **Addresses.** A `gs://` or console address pasted in the search box goes straight there, on any page.
- **Leaving with work running.** A download stays visible in Spanner, and quitting asks first, with "Keep it open" focused.
- **Settings and access** read like sentences, not like field names.

## Not judged

- Real Google Cloud, real smoothness, screen readers, dropping files from the Finder, and everything that opens the Finder, a browser or another app.
- Photos: I opened 38 of the supplied ones, in light and dark and both sizes, including all six with large text. My own runs were mostly dark at 1440x900.
- Sound and film were seen only in the photos. A download cut off half way finished, but I did not see it stop and go on.
- A refused download names the permission to list files. That name comes from the stand-in, so I don't count it.

# Spanner, review round 3

## TL;DR

- Nearly everything from round 2 is fixed. The serious problem is gone from the buttons: a list that stopped half way now goes on from the right place and does not repeat a change.
- It does not pass yet: Keyboard scores 3, the other six score 4.
- The keyboard has three new traps: Enter in the export window closes it without making a file, Enter in a filter on a JSON field searches for empty text, and most shortcuts stop working when Tab has moved to the title bar.
- One way to add a row twice is left: correct a mistake in the text and run the whole list again. The app gives advice beforehand, but does not ask.
- In a small window with large text, the form for query values is printed over the query itself.

## Scores

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | "sr" cut the warehouse tables to 6. `Detail.ship_to.city` contains "öteb", sorted by Total, was done without the mouse. An UPDATE written from a cell sets only that column. A join of four tables gave 8,324 rows. A plan with warnings, a new backup and a CSV export worked. |
| Clarity | 4 | Project, production mark, database and unsaved work are always in view. The mark in another project now names the project and the minutes. The save bar counts rows per table. Weak: old rows of a different query can stand under a failed statement (finding 9). |
| States | 4 | No access (with the permission named), API switched off, no instances, loading, empty table, filtered to nothing, cut connection, lost session, expired login and aborted commit each have their own message. After signing in, the next rows loaded by themselves. Weak: one offline message stays too long (finding 6). |
| Speed | 4 | 60 jumps to the end loaded 6,100 rows without trouble. An 8 second query stopped at once with Esc. A slow table (4 s) never replaced the next one clicked. I did not repeat the 100,000 row run, and the driver says nothing certain about smoothness on a real display. |
| Keyboard | 3 | Cmd+J, the arrow keys, the offered fields, operators by letter, sorting from Cmd+K, commit and a typed name all work. But findings 2, 3 and 4 are traps in everyday work: two give a wrong or missing result, and one makes the shortcuts silent. |
| Look | 4 | Calm, aligned and consistent in light and dark, at 1440x900 and 1000x700. Overlapping text only at 1000x700 with 150% text (finding 5). |
| Safety | 4 | Read-only refusal, preview, typed name for a DELETE, questions before closing, and undoing a stopped change all worked. "Run it again" after an aborted commit repeated both runs of that transaction, each once. Finding 1 keeps this from being higher: it is announced, counted in the bar and can be rolled back. |

## Findings of round 2

| Nr | Finding | Status | What I saw |
|---|---|---|---|
| 1 | "Try again" repeats changes | Mostly | Failure (503) at the second statement: "Go on from here", and one row stayed one row. After a rollback the button ran everything once. After an expired login: "You are signed in again … What ran before it is in place and does not run again", with counts 1 and 1. With a commit in between, going on ran only the rest, and "Run it again" after a second, aborted commit repeated only that rest. Left: running the whole list again (finding 1). |
| 2 | No key from editor to results | Fixed | Cmd+J goes to the first cell and back. Arrows and Space then work. It is in the shortcut list and in Cmd+K, but Cmd+K finds nothing for "result". |
| 3 | Save bar covers text | Fixed for normal use | 1000x700 at 150%, `DELETE FROM Payments`, also after a minute: everything readable. With changes in four tables and three warnings, the bar again covers the error heading. |
| 4 | Dead ends for the keyboard | Fixed | Down and nine times Right chose cells and moved the grid. "sh" and Enter took `ship_to`. "c" chose "contains". Cmd+K sorts and opens the export. Shift+F10 is in the list. Left: letters do nothing while the list of operators is open. |
| 5 | Empty text parameter | Fixed | "Type a value, choose NULL, or run again for empty text". The second Cmd+Enter runs it. |
| 6 | Row panel hides the cell | Fixed | With DeliverOn selected at the far right, the cell stayed in view. |
| 7 | "Not saved" says little | Fixed | "Not saved in Northwin…duction, 1 min", red after a minute, with a full sentence on hover. |
| 8 | Old text after signing in | Fixed | "The login ended before it was saved. You are signed in again". |
| 9 | Details | Fixed, one not tried | UPDATE sets one column. Both places say "Ready, optimizing after a restore". The cut error above the table list was not tried again. |

Left from round 1: `SELECT Detail.ship_to.sreet` still gets no hint. The stand-in answers with NULLs under a column without a name. Real Spanner probably gives an error (a guess).

## New findings

1. **Medium: running the whole list again repeats a change that is in place, without a question.**
   - Steps: editing on. Run `INSERT INTO LateRefunds … GENERATE_UUID() …; SELECT COUNT(*) FROM LateRefundz; SELECT 7` with Cmd+Shift+Enter. Correct the name and press Cmd+Shift+Enter again.
   - Happened: the INSERT ran a second time in the same transaction, and the bar said "2 rows in LateRefunds". The same happens after a 503, when you press Cmd+Shift+Enter out of habit instead of "Go on from here". The message before it does say "Run only the rest, or roll back first", but there is no button for the rest.
   - Should: ask once, with "Go on from the statement that failed" and "Roll back and run everything" as choices.

2. **Medium: Enter in the export window closes it without exporting.**
   - Steps: open Events, Cmd+K, "export", Enter. Type a folder (or a file name) and press Enter.
   - Happened: the window closed, there was no file and no message, and the typed folder was forgotten. The Export button with the same folder worked. Enter in the backup window does make the backup.
   - Should: Enter exports.

3. **Medium: Enter after the field name of a JSON column filters on empty text.**
   - Steps: open Customers, Cmd+Option+F, "Address", Enter, "city", Enter.
   - Happened: the filter `Address.city is ""` was applied at once, with "No rows fit the filters". What you type next is lost. For a protobuf column, Enter goes on to the value. A normal text column also accepts an empty value without asking, unlike a query parameter now.
   - Should: Enter goes to the value while that is empty. Empty text should be a deliberate choice.

4. **Medium: shortcuts stop when Tab reaches the title bar.**
   - Steps: open the backups of a database, press Down, then Tab once. Or press Tab four times from the rows of a table. The project button now has the focus. Press Cmd+T, Cmd+W or Cmd+F.
   - Happened: nothing, and no hint. Text typed after Cmd+T is lost, and Enter opens the project list. Closing that list with Esc does not bring the shortcuts back. Cmd+K still works, and is the way out.
   - Should: the shortcuts of the open tool work wherever the focus is in its window.

5. **Medium: the form for query values covers the SQL in a small window with large text.**
   - Steps: 1000x700, text at 150%, `SELECT * FROM Orders WHERE OrderId = @id`, run it.
   - Happened: once there is a result, `@id`, the type box and the value field are printed over the query, and neither can be read. The NULL box is outside the view. The message about an empty value is cut off at the right edge. It is fine before the first run, and at 1440x900 and 100%.
   - Should: give the form its own room, or let it scroll below the text.

6. **Small: "Can't reach Google Cloud" stays after a success.** Cut the connection during `SELECT * FROM Events`, then run it again with a good connection. 10,000 rows arrive, but the bar and "no connection" were still there after 30 seconds and another good run. A small query makes them go away. It seems to depend on results that stop at 10,000 rows (a guess).

7. **Small: the database page is cut at 1000x700 with 150% text.** The Operations tab is outside the view, also when it is the open one, and the line with the date of the database runs off the edge.

8. **Small: the save bar can still grow over the result.** Changes in four tables at 1000x700 and 150%: see round 2, finding 3.

9. **Small: details.**
   - A failed statement in a list can show the rows of an unrelated earlier query, such as a count under `SELECT 1 AS a`. The bar says "from the run before", but not from which query.
   - After an aborted commit the bar says "Nothing was saved" twice.
   - Shift+F10 without a selected cell does nothing and says nothing.

## The ranked jobs, by keyboard

1. **Look something up:** done from start to finish. It got stuck only on a field in a JSON column (finding 3).
2. **Ask a question in SQL:** done, including parameters, rows, row panel and back to the text.
3. **Fix a few rows:** done, from the cell menu to the UPDATE, and a DELETE in production with the typed name. Running a corrected list again is the weak spot (finding 1).
4. **Understand the schema:** the schema and DDL open with a key. Links to other tables were seen in photos, not followed this time.
5. **Slow query, backups, operations:** plan, backup list, a new backup and operations worked. Tab from the list leads out of the tool (finding 4).

## Not judged

- Real Google Cloud, smoothness on a real display and screen readers.
- PostgreSQL databases and web console links (not allowed here).
- Restoring and deleting a backup, dropping a table, cancelling an operation, descriptor files, renaming and moving tabs, exporting every row, and the automatic roll back after 5 minutes. Some of these were checked in round 2.
- With larger text, the SQL fell back to its normal size when the test driver switched light and dark. The buttons in Settings do not cause it. Whether a change of the Mac's own setting does was not tried.
- Light mode was judged from a part of my own runs and a selection of the supplied photos, not all of them.

## The ten old mistakes

1. A failure shown as an empty list: **not returned.** No access, API switched off and no instances read differently.
2. All tabs share one database: **not returned.** A query stayed on orders while the explorer moved to warehouse.
3. "Open as query" overwrites a tab: **not returned.** The button beside the SQL opened a new tab next to an existing query.
4. Partitioned updates report 0 rows: **not returned.** "At least 844 rows were changed".
5. Partitioned is the default: **not returned.** It is a menu choice with a count and an explanation.
6. Statements judged by their first word: **not returned.** A DELETE after a hint and a comment was refused in read-only, and a WITH after comments that name DELETE and UPDATE ran as a read.
7. NULL as text, and numbers guessed: **not returned.** NULL, empty text and the word NULL look different. The requests themselves were not inspected.
8. Pages without an order: **not returned.** `ORDER BY Total, OrderId`, and row numbers matched EventId at 6,000.
9. Only the first 200 items (buckets): **does not apply.** No such limit was seen here; 6,100 rows loaded.
10. A slow older answer replaces a newer one: **not returned.** A table that took 4 seconds did not replace the one clicked after it.

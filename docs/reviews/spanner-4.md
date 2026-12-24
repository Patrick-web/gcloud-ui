# Spanner, review round 4

## TL;DR

- It passes: all seven scores are 4. I found nothing that loses data or gives a wrong answer without a sign.
- Of the nine findings of round 3, eight are fixed. One is partly fixed: with large text in a small window, a long save bar still pushes texts over each other.
- The question that stops a change from being made twice can still be missed: press Format between the two runs, and the change is made again without a question. The bar shows the higher count, and it can be rolled back.
- Four things will annoy a daily user: long numbers are cut off in results, long column names are cut off in the row panel, a refresh loses your place, and the menu of a nested field needs a mouse.
- Restoring and deleting a backup, dropping a table, exporting 100,000 rows and the automatic undo after 5 minutes were tried this time, and all worked.

## Scores

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | "qmw" found one table among 312. A filter on `Detail.ship_to.city` was done with the keyboard. All 100,000 rows of Events were exported to CSV, each once. Backup, restore, schema, plan and lists of statements work from start to finish. Weak: cut numbers and cut column names (findings 2 and 3). |
| Clarity | 4 | Project, production mark and database are always in view. Old rows now say which query they come from. The restore window says what is made and that no other database changes. Weak: an open transaction in another tab of the same project shows only as a small lock (finding 8). |
| States | 4 | No access (with the permission), API switched off, no instances, loading, expired login, cut connection, aborted commit, lost commit answer and a dropped table each have their own message. A cut result kept its 199 rows, marked as incomplete. Weak: a refresh throws away most loaded rows (finding 4). |
| Speed | 4 | All 100,000 rows were loaded by jumping to the end, and the arrow keys still answered. An 8 second query did not hold up opening three tables, and stopped with Esc. The driver cannot prove smoothness on a real display. |
| Keyboard | 4 | The three traps of round 3 are gone. Backups were restored and deleted, and a table dropped, with typed names and Enter. Weak: the menu of a nested field (finding 5), and smaller gaps (findings 6, 7 and 10). |
| Look | 4 | Calm and aligned in light and dark, at both sizes. The query values and the database page now fit at 1000x700 with 150% text. Texts overlap in one extreme case (finding 9). |
| Safety | 4 | Preview, typed names, the question before closing, "It is not known whether this was saved" and the undo after 5 minutes all worked. A wrong name was refused for a backup and a table. Finding 1 keeps it from being higher. |

## Findings of round 3

| Nr | Finding | Status | What I saw |
|---|---|---|---|
| 1 | Running a whole list again repeats a change | Fixed for the reported steps | "Some of this is in the open transaction already", with Cancel, "Roll back and run everything" and "Run only the rest". It also worked with a new statement put in front, with another order, and with a comment added. Left: after Format it does not ask (new finding 1). |
| 2 | Enter in the export window makes no file | Fixed | Enter in the folder and in the name field both made the file. The folder was remembered, and a second file became "Events 2". |
| 3 | Enter after a JSON field filters on empty text | Fixed | It goes to the value and says "Type a value, or press Enter again for empty text". "Cork" then gave 47 rows. Email asks too. |
| 4 | Shortcuts stop in the title bar | Fixed | After closing the project list and the app menu with Esc, Cmd+T, Cmd+W and Cmd+F worked. |
| 5 | Query values cover the SQL in a small window | Fixed | At 1000x700 and 150%, with one and two values, before and after a result: everything readable. |
| 6 | "Can't reach Google Cloud" stays | Fixed | The bar went away with the next good run of `SELECT * FROM Events`, twice. |
| 7 | Database page is cut | Fixed | All four tabs are in view and the line with the date wraps. |
| 8 | Save bar grows over the result | Partly | The bar has its own room and the buttons stay. The status line is now printed over the error text (finding 9). |
| 9 | Details | Fixed | "These rows are from the run before: SELECT 1 AS a". "Nothing was saved" appears once. Shift+F10 without a cell opens the menu of the first cell. |

## New findings

### High

None.

### Medium

1. **After Format, running a list again repeats a change without a question.**
   - Steps: editing on. Run `INSERT INTO LateRefunds …; SELECT COUNT(*) FROM LateRefundz; SELECT 7` with Cmd+Shift+Enter. The second statement fails. Press Cmd+Shift+F, then Cmd+Shift+Enter.
   - Happened: no question. The INSERT ran again and the bar said "2 rows in LateRefunds". The message on screen promises the opposite: "Run the list again to choose". It happens with keywords already in capitals, so different spaces and line breaks are enough. An added comment does not cause it.
   - Related: when you correct the INSERT itself (amount 1 to 2), the old and the new row both stay, also without a question.
   - Should: compare statements without their spacing. If a list that stopped is run again with a changed first part, ask as well.

2. **Long whole numbers are cut off in query results.**
   - Steps: run `SELECT 9007199254740993123 AS id, 1234567890123456 AS small`.
   - Happened: the cells show "900719925474099…" and "123456789012…", with plenty of empty room beside them. Two different long keys can look the same. The row panel shows all digits. I did not try a table with such keys.
   - Should: make a number column wide enough for its values. 19 digits is normal for a Spanner key.

3. **Long column names are cut off in the row panel.**
   - Steps: open QualityMeasurementWide in warehouse and press Space on a row.
   - Happened: 80 lines all say "MeasurementOf…", so you cannot tell which value belongs to which column. No hint came on hovering. Dragging the panel to twice its width helped, but most names were still cut at the end. I found no way to widen it with the keyboard. With the last column selected, the panel still opened at the first column.
   - Should: let the name wrap, as values do, and open at the selected column.

4. **A refresh loses your place.**
   - Steps: open Events, go down until 500 rows are loaded, select row 398, press Cmd+R.
   - Happened: 200 rows were left, the view stood at rows 77 to 100, and no selected cell was in view. With all 100,000 rows loaded, it went back to row 1,000.
   - Should: read again as far as the place you were looking at, and keep the selected row.

5. **The menu of a nested field works only with the mouse.**
   - Steps: Space on a row of Orders, Tab to the values, Down to `Detail.total.currency`, Shift+F10 or Enter.
   - Happened: nothing. A right click there offers "Copy the value", "Copy the path" and "Only rows with this value". Folding with Left does work. The filter bar is a way around it for filtering.
   - Should: Shift+F10 opens the same menu, as in the grid.

### Small

6. **With several empty query values, the keyboard goes to the last one.** Run `… WHERE OrderId = @id AND Total > @min`: both are marked, but `@min` gets the focus, so the order number is typed into the wrong field. It should be the first.
7. **Cmd+K does not know the backup actions.** With a backup selected, "restore" says "Nothing matches". Shift+Tab from the list does reach the buttons.
8. **An open transaction is easy to forget in the same project.** In another tab, only a small lock on the first tab shows it, also shortly before the undo at 5 minutes. Another project gets a clear mark in the title bar.
9. **Overlapping text with a very long save bar.** At 1000x700 and 150%, with changes in four tables and a failed statement, "Failed · 0 ms" is printed over "Unrecognized name: nope", and the last warning in the bar is cut in half.
10. **Small keyboard gaps.**
    - Esc in "Find a table" does not clear it, although the shortcut list says "Clear the search".
    - Cmd+J from a query value goes to the SQL, not to the rows.
    - Cmd+J in a table tab, with the focus in the table list, does nothing.
11. **Details.**
    - Quitting during an export leaves a half file with the ending `.part` (seen when the test driver quit the app). Stopping it with the button cleans up, but gives no message.
    - The message about the undo after 5 minutes stays over the status line. It still says "Nothing was changed" beside a new open transaction.
    - A result column without a name, such as `COUNT(*)`, has an empty header.
    - The table list shows a refused refresh in a very narrow column of seven lines.
    - A dropped table still says "0 rows, all loaded" under "There is no table LateRefunds here".
    - The question before a DELETE of one row says "they cannot be brought back".

## The ranked jobs, by keyboard

1. **Look something up:** done. Table by initials, nested filter, row panel and folding. Stuck on the menu of a nested field (finding 5).
2. **Ask a question in SQL:** done. Field names inside a protobuf column were offered after `o.Detail.`. Two empty values sent me to the wrong field (finding 6).
3. **Fix a few rows safely:** done, from the cell menu to an UPDATE with only that column. Commit from Cmd+K worked. Weak spot: Format (finding 1).
4. **Understand the schema:** done. Key, indexes, foreign keys and child tables are on one page. I did not follow the links.
5. **Slow query, backups, operations:** done. The plan marks "Reads the whole table". A restore moved to Operations by itself, showed its progress and ended as "Done".

## Not judged

- Real Google Cloud, smoothness on a real display and screen readers.
- PostgreSQL databases and web console links (not allowed here).
- Cancelling an operation, descriptor files, renaming and moving tabs, saved queries, and what the copy actions put on the clipboard.
- Signing in again half way was seen up to the message with "Sign in". I did not repeat the login itself.
- Photos: 14 of the supplied ones opened, in light and dark and both sizes. The rest was judged from my own runs, mostly dark at 1440x900.
- The stand-in gave no name for an alias with a space (`a b`). Probably the stand-in and not the app (a guess).

## The ten old mistakes

1. A failure shown as an empty list: **not returned.** No access, API off and no instances read differently.
2. All tabs share one database: **not returned.** Each query shows its own database beside Run, and an open table stayed when the explorer moved to warehouse.
3. "Open as query" overwrites a tab: **not returned.** Writing an UPDATE from a cell opened a new tab. I did not press "Open as a new query" itself.
4. Partitioned updates report 0 rows: **not run this time.** The question in the photos says that Spanner tells only the least number of rows.
5. Partitioned is the default: **not returned.** UPDATE and DELETE opened a transaction.
6. Statements judged by their first word: **not returned.** A DELETE behind a hint was held in a transaction, and WITH and a hinted SELECT with "DROP TABLE" in its text ran as reads.
7. NULL as text, and numbers guessed: **not returned.** NULL, "NULL" and empty text look different. The requests themselves were not inspected.
8. Pages without an order: **not returned.** Row numbers matched EventId up to 100,000, and sorting added the key.
9. Only the first 200 items (buckets): **does not apply.** All 100,000 rows loaded.
10. A slow older answer replaces a newer one: **not returned.** Three quick clicks during a slow query ended on the last table. I did not slow down a table itself.

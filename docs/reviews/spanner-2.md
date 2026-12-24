# Spanner, review round 2

## TL;DR

- The findings of round 1 are fixed, apart from a few small leftovers. The tool is deep, calm and quick, and none of the ten old mistakes came back.
- It does not pass yet: Safety and Keyboard score 3, the other five score 4.
- The serious new problem: when a list of statements stops half way, "Try again" also repeats the changes that had already worked. A row is then added twice, and one press on Commit saves both.
- After running a query there is no practical way to reach the results without a mouse.
- In a small window with large text, the bar that asks to save or undo is printed over other text and becomes hard to read.

## Scores

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | "sr" cut the warehouse tables to 6. A filter on `Detail.ship_to.city` contains "öteb" worked. So did the row panel, the jump from an order to its customer, sorting, a query of 20,000 joined rows, a plan, a restored backup opened and read, a schema change and a CSV export. Small gap: an empty text parameter (finding 5). |
| Clarity | 4 | Project, production mark, database and unsaved work are always in view. Twin tabs name their database, and a preview tab says "preview". Weak spot: the "Not saved" mark does not name the project (finding 7). |
| States | 4 | No access, API switched off, no instances, loading, filtered to nothing, empty table, 503, quota, stopped query, expired login and lost commit answer each have their own message. Old rows stay with a bar above them. One message is out of date after signing in (finding 8). |
| Speed | 4 | Rows loaded past 16,000 at 100 a page without trouble. 150 Page Down presses took about 1.7 seconds longer than 150 idle frames in the driver, about 11 ms each. An 8 second query stopped at once with Esc. A slow first table never replaced the last one clicked. I did not repeat the 100,000 row run of round 1. |
| Keyboard | 3 | Finding a table, a nested filter, the row panel, commit, roll back, the plan and operations all work. But no key goes from the editor to the results (finding 2), and the arrow keys and the filter have dead ends (finding 4). |
| Look | 4 | Consistent and aligned in light and dark, at 1440x900 and 1000x700. The overlapping text appeared only at 1000x700 with 150% text (finding 3), but it hits the most important bar. |
| Safety | 3 | Read-only refusal, preview, typed names, questions before closing or switching, the 5 minute roll back and the lost commit answer all worked. Finding 1 can store a change twice. |

## Findings of round 1

| Nr | Finding | Status | What I saw |
|---|---|---|---|
| 1 | "Run in pieces" gives no warning | Fixed | Without WHERE: "The DELETE reaches every row of Payments", 4,138 rows. With WHERE: 1,396 rows. `WHERE 1=1` is recognised too. When counting fails, it says so and keeps the warning. |
| 2 | Shortcuts stop after an empty filter | Fixed | New filter, schema, Cmd+F, Cmd+T and typing all worked. After clicking Roll back and Commit, also with a typed name, typing went to the editor. Left over: nothing shows the focus right after the empty result. |
| 3 | Switching project hides a transaction | Fixed | An amber "Not saved" stands in the title bar of the other project. One click leads back to the open transaction. After 5 minutes the message names Northwind Production. |
| 4 | Row numbers lose a digit | Fixed | 15977 to 16000 shown in full at 100 rows a page. |
| 5 | Nested fields typed from memory | Mostly | The filter lists the names and refuses a wrong one with the list of right ones. The editor offers names at every level. Not done: `Detail.ship_to.sreet` in a query gets no hint and answers "No rows". Real Spanner probably gives an error there (a guess). |
| 6 | Same table in two databases | Fixed | "Orders · orders-restored" beside "Orders preview · orders". |
| 7 | Expired login with several statements | Fixed | Three reads continued by themselves after signing in. With changes in the list it asks first, which is right, but see finding 1. |
| 8 | Messages stay over the grid | Fixed | The schema message was gone within 12 seconds. The export message has a close button. |
| 9 | Transaction kept after a failed commit | Fixed | After signing in again, a CREATE TABLE worked at once. |
| 10 | Details | Mostly | Fixed: preview mark, key column stays in view, time in the history, typing in the Column box, export folder remembered. The repeated warning was not tried again. New values without the old ones is a written decision. |

## New findings

1. **High: "Try again" and "Run again" repeat changes that had already worked.**
   - Steps: with editing on, run `INSERT INTO LateRefunds … GENERATE_UUID() …; SELECT COUNT(*) FROM LateRefunds` with Cmd+Shift+Enter. Let the service fail (503) at the second statement. Press "Try again" in its result.
   - Happened: the INSERT ran a second time in the same open transaction. The count was 2, the bar said "2 rows in LateRefunds", and Commit saved both. The same happens with "Run again" after an expired login: "1 row in LateRefunds, 1 row in Orders" became 2 and 2, with `Total = Total + 1` applied twice. The text above that button says "It did not run", which is true only for the failed statement.
   - Should: go on from the statement that failed, or roll back first and run everything again. The button should say which.

2. **Medium: no key leads from the editor to the results.**
   - Steps: Cmd+T, write a SELECT, Cmd+Enter. Try to select a row without the mouse.
   - Happened: Tab goes into the SQL text, Cmd+K finds nothing for "result", and the shortcut list has no entry. The only way I found was Cmd+Y and then Shift+Tab 11 times. Reading a full row, copying it, or using its menu after a query therefore needs the mouse.
   - Should: one shortcut that moves between editor and results, shown in the list.

3. **Medium: the transaction bar covers other text in a small window with large text.**
   - Steps: 1000x700, text at 150%, run `DELETE FROM Payments`.
   - Happened: "Not saved yet", the row count and the status line are printed on top of each other. After a minute one more warning is added and the bar also covers the rows. It is fine at 100% and 125%. The supplied photo at 150% shows a one-row change, where the text is short.
   - Should: give the bar its own room, or shorten it.

4. **Medium: small dead ends for the keyboard.**
   - Open a table with Cmd+F and Enter, press Down, then Right nine times: the whole row stays selected, no cell is chosen and the grid does not move sideways. Cmd+Up or Cmd+Down first does choose a cell, but nothing says so. Without a cell, the menu (Shift+F10) has no filter, sort or copy for the value.
   - In a filter, typing "sh" shows the single name `ship_to…`, but Down and Enter do not take it. Enter gives an error, shown under Value and not under the field.
   - The box with "is" and "contains" ignores typed letters, unlike the Column box. Tab in its open list jumps to the project button in the title bar while the list stays open.
   - Cmd+K finds nothing for export, sort, update, commit or transaction. Shift+F10 is not in the shortcut list.

5. **Small: an empty text parameter runs as empty text.** `WHERE OrderId = @id` with nothing filled in answers "No rows". A number parameter says "Type a value, or choose NULL".

6. **Small: opening the row panel can hide the selected cell.** Select PlacedAt, at the far right, and press Space: the grid gets narrower and the cell is out of view.

7. **Small: the "Not saved" mark says little.** The project name is only in its hidden label for screen readers and tests; I did not check for a tooltip. The mark looked the same at 1 minute and at more than 3 minutes, while the bar in the project itself warns after one.

8. **Small: old text after signing in.** After a commit that failed on an expired login, the bar still says "Your Google Cloud session has expired. Sign in again" once signed in.

9. **Small: details.**
   - "Write an UPDATE of this row" sets every column, so columns you leave alone can overwrite newer values from someone else.
   - The same database state is called "Optimizing after a restore" in the picker and "Ready, being tidied" on the instance page.
   - The error above the table list is cut to "You don't have a…".

## Not judged

- Real Google Cloud, smoothness on a real display and screen readers.
- PostgreSQL databases and web console links (not allowed here).
- Running the written UPDATE of a row with a protobuf column: the stand-in does not know `FROM_BASE64`. The same goes for a WITH after a hint, and for nested fields after an alias in a SELECT.
- Decoding bytes with a descriptor file, cancelling an operation, moving and renaming tabs, deleting a backup, and exporting every row (only the loaded rows were exported this time).
- Light mode was judged mostly from the supplied photos. My own runs were mostly dark.

## The ten old mistakes

1. A failure shown as an empty list: **not returned.** No access and API switched off say so; a project without instances reads differently.
2. All tabs share one database: **not returned.** Each query shows its own, and switching it with an open transaction asks first.
3. "Open as query" overwrites a tab: **not returned** for the row menu, which opened a new tab. The button beside the SQL was not pressed this time.
4. Partitioned updates report 0 rows: **not returned.** "At least 1,396 rows were changed".
5. Partitioned is the default: **not returned.** It is a menu choice with a warning, a count and an explanation.
6. Statements judged by their first word: **not returned.** An INSERT behind a comment and a GRANT were refused in read-only, and a DELETE behind a comment and a hint was recognised.
7. NULL as text, and numbers guessed: **not returned.** NULL, empty text and the word NULL look different, also in the CSV. The requests themselves were not inspected.
8. Pages without an order: **not returned.** Sorting by Total gave `ORDER BY Total, OrderId`, and row numbers matched EventId up to 16,000.
9. Only the first 200 items (buckets): **does not apply.** No such limit was seen; 16,100 rows loaded.
10. A slow older answer replaces a newer one: **not returned.** Four tables clicked quickly with a slow first answer; the last one stayed.

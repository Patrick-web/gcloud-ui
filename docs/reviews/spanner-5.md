# Spanner, review round 5

## TL;DR

- It does not pass yet: Clarity and Keyboard score 3, the other five score 4. The new look itself is good: calm, consistent, and always clear about project and database at normal sizes.
- The serious problem: select three rows, then sort or filter, and the app still says "3 rows selected", but they are three other rows. Export then writes the wrong rows to the file.
- Sorting also leaves you in the middle of the list, so the first number you see is not the smallest one.
- The most used shortcut fails the second time: Cmd+F puts the new word behind the old one, and nothing is found.
- All larger findings of round 4 are fixed. Changes in production are still well guarded, with one surprise: "Switch editing on" also runs the waiting UPDATE.

## Scores

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | "sr" cut the warehouse tables to 6. A filter on `Detail.ship_to.city` was built with the keyboard, with the field name completed. Row panel, parameters, plan, saved query, backup and export worked. Weak: selected rows in a query result have no Copy and Export bar (finding 6). |
| Clarity | 3 | Project, production mark, instance and database stand at the top, and "not saved" is on the tab. But a selection silently becomes other rows (finding 1), a sorted table opens in the middle (finding 2), and sorting a cut-off result gives a wrong smallest value without a word (finding 5). |
| States | 4 | No permission (named), API off, no instances, loading, 503, no connection, expired login, stopped and empty each have their own message. Old rows stay with a bar and "Try again". |
| Speed | 4 | 58,500 rows were loaded by jumping to the end 110 times, and Page Up and the row panel still answered. A 20 second query stopped with Esc. Three quick clicks on slow tables ended on the last one. The driver cannot prove smoothness on a real display. |
| Keyboard | 3 | Most jobs work without a mouse, and the menu of a nested field and Cmd+K for backups now do too. But Cmd+F fails on its second use, in the job done dozens of times a day (finding 3), and Cmd+J does nothing from the table list (finding 7). |
| Look | 4 | One system in light and dark, at 1440x900 and 1000x700. Numbers line up on the right, menus and questions match. Weak: the open tab is hardly visible in light, and small alignment faults (findings 9 and 10). |
| Safety | 4 | A DELETE behind a comment was refused in read-only. With editing switched off again, Commit was blocked from the shortcut and from Cmd+K. A wrong table name did not commit. Dropping a column or an index asks for its name. Finding 4 keeps it from being higher. |

## Findings

1. **Serious: selected rows become other rows after a sort or a filter.**
   - Steps: open Orders. Click ORD-1000001, press Shift+Space, then Shift+Down twice: "3 rows selected". Click the heading Total. Press Export…, then Enter.
   - Happened: the bar still said "3 rows selected". The file held ORD-1003805, ORD-1001694 and ORD-1000486, none of which I had selected. A filter (Status is LATE) did the same with two rows, and so did sorting a query result. The app keeps the line numbers, not the rows.
   - Same cause, after a refresh: with the row panel open on ORD-1000003 in Payments, I deleted the payment of ORD-1000000 in a query, committed, and pressed Cmd+R in Payments. The panel now showed ORD-1000004.
   - Should: keep the selection by key, or clear it when the order, the filter or the rows change.

2. **Medium: after sorting or filtering, the table stands in the middle.**
   - Steps: open Events, click a cell, press Page Down three times, click the heading Value.
   - Happened: the view showed rows 54 to 74 of the new order. The first value in view was 0.57, not the smallest. Sorting the other way and adding a filter also stayed at row 54. Only the line numbers give it away. Running a changed query does start at the top.
   - Should: a new order or filter starts at row 1. Only a refresh keeps the place.

3. **Medium: Cmd+F does not replace the old search.**
   - Steps: Cmd+F, type "customers", Enter. The table opens. Cmd+F again, type "orders".
   - Happened: the field said "customersorders", with "No table or query matches". You have to press Cmd+A or Esc first, every time.
   - Should: Cmd+F selects the text that is there, so typing replaces it.

4. **Medium: "Switch editing on" also runs the statement, and does not say so.**
   - Steps: production project, read-only. Write `UPDATE Orders SET Total = Total + 1 WHERE OrderId = 'ORD-1000001'`, press Cmd+Enter, then click "Switch editing on".
   - Happened: the UPDATE ran at once. The question shows neither the statement nor that it will run. If you then press Cmd+Enter, as the words suggest, it runs twice: Total went from 67.22 to 69.22. The bar said "2 rows in Orders", though only one row is touched. The supplied photo `transaction-light-1440.png` shows it too: 19 rows below the grid, 38 in the bar.
   - It stays in an open transaction and can be rolled back, so nothing is lost by itself.
   - Should: "Switch on and run", with the statement shown, or only switch on. The bar should say that the same rows were changed twice, or name the number of statements.

5. **Medium: sorting a cut-off result gives a wrong first row.**
   - Steps: run `SELECT EventId, Value FROM Events` (100,000 rows, of which 10,000 are shown). Click the heading Value.
   - Happened: the first row was event 725 with 0.02. `ORDER BY Value` gives event 26197 with 0.0, and two more rows before 725. The line below still says "First 10,000 rows", but nothing says that only those were sorted.
   - Should: say "Sorted within the first 10,000 rows", or offer to run it again with ORDER BY.

6. **Small: no selection bar in query results.** In a query result, Cmd+J, Down, Shift+Space, Shift+Down selects two rows. No "2 rows selected" with Copy and Export appears, as it does in a table. The tool's document promises it for a grid.

7. **Small: Cmd+J does nothing from the table list.** Click Events in the side column and press Cmd+J, then Cmd+Down. The focus stays in the list. This was already in round 4.

8. **Small: in a small window with very large text, the database name disappears.** At 1000x700 and 150%, in a production project with editing on, only an icon is left of the database at the top, and the instance is gone. A table tab then names its database nowhere. A query tab does. At 125% it is fine. At that same size, a transaction over four tables cuts off its last warnings behind the buttons.

9. **Small: the open tab is hard to see in light.** Its background is `#ffffff` on `#fdfdfd`; only slightly darker text marks it. With seven tables open I had to search for it. In dark it is clear. In the photos at 1000 wide (`query-running-light-1000.png`), the open tab is also cut to "Quer" or pushed out of view after the window became smaller. New tabs made in a small window were in full view.

10. **Small: details of the look.**
    - With two query values, the fields do not start on one line, because the boxes for STRING and NUMERIC have different widths.
    - The example "12.5" in an empty number field looks like a value that is filled in.
    - The line for a new filter sits directly against the toolbar above it.
    - Questions have twice as much room below the buttons as at the sides, but "Switch editing on" does not.
    - `docs/DESIGN.md` promises a tick box on hover in the place of the line number, and group headings in capitals. The grid shows no tick box, and "Tables" and "Manage" are not in capitals.

11. **Small: other details.**
    - After a failed refresh, "Google Cloud had a problem" stays above the table list until you press Try again there, also when everything else loads again.
    - The list of shortcuts has no search, though the design document asks for one.

## Findings of round 4

| Nr | Finding | Status | What I saw |
|---|---|---|---|
| 1 | Format and run again repeats a change | Fixed | It asks, with "Run only the rest". A corrected INSERT now asks too. |
| 2 | Long numbers cut off | Fixed | 19 digits in full (photo). |
| 3 | Long column names in the row panel | Fixed | Names wrap (photo). The panel opens at the selected column. |
| 4 | A refresh loses your place | Fixed | 400 rows and row 297 stayed. It led to findings 1 and 2 (a guess about the cause). |
| 5 | Menu of a nested field by keyboard | Fixed | Shift+F10 opened it. |
| 6 | Empty query values | Fixed | The first one gets the focus. |
| 7 | Backup actions in Cmd+K | Fixed | "restore" offers "Restore nightly-2026-12-23…". |
| 8 | Open transaction easy to forget | Fixed | "not saved" in amber on the tab. |
| 9 | Text over text with a long save bar | Mostly | Nothing overlaps, but warnings are cut (finding 8). |
| 10 | Small keyboard gaps | Partly | Esc clears the search and Cmd+J from a value goes to the rows. Left: finding 7. |
| 11 | Details | Partly tried | Columns without a name now say "no name". The rest was not tried again. |

## What works well

- The path at the top and one side column make it quick to see where you are.
- A list that stops half way is handled better than in any tool I know: it says what is in place and lets you choose.
- The app notices that a project looks like production, and offers to mark it.
- Failures always stand where the result would be, name the permission, and keep old rows.
- Tabs and the open table come back after a restart.

## Not judged

- Real Google Cloud, smoothness on a real display, screen readers, PostgreSQL databases and web console links.
- What the copy actions put on the clipboard. I did not want to overwrite the user's clipboard.
- Restoring and deleting a backup, cancelling an operation, running in pieces, a lost commit answer and dropping a table were seen as questions or photos, not carried out. The undo after 5 minutes was not waited for; the warning after one minute was seen.
- 36 of the supplied photos were opened, in light and dark and both sizes.

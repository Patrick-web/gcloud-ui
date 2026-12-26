# Spanner, review round 6

## TL;DR

- It does not pass yet: Clarity scores 3, the other six score 4.
- The faults of round 5 are fixed, the serious one too: selected rows now stay the same rows, or the selection is cleared. One small part is left, at the largest text size.
- What keeps Clarity at 3 is new to these reviews: after you choose another database, the top of the window names that one, while the open table still shows rows of the old one. Nothing on the screen says so.
- The new question "Switch on and run" shows the statements, but a longer list is cut off without a sign. In my test the hidden part deleted a whole table. Nothing is saved before you commit.
- This was a small round: the old findings, the low scores and what lies next to them.

## Scores

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | "sr" cut 313 warehouse tables to 6. Selected rows in a query result now have Copy and Export, and the file held exactly the two rows I chose, also after sorting. Tick boxes select separate rows with the mouse. "Write a DELETE of this row" opened in the right database. Weak: a right click drops the selection (finding 4). |
| Clarity | 3 | Better: a sort or a filter starts at row 1, selections stay true, and a sorted part says "Only these rows are sorted". But after a switch to "warehouse" the path says warehouse above rows of "orders", also while I clicked, sorted and opened a row there (finding 1). With two databases that hold the same tables, nobody could tell. |
| States | 4 | A failed refresh kept the old rows with a bar, and both bars went away by themselves when Google Cloud answered again. No permission names the permission and project. A stopped query says that the rows are from the run before. An aborted transaction says that nothing was saved. |
| Speed | 4 | A query slowed to 20 seconds stopped with Esc after 1.3 s, with the old rows in view. Sorting 10,000 result rows and loading 10,000 more were done within the 0.8 and 1.5 s I waited. Smoothness on a real display can't be judged through the driver. |
| Keyboard | 4 | Cmd+F twice now replaces the old word. Cmd+J goes from the table list to the rows and back, and arrows work after a click on a heading. The list of shortcuts has a search. Weak: the cut-off statements in the question can't be scrolled with the keys I tried (finding 2). |
| Look | 4 | The open tab is now clear in light, and stays whole when the window shrinks to 1000x700 with seven tabs open. Query values line up, questions have even room. Weak: the last line of the save bar touches the buttons at 150% (finding 5). |
| Safety | 4 | A DELETE behind a comment was stopped in read-only, with Cancel focused. A wrong table name did not commit. Closing the tab asked first. The question now says that the statement runs. The DELETE it did not show (finding 2) was named in the save bar afterwards, with a warning, and could be rolled back. |

## Findings

1. **Medium: the path at the top names another database than the rows on screen.**
   - Steps: open Orders in the database orders. Press Cmd+O, type "warehouse", Enter.
   - Happened: the path says "Commerce main / warehouse" and the side column shows the warehouse tables. The open tab still shows Orders from the database orders. Clicking a cell, sorting by Total and opening the row panel changed nothing: the path kept saying warehouse. The tab, a hover over it and the Export question don't name the database either. Only a click on the tab itself brings the path back. A query tab does show its own database beside Run.
   - It costs most with a test and a live database that have the same tables. New statements are safe: "Write a DELETE of this row" opened a query on orders.
   - Should: the path follows the tab you work in, or a table tab of another database says which one, as a query tab does.

2. **Medium: "Switch on and run" hides part of what will run.**
   - Steps: production project, read-only, 1440x900. Write three UPDATEs (Orders, Customers, Payments) and then `DELETE FROM OrderLines WHERE TRUE`. Press Cmd+Shift+Enter.
   - Happened: the box shows the three UPDATEs and ends exactly there. No scrollbar, no "1 more", and the text says "The statement below". The DELETE appears only if you scroll inside the box with the mouse. Down, Page Down and End did not move it, and neither did Page Down after Shift+Tab. After "Switch on and run", 9,990 rows of OrderLines were deleted in the open transaction. The save bar then said so.
   - Should: name the number ("4 statements run right after"), show that there is more, and let the keyboard scroll it.

3. **Small: with rows selected, the warning about a partly sorted result is gone.**
   - Steps: run `SELECT EventId, Value FROM Events`, press Cmd+J, Shift+Space, Shift+Down, then click the heading Value.
   - Happened: the bar "2 rows selected" takes the place of the whole status line, so neither "First 10,000 rows", "Only these rows are sorted" nor "Load more" is in view. The first value is 0.02, while the real smallest is 0.0.
   - Should: keep the warning in view beside the selection.

4. **Small: a right click on a selected row drops the selection.**
   - Steps: in Orders, select three rows with Shift+Space and Shift+Down. Right-click the second one.
   - Happened: the selection was gone, also after Esc, and the menu offers only things for one row.
   - Should: keep the selection when the click is inside it, and offer "Copy 3 rows".

5. **Small: at 150% in a 1000x700 window, the last line of the save bar is clipped.**
   - Steps: run the list of finding 2, make the window 1000x700 and press Cmd+= five times.
   - Happened: the bottom of the letters in "The DELETE reaches every row of OrderLines" is cut off, directly above the buttons. It can still be read. The same after one minute, when the bar gets longer.
   - Should: room for the whole line.

## Findings of round 5

| Nr | Finding | Status | What I saw |
|---|---|---|---|
| 1 | Selected rows become other rows | Fixed | Sort or filter in a table clears the selection. In a result it follows the rows, and the file was right. After a refresh with one selected row deleted elsewhere, the other two stayed selected. The row panel stayed on ORD-1000003. |
| 2 | Table stands in the middle after a sort or filter | Fixed | From row 54, sorting Events by Value started at row 1 with 0.0. |
| 3 | Cmd+F does not replace the old search | Fixed | "customers", Enter, Cmd+F, "orders" gave "orders". |
| 4 | "Switch editing on" also runs the statement | Fixed | "Switch on and run", with the statement shown. The bar says that a row changed twice is counted twice. New weakness: finding 2. |
| 5 | Sorting a cut-off result | Fixed | "Only these rows are sorted. Add ORDER BY to sort all of them". Hidden while rows are selected: finding 3. |
| 6 | No selection bar in query results | Fixed | "2 rows selected" with Copy and Export. |
| 7 | Cmd+J from the table list | Fixed | It went to the rows, Cmd+Down reached row 100, Cmd+J went back. |
| 8 | Small window with very large text | Partly | The database name stays in view, all warnings are there. The last line is still clipped: finding 5. |
| 9 | Open tab hard to see in light, cut in small windows | Fixed | Clear at both sizes, and whole after shrinking. |
| 10 | Details of the look | Fixed | Fields line up, "such as 12.5", room around the filter line, even room in questions, a tick box on hover, headings in capitals. |
| 11 | Other details | Fixed | The bar above the table list went away by itself. The shortcuts have a search. |

## What works well

- A selection can be trusted now, also when rows disappear in between.
- The save bar says plainly what is open, for how long, and that a DELETE reaches every row.
- After Esc, the app says which run the old rows belong to.
- Cmd+F, a few letters and Enter is now a quick way through many tables.

## Not judged

- Real Google Cloud, smoothness on a real display, screen readers, and what the copy actions put on the clipboard.
- Schema changes, backups, operations, plans, saved queries and the emulator: not part of this round.
- The supplied photos were not opened again; every picture I judged was taken in this round.

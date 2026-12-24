# Spanner, review round 1

## TL;DR

- This is a deep and fast tool that a daily user could work in. Finding tables, reading nested data, changing rows with a preview, backups and restores all worked.
- It does not pass yet: Keyboard and Safety score 3, the other five score 4.
- The most dangerous way to delete, "Run in pieces", does not say that a DELETE reaches every row. The safer way does say it.
- After a filter that finds nothing, the Spanner shortcuts stop working until you use the mouse.
- None of the ten old mistakes came back.

## Scores

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | "sr" cut 313 tables to 6. Filtering Orders on the protobuf field `Detail.ship_to.street` gave 15 rows. Row panel, copy as CSV, JSON and INSERT, a written UPDATE, plan, measured run, export of all 5,000 rows, backup, restore and backup delete worked. Missing: names of nested fields in the filter and in completion (finding 5). |
| Clarity | 4 | Project, production mark, instance and database are always in view, and each query shows its database beside Run. Weak spots: two tabs both called "Orders" from different databases, and nothing that tells a preview tab from a kept one (findings 6 and 10). |
| States | 4 | No permission (names the permission and project), quota, service down, expired login, stopped query, filtered to nothing and empty table each have their own message. One result keeps saying the login has expired after signing in (finding 7). |
| Speed | 4 | All 100,000 Events rows loaded in about 9 seconds of paging at 1,000 a page. After that a key press took 66 ms and a scroll 69 ms on average through the driver, where an idle frame also takes 66 ms. A slow query stopped at once with Esc. Smoothness on a real display was not judged. |
| Keyboard | 3 | Table search, grid, cell menu, history, run, commit and roll back work without a mouse, and the shortcut list is good. But the focus is lost in a very common state, and then most of the tool stops answering (finding 2). |
| Look | 4 | Calm, consistent and aligned in light and dark, and usable at 1000x700 with 150% text. Row numbers lose their first digit from 10,000 (finding 4), and some messages stay over the grid (finding 8). |
| Safety | 3 | Read-only refusal, preview, typed names for DELETE, DROP and backup delete, the question on closing a tab and on quitting, and the roll back after 5 minutes all worked. Findings 1 and 3 are open. |

## Findings

1. **High: "Run in pieces" does not warn that every row will go.**
   - Steps: in a production project with editing on, write `DELETE FROM Payments`, open "More ways to run", choose "Run in pieces, without a transaction…".
   - Happened: the question explains the method and asks for the table's name. It does not say that there is no WHERE, or how many rows are reached. The normal run of the same kind of statement says "4,138 rows" and "The DELETE reaches every row of Payments".
   - Should: give the same warning, and a row count or an estimate. This is the run that cannot be undone.

2. **High: the keyboard stops working after a filter that finds nothing.**
   - Steps: open Orders, press Cmd+Option+F, choose CustomerId, type `nosuch`, press Enter. Then press Cmd+Option+F, Cmd+Option+2, Cmd+F, Cmd+O or Cmd+T.
   - Happened: none of them does anything, and Tab shows no focus. Cmd+K still opens. A click brings the rest back. Repeated in two separate runs of the app.
   - Should: move the focus to "Clear the filters" or the filter, and keep the shortcuts working.
   - Related: after clicking Roll back with the mouse, Cmd+A, typing and Cmd+Enter did nothing until the editor was clicked. Rolling back with the keyboard was fine.

3. **Medium: switching project hides an open transaction in production.**
   - Steps: run an UPDATE in the production project, do not commit, press Cmd+P and open another project.
   - Happened: no question, and no sign in the other project, also after 70 seconds. The transaction still keeps others from changing those rows. After 5 minutes it is rolled back with a message that does not name the project, so it reads as if it were about the project on screen.
   - Should: ask first, as the tool's own document says, or show it in every project. Name the project in the message.

4. **Medium: row numbers lose their first digit.**
   - Steps: open Events at 100 rows a time and page down past row 10,000.
   - Happened: row 13,977 is shown as "3977". At 1,000 a time the column was wide enough for five digits.
   - Should: widen the column as rows load.

5. **Medium: nested fields must be typed from memory, and a mistake is not noticed.**
   - Steps: filter Orders on Detail with the field `ship_to.sreet`. In a query, type `o.Detail.`.
   - Happened: the filter says "No rows fit the filters", as if the data were not there. The filter box and the editor offer no field names, although the app knows the type and shows the fields in the row panel.
   - Should: offer the names, and say when a protobuf type has no such field. Real Spanner probably answers this mistake with an error (a guess); the stand-in does not.

6. **Medium: tabs of the same table in two databases look the same.**
   - Steps: open Orders in `orders`, then Orders in `orders-restored`.
   - Happened: two tabs named "Orders". Only the database name above the table list tells which one is open.
   - Should: add the database to the name when two tabs share one.

7. **Medium: a result still says "Your Google Cloud session has expired" after signing in.**
   - Steps: let the login expire, run several statements with Cmd+Shift+Enter, press Sign in in the result.
   - Happened: the bar at the top went away, but the result kept the message and its Sign in button, and nothing ran. With a single statement the query did continue.
   - Should: continue, or offer "Run again".

8. **Small: some messages stay on top of the grid.**
   - Steps: run a SELECT and an ALTER TABLE together.
   - Happened: "A schema change cannot run together with other statements" was still there more than 5 minutes later, covering cells, with no close button in view. The export message also stayed until the app restarted.
   - Should: go away by itself, or show how to close it.

9. **Small: a transaction is not released after a commit that failed on an expired login.**
   - Steps: run an UPDATE, let the login expire, commit, sign in again, then run a CREATE TABLE or DROP TABLE.
   - Happened: the app says "Nothing was saved", but the stand-in then refused schema changes with "database is locked" or "Table not found". In a fresh run the same changes worked. That the old transaction was the cause is my reading, not proved.
   - Should: roll it back after signing in. By the tool's document, real Spanner ends an idle one after 10 seconds, so the effect there should be short.

10. **Small: details.**
    - A preview tab looks the same as a kept one (its document says italic), so a tab seems to vanish at the next click.
    - The same warning is repeated in the transaction bar for each statement.
    - The key column does not stay in view when scrolling sideways.
    - History cuts off the time and duration at the normal width.
    - Letters typed in the Column box of a new filter are lost until Enter opens it.
    - The export folder goes back to Downloads each time.
    - The preview of an UPDATE shows the new values, not the old ones beside them.

**Not judged:** real Google Cloud, smoothness on a real display, screen readers, the PostgreSQL database and web console links (not allowed here), decoding bytes with a descriptor file, cancelling an operation, moving and renaming tabs, and a project without instances. The lost answer to a commit was only seen in the supplied photo.

## The ten old mistakes

1. A failure shown as an empty list: **not returned.** With permission refused, the picker, the table list and the rows each showed the error with Try again. Secret versions are not part of this tool.
2. All tabs share one database: **not returned.** Query 1 stayed on `orders` while the table list moved to `warehouse`, and a new query started on `warehouse`.
3. "Open as query" overwrites a tab: **not returned.** It opened Query 6 and left the others alone.
4. Partitioned updates report 0 rows: **not returned.** It said "At least 16,716 rows were changed".
5. Partitioned is the default: **not returned.** The default is a transaction with a preview. The other way is a menu choice with an explanation, but see finding 1.
6. Statements judged by their first word: **not returned.** A DELETE behind a comment and a hint was refused in read-only and then handled as a DELETE. INSERT and WITH were not run.
7. NULL as text, and numbers guessed: **not returned.** NULL, an empty text and the word NULL look different, and the CSV keeps NULL and empty text apart. `123` on a text column was shown as `'123'`. The request itself was not inspected.
8. Pages without an order: **not returned.** The SQL always had ORDER BY on the key, also after sorting. Row numbers matched EventId in the parts I looked at, near rows 14,000 and 99,200.
9. Only the first 200 items (buckets): **does not apply to Spanner.** The same kind of limit was not found: 313 tables were counted and 100,000 rows loaded.
10. A slow older answer replaces a newer one: **not returned.** Events was slowed by 2.5 seconds and Orders clicked straight after; Orders stayed.

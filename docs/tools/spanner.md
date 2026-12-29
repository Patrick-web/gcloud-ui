# Spanner

## The jobs, ranked

1. **Look something up.** Find one table among 300, find one row by its key or by a field inside a JSON or protobuf column, and read all of it. Dozens of times a day.
2. **Ask a question in SQL.** Write a query with names completed from the schema, run it, change it, run it again, keep the good ones.
3. **Fix a few rows safely.** Run an UPDATE, INSERT or DELETE, see exactly which rows change, then commit or roll back.
4. **Understand the schema.** What points at this table, what is its key, which indexes exist, what is the DDL.
5. **Find out why a query is slow,** and see whether a backup, a restore or a schema change is still running.

## What the web console does today, and where it wastes time

- Instance, database and table are three page loads, each 3 to 8 seconds, and the table list has no memory. Going from one table to another means going back.
- The data tab shows a fixed page of rows without a filter on nested fields. Protobuf columns are unreadable base64.
- Studio keeps queries in browser tabs that lose their results. The database is chosen by the page, so a tab does not say in its own text where it will run.
- An UPDATE runs and commits. The count comes after the fact.
- A wide row has to be read sideways. Copying it as JSON is not possible.

## Screens and how you move between them

One screen with two parts that stay:

- **Side column** (left, resizable, Cmd+B hides it): a filter box and four groups. *Tables* (an interleaved table sits indented under its parent; system tables are folded), *Views*, *Queries* (saved ones, and History), and *Manage* (databases and backups, operations). Instance and database stand in the path at the top, which also switches them.
- **Documents** (right): tabs. Four kinds:
  - *Table*: Data, Schema and DDL. Data is the grid with a filter builder, column picker, sorting and the SQL that is running, always in view.
  - *Query*: its own database (shown, and changeable), editor above, results below. Results have pages for Results, Plan and, for changes, Preview.
  - *Database*: DDL of everything, a picture of the schema, protobuf types, backups and running schema changes.
  - *Instance*: databases, backups, operations.
- **Row panel** (right side of a grid, Space or Enter): every column of one row in its place, one line per column with a thin line between them. A column without a value shows a grey NULL. Nested values are a tree. Up and Down move to the next row while it is open.

With several rows selected, the toolbar shows how many, and Copy and Export for them.

**The picture of the schema** ("Schema" of a database). Every table is a box with its columns, the key first. A solid line means "stored inside" (interleaved), a dashed one "points at" (a foreign key), and the arrow is at the table that has to exist first. A small schema opens whole. A large one opens readable, on the table with the most links, with a small map in the corner. A click on a table lights up its links and the tables at their ends, and a panel on the right says every link in words. A click on a line says that one. The picture is only for looking: tables can't be moved, and nothing about it is remembered.

A single click on a table opens it in a preview tab that the next click replaces (it carries the word "preview"). Editing a filter, sorting, or a double click keeps the tab. This is how one looks through ten tables without ending up with ten tabs.

### Two layouts considered

**A. Explorer + document tabs (chosen).**

```
┌ [Filter 312 tables        ] ┬ Customers │ ▸Orders │ late refunds* │ + ┐
│ TABLES                  312 │ Data  Schema  DDL        Columns  Export │
│   Customers                 │ + Filter   Status = "LATE" ×             │
│   Orders                    │ SELECT * FROM Orders WHERE … LIMIT 100   │
│     OrderLines              ├──────────────────────────────┬───────────┤
│ VIEWS                     2 │ OrderId │ Status │ Total     │ OrderId   │
│ QUERIES                     │ …       │ LATE   │   12.50   │ 8812…     │
│   Late refunds              │                              │ Address   │
│   History                   │                              │ City  …   │
│ MANAGE                      │ 100 rows · 41 ms · read 09:12│           │
└─────────────────────────────┴──────────────────────────────┴───────────┘
```

**B. Page per level.** Instances, then databases, then tables, each a full-width list with breadcrumbs, and the SQL editor on its own page. It gives lists more room and suits a small window. But the most frequent job is going from table to table and from a table to a query, and B makes each of those a trip up and down. It is the console's own weakness.

A was chosen. At 1000 pixels the side column narrows and the row panel lies over the grid instead of beside it.

## Rules for running SQL

| Statement | What happens |
|---|---|
| SELECT, WITH … SELECT, SHOW | Runs in a strong read-only transaction. Results arrive in pieces, Cancel is there from the first moment. Without a LIMIT, the grid stops after 10,000 rows and says so, with "Load more" |
| INSERT, UPDATE, DELETE | Needs editing to be on. Runs in a read-write transaction that stays open: the count and the changed rows are shown, and a bar waits for **Commit** or **Roll back**. More statements can join the same transaction. In production, committing a DELETE asks for the table's name |
| The same, partitioned | Chosen in the Run menu, for one UPDATE or DELETE. A question explains: it cannot be rolled back, it may apply part of the change, and it reports "at least N rows" |
| CREATE, ALTER, DROP … | Needs editing. A question shows the statements; DROP in production asks for the name. Runs as a schema change that can be followed under Operations |
| Several statements | Run one by one; the first failure stops the rest. Reads and changes can be mixed; a schema change cannot be mixed with others |

The kind is found with a real SQL tokenizer: comments, hints (`@{…}`) and WITH do not fool it. What cannot be classified is treated as a change.

An open transaction holds locks, so the bar counts how long it has been open. Google ends an idle one after 10 seconds, so the app keeps it alive with `SELECT 1`, warns after 1 minute, and rolls back by itself after 5. Closing the tab or the app rolls back too, after asking. Another project can be opened meanwhile: the title bar then says where a transaction is still open, and leads back to it.

`@name` in a query opens a small form with one typed field per parameter. NULL is a choice of its own, not the text "NULL".

## Values

- Values keep their type from the API to the cell. NULL is a grey word that no text can imitate, an empty string shows as `""` in grey.
- Numbers are right aligned. INT64 and NUMERIC keep every digit.
- TIMESTAMP shows in local time or UTC (one switch), with the exact value in the row panel.
- JSON and protobuf show as one line in the cell and as a tree in the row panel. Any leaf can be copied, filtered on, or have its path copied.
- BYTES shows its length and start, and can be decoded as a protobuf type the user picks. The choice is remembered per column. Types come from the database, or from a descriptor file.

## States

| State | What you see |
|---|---|
| No instances, no databases, no tables | What is missing, and the link that creates it in the console |
| Instances, databases, tables or DDL failed | The error in that place, with Try again. The rest keeps working |
| Schema still loading | Placeholder rows in the side column; queries can already run |
| Table is empty, filter leaves nothing | Two different messages; the second offers "Clear filters" |
| Query running | Old rows stay, dimmed; time counts up; Cancel (Esc) |
| Query failed | The message, with the position underlined in the editor |
| Refresh failed | Old rows stay with a bar |
| Cut off (10,000 rows) | "First 10,000 rows" with Load more |
| Connection lost while rows arrive | What came stays, marked as incomplete |
| Transaction lost (aborted, expired) | Says that nothing was changed, and offers to run it again |
| Commit answer lost | "It is not known whether this was saved", with a query to check. Never repeated by itself |

## Shortcuts

| Keys | Does |
|---|---|
| Cmd+T | New query on the current database |
| Cmd+W | Close the tab |
| Ctrl+Tab, Ctrl+Shift+Tab | Next, previous tab |
| Cmd+Enter | Run the selection, or the statement under the cursor |
| Cmd+Shift+Enter | Run all statements |
| Esc | Cancel what is running; close the row panel |
| Cmd+S | Save the query |
| Cmd+Shift+F | Format the SQL |
| Cmd+F | Filter: tables in the side column, rows in a table |
| Cmd+B | Show or hide the side column |
| Cmd+J | To the rows, and from there back to the SQL or the side column |
| Space, Enter | Open the row panel |
| Cmd+C | Copy the cell; with rows selected, the rows as CSV with the column names |
| Cmd+Option+C | Copy the row as JSON |
| In the picture of the schema: arrows | The next table on that side |
| Shift+arrows | Move the picture |
| Enter | Open the chosen table |
| F | Find a table by its name or a column |
| + and -, 0, 1 | Larger and smaller, everything, full size |
| Esc | Nothing chosen |

## What can go wrong, and what it costs

| Risk | Cost | Answer |
|---|---|---|
| A query runs against another database than intended | Data loss | Each tab owns its database and shows it beside Run; a restored tab keeps it |
| A change is committed without looking | Data loss | Transaction and preview are the default; editing is off by default |
| A forgotten open transaction blocks others | An outage | Counted, warned, rolled back |
| Commit is sent twice after a lost answer | Double booking | Never repeated; said plainly |
| An older answer replaces a newer one | Wrong conclusions | Every request has a ticket; stale answers are dropped, and the request is stopped |
| `SELECT *` on a huge table | Memory, cost | Stops at 10,000 rows held and stops reading |
| Rows repeat or go missing between pages | Wrong conclusions | Pages follow the primary key, never OFFSET |
| CSV that starts a formula in a spreadsheet | Code run at the reader | Such cells get a leading apostrophe |

## Left out, with the reason

- **PostgreSQL-dialect databases:** the SQL, the quoting and the information schema all differ. They are listed, marked, and open in the console instead of failing half way.
- **Editing in the cell.** It hides the statement. "Update this row" opens a query tab with the UPDATE filled in, which goes through the preview.
- **Creating and resizing instances.** Rare, and costs money. The console link is there.
- **IAM and backup schedules.** IAM is a tool of its own (stage 3).
- **Old values beside the new ones in the preview of an UPDATE.** They would need a second read with the same condition before every change, which holds locks for longer. The key and the columns that change stand first, and rolling back and reading again shows the old values.
- **Charts of results.** Not one of the jobs.

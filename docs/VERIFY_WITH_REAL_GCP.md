# To verify with a real Google Cloud login

This app was built without a login, against a stand-in server. These checks only read. Each takes about a minute.

## Foundation

1. **Sign-in is picked up.** Run `gcloud auth list` in a terminal, then start the app. The status bar shows the same account.
2. **Projects are listed.** Press Cmd+P. The list matches `gcloud projects list`.
3. **A missing permission is named.** Open a project where you have no Spanner access. The message names the permission and the project.
4. **An API that is off is named.** Open a project without Spanner. The message offers "Enable in the console". Do not press it unless you want that.

## Spanner

Use a project that is **not** marked as production, and leave it Read-only: then the app refuses every change by itself.

1. **Tables are complete.** Open a database. The number beside Tables matches the console, and a table with a foreign key or a check shows it under Schema.
2. **Rows and types.** Open a table with a NUMERIC, TIMESTAMP, JSON or ARRAY column, and compare one row with the console. If you have an INTERVAL column, look at that too: its form is not documented.
3. **Protobuf columns.** Open a table with one. The cell shows fields, not a row of letters.
4. **A long answer.** Run `SELECT * FROM <a table with more than 10,000 rows>`. Rows appear before the query is done, and Stop ends it.
5. **A query plan.** Use "Show the plan" on a SELECT with a join. The steps, and after "Run and measure" the times, match the console. The form of the measured numbers is not documented.
6. **Backups and operations.** Open Backups on an instance that has some. State, size and expiry match the console. Operations lists the same work.
7. **An hour without use.** Leave a query tab open for more than an hour, then run it again. It works without a message: Spanner forgets the connection after an hour.
8. **An SQL mistake.** Run `SELECT Nmae` in a query tab. The message names `Nmae`, and the wrong word is marked in the text. Google's emulator leaves the message out, so this was only tested against the stand-in.

Only with a change, so not read-only. Do these in a test database when it suits you: the plan of an UPDATE before it runs, a commit, a partitioned run, a new index with its progress, a backup and its restore.

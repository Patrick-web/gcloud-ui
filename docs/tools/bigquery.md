# BigQuery

## TL;DR

- This tool finds a table, shows what is in it, and runs questions on it without a surprise bill.
- Before a query runs you see how much data it will read, and a limit stops expensive ones.
- It only reads: anything other than a SELECT is not sent.
- Looking at a table's first rows costs nothing.

The plan, with the facts that were checked, is `bigquery-plan.md`. A rough picture of the two main screens is `../prototypes/bigquery.html`. Where this and `../DESIGN.md` differ, `DESIGN.md` wins.

## The jobs, ranked

1. **Find a table and see what is in it.**
2. **Ask it a question without a surprise bill.**
3. **See what ran before, who ran it and what it cost.**

## What the web console does today, and where it wastes time

- The estimate is a small line in a corner, and nothing stops a costly query unless you set it up.
- "Preview" and "Query" look alike, but only one is free.
- The job history hides the SQL and the cost behind a click each.

## Screens and how you move between them

Path bar: `Project / BigQuery / dataset / table`. The header has two views: **Data** (first) and **History**.

- **Data:** the explorer on the left (datasets, then tables and views, with a search box; tables load in pages), tabs on the right. A tab is a table or a query. ⌘T opens a query.
- **Table tab:** **Schema** (a tree for nested columns, with type, mode and description), **Details** (rows, size, partitioning, clustering, location, expiry; for a view its SQL), **Preview** (the shared grid and row panel; "Read more rows" below; a line says no query ran). A view has no Preview and says why.
- **Query tab:** the shared query screen. Below the editor: the estimate ("Reads about 1.2 GB"), the location, and **Run** (⌘Enter). Results in the shared grid, then bytes billed, time and "from cache".
- **History:** a table (started, state, user, bytes billed, duration, start of the SQL), filter by state and text, "Load more". A line says whose jobs are shown. A job's panel has the whole SQL, "Open in a tab" and, while running, "Cancel job".

## The estimate and the limit

| What is known | The line under the editor |
|---|---|
| Typing | nothing new until a pause of 600 ms |
| Exact | Reads 1.2 GB |
| Upper bound (clustered) | Reads at most 1.2 GB |
| Lower bound | Reads at least 1.2 GB |
| Not known | How much it reads is not known |
| The query is wrong | the error, marked at its place |
| The estimate failed | "No estimate" and why; never 0 B |

- The limit is 100 GB per query (a setting). It is sent with every run, so Google enforces it too.
- Above the limit, Run opens a question with Cancel focused: "This query reads 412.0 GB. Run it?" with "Run and read 412.0 GB". The limit of that one run is then the estimate, rounded up to the next GB.
- In a production project the question also asks for the project's name to be typed.
- Nothing runs without Run. Opening a table, completing and restoring tabs run no query.

## Read only

A dry run names the kind of statement. Only `SELECT` is sent; the client itself refuses the rest, so no screen can get around it. The message: "Only SELECT queries run here. This is an UPDATE." A script of several statements is refused as a whole; run one statement at a time.

A SELECT can still call a remote function, which runs code outside BigQuery. That is not detected.

## Running

Queued → Running (time, Stop) → Done, or Failed with the error at its place. Stop cancels the job. The job id is chosen by the app: after a lost connection the same id finds the job again, so nothing is billed twice. An expired login keeps the text and the old rows.

## Names and keys

Copying a table's name gives `` `project.dataset.table` ``. Keys are those of the shell and of the query screen: ⌘Enter run, ⌘S save, ⇧⌘F format, ⌘F filter, ⌘K every dataset and table, Esc back.

## Left out of the first version

Changing data or tables, loading data, scripts, scheduled queries, models, routines, charts, money next to bytes, array and struct parameters.

# Plan: BigQuery, on the pieces Spanner already has

Status: **being built since 2 January 2027** (the user asked for it). The design is `bigquery.md`.

## TL;DR

- BigQuery gets built in two parts: first the results table and the query screen become shared, then BigQuery is built on them.
- The first part changes nothing for Spanner users.
- People will see what a query is expected to cost before it runs, with a limit that stops expensive ones.
- The first version only reads. Changing data or tables is left for later.
- It is being built. The choices taken are at the end.

## 1. What is in the first version

**The jobs it serves:** find a table, see what is in it, ask it a question without a surprise bill, and see what ran before and what it cost.

| In | Left out, and why |
|---|---|
| Projects' datasets, tables and views, with search | Creating, changing or deleting datasets and tables: rare, and risky |
| Table schema (also nested columns), size, rows, partitioning, clustering | Loading and streaming data: another job, better done by pipelines |
| Table preview that runs no query | Editing rows: BigQuery is not used that way |
| SQL editor with completion, formatting, saved queries, history | DML, DDL and scripts: refused with a clear message in version 1 |
| Cost estimate before running, and a limit on billed bytes | Scheduled queries, models, routines, BI settings |
| Results, export, job history, cancel a job | Charts of results |

**Read-only is enforced, not assumed:** before running, a dry run reports the statement type; anything but `SELECT` is not sent.

## 2. Rules for every step

The loop in `AGENTS.md`: test first, see it fail, write the code, break it once, run the touched tests, photograph light and dark at both sizes, look at every photo. Only invented names and `fakecloud`. No real Google Cloud. Commit after each checked group. One independent review per tool, at its end.

## 3. Step 0: check what Google offers

Checked on 2 January 2027 against Google's public documentation. "Not stated" means the pages did not say; those are in `../VERIFY_WITH_REAL_GCP.md`.

| Question | Answer | What the client does |
|---|---|---|
| Dry run | `jobs.insert` and `jobs.query` take `dryRun`; the statistics give `totalBytesProcessed`, `statementType` and `totalBytesProcessedAccuracy` (PRECISE, UPPER_BOUND, LOWER_BOUND, UNKNOWN). With row-level security a dry run answers 0 bytes | `jobs.insert` with `dryRun`; the accuracy is put in words |
| Cost limit | `maximumBytesBilled`: a larger query fails without a charge. Whether a dry run above it is refused: not stated | Always sent. A dry run sends the largest number there is, so that it always gives its estimate |
| Upper bounds | For clustered tables the estimate is an upper bound | "At most" |
| Price | Billed by bytes, rounded up to the MB, at least 10 MB per table and per query; errors and cached answers are not charged; a cancelled query can cost up to its full price | Bytes only, no money |
| Preview | Google's cost advice: table preview and `tabledata.list` read rows "at no charge". It needs `bigquery.tables.getData`. Views and external tables: not stated (believed refused) | `tabledata.list` for tables and snapshots only |
| Job ids | Only `jobs.insert` takes the caller's `jobId` (`jobs.query` has a `requestId` good for 15 minutes). Letters, digits, `_` and `-`, up to 1,024 | `jobs.insert` with our own id; a retry reuses it, and "already exists" (409, not stated on these pages) reads that job |
| Paging and cancel | `jobs.getQueryResults` takes `pageToken`, `maxResults`, `timeoutMs`, `location`; it answers `jobComplete: false` while running. `jobs.cancel` returns at once and may not succeed; `location` is needed outside `us` and `eu`. `jobs.list` takes `allUsers`, `stateFilter`, `maxResults`, `pageToken`, `projection` | Location is kept with every job; after cancel the job is read again |
| Permissions | Running needs `bigquery.jobs.create`, reading rows `bigquery.tables.getData`. Anyone lists their own jobs; others' jobs need a project role (`bigquery.jobs.listAll` for all details, `bigquery.jobs.list` redacted) | Ask for everybody's; when refused, ask for one's own and say so |
| Nested rows | Rows are `f`/`v` objects. Timestamps are doubles unless `formatOptions.useInt64Timestamp`. The shape of nested, repeated and NULL cells is not on the REST pages (known from Google's client libraries: a record is `{f: […]}`, a repeated field `[{v: …}]`, NULL is `v: null`, numbers are text) | Microseconds asked for; the reader keeps anything unexpected as it came |

## 4. Part A: make Spanner's pieces shared

No behaviour changes. Spanner's tests pass unchanged after every step; a test that must change is a sign the step is wrong.

| Step | What | Done when |
|---|---|---|
| A1 | Describe what a grid needs from its data: per column a name, whether it is a number, code-like or orderable, and how a value is shown, compared and copied. No "key" is a normal case | Grid code names no Spanner type for showing or sorting |
| A2 | The tool supplies the row, cell and column menu entries (filter, open foreign key, UPDATE/INSERT/DELETE, read as protobuf) | `grid.rs` builds no SQL |
| A3 | Move the grid and row panel to `crates/app/src/ui/`, with component tests and a place on the Components screen | `reuse.rs` and all Spanner tests pass |
| A4 | Move the export dialog and file writing to shared code; the tool supplies how rows are read | Spanner export tests pass |
| A5 | Split the query screen: editor, chosen statement, marking what ran and the mistake, format, save, toolbar frame, editor and results split | `query_doc.rs` keeps only running, transactions and Spanner's options |
| A6 | Share history and saved queries, stored per tool | Old saved queries and history still load (test with an old settings file) |

**What stays in Spanner:** `session.rs`, transactions, run in pieces, row counting before a change, schema-change questions, plan view, catalog, explorer, picker.

**Shape of the plug points.** A small trait or a set of callbacks per concern (cells, menus, running, completion), not one large "database" trait: the two products differ most in running, so that stays in each tool. Extract only what BigQuery will really call.

**Before A1:** read `results.rs`, `row_panel.rs`, `table_doc.rs`, `export.rs`, `assist.rs`, `params.rs` and `picker.rs` in full. This plan read them only in outline, except `grid.rs`, `query_doc.rs` and parts of `session.rs`.

## 5. Part B: build BigQuery

Code: `core/src/bigquery/` (values, schema, cost, job state), `gcp/src/bigquery/` (client behind a `BigQueryApi` trait), `fakecloud/src/bigquery/`, `app/src/tools/bigquery/`, `crates/app/tests/bigquery.rs`. Register it in `tools/mod.rs` and `tests/all.rs`.

| Step | What | Behaviours |
|---|---|---|
| B1 | Design `docs/tools/bigquery.md` with mock-ups for the user to approve; add the behaviours to `docs/tools.json` | — |
| B2 | Client and stand-in: datasets, tables, schema, rows, dry run, jobs, errors and permissions | — |
| B3 | Explorer and table page: schema, details, preview | Q001–Q012 |
| B4 | Editor: completion, format, saved, parameters | Q020–Q027 |
| B5 | Running: estimate, limit, states, results, stop, errors | Q030–Q042 |
| B6 | Export and copy | Q050–Q053 |
| B7 | Job history | Q060–Q065 |
| B8 | Palette, console links, explanations of labels, Learn links, review | Q070–Q073 |

## 6. Behaviours to add to `docs/tools.json` when work starts

They are not there yet, so that `scripts/check.sh` does not count unstarted work as open.

**Explorer and tables**
- Q001 Datasets of the project load, with search by name
- Q002 Tables and views of a dataset load in pages; thousands stay smooth
- Q003 A failure to load never looks like an empty dataset
- Q004 A missing permission is named, and what was loaded stays
- Q005 The schema shows nested and repeated columns as a tree
- Q006 Details show rows, size, partitioning, clustering, location and expiry
- Q007 A view shows its SQL
- Q008 Preview shows first rows without running a query
- Q009 Preview reads further only when asked
- Q010 NULL, empty text and nested values can be told apart
- Q011 Large integers, decimals, timestamps and geography are shown without loss
- Q012 A table's name copies in the form SQL accepts

**Editor**
- Q020 Completion offers datasets, tables, columns and nested fields
- Q021 Names with hyphens or reserved words are quoted
- Q022 Format changes the layout, never the meaning
- Q023 The statement at the cursor or the selection runs
- Q024 Saved queries are kept per project
- Q025 Named parameters are asked for with their types
- Q026 The location a query runs in is shown and can be chosen
- Q027 Tabs and their text come back after a restart

**Running**
- Q030 The estimate appears after typing pauses, without running anything
- Q031 An invalid query shows its error at the place, before running
- Q032 An estimate that fails never reads as zero bytes
- Q033 Above the limit, Run asks first and says how much
- Q034 The limit is sent with every query, so Google enforces it too
- Q035 In a production project the question is stricter
- Q036 Anything but a SELECT is not sent, and the message says why
- Q037 A running query shows its time and can be stopped, which cancels the job
- Q038 After a lost connection the job is found again, not started twice
- Q039 Results read further in pages
- Q040 A finished query shows bytes billed, time and whether it came from the cache
- Q041 An expired login keeps the text and the old rows
- Q042 Sorting held rows says when not all rows are held

**Export and copy**
- Q050 Rows copy as text, CSV, JSON and INSERT
- Q051 Nested values keep their structure in JSON
- Q052 Export of all rows shows progress and can be stopped
- Q053 Export reads the finished job's results and does not run the query again

**Job history**
- Q060 Recent query jobs with state, user, bytes billed and duration
- Q061 A job's SQL opens in a new tab
- Q062 A running job can be cancelled after a question
- Q063 It says whose jobs are shown
- Q064 Filter by state and by text
- Q065 More jobs load on request

**Fitting in**
- Q070 Datasets and tables are found with Cmd+K
- Q071 A console link to the table or job is offered
- Q072 Every new label has an explanation
- Q073 Both sizes, both looks, and the keyboard alone

## 7. Money and safety

1. The dry run is free and runs no query. Debounce it, and drop the old call when the text changes.
2. Default limit on billed bytes: 100 GB per query, changeable in settings. Going above it asks each time.
3. Never start a query without the user pressing Run. Opening a table, completing or restoring a tab runs none.
4. Do not fill the explorer from `INFORMATION_SCHEMA`: each query there is billed. Use the list and get calls.
5. A retry after a network fault must reuse the job id, so that nothing is billed twice.

## 8. The stand-in

`fakecloud` gets an invented project with a few datasets, a nested table, a table large enough to page, and a view. It answers dry runs with a byte count, refuses above the limit, holds a job "running" until told, and can fail on demand (`faults.rs`). It does not execute SQL: it answers known queries with fixed rows, and its tests say so.

## 9. Risks

| Risk | What we do |
|---|---|
| The shared grid becomes full of special cases | Menus and values come from the tool. If A1 or A2 needs a flag per product, stop and redesign |
| Part A breaks Spanner quietly | Small steps, Spanner tests after each, `mutate.py` on the Spanner faults after A3 and A5, photos compared |
| Estimates mislead | Say "at most" or "not known"; the billed-bytes limit is the real guard |
| The stand-in differs from Google | List the real-login checks in `docs/VERIFY_WITH_REAL_GCP.md` |

## 10. Choices for the user

Each has a default that applies unless they say otherwise.

| Choice | Default |
|---|---|
| Where BigQuery comes in the order | The brief puts it last, after Cloud Run, Secret Manager and Pub/Sub |
| Read-only first version | Yes |
| Show money next to bytes | No: bytes only, because prices differ by region and plan |
| Limit per query | 100 GB |

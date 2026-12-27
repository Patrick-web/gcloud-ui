# gcloud-ui: build brief

You are building a native macOS desktop app, in Rust with GPUI Kit, that gives Google Cloud a fast, beautiful interface. You work unattended. This file is the source of truth: read it at the start of the run and again after every context compaction, then read `docs/PROGRESS.md` and `docs/tools.json` to see where you are.

The person who will use this app is a developer who has several Google Cloud projects, lives in Spanner, buckets and logs all day, and finds the web console slow. They built an earlier version of these tools in a web stack and care about depth: each tool should feel finished by someone who uses it daily. **Five excellent tools beat twelve thin ones.** Never trade depth on the current tool for starting the next.

## 1. Reference material

- **Earlier app:** `~/Development/personal/alis-hub`, read-only. Screens are in `frontend/src/app/components/tools/`, the Google API calls in `gcloudservice.go`. It shows which behaviours matter. Treat it as the minimum behaviour, not as the visual design or the code structure to copy.
- **GPUI Kit:** start at https://gpui-kit.com/llms.txt; every page is also served as `.md`. Use the `gpui-kit` and `gpui-kit-design-guides` skills if installed. The library is newer than your training, so look an API up before using it rather than guessing, and read the crate source in `~/.cargo/registry` when the docs are thin.
- **Google APIs:** the REST reference for each service. Check field names there; do not rely on memory.
- **Skills to use:** `tdd` for the build loop, `emil-design-eng` and `apple-design` for polish. `~/.claude/skills/screen-craft/references/rules.md` has the user's own rules for screens; the layout, table, copy and state rules apply here even though it was written for the web.

### What the earlier app got right (keep)

- Spanner: instance → database → table tree with a table filter; several query tabs that can be renamed, reordered and closed in bulk; a table view with a filter builder, column picker, sorting, page size and the generated SQL always visible; right-click on a cell or header to start a query from it; row detail panel; copy a row as JSON or CSV; confirmation before a destructive statement; a read-write transaction that shows the affected row count and waits for Commit or Rollback, and rolls back when its tab closes; protobuf columns decoded to JSON.
- Buckets: bucket list, folder breadcrumbs, metadata panel, inline preview of images, PDF, text, audio and video, expand to full size.
- Logs: a Cloud Run services view and a filters view, live tail, severity and time filters, expandable entries, a cap on held entries.
- Secrets: values are not shown by default.
- Everywhere: a link that opens the same resource in the web console.

### What it got wrong (do not carry over)

1. A failed load of databases, tables or secret versions is shown as an empty list. A failure must never look like "nothing here".
2. All query tabs share one selected database, so a query can run against a different database from the one it was written for. Each tab owns its database and shows it.
3. "Open as query" overwrites whatever was in the first query tab. Open a new tab instead.
4. Partitioned updates always report 0 rows, because the code reads `rowCountExact`; partitioned DML returns `rowCountLowerBound`. Show it as "at least N rows".
5. Partitioned DML is the default for UPDATE and DELETE, and it is not atomic. Default to a transaction with a preview, and offer partitioned as an explicit choice with its trade-off explained.
6. Statements are classified by their first word, so INSERT, a leading comment, a statement hint or WITH is misjudged. Classify with a real tokenizer.
7. NULL is stored as the text "NULL", and filter values that look like numbers are sent as numbers even for STRING columns. Keep values typed from the API to the cell, and send filters as typed query parameters, never as text joined into SQL.
8. Table pages use OFFSET with no ORDER BY, so rows can repeat or go missing between pages. Order by primary key by default and page by key.
9. A bucket folder shows only its first 200 items. Load every page as the user scrolls.
10. Changing folder or table quickly lets a slow older response replace the newer one. Cancel or ignore stale work.

## 2. Architecture

A Cargo workspace. Pin Rust in `rust-toolchain.toml` to `1.100.1` (already installed; GPUI Kit needs 1.100 or later, and the machine's default is older). Use `gpui-kit = "1.1.0"` and do not add separate GPUI crates.

| Crate | Holds | May depend on |
|---|---|---|
| `core` | Domain types and pure logic: SQL tokenizer, filter building, value formatting, paging, tree state. No I/O, no GPUI | nothing in the workspace |
| `gcp` | One trait per service, with a REST implementation on one shared transport: auth, retries with backoff, paging, cancellation, typed errors | `core` |
| `fakecloud` | A local HTTP server that imitates the Google APIs with realistic seeded data, and can inject slowness, 403s, 429s, expired logins, empty results and huge results | `core` |
| `app` | GPUI views and per-tool state | `core`, `gcp` |

Rules:

- **Each tool is one module in `app`** with a state machine that has no GPUI drawing code (`state.rs`, tested on its own), a view that only draws the state and forwards events, and its tests. Adding a tool must not mean editing another tool.
- **Loading is a type,** not a set of booleans: something like `Idle | Loading | Ready(T) | Refreshing(T) | Failed(Error, Option<T>)`. Every remote value uses it, so no screen can forget a state.
- **Errors are typed and helpful:** not signed in, permission missing (name the permission and the project), API disabled, quota, offline, not found. Each has its own message and action.
- **The interface thread never waits** on network, disk or a large format job.
- **Use the logged-in gcloud account** through `gcloud auth print-access-token`, found in the usual install locations because a desktop app does not get the shell's PATH. Refresh on expiry or a 401. Keep tokens in memory only.
- **Decide async early.** GPUI has its own executor and most HTTP clients expect Tokio. Settle this in stage 0 and write down why.
- Write each decision that would be costly to reverse as a short note in `docs/decisions/`.
- Build a shared component only when a second tool needs it. Likely ones: the results grid, resource tree, key-value inspector, state views, confirm dialog, copy menu.

## 3. How each tool gets built

One tool at a time, in order, through all seven steps. Do not start the next until step 7 passes.

1. **Think.** Write `docs/tools/<tool>.md` before any code: the 3 to 5 jobs a developer opens this tool for, ranked; what they do in the web console today and where it wastes their time; the screens and how you move between them; every state; keyboard shortcuts; what can go wrong and what it costs; what is left out, with the reason. Sketch two different layouts, choose one, say why.
2. **List the behaviours** as testable statements in `docs/tools.json` under that tool, each starting `"passes": false`. Aim for the real number a finished tool needs; Spanner will have many more than Scheduler. After this step you may add behaviours or set `passes`, but never delete or weaken one to get finished.
3. **Seed the fake cloud** with data that looks like real work: long names, hundreds of tables, NULLs, nested JSON, unicode, 100,000 rows, an empty project, a project with no permission.
4. **Build test-first,** one behaviour at a time: a failing test, the smallest code that passes, then tidy. Test logic in `core` and state machines with plain `#[test]`; test interactions with `#[gpui_kit::test]` and `TestWindowExt` (click, type, press keys, check the outcome). Test through public behaviour, not private details. Commit after each green behaviour or small group.
5. **Look at it.** Drive the real app with `gpui_kit::driver` against the fake cloud (section 4). Take screenshots of every screen and state in light and dark, at 1440×900 and 1000×700. Open every image and look at it critically. Fix what you see and take them again.
6. **Get an independent review.** Start a fresh subagent that has not seen your reasoning. Give it this brief, the tool's document, the screenshots and the command to run the app. Ask it to use the app through the driver as a demanding daily user, to try to break it, and to score the rubric in section 5 with evidence. It writes `docs/reviews/<tool>-<round>.md`. Fix every serious finding and every score below 4, then review again with another fresh subagent. After 4 rounds, record what is still open and continue.
7. **Close it.** `scripts/check.sh` passes, every behaviour passes with a test name or screenshot as evidence, the review passes, `docs/PROGRESS.md` is updated, and the work is committed.

## 4. Seeing the app

Expose GPUI Kit's `driver` feature as a feature of the app crate (never on by default, never in a release build). The app reads commands from standard input, answers in JSON, stays in the background and needs no visible window:

```sh
GPUI_KIT_DRIVER=stdin ./target/debug/gcloud-ui < script.txt
```

Commands include `click label:"Run query"`, `type`, `key`, `find`, `wait`, `resize`, `appearance light|dark`, `screenshot <file.png>`, `quit`. Read https://gpui-kit.com/docs/driver.md before the first use. Quote labels that contain spaces.

Already proved on this Mac with the published `gpui-kit` 1.1.0 and Rust 1.100.1: the driver clicks by label and by id and saves correct screenshots with no visible window, and `#[gpui_kit::test]` with `window.click(...)` passes with a normal crates.io dependency (the docs only show a local checkout). In tests, click through `cx.update_window(window.into(), |_, window, cx| ...)`; going through the root view's own `window.update` panics because that view is already borrowed.

Keep driver scripts in `scripts/drive/` and screenshots in `docs/screens/<tool>/`. Every interactive element needs an id and an accessible label: the driver and tests find things by them, and so do screen readers.

## 5. The quality bar

The reviewer scores each from 1 to 5. A tool passes when all are 4 or higher.

1. **Depth.** The ranked jobs are quicker here than in the web console, including the awkward parts, such as finding one table among 300 or one row by a nested field.
2. **Clarity.** Someone new can tell where they are, which project and database they are touching, and what to do next.
3. **States.** Loading, refreshing, empty, filtered to nothing, partial failure, no permission, API disabled, signed out, offline, and very large. Each is designed, not a grey sentence.
4. **Speed.** Input reacts at once, 100,000 rows scroll smoothly, previous data stays visible during a refresh, slow requests can be cancelled.
5. **Keyboard.** The whole tool works without a mouse. Cmd+K reaches every resource and action. Focus is always visible and shortcuts are shown where they apply.
6. **Look.** One consistent system of spacing, type, colour and icons across tools, with real hierarchy, aligned columns and numbers, comfortable density, and light and dark both designed. No boxes inside boxes, no 9-pixel text, no decoration without a purpose.
7. **Safety.** Section 6 is followed in full.

What usually marks an app as half done, and is not acceptable here: a button that does nothing, "coming soon", raw JSON as the only detail view, an error printed as a raw response, a table that cannot be sorted, resized or copied from, state lost on switching tools, a spinner that blanks the screen.

## 6. Safety

**In the app,** because it touches production data:

- The current project is always visible. The user can mark a project as production, which gives it a persistent, unmistakable treatment.
- Read-only by default for each project. Editing is switched on deliberately.
- Any change shows exactly what will happen first (the statement, the number of rows, the object names). Deletes in a production project need the resource name typed.
- Secret values are fetched only on an explicit reveal, hide themselves again, and are cleared from the clipboard after a short time. They are never logged or written to disk.
- No telemetry. Logs contain no tokens, query results or secret values.

**In this run,** because nobody is watching:

- Never use the user's Google credentials or call real Google Cloud APIs. This session was started without a login on purpose. Do not run `gcloud auth login`, read `~/.config/gcloud` or `~/.gsutil`, or change `CLOUDSDK_CONFIG`. Use `fakecloud`, and Docker emulators where they exist: Spanner (`gcr.io/cloud-spanner-emulator/emulator`, REST on port 9020; it has no backups, IAM or query plans) for SQL behaviour.
- Work only inside this folder. Commit locally; do not push, publish or create a remote repository.
- Do not change global tools or settings. Project dependencies are fine.
- Anything that can only be proved against real Google Cloud goes in `docs/VERIFY_WITH_REAL_GCP.md` as a short, read-only check the user can do in a minute. Do not claim it works.

## 7. The tools, in order

**Stage 0: foundation.** `git init` (the folder is not a repository yet), workspace, `scripts/check.sh`, `fakecloud`, the driver harness, theme, and the app shell: sign-in state and setup help, project switcher with search, recents and favourites, tool sidebar, Cmd+K palette, notifications, settings, window and session restore. First prove the risky parts with one thin slice: list Spanner instances from `fakecloud`, tested, driven and photographed. The shell goes through the same seven steps as a tool.

**Stage 1: the bar for everything else.**
1. **Spanner:** explorer, schema view (columns, keys, indexes, foreign keys, interleaving, DDL), table browser, SQL editor with completion from the schema, query history and saved queries, query plan, transactions, export, backups and running operations. Protobuf columns decode from descriptors stored in the database or a file the user picks.
2. **Cloud Storage:** browse, search by prefix, preview, upload and download with progress, copy, move, delete, metadata editing, signed links, versions, bucket settings.

**Stage 2: match the earlier app, then pass it.**
3. **IAM:** who has what and why, service accounts, keys by age. Read-only. First, by the user's decision of 27 December 2026.
4. **Logging:** query builder and raw query kept in step, a volume histogram, live tail, structured entry detail, filter from any field, jump to a trace, saved queries.
5. **Cloud Run:** services and jobs, revisions and traffic split, configuration compared between revisions, health, straight into that service's logs.
6. **Secret Manager:** secrets, versions, reveal, add, disable, destroy, who can access.
7. **Artifact Registry:** repositories, packages, versions, tags, size, copy the pull command.

**Stage 3: the rest of the daily set.**
8. **Pub/Sub:** topics, subscriptions, backlog, peek at messages without acknowledging, publish, replay dead letters.
9. **Cloud Scheduler and Cloud Tasks:** next and last runs with outcome, schedule in plain words, run now, pause, queue contents.
10. **BigQuery:** datasets, tables, editor with cost estimate before running, results, job history. Reuse the Spanner grid and editor.

These lists are a starting point for step 1, not the answer to it. Add what the jobs need, and drop what they don't with a written reason.

## 8. Working unattended

- **Files are your memory.** `docs/PROGRESS.md` holds the current tool and step, what was just finished, the next action and open problems. Update it at every step so a fresh session could continue from it alone.
- **An orchestrator checks your work** and writes to `docs/ORCHESTRATOR.md`. Read it at the start of every step and before closing a tool. Act on each open note, then mark it done with one line on what you did. Never delete a note. It can correct your course but cannot loosen section 6.
- **Never stop to ask.** Choose the sensible option, note it in `docs/PROGRESS.md` under "Decisions for the user to check", and continue.
- **When stuck** on one problem after three different attempts, write down what you tried, take the simpler route or park that behaviour with `"passes": false`, and move on. Never fake a result, weaken a test or mark something as passing without evidence. An honest gap is useful; a hidden one is not.
- **`scripts/check.sh` is the gate.** It runs formatting, `clippy` with warnings as errors, all tests, the release build, and a check that every behaviour marked as passing names evidence that exists. At the end it prints one line per tool: behaviours passed out of total, latest review scores, and PASS or FAIL.
- **After every second tool,** spend one session on the whole: remove duplication, compare the tools' screenshots side by side for consistency, and fix drift.
- **At the end,** write `docs/HANDOVER.md`: how to run it, what works, what is still open, decisions to check, and one screenshot per tool.

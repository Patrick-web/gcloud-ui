# Google Cloud Logs Explorer, studied live

## TL;DR

- This is a hands-on study of Google's log viewer on a real, busy project (about 1.5 million log lines a day, almost all from Cloud Run), done on 28 Dec 2026 by looking and clicking only. Nothing was saved, created, downloaded or changed.
- The viewer is powerful but slow to steer: a simple "errors of one service in the last hour" takes 8 clicks and about 10 seconds of waiting, because every filter change runs the whole search again.
- The worst habits: the page rearranges itself (live mode and "correlate" hide the filter and the chart), an open log line closes whenever you filter from it, and there are no keyboard shortcuts for logs except one hidden one.
- The best ideas to keep: clickable chips in each line, "highlight without filtering", one-click "errors and worse", a link that carries the whole view, and a time chart you can zoom from.
- All names below are invented (project `northwind-dev-4481`, services `checkout-api`, `billing-api`, `auth-api`, `pricing-api`, worker `billing-worker`). Field names of Google's schema are real. Nothing for you to do.

Conditions: Chrome Beta, window about 1333 × 880, dark theme, time zone EAT (UTC+3). The page as found: "Last 1 day", empty query, Fields pane collapsed, "Show query" on, timeline shown, newest on bottom, streaming off. It was put back that way.

Times are measured with a 100 ms recorder on the page (spinners, result count, first row). "Rows" = first rows on screen, "settled" = no spinner left.

---

## 1. Inventory (top to bottom)

### 1.1 Console banner (not part of Logs Explorer, but always there, 56 px)

1. Navigation menu (shortcut `.`)
2. Project picker (`⌘O`)
3. Search box "Search (/) for resources, docs, products, and more" (`/`)
4. Gemini (`Option G`), Cloud Shell (`G` then `S`), Notifications (`G` then `N`), Settings/utilities (`G` then `M`), Account

### 1.2 Left navigation "Observability › Logging" (about 190 px wide, collapsible)

Overview, Dashboards, Application monitoring. **Explore**: Metrics explorer, Logs explorer, Observability analytics, Trace explorer, Cost explorer. **Detect**: Alerting, Error reporting, Uptime checks, Synthetic monitoring, SLOs. **Configure**: Integrations, Log-based metrics, Log router, Logs storage, Metrics management, Groups, Settings, Permissions. Then "Observability Scopes" card and "Release Notes".

### 1.3 Header row

| # | Control (exact label) | What it does |
|---|---|---|
| 1 | "Logs Explorer" | Title |
| 2 | "Query library" | Modal dialog: Recent, Saved, suggested queries (section 4) |
| 3 | "Share link" | Menu: "Copy with absolute time range" (shows the two times) / "Copy with relative time range" (shows "Last 1 hour"). Makes a short link; toast "Creating short link…" then "Created short link with relative time range and copied to clipboard. View link" |
| 4 | "Preferences" | Menu. **View ▸** Show timeline ✓, Show log fields, Show frequent fields ✓, Show summary chips ✓, Newest on top ○ / Newest on bottom ●. **Format ▸** "Date, time, and timezone" / "Date and time" ● / "Time only", "Wrap lines" ☐. **"Manage summary fields"** dialog: "Custom summary fields" input, "Truncate summary fields" toggle, "Character maximum" 32 with Beginning/End, "Hide or show default summary fields (0 of 90 hidden)", Cancel / Apply |
| 5 | "Shift time backwards" (‹) | Moves the window back by its own length |
| 6 | Time combobox "Last 1 day" + zone chip "EAT" | Opens the time picker (1.9) |
| 7 | "Jump to now" (→\|) | |
| 8 | "Shift time forwards" (›) | |
| 9 | "Stream logs" (icon only, tooltip) | Live tail. Becomes an unlabeled square "Stop stream". Disabled with a syntax error; tooltip then: "Streaming is not available if the query is invalid or when the query contains a timestamp restriction." |
| 10 | "Learn" | Opens a tutorial panel on the right that narrows the whole page |

### 1.4 Query row

| # | Control | Notes |
|---|---|---|
| 1 | "Project logs" | Dialog "Refine scope": Current project / Log scope / Log view; Cancel / Apply |
| 2 | "Search all fields" text box | Free text. Enter runs. Writes `SEARCH("text")`… into the editor as you type; shows a chip ("Faster" / "Finds everything") and suggestion rows while typing |
| 3 | "Clear query" (bin icon) | Empties the editor but does **not** run |
| 4 | "Save" (disk icon) | Not pressed |
| 5 | "Run query" (primary, blue) | Becomes "■ Stop query" while running. Greyed while the query has a syntax error |

### 1.5 Builder row

"All resources", "All log names", "All severities", "Correlate by", a "+1 filter" chip (appears when the text holds something the dropdowns can't show), and on the right the switch "Show query".

### 1.6 Query editor (Monaco)

- Placeholder: "Start writing a query using LQL (Logging query language)". Line numbers. A drag handle below to resize (about 3 lines by default).
- Below: links "Example queries" and "Query language guide" (both open a new tab; not opened), and "Language: LQL".
- Error bar between editor and links when the text is wrong (section 5.2).

### 1.7 "Fields" pane (left of results, collapsed by default to a vertical word "Fields")

- "Search fields and values"
- "System Metadata": Severity (values with counts, "Showing top 5 of 6 values", "Show more"), Resource type (Cloud Run Revision ≈1.0M, Cloud Run Worker Pool ≈548k, Cloud Scheduler Job 98, Audited Resource 2, over one day)
- "JSON payload (most frequent)" with a "Show frequent fields" switch: `@type`, `jobName`, `pubsubTopic`, `targetType`, `scheduledTime`
- Empty state: "No data found" + "Re-run query"
- There is no service name or log name at the top level: the two things you filter by most on a Cloud Run project.

### 1.8 "Timeline" (histogram, about 90 px tall)

- "Zoom out", "Zoom in", "Collapse timeline", arrows left and right, two draggable handles with time labels, an eye marker for where the list is scrolled.
- Bars stacked by severity colour.
- Hover tooltip: bucket time range, "Zoom to time", "Scroll to time", one line per severity with its count (Default n, Debug n, Info n …), "Total n", "Click on chart to lock in place".

### 1.9 Time picker (popover)

- Text box focused: "Relative time (15m, 1h, 1d, 1w)". Typing `1d` + Enter works.
- Presets: Today, Yesterday, Last 15 seconds, 30 seconds, 1, 5, 10, 15, 30, 45 minutes, 1, 3, 6, 12 hours, 1, 2, 7, 14, 30 days.
- "Start and end times": segmented fields (Month / Day / Year / Hours / Minutes / Seconds / Milliseconds / Period) twice, date pickers, Cancel / Apply. "Tip: Paste timestamps (ISO 8601 format) into the date or time fields". "Change date & time format".
- "Around a time".
- "Time zone: EAT (UTC+3)".

### 1.10 Results bar and table

- "N results" (a `~` in front while counting), "Actions ▾" (Highlight in results, Create metric, Create sink, Create log alert, Manage alerts, Download), and a full-screen icon button.
- Columns: Severity | Time | Summary. Only three; no column per field.
- First and last row are an information row: "Showing logs for last 1 hour from 12/28/26, 8:57 AM to 12/28/26, 9:57 AM." + "Extend time by: 1 hour" + "Open duration menu" + "Edit time".
- When the editor differs from what was run: blue row "This query has been updated. Run it to view matching entries." + "Run query" + close.
- While older pages load: "Loading… Scanned up to 12/27/26, 2:34 PM."

Each row:

1. "Expand this log entry" (a 16 px arrow; clicking the row text does nothing)
2. Severity icon, with a menu "Open severity menu": Show info entries and higher / Show info entries / Hide info entries / Copy value
3. Time `2026-12-28 09:57:03.613`
4. Summary: chips first (for requests: method, status, response size, latency with a trace icon, user agent), then text. Each chip is a button with its own menu (section 2, T3).
5. On hover: "Pin this log entry" and "Pin and show in context" (Show entries from this Cloud Run Revision / from all Cloud Run Revisions / from this trace / Show all entries).

Expanded entry: toolbar "Investigate log" (Gemini), "Copy ▾" (Copy as JSON / Copy link), "Expand nested fields" ↔ "Collapse nested fields", "Hide log summary"; then a JSON tree with a "toggle node" arrow per object. Clicking a value opens: Show matching entries | Hide matching entries | Add field to summary line | Pin to Fields pane | Copy value.

### 1.11 Keyboard shortcuts

- `?` opens "Configure keyboard shortcuts". It lists only console-wide ones: `?`, `.` navigation menu, `U` up one page, `⌘O` project navigator, `/` find products, `G` then `H` help, `G` then `M` utilities, `G` then `N` notifications, `G` then `S` Cloud Shell, `Shift L` debug log window, `Option G` Gemini.
- **Nothing for logs is listed.** Found by trying: Enter in "Search all fields" runs; **`⌘ Enter` in the editor runs the query** (not shown anywhere); `Ctrl Space` opens autocomplete; Monaco says "Press Alt+F1 for Accessibility Options". Toasts say "Use Command + F6 to jump to and from this notification, use Command + F7 to close".
- No keys for: next/previous entry, expand, copy, focus the query, change time, toggle stream.

---

## 2. Timed tasks

Start for each: the page as found, then counted from there.

| Task | Clicks | Typing actions (characters) | Waiting | Result |
|---|---|---|---|---|
| T1 errors of one service, last hour | 8 | 0 | ≈10 s over 3 automatic runs | 0 results |
| T2 find a phrase | 1 | 1 (15) + Enter | ≈2.6 s | 11,342 results |
| T3 all lines of one request | 2 | 0 | ≈1.9 s | 1 result (incomplete) |
| T4 open an entry, filter by a field, copy JSON | 7 | 0 | ≈5 s | done, entry had to be found again |
| T5 live tail of one service | 2 (after filter) | 0 | first rows ≈1.8 s, batches every ≈3.3 s | works, page changes shape |
| T6 download / share | 2 + dialog / 2 | 0 | <1 s / ≈1 s | dialog read, closed; link copied |

### T1. "Errors of service `checkout-api` in the last hour"

1. Click time combobox. 2. Click "Last 1 hour" (whole page reloads results, ≈3–4 s).
3. Click "All resources". 4. Click "Cloud Run Revision". 5. Click the service in the second column. 6. Click "Apply" (rows after 3.7 s, settled 5.4 s).
7. Click "All severities". 8. Click "Error and higher" (≈2.5 s).

- Text produced: `resource.type="cloud_run_revision"` / `resource.labels.service_name="checkout-api"` / `severity>=ERROR`.
- Each of the three choices ran the query on its own. There is no way to make three choices and run once from the dropdowns.
- The resource dialog needs "Apply"; the severity list applies on click. Two rules for neighbours.
- Result was "0 results" shown as two identical information rows and an empty chart. No sentence says "nothing matched".
- By typing instead: 71 characters + `⌘ Enter`, one run, but the shortcut is hidden.

### T2. "Find the phrase ExecuteActivity"

1. Click "Search all fields". 2. Type `ExecuteActivity` (15). 3. Enter.

- Count appeared at ≈1.3 s, rows at ≈2.6 s. Matches are marked orange in the rows.
- The box rewrites the editor to `SEARCH("ExecuteActivity")` while you type; whatever was in the editor from the builder stays.
- Unclear: the chip in the box ("Faster" vs "Finds everything") is never explained on the page.

### T3. "All lines of one request"

1. Click the latency chip of a request row. 2. Click "Show entries for this trace".

- Chip menu: View trace details | Show entries for this trace | Show only traced requests | Show matching entries | Hide matching entries | Show greater than | Show greater than or equal to | Show less than | Show less than or equal to | Copy value.
- It **replaced** the query with `trace="projects/northwind-dev-4481/traces/<32 hex>"` and returned **1 result**: the request line itself. The app's own lines (stdout/stderr) carry no trace, so they are not found.
- The other route is "Correlate by ▸ requests" (a parent/child view, URL gets `parentLog=`). It nests app lines under their request, but it collapses the editor, timeline, Fields pane and left navigation, and leaves "Show query" off and the timeline collapsed afterwards.
- The hover action "Pin and show in context ▸ Show entries from this trace" is a third route to the same thing.

### T4. "Open an entry, filter by one of its fields, copy it as JSON"

1. Click the expand arrow (0.6–1.2 s to open). 2. Click "Expand nested fields" (nested objects are closed every time). 3. Click the value of `resource.labels.service_name`. 4. Click "Show matching entries" (rows 1.9 s, settled 2.9 s). **The open entry closes and the list scrolls away.** 5. Find a row again and expand it. 6. Click "Copy". 7. Click "Copy as JSON".

- No toast was seen after "Copy as JSON" (the link copy does show one).
- Only the value is clickable, not the key and not the line.

### T5. "Live tail of one service"

With the service filter in place: 1. Click "Stream logs". Later: 2. Click the square to stop.

- First streamed rows ≈1.8 s; new batches about every 3.3 s.
- In streaming the editor, builder row, timeline, Fields pane and left navigation disappear. The time picker reads "Unavailable". The information row says "Streaming logs...". The result count stays at its old number.
- You can't see or edit the filter while tailing. The stop button has no label, only a tooltip "Stop stream".
- After stopping, "Run query" read "Stop query" for a long while with nothing loading; pressing it gave "The query was stopped. Re-run query".

### T6. "Download what you see / get a link"

- Download: 1. "Actions". 2. "Download". Dialog "Download logs": "Log entries matching your query will be downloaded. If you need over 10,000 logs consider exporting your logs." "Maximum log entries" default 500. Format JSON | CSV. Buttons "View in New Tab", "Save to Google Drive", "Download". No Cancel button, only the X. Closed with X; nothing downloaded.
- Link: 1. "Share link". 2. "Copy with relative time range" (or absolute). ≈1 s, a short link is created and copied.
- Also: per entry "Copy ▸ Copy link". And the address bar itself holds the query, `cursorTimestamp` and `duration`, so copying the URL works too.

---

## 3. Entry shapes

Line counts are rows of the JSON tree with every node open.

### 3.1 Cloud Run request log (`logName …/logs/run.googleapis.com%2Frequests`)

- No payload at all. `httpRequest{latency, protocol, remoteIp, requestMethod, requestSize, requestUrl, responseSize, serverIp, status, userAgent}`, `insertId`, `labels{instanceId}` (a 180-character hex string), `logName`, `receiveTimestamp`, `resource{labels{configuration_name, location, project_id, revision_name, service_name}, type:"cloud_run_revision"}`, `severity:"INFO"`, `spanId`, `timestamp`, `trace`.
- 12 lines with nested closed, 29–33 open.
- Collapsed summary: chips `POST` `200` `1.3 KiB` `27 ms ⇶` `grpc-go 1.85…` then `https://checkout-api-ab12cd34ef-uc.a.run.app/northwind.checkout.v1.CheckoutService/GetPaymentContext` (cut at the pane edge).

### 3.2 Cloud Run app log, stderr/stdout (`…/logs/run.googleapis.com%2Fstderr`)

- `insertId`, `labels{instanceId}`, `logName`, `receiveTimestamp`, `resource{…cloud_run_revision…}`, **`textPayload`**, `timestamp`. Often **no `severity` field** (shown as "Default"); no `trace`, no `spanId`.
- 16 lines open.
- Summary = the text itself, one line: `2026/12/28 06:40:18 rpc error: code = PermissionDenied desc = Permission monitoring.timeSeries.create denied (or the resource may not exist). Need monitoring metric writer permission on project=northwind-stg-2207. Follow https://…`
- Another common one: `2026/12/28 06:46:42 DEBUG ExecuteActivity Namespace northwind-dev.ab1cd TaskQueue billing-payment-v1 WorkerID 1@localhost@ WorkflowType PaymentFlow WorkflowID <id> RunID <uuid> …`. The word DEBUG is inside the text; the entry's severity is Default. The time is in the text a second time, in UTC, next to the row's local time.

### 3.3 Multi-line text (the closest thing to a stack trace found)

- No Go panic, "goroutine" or "Traceback" in the last day (`textPayload:("goroutine" OR "panic" OR "Traceback" OR "\n\tat ")` → 0).
- 13 entries with a line break in `textPayload` (`textPayload=~"\n."`), `severity:"ERROR"`, service `auth-api`: `sync built-in roles: organisations/<uuid> has 0 active Owners, want 1\norganisations/<uuid> has 0 active Owners, want 1\n…` (5 lines).
- Collapsed: all lines run together on one row, cut at the edge. Expanded: the value keeps its line breaks, later lines indented under the first (17 tree items, the value 5 text lines). Screenshot `google-27-multiline-entry.png`.

### 3.4 Cloud Run Worker Pool (`resource.type="cloud_run_worker_pool"`)

- Same as 3.2 but `resource.labels` has `worker_pool_name` in place of `service_name`; here with `severity:"WARNING"` and `textPayload`. 17 lines.
- Summary: `payment pass for organisations/<uuid>/orders/<uuid> refused with DeadlineExceeded: context deadline exceeded (attempt 1, retrying)`.
- A filter on `resource.labels.service_name` silently misses these.

### 3.5 Cloud Scheduler job (`…/logs/cloudscheduler.googleapis.com%2Fexecutions`)

- `insertId`, **`jsonPayload{@type, jobName, pubsubTopic, targetType}`** (also `scheduledTime` on the "started" kind), `logName`, `receiveTimestamp`, `resource{labels{job_id, location, project_id}, type:"cloud_scheduler_job"}`, `severity:"INFO"`, `timestamp`. 17 lines.
- Summary = the whole payload as one line of JSON: `{"@type":"type.googleapis.com/google.cloud.scheduler.logging.AttemptFinished", "jobName":"projects/northwind-dev-4481/locations/us-central1/jobs/billing-fee-run", "pubsubTopic":"projects/northwind-dev-4481/topics/billing-fee-run", "targetType":"PUB_SUB"}`. The useful words (job name, finished) are buried.

### 3.6 Audit log (`…/logs/cloudaudit.googleapis.com%2Factivity`)

- `insertId`, `logName`, **`protoPayload{@type:"type.googleapis.com/google.cloud.audit.AuditLog", authenticationInfo{oauthInfo{oauthClientId}, principalEmail, principalSubject, serviceAccountKeyName}, authorizationInfo[{granted, permission, permissionType, resource, resourceAttributes{name, service, type}}], methodName, request{@type, service{ingress, labels{}, launchStage, name, template{containers[{image, ports[], resources{limits{cpu, memory}}, startupProbe{…}}], maxInstanceRequestConcurrency, scaling{}, serviceAccount, timeout}, traffic[]}}, requestMetadata{callerIp, callerNetwork, callerSuppliedUserAgent, destinationAttributes, requestAttributes{auth, time}}, resourceLocation{currentLocations[]}, resourceName, serviceName, status{}}`**, `receiveTimestamp`, `resource{…}`, `severity:"NOTICE"`, `timestamp`.
- **89 lines** open; about two screens.
- Summary is the best of all kinds: chips `Cloud Run` `UpdateService` `us-central1:storefront` `deploy-bot@northwind-build-7…` then `audit_log, method: "google.cloud.run.v2.Services.UpdateService", principal_email: "deploy-bot@northwind-build-7730.iam.gserviceaccount.com"`.

---

## 4. The user's own queries

- **Saved: 0.** The user has never saved a query here.
- **Recent**: showed 0 at the start of the study ("No recent queries. Queries that you run will show up here for 28 days." + "Open query builder"). At the end it showed 13, all of them mine from this study. So before today the user had run no typed query on this project for 28 days. The only trace of habit is the page as found: "Last 1 day", empty query, reached from the console search. They browse and scroll; they do not write queries.
- Shape of Recent: a table "Query | Last run | Actions". The query is the raw text on one line (no name, no time range, no result count). "Last run" is relative ("Just now", "1 minute ago"), sortable. Actions per row: "Stream", "Run", and "More options" which holds only "View". A "Filter" box above. Queries run from the dropdowns and from clicks in entries are listed too, not only typed ones.
- **Suggested**: a tree of COMPUTE 51 (App Engine 5, Cloud Functions 2, Compute Engine 6, Kubernetes 38), STORAGE 3, DATABASES 3 (Cloud SQL), NETWORKING 4, OPERATIONS 21 (Application 15, Deployment Manager 1, IAM 3, Operations Suite 2), BIG DATA 12 (BigQuery 9, Cloud Dataproc 1, Dataflow 2). Table "Category | Description | Occurrences (last 1 hr)" with "Stream" and "Run". **No Cloud Run group**, on a project that is all Cloud Run.

---

## 5. Query language as seen

### 5.1 Autocomplete

- Opens by itself while typing a name, or with `Ctrl Space`. A plain Monaco list, no descriptions, no counts.
- Empty editor: field paths taken from the entries now loaded: `httpRequest.latency`, `httpRequest.protocol`, `httpRequest.remoteIp`, `httpRequest.requestMethod`, `httpRequest.requestSize`, `httpRequest.requestUrl`, `httpRequest.responseSize`, `httpRequest.serverIp`, `httpRequest.status`, `httpRequest.userAgent`, `insertId`, `labels.instanceId`, `logName`, …
- After `res`: `resource.labels.configuration_name`, `.location`, `.project_id`, `.revision_name`, `.service_name`, `.worker_pool_name`, `resource.type`, and then the same list again with a minus in front (`-resource.labels.service_name` …), which doubles the list.
- After `resource.labels.service_name=`: **nothing**. With `Ctrl Space`: only `AND`, `LOG_ID`, `NOT`, `OR`, `SEARCH`, `SOURCE`. **Values are never offered**, although the Fields pane and the resource dialog know all 28 services.
- Exception: `severity=E` offers `EMERGENCY`, `ERROR`.
- Screenshot `google-24-autocomplete.png`.

### 5.2 A wrong query

- Tested `severity=ERROR AND (httpRequest.status>=` and an unclosed quote.
- About one second after typing stops: a red bar under the editor "Syntax error in filter on line 1." (sometimes "…line 1, column 13.") with a button "Discard changes"; one red squiggle at the end of the line; a red "!" icon beside "Correlate by"; the builder dropdowns, "Run query" and "Stream logs" go grey.
- It never says what is wrong or what was expected. `⌘ Enter` does nothing, without a word.
- Old results stay on screen. Screenshot `google-25-query-syntax-error.png`.

### 5.3 What the dropdowns write

| Control | Text written |
|---|---|
| Resource ▸ Cloud Run Revision ▸ service | `resource.type="cloud_run_revision"` newline `resource.labels.service_name="checkout-api"`; button reads "Cloud Run Revision +1" |
| Severity ▸ "Error and higher" | `severity>=ERROR`; button reads "Error+" |
| Log names (two ticked) | `logName=("projects/northwind-dev-4481/logs/run.googleapis.com%2Fstderr" OR "projects/northwind-dev-4481/logs/run.googleapis.com%2Fstdout")` |
| Search box | `SEARCH("ExecuteActivity")` |
| Value ▸ "Show matching entries" | `resource.labels.service_name="checkout-api"` |
| Chip ▸ "Show entries for this trace" | `trace="projects/northwind-dev-4481/traces/<32 hex>"` (replaces the query) |
| Correlate by | nothing in the text; `parentLog=` in the URL |

- Lines are joined by an unwritten AND. `log_id("run.googleapis.com/stderr")` is the short form of the long `logName=` and works; the builder never writes it.
- Other forms that ran: `logName:"cloudaudit.googleapis.com"` (contains), `textPayload=~"\n."` (regular expression), `jsonPayload.message:*` (field exists), `textPayload:("a" OR "b")`.
- Text the dropdowns can't show becomes the "+1 filter" chip.

---

## 6. States

1. **Loading.** Spinners in the Fields pane, timeline and list; a thin progress bar under the editor; "Run query" becomes "■ Stop query"; the list is emptied to one row "Loading…"; the count goes "0 results" → "~0 results" → "N results". The old rows are thrown away at once, so the screen is blank for 1–4 s on every change. Screenshot `google-26-loading.png`.
2. **Still scanning.** After the first rows a bottom row "Loading… Scanned up to 12/27/26, 2:34 PM." walks back in time. For one day and a narrow filter this ran 5–20 s. The count can read "~0 results" for seconds before becoming 13.
3. **No results.** `textPayload:"zzqqxx-nothing"`: settled in 3.4 s. "0 results", an empty timeline, and two identical rows "Showing logs for last 1 hour from … to …. Extend time by: 1 hour / Edit time". No "nothing matched", no hint about the filter. Fields pane: "No data found / Re-run query". Screenshot `google-14-no-results.png`.
4. **Edited but not run.** Blue row "This query has been updated. Run it to view matching entries." + "Run query". Also after "Clear query": the old results stay and the URL keeps the old query.
5. **Syntax error.** Section 5.2.
6. **Stopped.** "The query was stopped. Re-run query".
7. **Streaming.** "Streaming logs...", time picker "Unavailable".
8. **Unstable count.** The same hour with an empty query gave 65,418, then 65,542, then 83,358, then 65,652. A day read 1,555,858.
9. **Quota, permission or network errors**: none came up in about 40 runs, so their wording is not recorded.

---

## 7. Friction, worst first

1. **Every filter choice runs the whole query again, and blanks the list.** T1 cost three runs and about 10 s of empty screen for one sentence of intent.
2. **Filtering from an open entry closes it.** "Show matching entries" reloads, collapses the entry and loses the scroll position (T4: 2 extra clicks and a hunt).
3. **The page changes shape under you.** Streaming and "Correlate by" hide the editor, builder, timeline, Fields pane and left navigation; correlate leaves "Show query" off and the timeline collapsed when you come back.
4. **No keyboard path.** Nothing for logs in the shortcut list; `⌘ Enter` exists but is hidden; rows can't be walked with arrow keys; the expand target is a 16 px arrow and the row itself is dead.
5. **"All lines of one request" does not work for app logs.** The trace filter returns the request line only (1 result); the working route is a separate mode with a different layout.
6. **Autocomplete knows names but not values.** After `service_name=` it offers nothing, so you copy a service name from somewhere else or go back to the 4-click dialog.
7. **Errors and empty results say nothing useful.** "Syntax error in filter on line 1." with no reason; no results is two copies of a time sentence.
8. **Nested fields are closed every time**, and audit entries are 89 lines long. One more click per entry, for ever; the preference list has no "open by default".
9. **Summaries of app logs are raw.** Text logs repeat their own time and level in the text while the severity column says "Default"; JSON logs show a blob; multi-line text is flattened. Only Google's own kinds get chips.
10. **Small traps.** "Clear query" does not run; "Stop query" stuck after a stream; the stop-stream button has no label; the download dialog has no Cancel and defaults to 500 of at most 10,000; counts change between identical runs; suggested queries have nothing for Cloud Run; "Learn" squeezes the page; no toast after "Copy as JSON".

---

## 8. Good ideas worth keeping, best first

1. **Chips in the summary line that are buttons**: status, latency, method each open a menu with "Show matching / Hide matching / greater than / less than / Copy value". Filtering starts from what you are looking at.
2. **"Highlight in results"**: colours matches without removing anything else, so context stays.
3. **The address holds the whole view** (query, time, cursor), plus "Share link" with the choice absolute or relative time, said in plain words with the actual times shown.
4. **Minimum severity in one click** ("Error and higher"), and the severity icon of a row offering "this level and higher / only this / hide this".
5. **Timeline with per-severity counts on hover**, "Zoom to time" and "Scroll to time", and handles to drag the range.
6. **Builder and text stay in step both ways**, with an honest "+1 filter" chip when the text says more than the dropdowns can show.
7. **Time entry by typing** (`1h`, `1d` + Enter) and pasting ISO timestamps; "Extend time by: 1 hour" at the ends of the list, exactly where you run out.
8. **"Pin and show in context"**: keep one line fixed and widen to its revision, its service or everything around it.
9. **"Add field to summary line" and "Pin to Fields pane"** from any value: the user shapes the row and the facets from real data.
10. **Search box beside the query language** for people who just want a word found, with orange marks on the matches; and the cascading resource picker (type → service → revision) for people who don't know the names.

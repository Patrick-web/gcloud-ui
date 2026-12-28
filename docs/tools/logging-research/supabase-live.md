# Supabase logs screens, studied live

## TL;DR

- This is a hands-on study of how Supabase shows logs: the new "Unified Logs" screen, the older one-source screens and the SQL screen. All six test tasks could be done; most took 1 to 5 clicks and 2 to 3 seconds of waiting.
- The best parts to copy: a filter column with counts, filters shown as editable chips, a small bar chart you can drag across to pick a time, a details panel with a menu on every value ("Filter: equals", "Copy"), arrow keys to walk through entries, and a live mode that marks each new batch.
- The worst parts to avoid: two sources are ticked by default without saying so, so searches silently miss the rest; the suggestion list stays open over the results; the chart goes stale in live mode; a "last 15 minutes" choice freezes into fixed times; the empty result gives no help.
- Only the dark theme was measured. Seeing the light theme needs a settings change, which was not allowed.
- Nothing for you to do. Nothing was saved, created or downloaded. One side effect: the clipboard was overwritten twice by the copy test.

All names below are invented: organisation "Northwind", project "storefront", project ref `abcdefghijklmnopqrst`. Paths such as `/rest/v1/orders` stand in for real ones. Window: 1470×970 CSS px, device pixel ratio 2. Date of the study: 28 Dec 2026.

Screenshots are in `/private/tmp/claude-501/s/367050050850/scratchpad/logging/shots/` and are named in each section. They show real names, so they stay on this Mac.

---

## 1. Inventory

### 1.1 Unified Logs (`/dashboard/project/<ref>/logs`), top to bottom

Shots: `supabase-01-unified-at-rest.png`, `supabase-02-filter-column.png`.

**A. Filter column (left, 256 px, resizable, can be hidden)**

| # | Control | Exact label | What it does |
|---|---|---|---|
| 1 | Heading | "Logs" + badge "BETA" | Title only |
| 2 | Icon button | "Reset filters and views" | Appears only when a filter is active; clears all |
| 3 | Card, can be dismissed | "NEW – Introducing unified logs" / "More information" | Announcement |
| 4 | Expander | "Saved views" | Lists saved filter sets (none existed) |
| 5 | Icon button | "New view" = "Save current filters as a new view" | Disabled until a filter exists; tooltip "Add a filter to save a view". Not pressed |
| 6 | Section "Time Range" | button "Last 60 minutes" | Opens the time picker (1.4) |
| 7 | Section "Log Type" | search box "Search"; tick boxes API Gateway, Postgres, PostgREST, Auth, Storage, Edge Function, Realtime, Supavisor, PgBouncer, Compute | Each row: tick box, name, count on the right. API Gateway and Postgres have an "Expand" (+) that shows sub-types (API Gateway → Auth, Storage, Postgrest). **API Gateway and Postgres are ticked by default** |
| 8 | Section "Level" | Success ▪ 2xx, Warning ▪ 4xx, Error ▪ 5xx | Tick boxes with colour square, sub-label and count |
| 9 | Section "User" | search box "Search by email or id"; list of user emails | Tick to filter by signed-in user |
| 10 | Section "Status" | e.g. "00000 Successful Completion 144", "200 OK 4", "404 Not Found 1" | Code, its meaning, count |
| 11 | Section "Method" | "Search"; GET, POST, PUT, DELETE, OPTIONS with counts | |
| 12 | Section "Pathname" | "Search"; the paths seen, with counts | |
| 13 | Card at the bottom, fixed | "Capture your logs – Send logs to your preferred observability or storage platform." / "Go to Log Drains" | Leaves the logs area. Not pressed |

Details of the facet rows: hovering a row shows a small "Only" button (keep only this value). A section with an active filter shows a "× 1" badge in its header that clears that section. Sections collapse; User, Status, Method and Pathname start collapsed. While loading, counts are grey skeleton bars. Counts are for the current time range.

**B. Toolbar (one row, 26 px controls)**

| # | Control | Label / tooltip | What it does |
|---|---|---|---|
| 1 | Toggle | tooltip "Toggle filter sidebar ⌘B" (aria "Hide filters") | Hides or shows the filter column |
| 2 | Icon | search glass | Turns into a spinner while loading |
| 3 | Filter input | placeholder "Filter by Time range, Log Type, Level..."; with chips: "Add more filters..." | See 1.3 |
| 4 | Icon button | "Refresh logs ⇧R" | Loads again. Dimmed during loading and in live mode |
| 5 | Icon button | "Toggle column visibility" | Popover: "Search columns...", list with drag handles and ticks: Date, Status, Method, Pathname, Pipeline_id (off), Event_message. Shot `supabase-13-column-options.png` |
| 6 | Icon button | "Download logs ⇧E" | Menu: "Add a Log Drain", "Download as CSV", "Download as JSON". Shot `supabase-14-download-menu.png` |
| 7 | Icon button | "Open in SQL editor. The time range applies only to this session." | Opens the same filter as SQL. Not pressed |
| 8 | Toggle button | "Live" | Live mode (4.6) |

Global header above: "Search... ⌘K" command menu, Help, Advisor Center, SQL Editor, AI Assistant. Notifications region: alt+T.

**C. Chart** (60 px high, full width). Stacked bars per minute: success, warning, error. Hover: tooltip. Drag: choose a range. Shots `supabase-03-chart-tooltip.png`, `supabase-03b-chart-drag-range.png`.

**D. Table**

Columns: [level dot / tick box] · DATE · [source icon] · [status] · METHOD · PATHNAME · (PIPELINE ID, hidden) · EVENT MESSAGE. Header words are upper-case. Method and Pathname appear only when such rows are loaded. Status and pathname cells show a "…" button on hover ("Actions for status") with the same menu as in the details panel. No sorting and no column resizing was found; newest is always on top. The table scrolls sideways (1805 to 2308 px wide).

Footer inside the list: "Load more" + "Showing 151 of 149 rows", then "No more data to load (151 of 149 rows)". (The two numbers disagree: a counting bug.) More rows load in batches of 50 when you scroll to the end.

**E. Details panel** (after clicking a row; 1.5).

### 1.2 Keyboard shortcuts and hints found

| Keys | Action | Where it is shown |
|---|---|---|
| ⌘K | Command menu (whole dashboard) | Header |
| ⌘B | Toggle filter sidebar | Tooltip |
| ⇧R | Refresh logs | Tooltip |
| ⇧E | Download logs | Tooltip |
| ↑ / ↓ | Previous / next log, the panel follows | Buttons "Previous log", "Next log" in the panel footer |
| ⇧↑ / ⇧↓ | Extend selection | kbd hint in the panel footer |
| Esc | Clear selection and close the panel; close a list or popover | Not shown |
| Enter | Accept the highlighted suggestion in the filter input | Not shown |
| alt+T | Notifications | aria only |

There are no shortcuts for "focus the filter", "live" or "copy".

### 1.3 Filter input and chips

Shots: `supabase-04-filter-input-suggestions.png`, `supabase-04b-text-filter-chip.png`.

- Focus opens a list: "New filter group", then Time range, Log Type, Level, Status, Method, Pathname, Event message, User, then a heading "Attributes" with fields found in the data.
- Typing free text puts "Search event message: "checkpoint"" first and already highlighted. Enter makes a chip.
- A chip has four parts: property ("Change property from …"), operator ("Operator for …"), value, and × ("Remove … filter"). Operators for text: "iLike ~~*", "Not iLike !~~*". For facets: "=".
- Several chips are joined by the word "AND". "New filter group" starts a bracketed group.
- Tick boxes in the filter column and chips are the same state: ticking "Error" adds a chip "Level = error", and the other way round.

### 1.4 Time picker

Shot: `supabase-05-time-picker.png`. Popover 457×390.

- Text box "e.g. 2h, 30m, 7d". Typing "15m" shows a matching suggestion "Last 15 minutes".
- Presets: Last 10 minutes, Last 30 minutes, Last 60 minutes, Last 3 hours, Last 24 hours; with a padlock (plan limit): Last 7 days, Last 14 days, Last 28 days.
- Start and end time fields (HH:MM:SS), a reset icon, a month calendar with previous / next.
- Buttons: "Copy range", "Today", "Apply".

### 1.5 Details panel

Shots: `supabase-06-row-detail-overview.png` (docked right), `supabase-06b-row-detail-bottom-dock.png` (default), `supabase-06c-multi-select.png`, `supabase-07-detail-value-menu.png`, `supabase-08-detail-raw-json.png`, `supabase-09-detail-timeline.png`, `supabase-10-detail-user.png`.

- Header: source icon, status pill, method, shortened path. Buttons: "Copy selected logs", "Explain with AI" (not pressed), "Clear selection".
- Tabs: **Overview**, **Raw JSON**, **Timeline**, **User**.
- Overview: line "Logged 28 Dec 2026 09:32:40", then collapsible groups: "Log" (Message, Level, Status, Method, Path; a database row shows "Statement"), "Details" (identifier, project, request_id, span_id, trace_id), "Request" (host, method, path, url), "Response" (origin_time, status_code), "Authorization", "Client" (country and so on), "Request headers", "Response headers". Each line: name on the left, value on the right.
- Each value shows a "…" button on hover, "Actions for <field>". Menu: "Filter: equals", "Filter: not equals", line, "Copy <field>".
- Raw JSON: the whole entry as text with flat keys such as `request.headers.user_agent`, and a button "Copy log as JSON".
- Timeline: the entries of the same request as a list (dot, icon, status, method and path, time).
- User: who made the request, or "No signed-in user – This request used the supabase_admin role rather than a user's access token."
- Footer: "⇧↑ ⇧↓ Extend selection", "Previous log", "Next log", "Dock side" (menu: "Dock to bottom", "Dock to right").
- With several rows selected: title "3 logs selected" and one JSON list of all of them with line numbers.

### 1.6 Older page for one source (`/logs/edge-logs`, `/logs/postgres-logs`, …)

Shots: `supabase-15-old-source-logs.png`, `supabase-15b-old-source-row-open.png`.

- Left column: "Search collections..." and "+", "Templates", "COLLECTIONS" (API Gateway, Postgres, PostgREST, Pooler, Auth, Storage, Realtime, Edge Functions, Cron), "QUERIES" ("No queries created yet – Create and save your queries to use them in the explorer" / "Create query").
- Toolbar: "Search events" (208 px), "Refresh logs", "Last hour", three filter buttons "Status", "Product", "Method", "Chart" (show/hide), "Download results", a link that opens the same query in the SQL explorer, "Source: Primary Database".
- "Status" popover: tick boxes "Error – 500 error codes", "Success – 200 codes", "Warning – 400 codes", with "Clear" and "Apply" (two steps, not immediate).
- Time popover presets: Last 15 minutes, 30 minutes, hour, 3 hours, 24 hours, 2 days, 3 days, 5 days; same calendar, "Copy range", "Today", "Apply".
- "Download results" menu: "Add a Log Drain", "Copy as Markdown ⇧⌘M", "Copy as JSON ⇧⌘J", "Copy as CSV ⇧⌘C", "Download CSV ⇧⌘D".
- Chart: taller bars, only two labels (start and end, "Dec 28, 2026, 08:56am").
- Rows: tick box, date, status pill (green 200, amber 404), method, path. About 40 px high with a line between rows. Footer: "Load older" and "Showing 5 results".
- Click a row: URL gets `?log=<id>`; a 402 px panel opens on the right with tabs "Details" and "Raw", a copy icon and a close icon. Details lists id, status, timestamp, method, path, search, user_agent, event_message, metadata (as JSON). Each field is a button with the menu "Copy status", "Expand value", "Search by status". Esc closes it.

### 1.7 Logs Explorer (SQL) and templates

Shots: `supabase-16-sql-explorer-templates.png`, `supabase-17-sql-explorer-query.png`.

- Templates page (`/logs/explorer/templates`): heading "Logs Explorer", links "Docs" and "Field Reference", 14 cards (306×176) each with a title, one line of text and "Preview": 500 Request Codes, Auth Audit Logs, Auth Endpoint Events, Commits By User, Error Count by User, Errors, Metadata IP, Requests by Geography, REST Requests, Slow Response Time, Storage Egress Requests, Storage Object Requests, Storage Top Cache Misses, Top Paths.
- Clicking a card opens the explorer with the SQL filled in and already run. The SQL is in the URL (`?q=…`).
- Explorer toolbar: "Insert source" (list of sources, each with a one-line description, for example "edge_logs – Logs obtained from the network edge, containing all API requests"), "Templates" (the same 14 as a menu), "Last hour", "Field Reference".
- Editor: 13 px monospace, line numbers, about 460 px high, with a draggable split below.
- Result bar: "Results" (menu, disabled when empty), "Save query" (not pressed), green "Run".
- Empty result: a picture, "No results found", "Try another search or adjust the filters".

---

## 2. Measured look

Theme: **dark** (`data-theme=dark`). Light was not measured. Numbers come from `getComputedStyle` and element boxes.

### Fonts

| Use | Font | Size / line | Weight | Other |
|---|---|---|---|---|
| Interface text | Inter | 12 to 13 px | 400 / 500 | |
| Column "Logs" heading | Manrope | 13 px | 600 | |
| Section header in filter column | Inter | 15 px | 500 | row 34.6 px high |
| Table header | Source Code Pro | 12 px | 450 | upper-case, letter-spacing 0.6 px |
| Table cell | Source Code Pro (date, status, method, path, message) | 12 px / 16 px | 400 | tight tracking |
| Detail: field name | Inter | 12 px / 20 px | | |
| Detail: value | Source Code Pro | 12 px / 20 px | | right-aligned |
| Raw JSON | Source Code Pro | 13 px / 18.2 px | | padding 16 px |
| Tabs | Inter | 13 px | | padding 10 px 0 |
| Chart ticks | Inter | 12 px | | |
| kbd hints | | 11 px | | |
| Status pill in panel header | Source Code Pro | 9 px | | |

### Sizes and distances

| Thing | Value |
|---|---|
| Product navigation | 208 px wide |
| Filter column | 256 px wide (x 208 to 464) |
| Toolbar controls | 26 px high; icon buttons 26×26; "Live" 65×26 |
| Filter input | 24 px high, padding 4 px 8 px, gap 4 px |
| Chip | 26 px high, radius 5.3 px, 1 px border |
| Chart | 60 px high, 989 px wide, 60 bars of 12 px |
| Table header | 36 px high |
| Table row | **30 px** high, no line between rows |
| Table cell padding | 4 px 8 px |
| Columns | select/dot 42 px, date 140 px, source icon 30 px, status 70 px, message takes the rest |
| Level dot | 6 px round; replaced by a 16 px tick box on hover |
| Live divider row | 24 px |
| Facet row | 32 px high; tick box 16 px, radius 5.3 px; colour square 10 px, radius 2 px |
| Time range button | 216×32, radius 8 px |
| Details panel, docked right | 400 px wide |
| Detail header and tab row | 36 px |
| Detail group header | 40 px |
| Detail line padding | 8 px 16 px 8 px 38 px |
| Value menu | 224 px wide |
| Columns popover | 200×213 |
| Download menu | 176 px wide |
| Chart tooltip | 134×94, padding 6 px 10 px, radius 10.7 px |
| Time picker popover | 457×390 |
| Old page row | about 40 px, 13 px monospace, 1 px line below |

### Colours (dark)

| Role | Value |
|---|---|
| Page background | #131413 |
| Text | #edefee |
| Lighter text | #bcbdbc |
| Muted text (headers, names, ticks) | #989a99 |
| Surface (tooltip, divider row) | #181a19 |
| Raised surface | #262827 |
| Overlay (menus) | #1e201f |
| Row hover | #dfdfdf at 3% |
| Selection | #ebebeb at 5% |
| Border | #f2f2f2 at 7% |
| Strong border (controls) | #f0f0f0 at 13% |
| Brand green | #3ecf8e; "Live" when on: #076e43 |
| Success (bar, dot, square) | #505050 (grey, not green) |
| Warning | #f2af48 |
| Error | #e54d2e (bars), #b54a46 (square in the filter column) |
| Warning row | warning colour at 10% at rest, 20% hover, 30% selected; status text #f2af48 |
| Warning pill | text #db8e00 on #f5b145 at 10%, border #693f05 |

### How things are marked

- **Level**: a 6 px dot in the first column, plus a tint over the whole row for warning and error. A success row has no tint and a grey dot. The status text takes the level colour.
- **Selected row**: tick box ticked and a very faint background (3%). On a warning row the tint grows to 30%. A plain selected row is hard to see.
- **Hover**: 3% background, the dot becomes a tick box, "…" buttons appear in status and path cells.
- **Live**: rows older than the newest batch are at 50% opacity.

---

## 3. Timed tasks

Each starts from the default state: last 60 minutes, API Gateway + Postgres ticked, nothing selected. Seconds are waiting time for results.

| Task | Clicks | Typed | Waited | Possible? |
|---|---|---|---|---|
| T1 Errors from one source, last hour | 2 | 0 | 2.8 s | Yes |
| T2 Find a text | 1 (+ Enter, + Esc) | 10 | about 1 to 2 s | Yes |
| T3 Everything from the same request | 2 (Timeline) or 4 to 5 (filter by trace id) | 0 | about 2 s | Yes, hard to find |
| T4 Open, see all, filter by a value, copy | 1 + 1 + 2 + 1 | 0 | under 1 s to open; 1.6 s for the filter | Yes |
| T5 Watch live, then stop | 1 + 1 | 0 | 10 to 25 s for each batch | Yes |
| T6 Export and link | 2 (not finished on purpose); link: 0, copy the address | 0 | – | Yes; limits not stated |

### T1. Only errors from Postgres in the last hour

1. Click the tick box "API Gateway" to untick it (Postgres stays). A chip "Log Type = postgres" appears.
2. Click "Error" under Level. A chip "Level = error" appears, joined with "AND".
3. Wait 2.8 s (measured from the second click to the result). Result: "No results found".

Unclear moments: I did not expect two sources to be ticked already, and nothing in the input or the address says so. The "Error" row was partly below the fold at this window height. For some seconds the old rows, which did not match the filter, were still shown with only a small spinner to say so. "Only" on the Postgres row would also do step 1 in one click, but it shows only on hover.

### T2. Find entries with the text "checkpoint"

1. Click the filter input. The list of properties opens.
2. Type `checkpoint` (10 characters). "Search event message: "checkpoint"" is highlighted.
3. Press Enter. Chip "Event message ~~* checkpoint". Wait about 1 to 2 s (not timed exactly). 24 rows.
4. Press Esc, because the suggestion list stays open over the first rows.

Unclear moments: "~~*" means nothing to most people. The matching word is not highlighted in the rows. The search covers only the message, not other fields.

### T3. Everything that belongs to the same request

Way A (2 clicks): click a row, click the "Timeline" tab. About 2 s. It showed one entry for the request tested, with no words to say whether that is all.

Way B (4 to 5 clicks): click a row; open the "Details" group; hover the `trace_id` value and click "…" (the first click only scrolled it into view, so a second was needed); click "Filter: equals". 1.6 s. The panel closes and the list shows that trace.

Unclear moments: nothing says "show the whole request". You have to know that Timeline or trace_id is the way. The filter still keeps only the two default sources, so parts of the request from other sources can be missing without a word.

### T4. Open one entry, see all of it, filter by a value, copy it

1. Click the row (1 click). The panel opens at the bottom (default) in well under a second.
2. Click "Raw JSON" (1 click) to see everything; scroll.
3. Back in Overview: "…" on a value, then "Filter: equals" (2 clicks). The panel closes and the selection is lost.
4. Copy: "Copy selected logs" in the header (1 click), or "Copy log as JSON" in the Raw JSON tab.

Unclear moments: with the bottom dock the panel covered the row I had clicked. Copy gives no message; the icon becomes a green tick for about a second. After "Filter: equals" I had to find and open the entry again.

### T5. Watch new entries arrive, then stop

1. Click "Live". The button turns green, the address gets `?live=true`.
2. Wait. New rows came in batches, 15 to 25 s after their own time stamps. Each batch starts with a line "28 Dec 26 09:50:23 REFRESH". Older rows go to half opacity.
3. Click "Live" again. It stops; the dividers stay, the dimming goes.

Unclear moments: the chart did not move at all during live mode. There is no count of new entries and no "paused because you scrolled" sign. When scrolled down, my place was kept (good), but nothing said that new rows were waiting above.

### T6. Get the results out, and a link to this view

1. Click "Download logs" (or ⇧E). Menu: "Add a Log Drain", "Download as CSV", "Download as JSON". I pressed Esc here and downloaded nothing.
2. Link: there is no "copy link" button. The address holds the state, so copying the address works: `?filter=log_type:eq:postgres,level:eq:error`, `&date=<start ms>-<end ms>`, `&id=<entry id>`, `&live=true`.

Unclear moments: the menu says nothing about how many rows or which columns are written (only the loaded ones, or all that match?). The default ticks and a relative range such as "Last 60 minutes" are not in the address, so a link without `date` shows the receiver a different hour. The time picker has "Copy range", which copies the times, not a link. The older page has more: copy as Markdown, JSON or CSV with shortcuts, and CSV download.

---

## 4. How it behaves

### 4.1 Loading and stale data
- The search glass becomes a spinner, "Refresh logs" dims, counts in the filter column become skeleton bars.
- Old rows stay on screen while the new ones load, also when they no longer match the filter. Nothing marks them as old.
- First page of rows after opening the screen: within a second (warm). A filter change: 1.6 to 2.8 s.

### 4.2 Empty and error
- Empty: the header row and the centred words "No results found". No hint, no button to clear filters, no mention of the time range. The chart shows an empty axis. Shot `supabase-11-empty-result.png`.
- The SQL explorer is a little better: "No results found – Try another search or adjust the filters".
- An error state was not seen.

### 4.3 Time
- Always absolute, never "2 minutes ago". Local time, 24 hour clock, with no time zone named anywhere. The raw JSON is in UTC, so list and raw differ by the zone offset without a word.
- Five formats on one screen: list "28 Dec 26 09:32:00"; panel "28 Dec 2026 09:32:40"; chart tooltip "Dec 28, 2026 09:28"; range button "28 Dec, 09:28 - 28 Dec, 09:43"; drag popover "Dec 28, 9:13 → Dec 28, 9:28".
- No milliseconds in the list; they are only in the raw JSON.

### 4.4 Time range
- Default "Last 60 minutes", sliding, not in the address.
- Choosing any other preset turns it into fixed start and end: the button reads "28 Dec, 09:28 - 28 Dec, 09:43", a read-only chip "Time range = …" appears, the address gets `date=<ms>-<ms>`. It no longer slides.
- Typing "15m" and pressing Enter does nothing; the suggestion must be clicked.
- 7, 14 and 28 days are locked by the plan (padlock).

### 4.5 Chart
- Hover: a tooltip with the minute and three counts ("Error 5xx 0", "Warning 4xx 0", "Success 2xx 2").
- Drag across bars: the range is shaded and a small popover shows the two times with one action, "Filter logs to selected range". Esc cancels. So choosing a range is drag plus one click.
- The chart did not refresh in live mode or after a reset: its last tick stayed 9 minutes behind the list.
- A single click on one bar was not tested.

### 4.6 Live mode
- New rows go on top, in batches, each batch under a "REFRESH" line with its time. Rows of earlier batches are dimmed to 50%.
- When you have scrolled down, your place is kept: the scroll offset grew by exactly the height of the added rows.
- Delay between an entry's time and its arrival: 15 to 25 s.
- Refresh is dimmed while live. Turning live off removes the dimming and keeps the rows. Shot `supabase-12-live-mode.png`.

### 4.7 Selection and the panel
- Click a row: it is selected, the address gets `id=`, the panel opens. The panel is at the bottom by default; "Dock side" moves it to the right, and the choice is remembered.
- ↑ and ↓ move through the rows and the panel follows. ⇧↑ and ⇧↓ select several; the panel then shows them all as one JSON list, and "Copy selected logs" copies all.
- Esc clears the selection and closes the panel.
- "Filter: equals" from a value closes the panel and drops the selection.

### 4.8 Long content
- The message column is one line, cut by the edge of the table; the table scrolls sideways. No wrapping option.
- In the panel, long values are right-aligned and wrap. Raw JSON is plain text without folding or colour. The old page has "Expand value" for long fields and shows nested metadata as indented JSON.

### 4.9 What stays in the address
- In: filters (`filter=field:op:value,…`), fixed time range (`date=`), open entry (`id=`), live (`live=true`). In the SQL explorer: the whole query (`q=`). On the old page: `log=<id>`.
- Not in: the two default ticked sources, a sliding range, column choices, panel dock side, sort (there is none).

---

## 5. Friction, ranked (all met while doing the tasks)

1. **Hidden default filter.** API Gateway and Postgres are ticked from the start, with no chip and nothing in the address. A text search or a trace filter silently leaves out every other source (T2, T3).
2. **Old rows shown as if current.** After a filter change, rows that do not match stay for 2 to 3 s with only a tiny spinner (T1).
3. **The suggestion list stays open after Enter** and covers the first results; it needs an Esc (T2).
4. **The chart goes stale.** It does not follow live mode or a reset, so chart and list disagree (T5).
5. **A relative choice freezes.** "Last 15 minutes" becomes two fixed times, so Refresh no longer brings newer entries; and typing "15m" + Enter is ignored (T1 variants).
6. **The panel hides the row and loses it.** The default bottom dock covers the clicked row; "Filter: equals" closes the panel and drops the selection (T4).
7. **Bare empty result.** "No results found" with no reason and no way out (T1).
8. **Five date formats and no time zone**, while the raw JSON is UTC (T4).
9. **Hard-to-find actions.** The "…" on values and "Only" on facets show only on hover; the first click on a "…" that is off screen only scrolls; nothing points to Timeline or trace id for "the same request" (T3, T4).
10. **Weak feedback and raw words.** Copy shows a one-second tick and no message; the operator reads "~~*"; columns are named "Event_message", "Pipeline_id"; the row counter says "151 of 149 rows"; the export menu states no limits (T4, T6).

Also met: a fixed notice card at the bottom right covered "Previous log", "Next log" and "Dock side"; the selected plain row is nearly invisible (3% background); locked presets take a third of the preset list.

---

## 6. Good ideas, ranked

1. **Filter column with live counts, "Only", and a per-section clear badge.** You see what exists before you filter, and one click isolates one value. Counts answer "is there anything?" without a query.
2. **One filter state in three places: tick boxes, chips, address.** A chip has property, operator and value, each editable in place. Ticking a box writes a chip; the address can be shared.
3. **A menu on every value: "Filter: equals", "Filter: not equals", "Copy <field>".** The fastest way from "this looks odd" to "show me all like it", and the same menu sits on table cells.
4. **Details panel with grouped Overview, Raw JSON, Timeline and User.** The readable view first, the full truth one tab away, related entries one tab away. Groups (Log, Details, Request, Response, Client, headers) make a long entry scannable.
5. **Arrow keys walk the list while the panel follows; Shift extends; several entries copy as one JSON list.** Reading many entries costs no clicks.
6. **Live mode with batch dividers, dimmed older rows and a kept scroll place.** You can see what is new and reading is never pushed away.
7. **Free text becomes "Search event message: …" as the first, preselected suggestion.** Type and Enter is enough; no need to learn a query language.
8. **Small bar chart above the list, stacked by level; drag selects a range, with a confirm popover.** Shows when the trouble was and lets you zoom there. Costs only 60 px.
9. **Level shown three ways: dot, row tint, coloured status text.** Problems stand out in a dense list; success stays quiet (grey, not green).
10. **Time picker with a free-text box ("2h", "30m", "7d"), presets and exact times in one popover.** Serves the quick and the exact case.
11. **Dense look: 30 px rows, 12 px monospace, no lines between rows, 36 px header.** About 26 entries are visible at once.
12. **Dock side choice (bottom or right), remembered.** Wide messages want the bottom, tall entries the right.
13. **From the old pages: copy as Markdown / JSON / CSV with shortcuts**, and SQL templates as cards with a one-line purpose, opened ready and already run.

---

## Notes on how this was done

- Look and read only. Nothing saved, created, dismissed or downloaded. "Explain with AI", "Open in SQL editor", "Go to Log Drains", "New view" and "Save query" were not pressed.
- Changed and put back: the panel dock side (bottom → right → bottom). The page was left on Unified Logs with no filters, live off, nothing selected.
- Not put back: the clipboard, overwritten twice by the copy test.
- Not tested: light theme, a single click on a chart bar, an error state, the real content of a download, saved views.

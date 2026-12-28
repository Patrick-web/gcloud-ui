# Logging: research and the prototype

## TL;DR

- This is the research and a clickable try-out for the new logs screen, in three layouts. Nothing is built into the app yet.
- A first-time user with no explanation finished every job in two of the three layouts. The plain one with the lines across the full width ("Lines first") was the easiest, and I recommend it.
- Against Google's own logs screen it needs fewer clicks on three of six everyday jobs (for example 3 instead of 8 to see the errors of one service) and the same on the other three. The aim of "fewer on every job" was not reached, and the report says why.
- People who know Google's screen can paste their queries unchanged: 317 of 321 of Google's own examples run, and the 4 others don't work at Google either.
- **For you to do:** open the try-out, choose a layout, and say yes or no to five small decisions at the end (section 7).


## 1. The five jobs, ranked

Everything in the prototype serves these five. The full evidence, with links, is in `docs/tools/logging-research/landscape.md` (section 1). The other notes behind this report are in the same folder.

| Rank | Job | Evidence | How sure |
|---|---|---|---|
| 1 | **See what went wrong for one service around a time.** Narrow to a service, a time and a severity, then read. | Microsoft 2016: 66% of engineers troubleshoot from logs every week, and filtering is their first step. Google 2020 and 2022: the menus for resource and severity were put first because users asked. | High |
| 2 | **Search for a word, a message or an id.** | Microsoft 2022 (105 engineers): 43% use keyword search, the largest single method. Google 2022: "many users needed simple free text search to find their logs." | High. Jobs 1 and 2 are close: in practice one move. |
| 3 | **Read around a hit, in order.** What the same program wrote just before and after. | Stack Overflow: "I often need to look at previous or subsequent entries". Hacker News: "see logs in the order they happened". | The need is well shown, the rank is my judgement. |
| 4 | **Open one entry fully and go on from a value in it.** Show only, hide, follow the request. | Microsoft 2022: tying sources together is a top pain. The Stack Overflow question on "does not contain" has 63,000 views. | Medium |
| 5 | **Watch live, then hand it over** (link, copy, file). | Google 2020: "verifying deployments". Hacker News 2018 on Google's console: "There's no way to tail logs". The 10,000 line download limit is a repeated complaint. | Medium |

1. No maker of a log tool publishes which actions its users take most. The ranks of 3, 4 and 5 are judgement; that troubleshooting, filtering and keyword search come first is solid.
2. Left out of the five on purpose: counting and grouping ("which address called most"). Google answers that with another product (Log Analytics, SQL). The cheap form, counts beside the filters and a chart, is in the prototype.
3. What users complain about most in Google's Logs Explorer, in their words: slow and heavy; the message is hidden behind summary fields; no way to see the lines around a hit; a query language that is hard to guess; the 10,000 line download limit; "nothing found" without a reason.


## 2. The counts, before and after

Each job starts from the page at rest. Google and Supabase were measured in your two open tabs; the prototype by a first-time user (a fresh agent with no explanation, see 6.2), in layout C. Typing the search word and Enter is the same everywhere and is left out of the clicks.

| Job | Google | Supabase | Prototype (C) | Against Google |
|---|---|---|---|---|
| T1 Errors of one service, last hour | 8 clicks, about 10 s, 3 runs | 2 clicks, 2.8 s | 3 clicks (2 in A and B) | **5 fewer** |
| T2 Find a word | 1 click + the word, 2.6 s | 1 click + the word, 1 to 2 s | 1 click + the word (or the `/` key) | The same |
| T3 All lines of one request | 2 clicks, but 1 line of the request found | 2 clicks, or 4 to 5 | 2 clicks from the line, 5 of 5 lines found | The same clicks, a complete answer |
| T4 Open, filter by a field, copy as JSON | 7 clicks, about 5 s, the entry closes | 5 clicks | 3 clicks, the entry stays open | **4 fewer** |
| T5 Watch live, stop | 2 clicks | 2 clicks, 15 to 25 s for each batch | 2 clicks (or L, L) | The same |
| T6 File and link | 5 clicks (2 + Download, 2) | 2 + the address | 4 clicks | **1 fewer** |

1. **The aim "fewer steps than Google on every job" is not met: three of six are fewer, three are the same.** Finding a word, one request and live are already two steps at Google, and I found no honest way below two.
2. On those three the gain is not in clicks. One request gives all lines instead of one. Live keeps the filter, the chart and the page as they are; at Google they disappear. Search does not rewrite what you typed.
3. Seconds for the prototype are not given: it reads invented data from memory, so any number would flatter it. The real waiting is measured in step 1 of the plan (time the steps).
4. Supabase is as short as the prototype on most jobs. Its weak points are elsewhere: two sources are ticked silently, so searches miss the rest; live comes in slow batches; old rows stay 2 to 3 s after a filter change.


## 3. What the tools can do

"Not found" means the sources read do not say; it is not a guess. Google and Supabase are from the live tabs, the others from their own documents.

| Capability | Google Logs Explorer | Supabase logs | Datadog | Grafana (Explore / Logs Drilldown) | lnav (terminal) |
|---|---|---|---|---|---|
| Search | "Search all fields" box + Enter writes `SEARCH("text")`; matches marked orange; query editor runs with `⌘ Enter`. | Type in the filter input + Enter: chip "Event message ~~* text". Message only; matches not highlighted. | Bare term searches `message`, `@title`, `@error.message`, `@error.stack`; `*:hello` searches all attributes; quotes for a phrase. | Explore: `{app="mysql"} \|= "error"`, `\|~` for regex. Drilldown: line filter field, no LogQL. Both: search in loaded lines. | `/` regular expression, searches as you type; `;` opens SQL over the log. |
| Filter from a field value | Value in an open entry, or a row chip: "Show matching entries" / "Hide matching entries". The open entry closes. | "…" on a value or cell: "Filter: equals" / "Filter: not equals"; facet row "Only". The panel closes. | Side panel attribute action adds the value to the search, including or excluding. Menu labels: Not found. | Explore: plus and minus filter icons in Log details. Drilldown: "Filter for value", "Filter out value", "Include". | `Shift+i` / `Shift+o` filter in or out by pattern. From a clicked value: Not found. |
| Time range | Type `1h`, `1d` + Enter; presets 15 seconds to 30 days; start/end fields; "Around a time"; "Jump to now". | Box "e.g. 2h, 30m, 7d" (suggestion must be clicked); presets 10 minutes to 24 hours; 7–28 days locked by plan. | Typed `5h`, `2d`, `3w`, `today`, `Jan 1 - Jan 2`, Unix times; arrow keys step the highlighted part. | Default last hour; presets "Last 5 minutes" to "Last 2 years"; typed `13h`, `now-5m`; keys `t` then `c`/`v`/`-`/`+`. | No picker. `:goto <time>`; `d`/`D` 24 hours, `1`–`6` ten-minute marks, `7`/`8` one minute. |
| Histogram | "Timeline", about 90 px, bars by severity; hover shows counts, "Zoom to time", "Scroll to time"; two drag handles. | 60 px, one bar per minute by level; hover counts; drag, then "Filter logs to selected range". Stale in live mode. | Not found | Explore: volume graph, drag to zoom, double-click zooms out. Drilldown: chart per service, label, field; drag: Not found. | `i` shows a stacked bar chart of messages over time; `z`/`Z` zoom; no drag. |
| Live tail | "Stream logs"; batches about every 3.3 s; hides editor, timeline and Fields pane; stops on scroll or "Stop stream". | "Live" toggle; polls every 10 s; each batch under a "REFRESH" line; older rows at 50%; 15–25 s delay. | "Live Tail" in the time range; 15-minute window; random sampling when volume is high. Pause: Not found. | Explore: "Live"; new lines at the bottom; "Pause", "Resume", "Clear logs", "Stop". Drilldown: Not found. | New lines load by themselves; `=` pauses and unpauses loading. |
| The whole entry | 16 px arrow opens a JSON tree inline; nested fields closed every time until "Expand nested fields". | Click a row: panel at bottom or right; tabs Overview, Raw JSON, Timeline, User. | Side panel: tags (host, service) above, JSON attributes below; tabs "Trace" and "Metrics". | "Log details" inline or sidebar, fields in groups. Drilldown adds field search and a "JSON" view. | `P` pretty-prints JSON/XML; `p` shows the parsed fields. |
| Lines around a hit | No "N lines around". "Pin and show in context": this revision, all revisions, this trace, all entries. | Not found | "View in context": lines before and after, also non-matching; scoped by host, service, filename, container_id. Count not stated. | Line menu "Show context"; "Context time window", "Open in split view". Line count not stated. | `:filter-context` sets the number of context messages to show. |
| Traces / one request | Chip ▸ "Show entries for this trace" (1 result live: app lines carry no trace); "Correlate by" nests child entries. | "Timeline" tab lists entries of the same request; or `trace_id` ▸ "Filter: equals". Unticked sources are left out. | "Trace" tab in the side panel; "View Trace Details". | Explore: data links and correlations shown as links in Log details. Drilldown: Not found. | `o`/`O` jump forward/backward through messages with the same "opid" field. |
| Saved queries and history | "Query library": Recent (kept 28 days), Saved (private or shared, name up to 64 characters), Suggested. | "Saved views" of filter sets; SQL explorer has "Save query" and recent queries, kept without a cap. | "Saved Views" keep query, time range, columns and facets; search bar keeps the 100 most recent searches. | Explore: "Query history" kept two weeks, "Starred" kept longer. Drilldown: Not found. | Session saved and restored automatically; named searches. |
| Copy | Entry "Copy ▾": "Copy as JSON", "Copy link"; "Copy value" on values and chips. No toast after JSON. | "Copy selected logs" (one or many, as JSON), "Copy log as JSON", "Copy <field>". One-second tick only. | Side panel Share → "Copy to clipboard" (Cmd/Ctrl+C) copies the log JSON. | Explore: "Copy log line". Drilldown: copy message, contents as JSON, and one field by its icon. | `m` marks lines, `c` copies the marked lines to the clipboard. |
| Export (with the stated limits) | Actions ▸ "Download": JSON or CSV; default 500, at most 10,000 entries; to computer, Drive or new tab. | "Download as CSV" / "Download as JSON"; menu states no limit; source code: 100, 500 or 1000 rows. | CSV up to 100,000 logs; API 5,000 per response; "Save to notebook"; copy as cURL. | "Download" as TXT, JSON or CSV; the loaded lines only. Row limit: Not found. | Not found |
| Sharing / link | "Share link": short link with absolute or relative time; address holds query and time; entry "Copy link". | No link button. Address holds filters, fixed range, open entry, live; not default sources or a sliding range. | "Share Event"; Saved View short link; address carries `from_ts`, `to_ts`, `live=true`. Per-entry link form: Not found. | "Copy shortlink" (`/goto/:uid`): absolute time, scrolls to the line. Drilldown: "Copy link to log line". | None (it reads local files). |
| Keyboard | Enter in the search box; `⌘ Enter` in the editor (shown nowhere). No keys for rows, expand or copy. | ↑/↓ rows, ⇧↑/⇧↓ extend, Esc close, ⌘B sidebar, ⇧R refresh, ⇧E download. Source code adds ⇧F filter, ⌘J live. | Cmd/Ctrl+C copies the open log; arrow keys step the time field. Row keys: Not found. | `?` lists shortcuts, `Ctrl+K` palette, `t` keys for time. Keys between log lines: Not found. | `e`/`E` error, `w`/`W` warning, `n`/`N` hit, `u`/`U` bookmark, `g`/`G` top/bottom. |
| Long lines and stack traces | One line, cut at the edge; "Wrap lines" up to 10 lines. Multi-line text is flattened until expanded. | Message is one line, cut; no wrap option; table scrolls sideways; panel values wrap. Stack traces: Not found. | "Options" sets content height (labels: Not found). Stack trace display: Not found. | Wrap off / on / on with prettified JSON. "Escape newlines" turns `\n` into real line breaks. | `Ctrl+w` toggles word-wrap; a multi-line message is one message; `{`/`}` jump between message starts. |

### What stands out

1. Lines around a hit: Datadog, Grafana and lnav have one command for it; Google has only the pin route and nothing was found for Supabase.
2. Export: every stated limit is low (Supabase 1000 rows, Google 10,000, Datadog 100,000), and Grafana writes only the loaded lines.
3. Keyboard: lnav is clearly ahead with keys for next error, warning and hit; of the hosted tools only Supabase walks rows with the arrow keys.
4. Long lines and stack traces: weak everywhere; the most on offer is Grafana's "Escape newlines" and lnav treating many lines as one message.
5. Traces / one request: Google and Supabase both miss lines without saying so (app lines with no trace; unticked sources).


## 4. The move from Google's Logs Explorer

The rule: what a person has learned in Google's console still works, and what they have written there still runs. "Keep" means the same thing under the same or a plainer name. "Change" means the same job, done differently, with the reason. "Drop" means not in the first version, with the reason.

### 4.1 The query language

| Part | Decision | Reason |
|---|---|---|
| `field=value`, `!=`, `>`, `<`, `>=`, `<=` | Keep | Checked with Google's own samples. |
| `:` (has) and `:*` (the field exists) | Keep | |
| `=~`, `!~` (regular expressions) | Keep | |
| `AND`, `OR`, `NOT`, `-`, brackets | Keep | Same order as Google: NOT first, then OR, then AND. Words side by side mean AND. |
| Value lists: `severity=(ERROR OR CRITICAL)` | Keep | |
| Quoted parts in a name: `labels."a.b/c"` | Keep | |
| `SEARCH()`, `log_id()`, `ip_in_net()`, `sample()`, `source()`, `cast()`, `REGEXP_EXTRACT()` | Keep | The text goes to Google unchanged, so Google decides the result. |
| `--` comments | Keep | |
| Severity names in any case, durations such as `latency>1s`, times | Keep | |
| `timestamp` in the query | Change | It still works. The time button then says "Time is set in the query", as Google disables "Zoom to time" in that case. |
| A bare word in the search field | Change | Google turns it into `SEARCH("word")`, which finds whole words only. Here it becomes `"word"`, which also finds a part of a word. A person who types `timeout` expects `timeouts` too. The query text shows what was made, so it is never hidden. |
| A query Google would refuse | Change | The mistake is named in plain words with its place, before anything is sent. The lines of the query before stay on screen. |

Proof: 317 of Google's 321 published sample queries are read, run, written back as text and read again with the same result. The other four are one that Google's own page marks as illegal, one where Google's page has a quote that is never closed, and two notes that are not queries.

### 4.2 What the console offers

| Google's console | Decision | Here |
|---|---|---|
| Query pane with the query text | Keep | "Query text" switch in the search field. Layout B shows it always. |
| "Search all fields" box | Keep | The search field. |
| Filter menus: Resource, Log name, Severity | Keep | Source and severity beside the search, or the list of filters at the side. Each choice shows its count. |
| Fields pane with counts | Change | The same list, but counted from the lines read so far, and it says so. Google's API gives no counts. |
| Timeline (the chart) | Change | Same reason. Time that is not read yet is hatched, never an empty bar. Drag to pick a time: kept. |
| "Scroll to time", "Zoom to time" | Change | One action: drag or click a bar to zoom. "Back to last hour" undoes it. |
| Expand a line in place | Change | The entry opens at the right, and the list stays usable with the arrow keys. Layout B keeps Google's way, to compare. |
| "Show matching entries", "Hide matching entries" | Keep | "Show only" and "Hide" on every field. |
| "Pin to Fields pane", "Add field to summary line" | Change | One action, "Column": the field becomes a column of the list. |
| Summary fields (chips at the start of a line) | Change | Columns do this job. Fixed columns: severity, time, source, message. |
| Pin a log entry | Change | The open entry stays selected when the search changes. "Around it" and "Show in the list" do what the pin menu does. |
| "Show all logs for this trace" | Keep | "This request" in the entry, and "Show in the list". Both forms of the trace id are matched. |
| "View trace details" | Drop | Cloud Trace is another tool. Later, as a link to it. |
| "Correlate by" (child lines under a request) | Change | "This request" shows the lines of one request in order with the time between them. |
| "Stream logs" | Keep | "Live". New lines never move what is being read: a "N new lines" button appears instead. |
| Download (CSV or JSON, at most 10,000) | Keep | Export as CSV, JSON or JSON Lines. It says when the file is not everything. |
| "Share link", copy an entry as JSON or as a link | Keep | Share: a link, the query, or a gcloud command. |
| Query library: recent, saved, suggested | Keep | In the list under the search field. Saved searches of the project (shared ones): later. |
| Time-range selector, "Jump to now" | Keep | Time button with the same kind of choices, and "Read again". |
| Time zone, "Wrap lines", format of the time | Keep | Under "View". |
| "Refine scope" (buckets and views) | Drop for now | The first version reads the project's own logs. It must say so where a search finds nothing, because logs kept in another project look like "no lines". |
| "Hide similar entries" | Drop for now | "Hide" on a field covers the common case. |
| "Highlight in results" | Change | What the search looks for is highlighted by itself. |
| Create metric, sink, alert | Drop | The app only reads. |
| "Investigate log" (Gemini) | Drop | Not part of reading logs. |
| "Analyze results" (SQL) | Drop | Needs an upgraded bucket and another API. |
| Monitoring and resource links | Drop for now | Later, as links to the app's own tools. |
| Names of Compute Engine machines instead of ids | Drop for now | Needs a second API. The id is shown. |

## 5. The prototype

Open `docs/prototypes/logging/index.html` in a browser. The dark strip on top is not the product: it switches layout, look, window size and pretended faults.

### 5.1 The three layouts

| | A. Filters at the side | B. Like Google | C. Lines first |
|---|---|---|---|
| Idea | Supabase: a column of filters with counts | Google: query text always shown, fields at the side, lines open in place, "Run query" | Nothing at the side: severity and source sit in the toolbar, the list has the full width |
| Narrow down by | Clicking a value in the column | Typing, or clicking a value in the column | Four severity buttons, a source menu, or a value in an open entry |
| A line opens | In a panel on the right | In place, under the line | In a panel on the right |
| Best for | Looking around in logs you don't know | People who think in query text | Reading: the most room for the message |

### 5.2 The same in all three

1. **One search field.** Words, an id, or a pasted Google query. It turns into small labelled chips; the `</>` button shows the same as query text.
2. **Suggestions** when the field is clicked: recent, saved, examples, filters and field names with their values.
3. **Time**: last 5 minutes to 7 days, from and to, or drag over the chart.
4. **Chart** counted from the lines that were read. Time that was not read is hatched and says so.
5. **List** of 100,000 lines without waiting. Columns can be added from any field. Long text and stack traces show a "+N lines" mark and open in the panel.
6. **The entry**: Fields (with Show only, Hide, Column, Copy on every field), JSON (folding, very large parts start folded), This request (all lines with the same request id, as a small timeline) and Around it (what the same source wrote before and after).
7. **Live** with a "N new lines" button when you have scrolled away, so the list never jumps.
8. **Copy**: line, message, JSON, value, field name, link, the query, and a `gcloud` command.
9. **Export**: CSV, JSON Lines or JSON, of what was read or of everything that matches, and it says before writing when the file will be incomplete.
10. **Keyboard**: `/` search, arrows or J and K, Enter, Esc, ⌘C, E for errors, L for live, ⌘R, ⌘E, `?` for the list.
11. **Failures**: slow, only a part, too many reads, no permission, offline, login expired. Lines read before stay, with one bar that says what is missing and one button. A search during a failure shows only what was read before and says so. "No lines" is only said when the reading finished, and it names the time and the filters.

### 5.3 The ugly data

Invented project `northwind-prod-4481`: 100,002 lines of one day from seven sources, with an outage 27 to 13 minutes ago. It holds a 39,000 character JSON entry, stack traces of 30 lines, lines without message, text logs that repeat their own time, audit entries, and requests whose program lines carry no request id.

### 5.4 Left out, and why

| Left out | Why |
|---|---|
| Counting and grouping with SQL (Log Analytics) | Another product at Google with another API. The counts beside the filters cover the simple cases. |
| Alerts, metrics from logs, sinks, exclusions | They change the project. The app only reads. |
| Saving queries to Google's shared library | The app only reads. Saved searches live in the app and are shared with a link. Showing the queries saved at Google (the API can list them) is suggested for the real tool; the prototype shows only its own. |
| Summary by AI, "Explain this entry" | Not needed for the five jobs, and it would send log text to another service. |
| Exact totals for a search | Google has no API that counts. The app counts what it read and says "at least". |
| Pattern grouping (fold repeated lines) | Useful, but a larger design of its own. Suggested for after the first version. |
| Real reading, real speed | The prototype pretends: reading is simulated in pages. The timing step of the plan measures the real thing. |
| Several projects or a folder in one search | The API can do it, the brief works per project. Kept for later. |


## 6. Proof that does not depend on you or me

### 6.1 Steps

See section 2. Three jobs fewer than Google, three the same, none more.

### 6.2 The cold test

A fresh agent got the address, six jobs and no explanation, and was forbidden to read the code. It did all six in each layout.

| Layout | Finished | First click on job 1 | Clicks for the six jobs |
|---|---|---|---|
| C. Lines first | 6 of 6 | "Errors" in the toolbar: "the clearest word" | 3, 1, 3, 3, 2, 4 |
| A. Filters at the side | 6 of 6 | "Error" in the side column: "it has a count" | 2, 1, 3, 3, 2, 4 |
| B. Like Google | 5 of 6, the sixth by a detour | "Errors" in the toolbar | 2, 2, 6, 3, 2, 4 |

Its verdict: "Easiest: C. One row of plain buttons led straight to each job, and the lines get the full width." A is nearly as quick. B is hardest: "a query language first, a separate Run button".

Where it hesitated or guessed wrong, worst first:

1. **B, one request:** the tabs of a line opened in place did nothing. A fault of the prototype, fixed after the test.
2. **A, errors:** "Error" in the side column leaves out the 2 "Critical" lines (92, not 94). Nothing warns. Open: see decision 3 in section 7.
3. **B, search:** Enter in the query box does not run, as at Google. It expected a search.
4. **B, one request by filter:** "Show only" on the request id kept the Errors filter, so 3 of 5 lines showed.
5. **All, filtering from a field:** nothing near the top says a field can be filtered; the hint stands at the very end of the fields.
6. **All, live:** the stop button still said "Live". Fixed: it says "Stop live". After stopping, the time stays a fixed range and not "Last hour".
7. **Words it did not understand:** "trace id", "insertId", "spanId", "JSON Lines", "gcloud command", "cloud_run_revision". It was unsure what "Around it" shows and did not open it.

Also seen and still open: in A at the small window the filter column gives way while an entry is open; after Live is stopped the list and the named time range differ by some seconds; with two filters the search field grows to two rows in C and pushes the list down; messages of a request are cut in the panel.

### 6.3 Google's own sample queries

321 queries from Google's documents were pasted into the prototype's reader: **317 are read and run**. The 4 others are not queries that work at Google either: one that Google itself marks illegal, one with an unclosed quote in Google's own page, and two notes of the researcher. Run it again: `node docs/prototypes/logging/parity.js docs/tools/logging-research/google-reference.md`.

### 6.4 Nothing promised that Google can't do

| The prototype shows | What the API reference says | So the tool says |
|---|---|---|
| A count of matching lines | No call counts lines | "At least 5,000 lines · read back to 13:45" until all is read |
| A chart and counts beside filters | No call for either | Counted from the lines read; time not read is hatched |
| "No lines" | An empty page with a token means "not finished" | Only said after the last page, with time and filters named |
| Export of everything that matches | 60 reads a minute for each project and person | The dialog says how much is read and that the rest takes time; a file says when it is incomplete |
| Live | The stream is in Preview: 10 at once in a project, 6,000 lines a minute each, and it reports dropped lines | "Live" shows dropped lines as a line in the list. If the stream is refused, the tool reads every few seconds and says so. Not in the prototype. |
| This request | The request id has two written forms; program lines often have none | Both forms are searched; a lone line says why and offers "Around it" |
| Audit lines of data access | Not readable with the plain viewer role | Named as missing, with the permission, never as "nothing" |

Eight points of the reference could not be confirmed from Google's pages (among them the default time span, what a partly refused read returns, and single quotes). They are listed in the reference notes and belong to the timing step, against the stand-in and then against Google's own documents.


## 7. What I recommend, and what it costs

**Layout C, "Lines first", with two things taken from the others.**

1. From A: the counts. Not as a column that is always there, but in the source menu and the severity buttons ("Errors 94"), and as a "Filters" column that can be opened.
2. From B: nothing as a layout. Its one strength, the query text, is already in all layouts behind the `</>` button, and a pasted Google query runs unchanged.

Why C: it was the easiest in the cold test, it gives the message the most room (the top complaint about Google is the hidden message), it is the only one that still works well at the small window, and it follows the rule of DESIGN.md that a line opens in a panel at the right.

What each costs to build, against the others:

| | Cost | Risk |
|---|---|---|
| C | The least. Toolbar, list, panel. Counts only for severity and source. | Low |
| A | C plus the column: counts for every field value on every page read, and a second place that changes the query. | Medium: the counts are "of the lines read", which needs words in a narrow column |
| B | C plus lines that open in place, so rows of different heights in a list of 100,000, and an editor that is always there. | High: uneven rows are the hard part of a fast list, and the cold test found it the hardest to use |

Parts needed by all three: the reader of Google's query language in `core` (the prototype's reader is about 600 lines and has the 317 samples as tests), the paged reading with "at least", the chart, the panel with its four tabs, export, and the failure states from the plan.

### Decisions for you

1. **Layout:** C (recommended), A or B.
2. **A bare word** such as `deadline` searches for the text anywhere in the line. Google's console turns it into whole-word search, which misses `deadline_exceeded`. A pasted query keeps Google's meaning. Recommended: keep the prototype's way.
3. **"Errors" means errors and worse** (Critical, Alert, Emergency), as Google's "Error and higher". In A the side column showed the exact level and the tester lost 2 lines. Recommended: "and worse" everywhere, exact levels in the menu of a severity mark.
4. **Enter runs the search** also in query text; Shift+Enter makes a new line. Google needs ⌘Enter. Recommended: Enter runs, ⌘Enter also works.
5. **Row height** 32 as the rest of the app, with "Closer lines" at 26. Supabase uses 30, Google about 28.
6. **The order of work:** this design came before steps 1 and 2 of the plan (time the steps, the shared page). They come next.


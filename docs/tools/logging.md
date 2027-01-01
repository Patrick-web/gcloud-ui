# Logging

## TL;DR

- This tool reads the logs of a project: find what went wrong, read around it, open one entry, watch live, and take it out as a copy, a link or a file.
- The user first chose "Lines first" (no side column). On 1 January 2027 they replaced that with a panel of all filters at the left; one entry still opens in a panel on the right.
- One search field takes plain words and also a query pasted from Google's Logs Explorer, unchanged.
- It never says "No lines" while something could not be read or is still being read, and a count says "at least" until all is read.
- It only reads. Nothing for you to do: the layout and the four small decisions at the end are confirmed.

The plan is `logging-plan.md`. The research, the counts and the clickable prototype this design comes from are in `logging-research.md` and `docs/prototypes/logging/`. This document says how the tool looks and behaves.

## The jobs, ranked

1. **See what went wrong for one service around a time.** Narrow to a source, a time and a severity, then read.
2. **Search for a word, a message or an id.**
3. **Read around a hit, in order.** What the same source wrote just before and after.
4. **Open one entry fully and go on from a value in it.** Show only, hide, follow the request.
5. **Watch live, then hand it over.** A link, a copy or a file.

The evidence for the order is in `logging-research.md`, section 1.

## What Google's console does today, and where it wastes time

1. Errors of one service in the last hour: 8 clicks and about 10 s, because every choice runs the whole query again and empties the list. Here: "Errors", the source menu, one source. The list keeps its lines while the new ones are read.
2. Filtering from an open entry closes it and loses the place. Here the entry stays open.
3. Live and "one request" change the whole page. Here the page stays as it is.
4. "All lines of one request" finds one line, because a program's own lines carry no request id. Here both written forms of the id are searched, and a lone line says why and offers "Around it".
5. No keys for the list. Here every job can be done from the keyboard.

## The screen

From top to bottom, in the place of a tool in the shell:

| Part | What it holds |
|---|---|
| Panel of filters, at the left | Saved queries, Time range, Severity, Source, Resource type, Log name, Status, Method, Path. Each group folds. A button beside the search hides it |
| Toolbar, one row | The button for the filters, the search field, Live, View, Share, Export |
| Chart, 60 high | Lines for each stretch of time, stacked by severity. Time not read is hatched and says "Not read yet before 13:45" |
| The bar | Only when something is missing, old or failed: one bar, one button |
| List | Columns Severity, Time, Source, added columns, Message. Newest first |
| Foot | What was read ("At least 5,000 lines · read back to 13:45"), "Read older lines", when it was read, Read again |
| Panel, at the right | One entry: Fields, JSON, This request, Around it |

There is no primary button: a search runs on Enter and a filter on the click.

### The search field

1. It takes words, an id, or a whole query in Google's language. A bare word finds the text anywhere in the line, in any letter case.
2. What it holds is shown as chips with plain labels ("Errors and worse", "Source: checkout-api", "\"deadline\""). A chip is removed with its cross and changed by a click.
3. The `</>` button shows the same as query text, over several lines, and back. Nothing is lost on the way; a query that can't be shown as chips stays text.
4. A click into the empty field lists: recent searches, saved searches, examples, the filters, and field names with values seen in the lines read.
5. A query that can't be read keeps the old lines on screen, marks the place, and says in plain words what is wrong there.
6. The star saves the search under a name. Saved and recent searches live in this app, for each project.

### Severity and source

1. Severity has four tick boxes: "Error and worse" (Error, Critical, Alert, Emergency), Warning, Info and Debug. Boxes ticked from the worst down are written as "this level and worse"; any other mix is written as those levels alone. Each box shows its count of the lines read.
2. Source lists the sources seen in the lines read, with counts, a search, a tick box for each and a Hide button under the pointer. Several ticked sources mean any of them. Enter in the search keeps the only source that matches. A source is the service, function, job or resource that wrote the line.
3. Every box writes into the search field, so there is one truth about what is filtered.
4. The panel is open at first. It is hidden with the button beside the search or "Filters" in the View menu, and that is remembered for each project. In a small window an open line takes its place.
5. Saved queries, Time range and the groups for requests (Status, Method, Path) are in the same panel.

### Time

1. Last 5, 15 minutes, 1, 6 hours, 1, 7 days; or "Other time": a calendar of days with the hours under it, or words such as `2h`, `90 min` or `yesterday 14:00 to 16:00`, confirmed with "Show this time". The start is "Last hour". Settings choose a 24 or 12 hour clock.
2. Dragging over the chart chooses that time. One step back returns to the time before.
3. Times are local, with thousandths of a second. "UTC" in the View menu changes all of them. Pointing at a time shows local, UTC, how long ago, and the text as Google sent it.

### The list

1. A row is 32 high: the severity as icon, word and colour, the time, the source, and the first line of the message in the code font.
2. Only Warning and above are coloured (amber, red). Text from the logs is never coloured or changed in case.
3. A message of several lines shows its first line and "+11 lines". "Wrap long lines" shows up to three lines for each row.
4. An entry without a message shows the most telling fields instead, for example method, status, path and time taken for a request, and who did what for an audit entry.
5. Words of the search are marked in the rows and in the panel.
6. Columns: any field can become a column, from the panel or the View menu. Columns sort by time only; they can be resized, and a column that is empty in all lines read hides itself.
7. A hundred thousand lines scroll without waiting.
8. A right click on a row: copy the line, the message, the JSON, a link; show only or hide its source; show around it.

### The entry

It opens on a click or Enter, in a panel at the right (480 wide, at most half), and the list stays usable with the arrow keys.

| Tab | What it shows |
|---|---|
| Fields | The message in full with stack traces kept in their lines, then the fields in groups: where it came from, the request, labels, the payload. On every field: Show only, Hide, Add as column, Copy. Each field shows its plain name and its path in Google's language |
| JSON | The whole entry as Google sent it. Parts can be folded; very large parts start folded and say their size. A click on a value offers the same four actions |
| This request | All lines with the same request id, in order, with the time between them. The tab shows their number. Only shown when the entry has an id |
| Around it | What the same source wrote before and after, with the entry in the middle; or all sources |

"Copy message", "Copy JSON" and "This request: 5 lines" stand under the message.

### Live

1. "Live" adds new lines at the top as they come, and reads "Stop live" while it runs. The filter, the chart and the page stay as they are.
2. When the list is scrolled away from the top it does not move: a button "12 new lines" over the list brings them in.
3. If Google reports that lines were dropped, a line in the list says how many and why.
4. If the stream is refused or not there, the tool reads again every few seconds and says "Reading every 5 seconds".
5. Stopping keeps what is on screen and names the time it covers.

### Copy, share, export

1. Copy: the line, the message, the entry as JSON, one value, one field's path, the query.
2. Share: a link to this view (query and time, fixed or "last hour"), a link to one entry, and the `gcloud logging read` command for the same query. The command is only copied, never run.
3. Export: CSV, JSON Lines or JSON; the lines read, or everything that matches. The dialog says how many lines that is, or "at least", and how long reading the rest takes at Google's limit. Reading can be stopped; the file then says in its name and in the dialog that it is incomplete.
4. The name of the file holds the project and the local time.

## Rules for what is said

1. "No lines" is only said after the last page was read. It names the time and the filters, and offers the next longer time and "Remove the filters".
2. Until then the foot says how far back was read. A count has "at least" until all is read.
3. The chart and all counts are of the lines read, and say so. Google has no call that counts.
4. What can't be read is named with the reason and the permission that is missing, for example the Data Access lines for a plain viewer.
5. One bar for everything that is old, missing or failed, with one button. No sentence twice.
6. A search while Google can't be asked shows the lines read before that match, and says that there may be more. Without a match: "No match in what was read", never "No lines".

## States

| State | What you see |
|---|---|
| First reading | Rows in outline, the foot says "Reading…" |
| More to read | The lines so far, "At least 5,000 lines · read back to 13:45", the chart hatched before that |
| All read | "1,204 lines in the last hour" |
| No lines, all read | "No lines in the last hour with these filters", with "Last 6 hours" and "Remove the filters" |
| Slow | The old lines stay; after 2 s the foot says "Still reading…" with Stop |
| Only a part | The lines read, and the bar: complete from when to when, older lines not read, Try again |
| Too many reads | The same, with the time when reading goes on by itself |
| No permission | The error in the place of the list, with the permission and Try again; lines read before stay, with their time |
| Offline, or the login expired | The lines read before, the bar that says from when they are, and what to do |
| A query that can't be read | The old lines, the place marked, the reason in words |
| A lone line in "This request" | "Only this line carries the id of the request", with "Show around it" |
| Live, lines dropped | A line in the list with the number |
| An entry that is gone after a refresh | The panel keeps it and says that it is no longer in the list |

The failure tests of the plan (`logging-plan.md`, section 3) go through every page with every failure.

## Shortcuts

| Key | What it does |
|---|---|
| `/` | To the search field |
| ↓ ↑ or J K | Line below, line above |
| Enter | From the search: run it and go to the lines. On a line: open the entry |
| Esc | Close the entry, or stop reading, or leave the search field for the list. It takes back what was written and never searched, and never clears the search |
| ⌘K | Everything the screen can do: Live, severities, times, saved searches, Export, Share and View |
| ⌘C | Copy the line, or the selection |
| E | Only errors, and back |
| L | Live, and back |
| ⌘R | Read again |
| ⌘E | Export |
| ⌘Enter | Run, in query text. Enter runs too; Shift+Enter makes a new line |
| `?` | The list of keys |

## Coming from Google's Logs Explorer

1. A pasted query runs unchanged. 317 of 321 samples from Google's documents are read by the prototype's reader; the 4 others don't work at Google. They become tests of the reader in `core`.
2. The whole table of what is kept, changed and dropped, for the language and for the console, is in `logging-research.md`, section 4.
3. Every field in the panel shows its path as Google writes it, and "Query text" is one click away, so the language can be learned by looking.

## What can go wrong, and what it costs

| Risk | What is done |
|---|---|
| Reading is slower than the prototype pretends | Timed first (plan, step 1). Old lines stay on screen during every read |
| 60 reads a minute | Pages of 1,000, newest first. The bar says when reading goes on |
| The stream for Live is in Preview | Falls back to reading every few seconds, and says so |
| Counts are taken for totals | Every count says what it is of |
| A very large entry | Folded parts, and only what is visible is drawn |

## Left out, and why

The list is in `logging-research.md`, section 5.4: SQL and grouping, everything that changes the project, AI summaries, exact totals, folding of repeated lines, and several projects in one search. Showing the queries saved at Google is possible and comes after the first version.

## Decisions, confirmed by the user on 28 Dec 2026

1. A bare word finds the text anywhere in a line. Google's console searches whole words.
2. "Errors" means errors and worse, everywhere.
3. Enter runs the search, also in query text.
4. Rows are 32 high, with "Closer lines" at 26.

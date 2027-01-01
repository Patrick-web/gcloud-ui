# Logs tool, review round 7

## TL;DR

- The Logs tool is quick and honest: finding errors takes two clicks, and slow or failed reading is explained while the old lines stay on screen.
- The worst faults of the last round are fixed: Tab no longer gets stuck, stopping live mode no longer freezes the time, and the calendar works by keyboard.
- Two scores are below 4. Some things on an open line can't be done without a mouse, and long text is cut off in several places.
- 11 things are left to fix: 3 medium and 8 small. None of them is serious.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Errors by source in 2 clicks, typed searches, typed times ("yesterday 2pm to 4pm" gave the right range), one line with its fields, raw form and request, live mode, saved searches, sharing, export choices |
| Clarity | 4 | Chips, footer counts and empty screens say what is shown. Faults: a footer that contradicts itself and pasted error messages being split into pieces |
| States | 4 | Made reading slow, stopped it, and caused refused, over-limit, signed-out, unavailable and empty answers. Each was explained and the lines stayed. Refused refresh loses "Read older lines" |
| Speed | 4 | Old lines stay visible during a slow refresh, Escape stops it, and ticking severities quickly during slow answers ended on the right result |
| Keyboard | 3 | Tabbed through the whole screen and round again, opened a line, moved through the calendar. The menus beside each field and the raw view can't be reached |
| Look | 3 | Read every photo at 1440 and 1000 wide, light and dark, and zoomed. Text cut in the raw view, the source list and the time button, and uneven time buttons |
| Safety | 4 | Nothing in the tool changes the project. Production is marked by tint, "Prod" and a lock. Sharing only copies text |

Not checked: pointer hover (the test driver has no hover, so the menus beside each field were not opened by me), and I did not complete an export to a file.

## Findings

1. **Medium. Parts of an open line need a mouse.** Steps: press E, Down, Enter, then keep pressing Tab. Happened: focus goes to the up, down and close buttons, the tab, "?", "…", "Got it" and "Copy: Message", then jumps to the tool list on the far left. It never reaches the "More for: Severity", "Time", "Service name" and other menus. In the JSON view it goes from "Got it" straight to the tool list, so nothing in the tree can be reached. Should: every field's menu and every fold in the tree can be reached and used by keyboard, as the brief says the whole tool works without a mouse.

2. **Medium. The raw view is cut off at the right edge.** Steps: open an error line and press "JSON", at 1440 or 1000 wide. Happened: "trace" and "textPayload", the message itself, run past the edge, with a sideways scroll bar. Should: long values wrap.

3. **Medium. A failed refresh takes away "Read older lines".** Steps: read the last hour until the footer says "At least 1,000 lines · read back to …", make reading refused, press ⌘R. Happened: the footer becomes "At least 1,000 lines". "read back to" and "Read older lines" are gone, although the old lines are still shown. Should: keep both, since those lines and that point in time are still true.

4. **Small. The footer says "complete" and "partly read" at once.** Steps: tick Error so the footer says "36 lines in the last hour", then type `severity>=ERROR AND` and press Enter. Happened: "36 lines in the last hour · read back to 20:27". Should: keep the footer as it was.

5. **Small. A pasted error message is not searched as text.** Steps: paste `rpc error: code = DeadlineExceeded desc = context deadline exceeded` and press Enter. Happened: it becomes six chips ("rpc", "error:", code=…, desc=context, …) and "No lines". Other messages, such as `GET /cart: 500 <nil>`, give a complaint about field names. "Search for this text" puts it right in one click. Should: when the text is not a clear field search, search it as text at once.

6. **Small. Counts disappear when a box is ticked.** Steps: tick Error. Happened: the counts beside Warning, Info, Debug and the other sources go blank, and the sources change order. Should: keep the counts and the order.

7. **Small. Two sources with the same name can't be told apart.** Steps: in the project with both "shop-front" sources, look at Source. Happened: "shop-front…" and "shop-front (se…". The word that tells the first one apart is hidden. Should: show both kinds in full.

8. **Small. The chosen time is cut off.** Steps: choose "yesterday 2pm to 4pm". Happened: the time button reads "31 Dec 2026, 14:00…", so the end is hidden there. Should: a shorter form, such as "31 Dec, 14:00 to 16:00".

9. **Small. A clicked column heading keeps the keys.** Steps: click the "Resource type" column heading, then press E or L. Happened: nothing; after Escape, E works. Should: the shortcuts work straight away.

10. **Small. Zoom hides everything behind an open line.** Steps: at 1000 × 700 open a line, then press ⌘= three times. Happened: the list, chart and filters are gone. Escape brings them back. Should: keep part of the list visible, or show a clear way back such as "Back to the lines".

11. **Small. Time buttons and copy buttons differ from the design.** Steps: press the time button, then open a line. Happened: the six quick times are three separate rounded groups of different widths. Under the message there are no "Copy JSON" or "This request" buttons, which the tool's document puts there; they are in the "…" menu. Should: one even grid of times, and either the buttons or a corrected document.

## What works well

- Loading, failure and signed-out states keep the old lines, name the missing permission and offer the next step.
- The chart marks the part of the hour that has not been read.
- Production is hard to miss in both light and dark.
- Typing a time in plain words shows the exact range before you accept it.

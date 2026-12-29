# Logging, review round 2

## TL;DR

- The Logs screen is much better than in round 1: Escape keeps your search, and the quick search box now offers the Logs actions.
- It does not pass yet: Keyboard and Look score 3.
- Without a mouse you cannot use the buttons next to the details of a log line, and you cannot leave the search box with Escape.
- "Wrap long lines" still makes every row very tall, and long values are still cut off in one view of the details.
- Nothing for you to do: the findings below go back to the builder.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Ran the errors, word search, open a line, show only from a field, JSON value menu, read around, live, share, export (read lines and everything, progress, reopen), save a search, chart click and drag, typed time, UTC, added a column, sort, read older. |
| Clarity | 4 | Plain words, "Errors+" labels, honest "Not read yet before …" and "not complete" messages. Some confusion left (findings 6, 8, 13). |
| States | 4 | First load slow and cancelled, unavailable, request limit, older read failed, no permission, API switched off, signed out at start, empty, no match and bad query were each designed and kept the old lines. |
| Speed | 4 | Typing and menus were instant, old lines stayed during a refresh, slow reads and exports can be stopped. Largest read was 2,481 lines, so 100,000 rows were not tried. |
| Keyboard | 3 | Arrows, J/K, Enter, E, L, ?, Cmd+C, Cmd+E and Cmd+K work from the list, with visible focus. Field actions are out of reach and Escape cannot leave the search field (findings 1, 3, 4). |
| Look | 3 | Calm and consistent in light and dark. Tall wrapped rows, cut JSON, a vanishing Message column and a toolbar that jumps look unfinished. |
| Safety | 4 | Project, production mark and read-only badge on every screen. Nothing changes the cloud, the gcloud command is only copied, and an incomplete export says so. Clipboard text and file contents were not inspected. |

## Findings

1. **Serious. The field actions of an open line cannot be reached by keyboard.** Cmd+4, Down, Enter, then press Tab repeatedly. Focus goes to the arrows, "Copy message", "This request", the Fields tab and the Message block; the next Tab jumps into the app's side bar, which opens over the content. "Show only", "Hide", "Add as column" and "Copy" on Severity, Log, Source and the other fields are never reached, and Enter on the Message block does nothing. The value buttons in the JSON tab were not Tab stops in the five presses tried. Expected: every field and its menu is reachable and Tab stays in the panel (job 4).
2. **Medium. "Wrap long lines" still makes every row very tall (round 1, finding 3).** View, "Wrap long lines", with all lines shown. A one-line row such as `GET 200 /cart 152 ms` becomes about 76px high, so only 8 rows fit at 1440x900. Expected: each row is as tall as its text.
3. **Medium. Escape does not leave the search field, so shortcuts are typed into it.** Cmd+4 puts the cursor in the field. Press `?`: a `?` is typed, no key list. Press Escape, then `e`: it is typed too. Only Down or Enter leaves. With the suggestions open, Down moves inside them; `?` and Enter after that searched for `"?"`. Expected: Escape closes the suggestions, then moves focus to the list without clearing the search.
4. **Medium. Cmd+K cannot find a service.** On the Logs screen press Cmd+K and type `checkout`: "Nothing matches", although `checkout-api` is in the list behind it. With an empty box, database, bucket and account entries also come before the Logs actions. Expected: "Show only checkout-api" and the like, with Logs entries first on the Logs screen.
5. **Medium. In a small window the Message column can disappear.** Resize to 1000x700, View, "Filters", open a line. Filters and panel remain and no Message is visible at all. Expected: one of the two side areas closes or shrinks so the message stays readable.
6. **Medium. A pasted error message turns into a wall of chips.** Type or paste a long sentence such as an error message into the search field and press Enter. It becomes about 30 chips, one for each word, filling three rows and pushing the list down. Expected: the sentence is searched as one phrase, or one chip offers that choice.
7. **Medium. Long values are still cut off in the JSON tab (round 1, finding 7).** Open a line, JSON tab: `trace`, `requestUrl` and `textPayload` run past the right edge with no wrap. Expected: wrapped, or a way to scroll sideways.
8. **Small. Source counts still drop to 0 after a search (round 1, finding 6).** Search `deadline`, open Source or the Filters column: nightly-export, report-builder and shop-front show 0, so the list no longer helps you switch. Expected: counts for the other sources without the current source choice, or none.
9. **Small. The "new lines" button makes the screen jump.** Start Live, scroll down, wait. "↑ 4 new lines" appears, "View" wraps to a second toolbar row at 1440 wide, and chart and table move down about 35px. Expected: the button sits over the list and nothing moves.
10. **Small. "Around it" times sit under the scrollbar (round 1, finding 13).** Open a line, "Around it": the scrollbar overlaps "+2.0 s" at 1440 and "+5.9 s" at 1000x700. Expected: space for the scrollbar.
11. **Small. Every Source cell is highlighted after filtering by source.** Open Source, type `checkout`, Enter. All Source cells turn amber like search hits. Expected: no highlight for a filter on a whole column.
12. **Small. Messages are cut mid-word without "…".** At 1000x700 with a line open, the Message column just stops. Expected: an ellipsis.
13. **Small. The key list says Escape clears the search.** Press `?` from the list: under "Everywhere", "Clear the search, then close the top layer: esc". On Logs, Escape never clears the search. Expected: wording that is true here.
14. **Small. The column choices are internal names only.** View: `resource.labels.project_id`, `httpRequest.latency` and so on. Expected: plain names, with the path as a second line as in the Fields tab.
15. **Small. Zoomed in a small window, little room is left for lines.** At 1000x700 press Cmd+= three times: the toolbar takes three rows and about 7 log rows remain. Expected: a more compact toolbar, or a smaller chart.
16. **Small. "This request" is offered twice.** Open a request line: a "This request: 2 lines" button sits directly above the "This request 2" tab. Expected: one of them.

## What works well

- Escape now keeps the search, and Enter on a search moves to the list.
- Failures say what happened, how old the lines on screen are, and offer "Try again".
- The chart: hover text, click or drag to zoom, a typed time such as `2h`, and one step back.
- Export says before it starts whether the file will be complete, shows progress, can be reopened and stopped.
- A bad query keeps the old lines and says where it could not be read.
- The Source menu now picks the only match with Enter and closes.

## Not checked

- What the clipboard received, and what is inside exported files.
- "Show in Finder", "How to install gcloud", console links and sign-in: not pressed.
- 100,000 rows: the stand-in gave fewer than 2,500 lines.
- Differences between projects: the stand-in gives the same lines for each.
- A sign-in that expires while the screen is open.
- Resizing columns by dragging, and pasting a full Google query.

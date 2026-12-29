# Logging, review round 1

## TL;DR

- The Logs screen does its main jobs well, and it is honest about failures and about lines it has not read.
- It does not pass yet: Keyboard scores 2, and Clarity, States and Look score 3.
- The worst fault: pressing Escape a few times throws the search away and can leave the wrong lines on screen.
- The quick search box of the app (Cmd+K) offers none of the Logs actions, and "Wrap long lines" makes every row very tall.
- Nothing for you to do: the findings below go back to the builder.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Ran the errors, word search, read around, follow a request, live, export (CSV dialog, JSON Lines written), share menu, save and reuse a search, time and source menus, UTC, filters column. All present and working apart from the findings below. |
| Clarity | 3 | Plain words and good messages. The severity buttons read as counts of each level when they are not (finding 6). |
| States | 3 | Slow, unavailable, forbidden, limit, dropped connection, expired session, empty project, no match and stopped export were all clear and kept the old lines. Finding 1 shows filtered lines under an empty search. |
| Speed | 4 | Typing and menus were instant, old lines stayed during refresh, refresh and export can be stopped. Read up to 2,000 lines; 100,000 rows were not tried. |
| Keyboard | 2 | Arrows, J/K, E, L, Cmd+C, Cmd+R, Cmd+E work from the list, but Escape destroys the search, Cmd+K has no Logs actions, and letters typed after a search go into the field. |
| Look | 3 | Calm and consistent in light and dark. Wrapped rows, the panel in a small window and clipped JSON look unfinished. |
| Safety | 4 | Project always on top, read-only badge, production mark, export names say "not complete", share only copies. Nothing tried could change anything in the cloud. |

## Findings

1. **Serious. Escape throws the search away and can leave the wrong lines on screen.** Open northwind-prod-4481, Cmd+4, type `severity>=ERROR`, Enter, Down, Escape, Escape. The search is gone and the field is empty, but only the 36 error lines stay listed, the buttons say "All 36 · Info 36", and a banner says "Reading was stopped". The last Escape seems to stop the fresh read. A single Escape in the Save dialog followed by further work also lost the search. Expected: Escape closes the top layer and does not destroy the search; the list never shows filtered lines under an empty search.
2. **Serious. Cmd+K has no Logs actions.** On the Logs screen press Cmd+K and type `live`: "Nothing matches". `export` finds only a service account; `log` finds the tool, a role and a bucket. Expected (brief): every action is reachable, such as Live, Export, errors only, time ranges, saved searches.
3. **Medium. "Wrap long lines" makes every row very tall.** View, "Wrap long lines". Every row, also `GET 200 /cart 152 ms`, becomes about three times as high with empty space below, so 8 rows fit instead of 20. Rows with a stack trace still say "+3 lines" (photo list-wrapped-dark-1000). Expected: each row is as tall as its text, and wrapping shows the hidden lines.
4. **Medium. After a search the keys still type into the field.** Cmd+4 or Enter on a search leaves the cursor in the field: `j` is typed as text, `e` opens field suggestions and Enter then adds `logName=`. It takes Down (or two Escapes, see finding 1) to get to the list. Expected: Enter runs the search and moves to the list, with `/` to go back.
5. **Medium. In a small window the panel hides the whole list.** Resize to 1000x700, open a line. Chart, severity buttons, time buttons and list are all gone. Expected (tool document): the panel is at most half, and the list stays usable with the arrow keys.
6. **Medium. The severity buttons and source counts mislead after filtering.** Search `deadline`: "All 36 · Info 36 · Warnings 36 · Errors 36", though no line is Info or a warning; they mean "Info and worse". The source menu shows 0 for every source that is filtered out. Expected: labels that say "and worse" or count each level, and source counts that help you switch.
7. **Small. Long values are cut off in the JSON tab.** Open an error line, JSON tab: the `trace` and `textPayload` values run past the right edge with no wrap. Expected: wrapped, or a way to scroll sideways.
8. **Small. The Source menu works poorly from the keyboard.** Open Source, type `checkout`, press Enter: nothing happens; two Tabs are needed to reach "Hide". The menu also stays open after "Only this" or "Hide". Expected: Enter picks the only match and the menu closes.
9. **Small. Focus is lost and the sidebar pops open while tabbing.** In the entry panel, Tab past the tabs: one stop shows no focus ring, then focus jumps to the sidebar, which expands over the content. Expected: every stop is visible and stays inside the panel.
10. **Small. Two different error icons.** A circle with a cross in the list, a warning triangle in the panel's Severity field. Expected: one icon for one status.
11. **Small. Offline shows two warnings with two "Try again" buttons.** Lose the connection and choose "6 hours": "Can't reach Google Cloud" at the top and "The log could not be read again" above the list. Expected: one.
12. **Small. Wide window wastes space.** At 1440 the Message column stops at about 510 px and the right third of the list is empty, while long messages in other places are cut. Expected: Message takes the rest of the width.
13. **Small. "Around it" time gaps sit under the scrollbar.** At 1000 wide, "+5.9 s" and "+4.0 s" overlap it.
14. **Small. A very long search makes the field grow by an empty second row.** Paste a `textPayload:"..."` of about 200 characters and press Enter: the chip is shortened with "..." and the field is still two rows high.

## What works well

- The honesty about partial reading: hatched "Not read yet" in the chart, "At least 1,000 lines", and exports that say "not complete".
- Failure messages name the cause (`logging.logEntries.list`, the time reading goes on) and keep the old lines.
- No-match and empty screens offer the next step ("Last 6 hours", "Remove the filters").
- The entry panel: full stack trace, "This request" with time gaps, "Around it".
- The search suggestions with recent, saved and examples, and clear messages for a broken query.

## Not checked

Dragging on the chart, the "new lines" button while live and scrolled, pasting a query from Google's console, extra columns, "Closer lines", the text that copy and link actions put on the clipboard, and 100,000 rows.

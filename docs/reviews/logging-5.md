# Logs: review 5

## TL;DR

- Looking through the log works well, and failures are explained clearly while the lines already loaded stay on screen.
- The biggest problem is choosing exact hours: what you type is often thrown away without a word, so you read the wrong time and think it is the right one.
- The keyboard can't do everything: calendar days can't be reached, and after some steps single-letter shortcuts just type into the search box.
- Long values, zoom and a small window still hide things.
- Not ready: several scores are below 4. Fix the hours first.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 3 | Read, filtered, opened lines, live, export, share, filters, chart drag and time words all worked. "Show me 09:00 to 10:30" fails unless you press Enter in each hour field first. |
| Clarity | 3 | Screen is easy to read and the project is clear. Ignored or invalid hours give no message, and pasted error messages get parser language back. |
| States | 4 | Tried forbidden, server problem, request limit, slow, expired session, switched off, empty and no match. Each said what happened; old lines stayed. |
| Speed | 4 | No freeze or wait seen while switching time and severity quickly, during a slow answer or with 1,000 lines. Not timed. |
| Keyboard | 3 | List, fields, field menus, row menu and severity work. Calendar days, JSON values and typed hours don't. |
| Look | 3 | Tidy in light and dark at 1440. The toolbar breaks onto a second row after choosing a time, JSON is cut at the edge, zoom hides the list. |
| Safety | 4 | Project, PRODUCTION and Read-only were visible on every screen. Export says when it is incomplete. Nothing I found changes anything in the cloud. |

## Findings

1. **Serious: typed hours are thrown away when you press "Show this time".** Steps: Other time, click the From hour, Cmd+A, type `09:00`, click the To hour, Cmd+A, type `10:30`, click "Show this time". Happened: the picker closes and the screen still shows the last hour. While the fields show 09:00 and 10:30, the summary under them still says "Last hour" and "1 hour". It only works if Enter is pressed in each field. Should: use what is in the fields, and update the summary while typing.

2. **Serious: "All day" silently beats typed hours.** Steps: Other time, click day 29 (this ticks All day), type `09:00` and `10:30` in the two hour fields, Show this time. Happened: All day stays ticked and the whole day up to now is shown (00:00 to 19:42). Should: typing an hour unticks All day, or the fields are disabled while it is ticked.

3. **Serious: Tab undoes a typed hour.** Steps: Other time, click the From hour, Cmd+A, type `09:00`, press Tab. Happened: the field goes back to the old value and focus stays; a second Tab moves to the To field. Should: keep 09:00 and move on.

4. **Medium: an impossible hour is ignored without a message.** Steps: type `25:99` in the From hour. Happened: no error, "Show this time" stays enabled. Should: say the hour is wrong and disable the button, as the words field already does.

5. **Medium: calendar days can't be reached by keyboard.** Steps: Other time, press Tab repeatedly. Happened: focus visits the shortcuts, "Month before", the month title, the hour fields and the buttons, never a day; arrows do nothing. After "Show this time", Tab leaves the still-open picker for the title bar. Should: one Tab stop for the grid, arrows between days, Shift or Enter for a range, and focus kept inside the picker.

6. **Medium: pasting a real error message still fails.** Type each in the search box and press Enter. `Error: ENOENT: no such file or directory, open '/tmp/x'` answers `"," can't stand here`. `GET /cart: 500 <nil>` answers `A field name must stand before ">"`. `couldn't connect to 'db': (timeout) -retry` answers the same about `":"`. `rpc error: code = DeadlineExceeded desc = context deadline exceeded` is quietly split into two field filters and finds nothing. "Search for this text" rescues each, but costs an extra step, and where no lines are showing the banner still says "The lines are from the search before it". Should: search such text as text straight away, with a way to switch to the query reading.

7. **Medium: arrows in the Source menu drive the list behind it.** Steps: click Source, type `check`, press Down, Enter. Happened: the menu stays open, focus moves to the log list, and Enter opens a log line. Esc closes that line and the menu is still floating. Tab to "Only this" does work. Should: Down and Enter pick a source in the menu.

8. **Medium: after the time picker, shortcuts type instead of acting.** Steps: open Other time, press Esc, press `e`. Happened: focus is in the search box, "e" is typed and field suggestions open. The same after Cmd+4, which starts in the search box. Should: return focus to the list or to the button that opened the picker.

9. **Medium: long values in JSON are cut with no sign.** Steps: open an error line, JSON. Happened: the request id runs off the panel edge; the message is one line with `\n` in it; scrolling sideways pushes all the names out of view and leaves mostly blank space. Clicking the value shows it all in a good dialog, but Tab never reaches a JSON value (after the card's close button it jumps to the sidebar). Should: wrap or mark cut values, and let arrows move through JSON values with Enter to open one.

10. **Medium: small window and zoom hide the screen behind an open line.** Window 1000x700, open a line, then: View, Filters does nothing at all. Cmd+= three times: the list, chart, severity and time buttons all disappear and only the panel is left. Should: say why filters can't open or make room, and keep the list and time controls reachable.

11. **Medium: choosing a time breaks the toolbar.** Window 1440 wide. Type `last friday 2pm to 4pm` in Other time and press Enter. Happened: the button reads "25 Dec 2026, 14:00 to 25 Dec 2026, 16:00", and Live and View drop to a second row, pushing the chart and list down. Should: "25 Dec, 14:00 to 16:00", on one row.

12. **Small: "Wrap long lines" makes every row tall.** One-line messages become rows about four times their normal height. Should: only rows that need it grow.

13. **Small: a chart note stays after dragging.** Drag across the part marked as not read. Happened: after release the new time loads fully, but "19:13 to 19:14: not read yet" stays on top of it. Should: remove the note on release.

14. **Small: Cmd+K can't choose another time.** "yesterday" finds nothing, "time" offers only UTC, and there is no "Other time". With an empty box, other tools' actions come above the Logs ones. Should: offer "Other time…" and the usual ranges, Logs first.

15. **Small: time words that fail all get the same answer.** `soon`, `tomorrow`, `45 days` and `yesterday 25:00 to 26:00` all say `Not understood yet. Try "yesterday" or "30 min".` `3 weeks ago` is read as "Last 21 days". Should: say which part is wrong, and not turn "ago" into "last".

## What works well

- Failures: plain words, the missing permission by name, when reading resumes, and old lines kept with their time.
- Words such as `2h` or `last friday 2pm to 4pm` move the calendar and show the result before you confirm; "The end must be after the start" is clear; old months warn that lines may be gone.
- The open line is clean: actions under one "…" menu, each field with its own menu reachable by keyboard, and the full-value dialog is excellent.
- Shortcuts now keep working after clicking a toolbar button, and wrapped text is no longer cut under the panel.
- Production colouring and Read-only are impossible to miss.

## Not checked

- No console link pressed, no export file written, and the contents of copied commands and links not read back.
- Offline, screen readers and exact timing not tested; saving a search was opened but not reused.
- Several saved photos (for example `whole-text-*`, `panel-fields-*`, `panel-json-*`) show an older open-line panel than the app now has, so they should be taken again.

## TL;DR

- Finding errors for one service now takes two clicks, and typed hours are no longer thrown away.
- The new filter panel breaks keyboard use: Tab goes round the top of the panel and never gets to the rest of the screen.
- Pasted error messages still fail, and stopping the live view quietly freezes the time.
- Not good enough yet: keyboard, clarity and look are below 4.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Filtered by severity and source, opened an error with its stack trace, followed its request, read the lines of the same time, went live, searched words, saved a search, opened Export and Share, and switched to empty and locked projects. All the ranked jobs can be done with a mouse. |
| Clarity | 3 | Chips, counts and empty states are plain. Pasted messages are read as query language (3), two sources have the same name (6), and other values lose their counts once one is ticked (9). |
| States | 4 | Refused, limited, unavailable, slow and expired reads keep the old lines and say why. Empty states are honest. Older lines cannot be read on after a failure or an unreadable search (5). |
| Speed | 4 | Every filter and time button answered at once. A read slowed to 8 s kept the old lines and showed "Refreshing" with a way to stop. The export of 7 days says how long it will take. |
| Keyboard | 2 | Tab cannot reach most of the screen (1), a filter heading switches the shortcuts off (2), and calendar days cannot be chosen (7). |
| Look | 3 | Tidy in light and dark, and the toolbar stays on one row. JSON values are cut at the edge (8), and zoom at 1000x700 leaves only the open line (12). |
| Safety | 4 | Project name, id and "Prod" are always visible, and the tool only reads. An incomplete export says so in the dialog and the file name (seen in the photos; I did not write a file myself). Read-only shows only as a lock icon. |

Checked with my own driver scripts against the built app and `fakecloud`, at 1440 and 1000x700, light and dark, and with a sample of the photos in `docs/screens/logging/`. I did not build or run tests.

## Findings

1. **Serious. Tab goes in a loop through the top of the filter panel.**
   Steps: open Logs, press Escape, then press Tab again and again.
   Happened: focus goes through the header, Saved queries, Time range, Other time, Severity and its four boxes, Source, "Search the sources", the first source, one stop with nothing visible, and then back to the project button. It never reaches the other sources, Resource type, Log name, Status, Method, Path, the time buttons, the search bar, Live, View, Share, Export or the list. Tabbing on from the list goes to Read older, the tool rail and then into the same loop.
   Should: Tab goes through every control once, in screen order, including the toolbar and the list.

2. **Medium. A filter heading or the source search takes the keyboard and does not give it back.**
   Steps: click the "Resource type" heading (or Tab to a heading). Press E, then L, then ⌘F, then Escape, then ↓.
   Happened: nothing at all. Focus stays on the heading. Enter only opens and closes the group. In the same way, click "Search the sources", press Escape, then E: the "e" is typed into that box.
   Should: the Logs shortcuts work from anywhere in the panel, and Escape returns to the list. Ticking a checkbox already returns focus to the list.

3. **Medium. A pasted error message does not find the error.**
   Steps: paste each of these in the search bar and press Enter: `Error: ENOENT: no such file or directory, open '/tmp/x'`; `GET /cart: 500 <nil>`; `rpc error: code = DeadlineExceeded desc = context deadline exceeded`.
   Happened: the first two say the search "can't be read" at `,` or `>`. The third is split into chips (`rpc`, `error:`, `code=DeadlineExceeded`, `desc=context`, `"deadline"`, `"exceeded"`) and shows no lines. A "Search for this text" button is offered, so there is a way through.
   Should: text that is clearly a message is searched as text at once, with the query reading offered as the other choice.

4. **Medium. Stopping the live view fixes the time, so Refresh shows nothing new.**
   Steps: with "1 hour" chosen, press L, wait, press L again. Wait 25 seconds and press ⌘R.
   Happened: the time changes to "18:23 to 19:23" and "1 hour" is no longer chosen. After ⌘R the newest line is still 19:23:02. Opening a line also changes "Other time" to a fixed range. The only sign is the text on a small button.
   Should: after Stop live, the lines stay still but the choice stays "1 hour", so Refresh brings new lines. If the time must be fixed, say so next to the list, with "Back to last hour".

5. **Medium. After a failed read or an unreadable search you cannot read older lines.**
   Steps: with "At least 1,000 lines · read back to 19:00" shown, type `GET /cart: 500 <nil>` and press Enter. Or make the next read fail (permission refused) and press ⌘R.
   Happened: "Read older lines" and "read back to" disappear. After the unreadable search the chart also loses the hatched "Not read yet" area, so the 35 minutes that were never read look as if they had no lines.
   Should: the old lines keep their footer, their button and their chart marks until new lines replace them.

6. **Medium. Two sources are both called "shop-front".**
   Steps: choose "1 hour" after new lines have arrived, and open Source. Or open ⌘K.
   Happened: two rows "shop-front" (for example 726 and 4), and two actions "Show only shop-front". Nothing tells them apart. This is most likely a load balancer and a Cloud Run service with one name.
   Should: add the resource type to the name when two sources share one.

7. **Medium. Calendar days cannot be chosen with the keyboard (open since review 5).**
   Steps: open "Other time" and press Tab until you pass the last control.
   Happened: Tab goes through the shortcuts, the month buttons, All day, the parts of the day, Cancel and "Show this time", and never a day. Then focus leaves to the header while the picker stays open, and Escape does not close it.
   Should: the days can be reached and moved through with arrows, and focus stays in the picker until it closes.

8. **Medium. JSON values are cut at the edge of the entry panel.**
   Steps: open an error line and choose JSON.
   Happened: the trace and the message run past the right edge, with only a horizontal scroll bar. There is no mark that they are cut.
   Should: wrap long values, or cut them with "…" and a way to open and copy them by keyboard.

9. **Small. Counts disappear when a box is ticked.**
   Steps: tick Error, or tick checkout-api.
   Happened: every other severity or source loses its number, so you cannot see how many warnings sit beside the errors.
   Should: keep the counts of the values that are not ticked, or say why there are none.

10. **Small. The bar speaks of lines that are not there.**
    Steps: run a search with no result, then type `severity>=` and press Enter.
    Happened: "The lines are from the search before it" above an empty screen.
    Should: leave that sentence out when no lines are shown.

11. **Small. ⌘K cannot open the time picker.**
    Steps: press ⌘K and type "time".
    Happened: only "Turn on: UTC times" and a lesson.
    Should: "Choose another time" is there.

12. **Small. Zoom hides the whole screen behind an open line.**
    Steps: at 1000x700 open a line, then press ⌘= three times.
    Happened: the list, chart and filters are all gone. Only the toolbar and the entry panel are left.
    Should: keep part of the list visible, or show the entry as a sheet with a clear way back.

13. **Small. The time buttons look like three separate controls.**
    Steps: look at Time range in the panel.
    Happened: three pill groups of different widths, two buttons each.
    Should: one even grid with one chosen state.

## What works well

- Errors for one service: two ticks, clear chips, and the count below the list.
- Typed hours are applied, wrong hours are explained, and the button is off until they are right.
- The open line: stack trace kept, "This request" with the time between lines, and "Same time" with the chosen line marked.
- Failed reads say what happened in plain words and keep what was on screen.
- The 7-day export says how many lines to expect and how long it takes.

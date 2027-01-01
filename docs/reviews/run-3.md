# Cloud Run review, round 3

## TL;DR

- You can see quickly what is broken and why, and the bad days (no access, no connection, signed out, slow) are explained well. Secret values stay covered.
- The special web addresses used to test a new version can be read but not copied.
- Going back to a list forgets what you searched for, and a shortcut can then act on a row you cannot see.
- Opening the logs of one failed job run shows nothing, and job settings list things that belong to services.
- Keyboard and depth are below the bar (3 of 5). The other five areas are at 4.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 3 | Jobs 1 to 3 and 5 (which tasks failed, and why) work end to end. Comparing revisions is very good, including in a history of 300. Job 4 stops short: test addresses cannot be copied. Logs of a run or task came up empty, and job settings show service settings. |
| Clarity | 4 | Failed and deploying services say what happened and what still serves. Status is icon, word and colour. Production is always marked. Copying an address gives no sign that it worked. |
| States | 4 | Tried slow, refused, quota, expired session, dropped connection, one region failing, empty project, locked project, API off, empty graphs and an empty search. Old data stayed, each said what to do, and quick switching between services never showed the wrong one. |
| Speed | 4 | Lists of 120 services and 200 tasks showed at once. 300 revisions loaded within 5 seconds with a named loading state. Refreshing kept the data on screen. |
| Keyboard | 3 | Find, open, logs, tabs, compare, reveal and command search all work without a mouse. Esc loses the search, leaves the selected row out of sight, and tag addresses cannot be reached. |
| Look | 4 | Calm and consistent in light and dark, fine at 1000x700 and when zoomed. Very wide empty columns, and the failure reason of a task is cut off in the small window. |
| Safety | 4 | Token-like values are covered, say when they will leave the clipboard, are not kept in Copies, and cover themselves again after about a minute or on changing tab. The tool only reads. A revealed value stays visible after leaving for another tool and coming back. |

## Findings

1. **Serious. Test addresses (tags) cannot be copied.** Steps: Cmd+K, `checkout-api`, Enter. On Overview, look at "Tag canary … https://canary---…". Hover over it, then right-click it. Happened: no copy button and no menu appeared, and "Copy address" and Cmd+C are for the main address. I found no keyboard way to reach the line. I did not try selecting the text by dragging. Should: each tag address has its own copy control, reachable by keyboard, with a Cmd+K action.

2. **Medium. Going back clears the search.** Steps: Cmd+8, type `reports-web` (or `checkout`), Enter, Esc. Happened: the list is back with an empty search field. The same on Jobs after searching `invoice`, opening it and pressing Esc twice. Searching inside Revisions is kept after leaving a comparison, so the two behave differently. Should: the search and scroll position are as you left them.

3. **Medium. After going back, shortcuts act on a row you cannot see.** Steps: as in 2 with `reports-web`, then Cmd+L. Happened: the list showed from the top with no highlighted row in view, yet Cmd+L opened the logs of `reports-web`. The footer still offered "Enter or a double click opens it". Should: the selected row is scrolled into view.

4. **Medium. Logs of one run or task are empty.** Steps: Jobs, open `invoice-run`, open the failed run, choose a failed task, Cmd+L. Also: open `nightly-export`, choose the newest run, Cmd+L. Happened: "No lines in the last 7 days with these filters" both times, although the same screen says the task failed. "Open logs" for the whole `nightly-export` job shows 9 lines. The stand-in's lines may not carry the run's name, which I could not settle from the screen. Should: the run's lines appear. If Google Cloud has none, offer the job's lines for that period.

5. **Medium. Job settings show service settings.** Steps: Jobs, open `nightly-export`, Settings. Happened: "Port 8080", "Fewest instances 1", "Most instances 40" and "Requests at once 80" are listed above Tasks, Retries and Time limit. A job does not serve requests or scale instances, so these mislead. Should: a job shows only what a job has.

6. **Small. Copying an address gives no feedback.** Steps: open `checkout-api`, click "Copy address" (or press Cmd+C). Happened: nothing visible changes after 1.5 seconds, although the text does arrive in Copies. Copying a covered value does show a message. Should: the same short "Copied" message.

7. **Small. A revealed value stays on screen after switching tools.** Steps: `checkout-api`, Settings, Reveal `PAYMENTS_API_TOKEN`, Cmd+4, Cmd+8. Happened: the value is still shown. Changing to another tab inside the service does cover it. Should: leaving the tool covers it too.

8. **Small. The row menu is thin.** Steps: right-click a row in Services. Happened: "Open", "Copy location" (or whichever cell) and "Copy the row" only. Should: also "Open logs" and "Copy address".

9. **Small. Column widths waste the window.** Steps: look at Services, Revisions or Access at 1440 wide, and at a failed run's tasks at 1000 wide. Happened: Traffic, Image or Role takes most of the width, leaving a large gap before the last column. At 1000 wide the task failure reason ends in "…". Should: width goes to the column whose text is cut.

## What works well

- The failed service page gives Google's full reason, a plain hint, what still serves, and a button to that revision's logs.
- Comparing two revisions shows only what changed and counts the rest as the same.
- Command search tells apart services with the same name by region.
- Failed tasks and services come first.
- A refused, limited or unreachable answer names the cause and the missing permission, and keeps what was already loaded.

Not checked: resizing columns by dragging, the exported file's contents, and anything that opens the browser or Finder.

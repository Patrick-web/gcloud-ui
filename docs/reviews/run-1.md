# Cloud Run, review round 1

## TL;DR

- The everyday path is good: broken things come first, the reason is in plain words, comparing two versions is excellent, and secret values are handled with care.
- Two serious problems: when the health graphs cannot be read, their error texts print on top of each other in a small window, and long pages cannot be scrolled with the keyboard.
- Some things that should be there are missing: a way to open a resource in Google's website, the logs of one task, and a way to stop a first load that is slow.
- The tool is not there yet: four of the seven scores are below 4.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 3 | Health, logs, compare, traffic and tags, and job runs all work and are quicker than the web console. There is no console link, no logs for one task, and the graphs show no times. |
| Clarity | 4 | Status is icon, word and colour. The failed deploy says why and which revision still serves. Traffic and differences read at once. |
| States | 3 | No permission, API off, quota, 503, signed out, one region failed, empty job and failed refresh each have their own screen. The failed graphs overlap, and one refusal names the wrong permission. |
| Speed | 3 | Lists and pages came quickly, old data stayed during a refresh, and quick switching ended on the right service. A slow first load cannot be cancelled, and changing the graph range blanks all four graphs. |
| Keyboard | 3 | Filter, open, back, refresh, logs, copy address, tabs and compare all work with a visible focus. Settings and Overview did not scroll by keyboard, and a setting cannot be copied. |
| Look | 3 | Calm, aligned, no boxes in boxes, good light and dark. Graph errors overlap and are cut, and the green button is cut off at 1000x700 when zoomed. |
| Safety | 4 | Production is marked, the tool only reads, secret-named values are covered, hide again, and a copied one is not kept in Copies. The public-access warning is clear. |

## Findings

1. **Serious. Failed graphs print over each other.** Steps: make the metrics calls fail (`!fault monitoring unavailable`), open checkout-api, resize to 1000x700. Happened: the long "Not read: Google Cloud had a problem. Google Cloud answered with status 503. Trying again usually helps." lines of the left and right columns are drawn over each other and cut at the window edge. At 1440 the same sentence appears four times, the right column runs to the edge, and no graph has "Try again". Should happen: one short message for the graph area, wrapped inside it, with one "Try again".

2. **Serious. The keyboard cannot scroll long pages.** Steps: open checkout-api, Settings, and press Page Down or Down. Do the same on Overview at 1000x700. Happened: nothing moved, so the settings below the fold (time limit, service account and so on) and the lower graphs could not be read without a mouse. The copy button of a setting also shows only on hover, and Tab reached the Reveal buttons but no copy button. Should happen: arrows and Page keys scroll the page, and each row can be focused and copied.

3. **Medium. "Logs" on one task shows the whole run.** Steps: open invoice-run, its run with failed tasks, select Task 7, press Cmd+L. Happened: the logs open filtered by job, run and region, with no task filter. Enter on a task row does nothing. Should happen: only that task's lines (the plan says "logs of what is selected").

4. **Medium. A failed deploy does not lead to its logs.** Steps: open orders-api. Happened: the red banner says "The logs of this revision have more about why" but has no link. "Open logs" above it opens the logs of the whole service. To get the failed revision's lines I had to open Revisions, select the row and press Cmd+L. Should happen: a button in the banner that opens that revision's logs.

5. **Medium. Nothing opens in the web console.** Steps: look at both lists, all four service tabs, and the job, run and task pages. Happened: I found no "Open in the web console" link anywhere. Should happen: every resource has one, as the brief and the plan say.

6. **Medium. A slow first load cannot be stopped.** Steps: `!fault run.googleapis slow=20000`, open Cloud Run. Happened: "Loading services…" with no Cancel and no sign of how long it has been. A refresh, by contrast, shows a cross to stop it. Should happen: the same cross, or a Cancel button, on the first load.

7. **Medium. The graphs cannot tell you when something started.** Steps: open checkout-api, look at "Server errors" in 1, 6 and 24 hours. Happened: the only times are "1 hour ago" (or 6, 24 hours) and "Now", with no scale at the side and no way from a spike to the logs of that time. I could not test hover. Should happen: times and values on the axes, and a click on a bar that opens the logs around it.

8. **Medium. A refused revision list names the wrong permission.** Steps: `!fault revisions forbidden`, open a service, Revisions. Happened: the screen says the account needs "run.services.list". "Compare from here" also stays enabled with nothing to compare. Should happen: "run.revisions.list", and the button off.

9. **Small. The green "Open logs" button is cut off.** Steps: 1000x700, zoom in with Cmd and =, open storefront-web, Revisions. Happened: the button runs past the right edge. Should happen: the actions shrink to icons or wrap.

10. **Small. Shortcuts are hidden and copying is silent.** Steps: select a service, press Cmd+C. Happened: the address was copied (it is in Copies) but I saw no message. The list footer mentions Enter only, and the row's right-click menu offers "Open", "Copy traffic" and "Copy the row" but not "Copy address" or "Open logs". Typing "logs" in Cmd+K on a service page showed no entry for that service's logs. Should happen: a "Copied the address" message, and both actions with their shortcuts in the menu and in Cmd+K.

11. **Small. Sorting takes the keyboard away from the filter.** Steps: click the "Last change" heading, then type "zzzz". Happened: the list did not change. Should happen: typing still filters, or the focus visibly stays on the table with an obvious way back (Cmd+F).

12. **Small. A job shows settings that belong to services.** Steps: open nightly-export, Settings. Happened: "Port 8080", "Fewest instances", "Most instances" and "Requests at once" are listed. This may be the stand-in's data. Should happen: a job shows task count, parallelism, retries and time limit, and nothing about requests.

13. **Small. Changing the graph range blanks the graphs.** Steps: with slow metrics (`!fault monitoring slow=6000`), press "6 hours". Happened: all four graphs empty and say "Reading". Should happen: the old graphs stay, marked as loading, until the new ones arrive.

14. **Small. The Traffic column is mostly empty.** Steps: open the Services list at 1440. Happened: the widest column holds only "00006-mfw" in most rows, with no percentage, and there is no address column. Should happen: "100%" beside a single revision, and the freed width used for the address or who deployed last.

15. **Small. Status words do not filter.** Steps: type "failed" in the services filter. Happened: "No service matches". Failed services are sorted first, which helps until the list is sorted by another column. Should happen: status words find services, or there is a status filter.

16. **Small. The settings heading says "Variable".** Steps: open any Settings tab. Should happen: "Variables".

## What works well

- The list: 120 services in 4 regions, failed first, then deploying, and filtering by name or region is instant.
- The failed service page answers "why" and "what is still serving" without a click.
- Compare shows only what differs, labels it Changed, Added or Removed, says how many settings are the same, and shows secrets as names and versions.
- Job runs and tasks: failed first, with exit code, duration, retries and reason.
- A covered value stays covered until asked, is covered again later, and its copy leaves the clipboard after 45 seconds.
- The state screens name the missing permission and offer a request for an admin, and one failed region does not hide the other three.

Not checked: very long names, mouse scrolling, hover on graphs, and a revision list of hundreds.

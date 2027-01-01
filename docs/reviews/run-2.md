# Cloud Run, review round 2

## TL;DR

- Most of the big problems from round 1 are fixed: failed graphs, keyboard scrolling, and getting to the logs of a task or a failed deploy.
- A refresh that fails on the revisions, runs or tasks pages says nothing, so old information looks current.
- Clicking a setting and pressing Command+C copies a different row, and "Compare from here" can do nothing at all.
- States and Keyboard are still below 4, so the tool does not pass yet. Fix findings 1 to 4 first.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Health, revisions with traffic and tags, comparing two revisions, settings, access, job runs and tasks, and log links from a service, a task and a failed revision are all there. Graphs have no scale and lead nowhere (finding 6). |
| Clarity | 4 | Status is icon, word and colour. A failed job or deploy says why in plain words. Comparing shows what changed, older on the left. Small faults in findings 5, 12 and 13. |
| States | 3 | First load, empty, filtered to nothing, API off, locked project, one region failed and signed out are all clear. A failed refresh is silent on three pages (finding 1), and one refusal names the wrong permission (finding 5). |
| Speed | 4 | 120 services and 300 revisions showed without trouble, Escape cancels a slow load, and switching services quickly ended on the right one. A change of graph range blanks all four graphs (finding 7). |
| Keyboard | 3 | Filter, Return, Escape, Command+L and scrolling work. Command+C can copy the wrong row, comparing and copying are not in Command+K, and sorting takes the keyboard from the filter (findings 2, 4, 8, 10). |
| Look | 4 | Calm and consistent in light and dark, at both sizes, and the production marking is plain. One button is cut off when zoomed (finding 9). |
| Safety | 4 | Read-only is stated, secret-like values are covered and covered again by themselves, a copied secret says it leaves the clipboard in 45 seconds, and it was not offered in the copy history. A wrong value can reach the clipboard (finding 2). |

## Findings

1. **Serious. A failed refresh says nothing.**
   - Steps: open checkout-api, Revisions. Make the revisions request fail (`!fault revisions unavailable`, also `forbidden`). Press Command+R and wait 5 to 20 seconds.
   - Happened: "Refreshing" shows and goes. The old rows stay, with no banner or message. The only trace is that the footer keeps the age of the last good read ("Read 2 minutes ago"). The same on ledger-sync revisions, on a job's Runs (`!fault executions unavailable`) and Tasks (`!fault tasks unavailable`). On a service's Overview (`!fault run.googleapis`) only the graphs get a banner; nothing says the service itself was not read again.
   - Should: the same banner the services list shows ("... Showing what was loaded just now." with "Try again"), naming the permission when access was refused.

2. **Serious. Click a row, press Command+C, and another row is copied.**
   - Steps: checkout-api, Settings. Click the REGION_GROUP row. Press Command+C. Open Copies.
   - Happened: the green ring stayed on the Image row while REGION_GROUP was only shaded. The one copy in the history is the image address, not "eu". No message said what was copied. Clicking the revealed PAYMENTS_API_TOKEN row and pressing Command+C did not copy the token either.
   - Should: a click moves the selection to that row, Command+C copies it, and a short message names it. Reaching the row with the arrow keys already works this way for the token.

3. **Serious. "Compare from here" with no row selected does nothing.**
   - Steps: checkout-api, Revisions, without selecting a row. Click "Compare from here". Then click it again and press Return.
   - Happened: nothing changes and nothing is said. With a row selected it says "Choose a second revision to compare with X, then press Enter."
   - Should: the button is disabled with the reason, or it starts from the newest revision and says so.

4. **Medium. Command+K offers almost nothing for the open service.**
   - Steps: on Revisions, Command+K, type "compare". On a service page, Command+K, type "copy", then "logs".
   - Happened: "compare" gives "Nothing matches". There is no "Copy address" and no entry for this service's logs, only "Copy the project id" and the Logs tool's own actions. Command+L and Command+C are not shown anywhere on screen. "Open in the web console" is there, but no page or list has a visible control for it.
   - Should: Command+K lists Compare, Copy address, Open logs and Open in the web console for what is open, each with its shortcut.

5. **Medium. The refused Jobs list names the wrong permission.**
   - Steps: choose the locked analytics project, Cloud Run, Jobs.
   - Happened: "You can't list jobs. You need run.services.list", and "Missing permission: run.services.list".
   - Should: run.jobs.list. A user would ask for the wrong role.

6. **Medium. The graphs have no scale and lead nowhere.**
   - Steps: checkout-api, Overview, look at the spike in "Server errors".
   - Happened: there is no value axis and no times except "1 hour ago" and "Now". I found no way from the spike to the logs of that time.
   - Should: a highest value and a few times on each graph, the value and time on hover, and a way to the logs of that period. (I did not check hover.)

7. **Small. Changing the graph range blanks all four graphs.**
   - Steps: with slow monitoring (`!fault monitoring slow=8000`), click "6 hours".
   - Happened: all four graphs are replaced by "Reading" for the whole wait.
   - Should: keep the old graphs, marked as the old range, until the new ones arrive.

8. **Small. Sorting takes the keyboard from the filter.**
   - Steps: Services, click a column header, then type "zzzz".
   - Happened: nothing changes.
   - Should: typing still goes to the filter.

9. **Small. "Open logs" is cut off when zoomed.**
   - Steps: window 1000x700, press Command+= twice, open a service's Revisions.
   - Happened: the green button is cut at the right edge.
   - Should: the buttons wrap or shrink to their icons.

10. **Small. Copying a row or an ordinary setting is silent.**
    - Steps: select a service or a setting with the arrow keys, press Command+C.
    - Happened: no message. A secret does get one.
    - Should: "Copied <what>".

11. **Small. An empty revisions answer shows the "filtered" message.**
    - Steps: `!fault revisions empty`, open a service's Revisions.
    - Happened: "No revision matches. Any part of a name or an image finds it", with an empty filter box and "0 revisions".
    - Should: say that no revisions were returned, and offer to read again.

12. **Small. Job settings show service-only rows.**
    - Steps: job nightly-export, Settings.
    - Happened: "Port", "Fewest instances", "Most instances" and "Requests at once" are listed.
    - Should: show what a job has (tasks, parallelism, retries, timeout).

13. **Small. The services list is weak on traffic and state words.**
    - Steps: Services. Read the Traffic column, then type "failed" in the filter.
    - Happened: a service with one revision shows only a suffix such as "00006-mfw", with no percentage, in a wide and mostly empty column. "failed" gives "No service matches" although the list has failed services.
    - Should: "100% 00006-mfw", and the filter also matches the status word.

14. **Small. A slow first load has no visible way to stop it.**
    - Steps: make the services request very slow and open Cloud Run. Wait 15 seconds.
    - Happened: no "Cancel" button or hint. Escape does cancel, but nothing says so.
    - Should: a "Cancel" button after a few seconds.

15. **Small. The compare view still says "Variable".**
    - Steps: compare two revisions.
    - Happened: the heading is "Variable", while Settings now says "Variables".
    - Should: the same word in both.

Not checked: very long names, mouse-wheel scrolling, graph hover, the right-click menu (the driver can't right-click) and a removed revision.

## What works well

- The services list puts failed services first, and "At least 89 services in 3 regions" is honest when a region fails.
- Failed graphs now give one message and one "Try again", and keep the old graphs on a refresh.
- The compare view shows only what differs and counts the settings that are the same.
- A failed deploy and a failed task both lead straight to filtered logs, and coming back keeps your place.
- Secrets stay covered, point to Secret Manager by name and version, and cover themselves again.

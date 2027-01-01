## TL;DR

- The everyday jobs (is it healthy, why did the deploy fail, logs, what changed, did the job run) are quick and clear, with mouse or keyboard.
- The weak point is a bad day: when one region stops answering, services you could see a moment ago disappear, and an open service page says the service is not here.
- A person without access to jobs is told to ask for the wrong permission.
- One score is below 4 (States), so the tool does not pass yet.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Failed deploy reason and its logs are one step from the list; comparing two revisions shows only differences; job runs lead to failed tasks and filtered logs. |
| Clarity | 4 | Project, production mark, breadcrumb and "only reads" are always there; footers count what was read. The task page does not name its run (finding 5). |
| States | 3 | Empty, no permission, API off, expired, quota, whole-service failure, graph refusal and cancelled loading are designed. A single failing region throws away loaded data (findings 1 and 2). |
| Speed | 4 | Typing and switching were immediate and old data stayed during a slow refresh, with a stop control. 300 revisions took several seconds (finding 6). |
| Keyboard | 4 | Lists, tabs, compare, job to tasks to logs, copy and Cmd+K all worked without a mouse, with visible focus. Enter fails on "Reveal" (finding 4). |
| Look | 4 | Consistent and aligned in light and dark, at 1440x900 and 1000x700. |
| Safety | 4 | Secret-looking values are covered, hide after a while and on leaving the tab, copies of them are not kept, and nothing changes Google Cloud. |

Not tested: window zoom, resizing columns, very long names, graph hover, Export, and anything that opens Finder or a browser.

## Findings

1. **Serious. An open service page says the service is not here when its region fails on a refresh.**
   Steps: open `checkout-api` (europe-west1), Overview; `!fault locations/europe-west1 unavailable`; Cmd+R.
   Happened: status, address, traffic, tags and graphs were all replaced by "This service is not here. It was deleted, or its region could not be read." No reason from Google and no "Try again" on the page.
   Should: keep the page as it was, with a banner saying europe-west1 did not answer and "Try again". "Deleted" should be said only when that is known.

2. **Serious. A failing region removes its services from the list, although they were already loaded.**
   Steps: Services list, type `checkout` (one match); `!fault locations/europe-west1 unavailable`; Cmd+R; then Cmd+K, `checkout-api`.
   Happened: "0 of 89 services", "No match in what was read"; Cmd+K said "Nothing matches yet". A banner does name the region. The same happens with `forbidden`. When the whole service fails, the old rows are kept.
   Should: keep that region's rows from the last good read, marked as old.

3. **Medium. The jobs page without permission asks for the services permission.**
   Steps: project `locked-analytics`, Cloud Run, Jobs tab; "Details".
   Happened: "You can't list jobs. You need run.services.list." The message for an admin lists only `run.services.list`. (With `!fault /jobs forbidden` in another project the banner rightly says `run.jobs.list`.)
   Should: name `run.jobs.list` on Jobs, or both if both are missing. Otherwise the admin grants it and Jobs still fails.

4. **Medium. Enter does nothing on the "Reveal" button.**
   Steps: `checkout-api`, Settings; Tab until the ring is on a "Reveal" button; Enter.
   Happened: nothing. Space reveals. Enter works on the other buttons, such as "Open logs".
   Should: Enter presses the focused button.

5. **Medium. The task page does not say which run it shows.**
   Steps: Jobs, `invoice-run`, open the newest run.
   Happened: breadcrumb stops at "Jobs / invoice-run"; no run name, status or start time on the page.
   Should: name the run in the breadcrumb or a heading, with its status and start time.

6. **Medium. 300 revisions show only a spinner for several seconds.**
   Steps: `ledger-sync`, Revisions; also Cmd+R there.
   Happened: "Loading revisions..." was still up after 3 seconds on first open; a refresh took about 7 seconds, against the local stand-in.
   Should: show the newest revisions as soon as the first answer arrives, with a count while the rest loads.

7. **Small. Opening a revision always opens a comparison.**
   Steps: Revisions, select one revision, Enter (tried on `ledger-sync-00001-mfw`).
   Happened: a comparison with its neighbour. I found no way to see all settings of one older revision.
   Should: Enter shows that revision's settings; comparing stays on "Compare from here".

8. **Small. The selected revision is lost after a comparison.**
   Steps: select a revision, Enter, Escape.
   Happened: the search is kept, but no row is selected.
   Should: the row stays selected, as it does in the service and job lists.

9. **Small. Settings has two cursors.**
   Steps: Settings; Tab to a "Reveal" button; press Down a few times; Cmd+C.
   Happened: the ring stays on one row's button while the row highlight, and what Cmd+C copies, is on another.
   Should: one cursor.

10. **Small. The row menu covers the row it belongs to.**
    Steps: select a row, Shift+F10 (also in the photo `menu-dark-1440`).
    Happened: the menu lies over the row's name and its neighbours.
    Should: open below or beside the row.

11. **Small. The first load of a slow project has no visible way to stop it.**
    Steps: switch to `slow-archive-19` with Cmd+K.
    Happened: "Loading services..." for more than 10 seconds with no stop control. A refresh there does show one.
    Should: the same stop control on the first load.

## What works well

- The failed deploy banner gives the full reason, says which revision still serves, and links to that revision's logs.
- Opening logs arrives with the right filters, and Cmd+8 returns to the exact page.
- Comparison shows only what differs and counts the rest.
- Revealing and copying secrets is careful and says when the clipboard clears.

## TL;DR

- The tool passes: every score is 4.
- The worst fault of last time is gone: a problem is now said once, with one button. A first load is no longer called "Refreshing".
- One earlier fault remains: going back into a list you have just read starts from blank again.
- What is left is small: one warning contradicts the numbers under it, Escape during a first load does not go back, and two saved photos are out of date.
- Nothing has to be fixed before closing the tool.

# Artifact Registry, review round 4

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Found images with their last push and tags, got pull commands by tag and by digest (mouse and keyboard), Python and Go install commands, read cleanup rules in Settings, sorted repositories by size, exported 88 versions with ⌘E. ⌘K found an image that was still unopened and jumped to it. |
| Clarity | 4 | Project name, id, PRODUCTION mark and path bar stayed on every production page, also zoomed and at 1000x700. Counts read well ("1 of 4 packages", "At least 4 repositories"). |
| States | 4 | Saw loading, slow with Cancel, cancelled, empty project, no match, no permission, API off, expired (with a working "Sign in"), offline, 503, one location missing, counts unreadable, and a deep page reopened under four failures. Each named the real problem. Small gaps in findings 2 to 4. |
| Speed | 4 | Sort, filter and panel answered at once on 214 versions, a refresh keeps the rows, leaving a slow page and opening another showed the right one. Going back still blanks (finding 1). |
| Keyboard | 4 | ⌘5, typing, Enter, arrows, Tab, ⌘E, ⌘K and Escape up the levels worked. Shift-Tab, Right and Enter reached Settings. Focus was visible. |
| Look | 4 | Photos and live screens: aligned columns, right-aligned sizes, long names and digests cut or wrapped sensibly, light and dark both clean, zoom keeps the layout. |
| Safety | 4 | "Read-only" and "This tool only reads" are shown, production is unmistakable, and I found no action that changes anything. Commands name project, location and repository, and "By digest" guards against a moved tag. Telemetry and logs cannot be judged from the screen. |

## Findings

1. **Small: going back into a list just read throws the rows away.** (Round 3 finding 3, not fixed.)
   - Steps: open `services`, `checkout-api`, wait for the 214 versions, press Escape. Make reads slow (`!fault artifactregistry slow=20000`), press Enter on `checkout-api`. Also: from the repositories page open `services` again.
   - Happened: grey bars both times, as if never read.
   - Should: show the rows read before, with their age, and refresh behind them.

2. **Small: the "could not be read" bar sits over the very numbers it says are missing.**
   - Steps: open `services`, wait for counts and sizes, `!fault /dockerImages unavailable`, ⌘R.
   - Happened: "Version counts and sizes could not be read…" while both columns are full (214, 18.4 GB and so on). Nothing says they are the old values.
   - Should: "Version counts and sizes could not be refreshed. Showing those read … ago."

3. **Small: after a failed refresh, the offline bar does not say the rows are old.**
   - Steps: open `services`, wait, `!fault artifactregistry drop_after`, ⌘R.
   - Happened: "Can't reach Google Cloud. Check your internet connection or VPN, then try again." above the heading. With 503 or no permission the bar sits under the search box and adds "Showing what was loaded just now". The tool's document asks for the age on a failed refresh. Only the footer "Read …" gives it.
   - Should: the same wording and place for every failed refresh.

4. **Small: Escape during a first load does not go back.**
   - Steps: make reads slow, open an image, press Escape.
   - Happened: the page stays, now saying "Loading was cancelled. Nothing was changed." A second Escape goes up a level.
   - Should: Escape goes one level up (and stops the load on the way), as the tool's document says.

5. **Small: the saved `stale-*` photos show a fault that is gone.**
   - Steps: open `docs/screens/registry/stale-light-1000.png`.
   - Happened: two stacked bars, each with "Try again". The live app, driven through the same steps, shows one bar. The photo is older than the fix.
   - Should: take the photos again, so the evidence matches the app.

## Earlier findings

| Round 3 | Now |
|---|---|
| 1. One problem reported two or three times | Fixed: offline, 503, no permission and expired on repository and repositories pages each showed one message and one button |
| 2. First load called "Refreshing" | Fixed |
| 3. Going back blanks the list | Not fixed, see 1 |

Also spot-checked and still fixed: a reopened deep page names the real failure (round 2), ⌘K finds digests and tags, ⌘E exports, the copy gives a notice, and the Go version has its "v" (round 1).

## What works well

- The version panel: one command, one green button, and a full digest.
- The failure pages name the role, the permission or the next step, each with the right button.
- Coming back to a project restores the page you were on.

## Not checked

- A list with very many rows (the largest had 214), column resizing and double click.
- What is inside the exported file this round, and what the Mac clipboard holds.
- The right-click menu live (judged from the photo).
- "Show in Finder" and console links, not pressed on purpose.

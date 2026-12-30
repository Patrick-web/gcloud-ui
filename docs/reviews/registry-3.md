## TL;DR

- The worst fault of last time is gone: a reopened page now says what really went wrong instead of claiming the repository was deleted.
- Search now finds versions by their code and remembers tags, and the fetch command is offered for the selected row.
- It does not pass yet. One score is below 4: with no connection, a page can say the same thing three times, with three "Try again" buttons.
- Two smaller faults: the first load is still called "Refreshing", and going back to a list you just saw starts from blank.

# Artifact Registry, review round 3

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Found images and their last push and tags, got pull commands by tag and by digest, got npm, Python and Go commands, read cleanup rules in Settings, sorted by size, filtered 214 versions to one and exported exactly that one (tags, full digest, bytes, time). ⌘K found a digest and tags after leaving the image, and Enter opened that version. |
| Clarity | 4 | Path bar, project, PRODUCTION mark, counts ("1 of 214 versions"), "newest first" dropped after sorting, "Enter or a double click shows the details", copy and export notices. Stacked warnings muddy the failure screens (finding 1). |
| States | 3 | Empty project, no match, no permission, API off, 503, expired login, slow with Cancel, cancelled with "Load again", and reopening on a deep page under four different failures were all right. Offline, expired, 503 and no permission on a repository page are still reported two or three times at once (finding 1). |
| Speed | 4 | Filter, sort and panel answered at once on 214 versions, a refresh keeps the rows, slow loads can be cancelled. Going back into a list just read shows grey bars again (finding 3). |
| Keyboard | 4 | ⌘5, typing, Enter, arrows, ⌘F, ⌘E, ⌘K and Escape up through the levels all worked. Tab goes search, Export, table, panel arrows, close, By tag, with a clear focus ring. Shift-Tab, Right and Enter reach Settings. ↓ moved to the next version with focus in the panel and kept "By digest". |
| Look | 4 | Photos in light and dark, and live in dark at 1440x900, 1000x700 and zoomed: aligned columns, right-aligned sizes, long names cut sensibly, the panel readable at full width. The stacked warning bars are the one untidy screen. |
| Safety | 4 | Name, id and PRODUCTION stayed on every production page, "Read-only" is always shown, and I found no action that changes anything. Telemetry and logs cannot be judged from the screen. |

## Findings

1. **Medium: one problem is reported two or three times.** This is round 2 finding 2 (and round 1 finding 10), still there on the repository page.
   - Steps: open `northwind-prod-4481`, Artifact Registry. Drop the connection (`!fault artifactregistry drop_after`). Type `web`, Enter.
   - Happened: three messages at once, each with "Try again": a top bar "Can't reach Google Cloud. Check your internet connection or VPN, then try again.", a second bar "Version counts and sizes could not be read. Check your internet connection or VPN, then try again.", and in the middle the title, sentence and button of the first bar again.
   - Also: `libs-npm` offline shows the bar and the middle message. A filled `web` page then ⌘R shows two stacked bars with 503, two with no permission, and two with an expired sign-in (one offers "Sign in", the other "Try again" while saying "Sign in again"). The stale photo `stale-*` shows two stacked bars as well.
   - Should: one message and one button. When the whole read failed, say nothing extra about counts and sizes.

2. **Small: a first load is still called "Refreshing".** Round 2 finding 5, unchanged.
   - Steps: make every read very slow, open `services`, then `notify` for the first time.
   - Happened: at 1.5, 11 and 21 seconds the top bar said "Refreshing ×" over grey bars. "This is taking longer than usual. Cancel" did appear by 11 seconds. A first load of a packages page says "Refreshing" too.
   - Should: "Loading" when there is nothing yet to refresh.

3. **Small: going back into a list just read throws the old rows away.**
   - Steps: open `services`, `checkout-api` (214 versions). Press Escape to `services`. Make reads slow. Escape, then open `services` again; or stay on `services` and open `checkout-api` again.
   - Happened: grey bars, as if it had never been read.
   - Should: show the rows read before, with their age, and refresh behind them.

## Round 2 findings

| # | Finding | Now |
|---|---|---|
| 1 | A failure looked like "this repository is gone" | Fixed: tried with no permission, API off, 503 and expired sign-in; each showed its own page and action |
| 2 | One problem reported twice | Not fixed on repository pages, see 1 |
| 3 | ⌘K missed digests and forgot tags | Fixed |
| 4 | ⌘K did not offer the command for the selected row | Fixed |
| 5 | First load called "Refreshing" | Not fixed, see 2 |

## What works well

- The failure pages: the role and permission by name, "Enable in the console", "Sign in", and "Try again", each where it belongs.
- The version panel: one command, one green button, and the arrows walk the list without leaving it.
- ⌘K finding a digest from part of it, anywhere in the tool.

## Not checked

- The light look was judged from the photos only.
- Double click and column resizing were not tried.
- A list with very many rows (the largest here had 214).
- "Show in Finder" and console links were not pressed, on purpose.
- What the Mac clipboard holds after a copy.

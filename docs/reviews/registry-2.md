# Artifact Registry, review round 2

## TL;DR

- Much better than round 1: exporting, copying, moving through versions and the right-click menu now work, also from the keyboard.
- It does not pass yet. One score is below 4: how the app behaves when something goes wrong.
- The worst fault: if the app is reopened on a repository while Google Cloud can't be reached or says no, it claims the repository may have been deleted.
- Smaller faults: the same problem is sometimes reported twice, and search still misses some things.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Found a build, copied pull and install commands by tag and by digest (button, right-click menu, ⌘K), sorted by size, read the cleanup rules in Settings, exported a version list (88 rows with tags, full digest, bytes, time). Search is still partial (findings 3 and 4). |
| Clarity | 4 | Path bar, counts, "Copied the pull command", "This tool only reads" and the no-permission page (names the role and permission) were clear. Offline and stale pages repeat themselves (finding 2). |
| States | 3 | Loading, API off (`fresh-start-731`), no permission (`locked-analytics`), slow (`slow-archive-19`), 503 and empty (photos) are designed. A restored repository page shows the wrong state for every failure tried (finding 1). |
| Speed | 4 | Opening one image and then another while the first was still loading showed the right one. "Cancel" appears on a slow versions page. The first load is still labelled "Refreshing" (finding 5). |
| Keyboard | 4 | ⌘5, typing, Enter and arrows reach a version. ⌘F, Escape and ⌘E work. Tab reaches By tag / By digest, arrows and Space pick it, Tab and Space copy, and ↓ then moves to the next version. Right arrow reaches the Settings tab. |
| Look | 4 | Photos in light and dark are aligned and calm. Live in dark: the panel takes the full width at 1000x700, zoom keeps the layout, long digests wrap inside the panel. |
| Safety | 4 | Project name, id and PRODUCTION mark stayed on screen on every production page. "Read-only" is always shown and I found no action that changes anything. Telemetry can't be judged from the screen. |

## Findings

1. **Serious: a failure looks like "this repository is gone".**
   - Steps: open `northwind-prod-4481`, Artifact Registry, `services`, `checkout-api`. Make the list of locations fail. Quit and reopen the app, so it returns to that page. Wait 12 seconds.
   - Tried with: no permission, API switched off, offline, 503 and expired sign-in.
   - Happened: every time, "This repository could not be found. It may have been deleted, or its location could not be read." with only "All repositories". No reason, permission name, enable button or Try again. Only offline also showed "no connection" in the top bar. ⌘R kept the same message (with an expired sign-in it showed the sign-in page).
   - Should: show the real failure with its usual action (sign in, enable the API, request access, try again). Say "not found" only when the lists were read and the repository is not in them.

2. **Medium: one problem is reported twice.** This is round 1 finding 10, fixed only on the repositories page.
   - Steps: go offline, then open the `web` repository.
   - Happened: a top bar "Can't reach Google Cloud … Try again", and the same title, sentence and "Try again" in the middle of the page.
   - Also: offline then ⌘R on a filled packages page gives the top bar plus "Version counts and sizes could not be read. Check your internet connection…". An expired session gives two bars in the same way. The photo of the stale state shows two stacked bars, each with its own "Try again".
   - Should: one message and one button.

3. **Medium: ⌘K still misses digests and forgets tags.** The rest of round 1 finding 3 is fixed.
   - Steps: with `checkout-api` open, press ⌘K and type `4ad86f` or `sha256:4ad86f`.
   - Happened: "Nothing matches", although that version is in the list.
   - Steps: after visiting `checkout-api`, go back to `services`, press ⌘K and type `v2.4`. Or open `invoice-render` and type `v2.41`.
   - Happened: "Nothing matches".
   - Should: find a digest, and keep finding tags already read in this session.

4. **Small: ⌘K does not offer the command for the selected row.**
   - Steps: `libs-npm`, `@northwind/money`, select 1.12.0 without opening it, press ⌘K, type `install`.
   - Happened: "Nothing matches". The right-click menu on that row does offer "Copy install command", and ⌘K offers it once the panel is open.
   - Should: offer it for the selected row.

5. **Small: a first load is still called "Refreshing".** This is what remains of round 1 finding 8.
   - Steps: make the versions of an image answer very slowly, then open it.
   - Happened: after 9 seconds there were grey bars and "Refreshing ×" in the top bar, with no other message. By 20 seconds "This is taking longer than usual. Cancel" had appeared.
   - Should: call a first load "Loading".

## Round 1 findings

| # | Finding | Now |
|---|---|---|
| 1 | ⌘E did not export | Fixed |
| 2 | ⌘K "export" left the tool | Fixed |
| 3 | ⌘K did not find images, packages, tags, "pull" | Mostly fixed, see 3 and 4 |
| 4 | Copy gave no feedback | Fixed |
| 5 | Arrows stopped after touching the panel | Fixed |
| 6 | Right-click menu lacked the copy actions | Fixed, tried by keyboard |
| 7 | "newest first" after sorting by size | Fixed |
| 8 | Slow first load called "Refreshing" | Mostly fixed, see 5 |
| 9 | "Refreshing" stayed after leaving | Fixed |
| 10 | Offline said everything twice | Partly fixed, see 2 |
| 11 | Go version without "v" | Fixed |

## What works well

- The version panel: the command, one green button, and the arrows walk the list while keeping "By digest".
- The no-permission and API-off pages.
- Long image names and digests are cut or wrapped sensibly, also in the small window.

## Not checked

- The light look was judged from the photos only. The live runs were in dark.
- Column resizing and the empty project `empty-sandbox` were not tried live.
- "Show in Finder" and console links were not pressed, on purpose.

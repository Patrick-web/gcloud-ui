# Foundation, review round 2

## TL;DR

- Much better than round 1: 13 of the 16 old findings are fixed and 3 are partly fixed. All five serious ones are gone.
- It does not pass yet. Two of the seven scores are 3: Safety and States.
- The new serious problem: when the app suggests marking a project as production, pressing Enter twice marks it and also switches editing on in it, with no button highlighted for the second press.
- Editing can also be switched on while signed out, where nothing on screen shows that it is on.
- Signing in still has weak spots: one Sign in button shows no reaction, and a login check that hangs has no way out. Fix findings 1 to 4 first.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Cmd+P, a few letters and Enter gave the new project's answer in about 0.2 seconds with the stand-in cloud. Cmd+P then Enter goes back to the previous project. Favourites work with mouse and keyboard, typed ids open, and the project and text size came back after a restart. With a favourite set, the quick way back is lost (6). Resource search is open and known (F026). |
| Clarity | 4 | The project name, production word and editing state stay visible at 1000x700 and at large sizes. The switcher and the palette both mark production, and unmarked projects that look like production get a suggestion. Long names lose the part that tells them apart (8), and a few messages are off (9). |
| States | 3 | Failed refresh, slow load, cancelled load, quota, offline, no permission, API off, empty, failed project list and waiting for the browser each have a clear view. But Sign in on an expired page shows no reaction (3), a hanging login check has no way out (4), and the palette offers a sign-in that cannot work without gcloud (5). |
| Speed | 4 | Layers open at once, old data stays during a refresh, and a running refresh is shown with Cancel. After a few seconds a slow first load says so and offers Cancel. Quick switching with a slow project in between ended on the right project. Large lists could not be judged in the shell. |
| Keyboard | 4 | Every ranked job can be done without the mouse. Nine shortcuts pressed during the editing question no longer steal the focus. Gaps: the focus is lost once (1), and the palette lacks several actions (5). |
| Look | 4 | One calm system, good in light and dark. The title bar now adapts: the id goes first, then the name shortens and search becomes an icon. Dialogs, palette and settings still fit at 150% in a 1000x700 window. |
| Safety | 3 | Read-only by default, a question that starts on Cancel, a question before the production mark goes, editing off after that and after a restart, and no login token in the saved settings file. But two presses of Enter switch editing on in a project just marked as production (1), and editing can be switched on where its state is not shown (2). |

Not judged, because no tool can change anything yet: previews of changes, typing a name to delete, and secret values. The window size is saved, but the driver sets its own size at start, so its return could not be seen. The clipboard and links that open the browser were not tried. The stand-in cloud gives most projects the same three instances, so data shown under the wrong project could not have been noticed; quick switching was judged by the project name and the final state only.

## Findings of round 1

| Round 1 | Status | What I saw |
|---|---|---|
| 1. Enter removes the production mark | Fixed | Searching `production` lists projects first. Removing asks, names the project, starts on Cancel, and switches editing off. |
| 2. A failed refresh says nothing | Fixed | 403, 502, 503 and quota all show a bar with the reason, "Showing what was loaded before" and Try again. |
| 3. Palette hides a failed or loading project list | Fixed | It says that the list did not load, with Try again, or that projects are still loading. Results appear by themselves later. |
| 4. Title bar loses its safety signs | Fixed | At 1000x700 and at 125%, 150% and the largest size I reached, the production word, editing state and menu stayed visible. |
| 5. Cmd+P takes the keyboard away | Fixed | All nine shortcuts I tried (Cmd+P, K, comma, slash, R, 1, 0, = and Shift+E) left the focus on Cancel. Escape and Tab still worked. |
| 6. Palette does not show production | Fixed | Same red label as in the switcher. |
| 7. A running refresh is invisible | Fixed | "Refreshing" with Cancel in the status bar. |
| 8. Waiting for the browser not explained | Fixed | "Waiting for your browser", Cancel, and Open the browser again. Cancel works. A different sign-in screen still has the problem, see 3 below. |
| 9. Slow first load has no words | Fixed | "This is taking longer than usual" with Cancel, then "Loading was cancelled" with Load again. |
| 10. Signed out, the palette offers a dead action | Partly | Fixed when signed out. When gcloud is not installed it now offers a sign-in that does nothing, see 5 below. |
| 11. Nothing suggests the production mark | Fixed | The editing question suggests it. The way it does so causes finding 1 below. |
| 12. Cmd+P selects the current project | Partly | The previous project is selected and the current one says "Open now", but only until there is a favourite, see 6 below. |
| 13. No visible favourite button | Fixed | A star on every row. |
| 14. Messages that do not fit | Partly | Quota, the first screen, the 30-character limit, the list footer and offline are fixed. "What is already loaded stays here" still appears with nothing loaded, on a project opened after the session expired. |
| 15. Name missing until the list arrives | Fixed | The last known names show in the title bar and recents with a failed list. |
| 16. Details in the menu and lists | Fixed | The menu says "Mark as production", Escape is described correctly and drawn as "esc", and ids in the switcher are cut in the middle. The title bar still cuts at the end, see 8 below. |

## Findings

1. **Serious: pressing Enter twice marks a project as production and switches editing on in it.**
   - Steps: open `northwind-prod-4481`, not marked. Press Cmd+Shift+E, Enter, Enter. Same with `beacon-services-prod`, and when "Mark as production" is clicked with the mouse and Enter is pressed once after it.
   - Happened: the first Enter pressed "Mark as production", which has the focus when the question opens. The question changed to the production wording, but no button had the focus. The second Enter switched editing on. It happened every time.
   - Should: after marking, put the focus on Cancel. Enter must never confirm this question unless "Switch editing on" itself has the focus.

2. **Medium: editing can be switched on while signed out, and nothing shows it.**
   - Steps: signed out, with `northwind-prod-4481` marked as production. Press Cmd+Shift+E, Tab, Enter. Then sign in.
   - Happened: the question opened over the sign-in page and accepted the answer. The title bar has no editing state on that page, so nothing changed on screen. After signing in, the production project opened with "Editing on". The same happens after a start with an expired session.
   - Should: ignore the shortcut until a project is really open, as Cmd+P already does there.

3. **Medium: Sign in shows no reaction in a project with nothing loaded.**
   - Steps: let the session expire while working, open another project with Cmd+P, press Sign in, and do not finish the login (`!slowlogin 600`).
   - Happened: the page stayed exactly the same, with the same Sign in button, no word about the browser and no Cancel. The login was running: the first project's bar said "Waiting for the browser… Cancel". When a short login finished, the page did load by itself. A sign-in started in one project is also not shown in the other.
   - Should: show the same waiting state everywhere, with Cancel, because there is only one login.

4. **Medium: a login check that hangs has no way out.**
   - Steps: `!login slow`, start the app, wait.
   - Happened: a spinner with "Checking your Google Cloud login" in an otherwise empty window for about a minute. No extra words came, no Cancel or Check again, and the project button was disabled. Cmd+R after 5 seconds brought nothing visible.
   - Should: after a few seconds say that gcloud is slow to answer and offer Check again, as the slow first load now does.

5. **Medium: the palette misses actions, and offers one that cannot work.**
   - Steps: (a) let the session expire while working, press Cmd+K. (b) Start without gcloud, press Cmd+K, Enter. (c) Type `dark`, `larger`, `favourite`, `copy` or `cancel`.
   - Happened: (a) no Sign in, although it is the one thing needed. (b) "Sign in with your browser" is the first, selected action; Enter closed the palette and nothing changed. (c) "Nothing matches. Try fewer letters."
   - Should: offer Sign in whenever the session has expired, leave it out without gcloud, and include appearance, size, favourite, copy the project id and cancel. The brief asks for every action in Cmd+K.

6. **Small: one favourite takes away the quick way back.** Star Atlas Services Development, work in Northwind Staging after Atlas Services Production, press Cmd+P. The favourite is selected, not the previous project, so Cmd+P then Enter goes somewhere else than before. The previous project should always be selected first.

7. **Small: marking a project as production leaves editing on.** Switch editing on in an unmarked project, then choose "Mark as production" in the menu. The bar turns red and "Editing on" stays, so the stronger production question is never asked. Switch editing off, or ask again.

8. **Small: the title bar cuts long names where they differ.** With `harbour-booking-widget-integration-eu-w1` at 1000x700 the id reads "harbour-booking-widget-integr…". At 150% the id is gone and the name reads "Harbour Booking Widget…". Two regional copies would look the same. Cut in the middle, as the switcher does, and keep the end of the id.

9. **Small: messages.**
   - The expired page shows raw gcloud text: "(gcloud.auth.print-access-token) There was a problem refreshing your current auth tokens".
   - The status bar keeps showing the account as normal while the session is expired or the network is gone. The tool document promises the connection state there.
   - The bar after a failed refresh does not say how old the data is. After a 403 it does not name the permission either, although the full page does.
   - Typing `Bad Id` says "type a full project id", not that capitals and spaces are not allowed.

10. **Small: "Not in the list" gets in the way.** Typing `northwind` in the switcher finds three projects and also offers "Open northwind". A typing mistake such as `atlass-services-prod` leaves only that offer, so Enter opens it and it stays under Recent, with no way to remove it that I could find. Offer it only when nothing matches, and keep a project out of Recent until it has loaded.

11. **Small: names for screen readers.** Every star in the switcher is called "Add to favourites" without its project, and the "Keep query history" switch has no name.

## What works well

- The title bar under pressure: the signs that matter for safety are now the last thing to go.
- The question before removing the production mark: it says what you lose, starts on Cancel and switches editing off.
- A failed or slow answer never replaces what was already on screen, and each one offers the next step.
- Slow loading, cancelling and loading again read as one clear story.
- The switcher: last known names, production labels, "Open now", stars, words in any order, and typed ids when the list fails.
- The first screen without a project puts the cursor in the search, so a new user can start typing.

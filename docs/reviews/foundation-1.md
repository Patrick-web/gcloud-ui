# Foundation, review round 1

## TL;DR

- The shell is calm, quick to move around in, and explains most problems well. It does not pass yet: only one of the seven scores reaches 4.
- The production warning is too easy to lose. One Enter in the search box removes it without a question, and a long project name in a small window pushes it off the screen.
- Some failures are hidden. A refresh that fails usually shows nothing at all, and the search box says "Nothing matches" when the project list did not load.
- The keyboard can get stuck behind the question about switching editing on, and then only the mouse helps.
- Fix findings 1 to 5 first. The rest is polish or smaller gaps.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Reached a named project with Cmd+P, a few letters and Enter; the new project's data was there when I looked half a second later. Favourites, recents, typed ids and the last project after a restart all work. Cmd+P then Enter stays where you are instead of going to the previous project (12). Resource search is open and known (F026). |
| Clarity | 3 | Name and id sit in the title bar, and production colours the whole bar and adds the word. But the palette leaves out the production mark (6), sign-in says "Checking" while it waits for the browser (8), and nothing suggests marking a project called "Northwind Production" (11). |
| States | 3 | Setup, signed out, expired, offline, no permission, API off, quota, empty and no project each have their own view. But a refresh failing with 403, 502 or 503 shows nothing (2), and the palette shows a failed or loading project list as "Nothing matches" (3). |
| Speed | 3 | Layers open at once, data stays during a refresh, and four quick project switches ended on the right one with no stale data. But a slow refresh gives no sign that it is running (7), and a slow first load shows only grey bars, with no words or Cancel (9). Large lists could not be judged in the shell. |
| Keyboard | 3 | Shortcuts, arrows, Tab order and focus rings work, and the editing question starts on Cancel. But Cmd+P during that question takes the keyboard away for good (5). |
| Look | 3 | One consistent system, good in light and dark, with readable type. The title bar does not adapt: at 1000x700 a long name pushes the menu out of the window, and so does 150% zoom with an ordinary name (4). |
| Safety | 2 | Read-only by default, a question that names the project, and editing off again after a restart all held. But one Enter removes the production mark while editing stays on (1), and the production word and editing state can both be off screen (4). |

Not judged, because no tool can change anything yet: previews of changes, typing a name to delete, and secret values. Window size after a restart, the clipboard and links that open the browser were not checked either.

## Findings

1. **Serious: one Enter removes the production mark, with no question, while editing stays on.**
   - Steps: open `northwind-prod-4481` marked as production and switch editing on. Press Cmd+K, type `production`, press Enter.
   - Happened: "Remove the production mark" was the first, selected result, above every project with Production in its name. The red bar and the word disappeared at once and "Editing on" stayed.
   - Should: ask first and name the project, switch editing off when the mark goes, and never select this action first for a search that also matches projects.

2. **Serious: a refresh that fails says nothing.**
   - Steps: open `northwind-prod-4481` and wait for the list. `!fault spanner forbidden`, Cmd+R, wait 9 seconds. Repeat with `unavailable` and `bad_gateway`.
   - Happened: the old list stayed with no message, mark or time in all three cases. Only an expired session and a lost connection show a bar.
   - Should: keep the old data and say beside it that the refresh failed, why, and offer Try again. F029 promises this. The list is a placeholder, but the shell should give every tool a place for this message.

3. **Serious: the palette shows a failed or loading project list as "Nothing matches".**
   - Steps: `!fault projects:search forbidden`, `!restart`, Cmd+K, type `atlas`. Also with `!fault projects:search slow=6000`, typing `ember` straight away.
   - Happened: both times "Nothing matches. Try fewer letters.", although both projects exist. The project switcher handles both cases correctly.
   - Should: say that projects are loading or did not load, with Try again. The brief lists a failure that looks like "nothing here" as a mistake not to repeat.

4. **Serious: the title bar loses its safety signs when space is short.**
   - Steps: open `harbour-booking-widget-integration-eu-w1`, mark it as production, resize to 1000x700. Then press Cmd+= five times, and five more.
   - Happened: at 100% the search button was cut and the "..." menu was outside the window. After five presses the word PRODUCTION was cut in half and the editing button was gone. After ten, the word was gone too and only the bar's colour was left. With the ordinary name "Northwind Production" at 150%, the menu is also out of reach.
   - Should: shorten the project name first, then reduce search to an icon. The production word, the editing state and the menu must always stay visible.

5. **Serious: Cmd+P during the editing question takes the keyboard away.**
   - Steps: Cmd+Shift+E, then Cmd+P, then Escape, Enter or Tab.
   - Happened: the question stayed, no button had focus, and none of those keys did anything. Clicking outside did not close it either; only clicking a button did. It happened every time. Cmd+K, Cmd+comma, Cmd+/ and Cmd+R on their own did not cause it.
   - Should: ignore Cmd+P while a question is open and leave the focus on Cancel.

6. **Medium: the palette does not show which projects are production.**
   - Steps: mark `northwind-prod-4481` as production, Cmd+K, type `production`.
   - Happened: it was listed like every other project. The switcher shows a red PRODUCTION label on the same project.
   - Should: show the same label in both places.

7. **Medium: a running refresh is invisible.**
   - Steps: `!fault spanner slow=5000`, Cmd+R, look after one second.
   - Happened: nothing on screen changed, in the tool or the status bar, so it looks as if the shortcut did nothing.
   - Should: show a quiet sign of work in the shell while old data stays.

8. **Medium: waiting for the browser sign-in is not explained and offers no way back.**
   - Steps: signed out, press "Sign in with your browser", and do not finish the login (`FAKE_GCLOUD_LOGIN_SECONDS=60`).
   - Happened: a spinner with "Checking your Google Cloud login" and no button. Someone who closed the browser tab sees no way out. Cmd+R does bring the page back, but nothing says so.
   - Should: "Finish signing in in your browser", with Cancel, and Open the browser again.

9. **Medium: a slow first load has no words and no Cancel.**
   - Steps: open `slow-archive-19` with `!fault spanner slow=2500`, wait 5 seconds.
   - Happened: the same grey bars after 5 seconds as at the start.
   - Should: after a few seconds, say that it is taking long and offer Cancel.

10. **Medium: signed out, the palette offers an action that does nothing.**
    - Steps: signed out, Cmd+K, type `switch project`, Enter.
    - Happened: the palette closed and nothing opened. Sign in, the one useful action there, is not in the unfiltered list.
    - Should: leave out what cannot work, and offer Sign in and Check again.

11. **Medium: a project that is clearly production looks like any other until someone marks it.**
    - Steps: open "Northwind Production" for the first time and press Cmd+Shift+E.
    - Happened: no label, no suggestion, and the ordinary blue editing question.
    - Should: when a name or id contains "prod", suggest the mark, at the latest in the editing question.

12. **Small: Cmd+P selects the project you are already in.** With no favourites, Cmd+P then Enter does nothing. The previous project should be selected, and the current one marked as current.

13. **Small: there is no visible way to set a favourite with the mouse.** Hovering or right-clicking a row in the switcher shows no star or menu, only the Cmd+D hint.

14. **Small: some messages do not fit the situation.**
    - Quota says "Try again in 0 seconds".
    - A fresh start with an expired login says "What is already loaded stays here", with nothing loaded.
    - A project list that failed on the first screen also says "No project matches" before anything is typed.
    - Typing a 33-character id says "type a full project id" without saying what is wrong with it.
    - "Enter to open" stays under a list with nothing to open.
    - Offline with no data shows the message and Try again twice, plus "Connection refused (os error 61)".

15. **Small: the project's name is missing until the project list arrives.** After a restart with a slow or failed list, the title bar and recents show ids only. The last known name should be remembered.

16. **Small: details in the menu and the lists.**
    - "Production project" without a tick in the "..." menu reads like a label, not something to switch on.
    - With text in the project search, the first Escape only clears it, while the shortcut list says Escape closes the top layer.
    - Escape is drawn as a symbol that few people will recognise; "esc" is clearer.
    - Long ids are cut at the end, which is where the region that tells them apart sits.

Test tool, not the app: one of my runs stopped answering at start-up and I ended it. The app was idle, and it did not happen again.

## What works well

- The production treatment, when there is room: the whole bar changes colour and the word is there, in light and dark.
- The editing question names the project, starts on Cancel and is worded more strongly for production. Editing belongs to one project and is off after a restart.
- Missing permission and switched-off API name exactly what is missing and where, with the right next step.
- Expired sessions and lost connections keep the data on screen and offer the way back in one bar.
- The switcher finds a project by parts of its name in any order ("atlas prod") and still takes a typed id when the list fails.
- Quick switching between projects never showed one project's data under another's name.

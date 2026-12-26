# Foundation, review round 4

## TL;DR

- The new look is calm and clear, and getting to a project, database, table or bucket is very quick. I found no serious problem.
- It does not pass yet: Keyboard scores 3. The list of shortcuts cannot be scrolled without a mouse, so its general part is out of reach.
- In Cmd+K, the selected line can also slide out of sight when results arrive late. Fix these two first.
- I could not get around any of the safety rules I tried. The two medium findings about them in round 3 are fixed.
- Two weak spots for clarity: with large text in a small window the database name disappears, and after a failed refresh the list contradicts itself.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Cmd+P, "atlas prod", Enter opened the project, and its databases were there within a tenth of a second with the stand-in cloud. Cmd+P then Enter went back to the previous project. Cmd+K opened a database, a table and a bucket by name. After a restart the project, database, open table and an unfinished query were back. Not 5: before a database was open, a search for "orders" found the database but not the table Orders in it. |
| Clarity | 4 | The path at the top always shows the project, the red bar and the word PRODUCTION, also at 150% in 1000x700. Unmarked projects that look like production get a suggestion. The database name is lost when space is short (3), and Settings has no visible way out (5). |
| States | 4 | I caused signed out, no gcloud, slow gcloud, waiting for the browser, expired, offline, quota, late and slow lists, and a project without buckets. Photos also show no permission and API off. Each says what to do. The query text stayed through an expired session and a new login. A failed refresh gives mixed messages (4). |
| Speed | 4 | Layers open at once. Moving quickly through a slow project ended on the right one with its own data, and nothing changed when the late answer came. A refresh keeps the data and shows Cancel. Very large lists were not judged here. |
| Keyboard | 3 | All ranked jobs work with keys only, and the focus ring is clear. But the shortcut list cannot be scrolled by keyboard at any size I tried (1), and Cmd+K can hide its selected line (2). |
| Look | 4 | One quiet system with real hierarchy, good in light, dark and all four accents. Settings, questions and lists fit at 150% in 1000x700. Small unevenness remains (8). |
| Safety | 5 | Read-only at the start, after a restart and in every other project. Cmd+Shift+E with Enter in one command no longer switches editing on. Six other shortcuts did not disturb the question. Deleting in production needs the file name typed, and a wrong name kept Delete off. Signed out or expired, editing cannot be switched on. The settings file is readable only by its owner; I found no login token and no query results in it. |

Not judged: secret values (no tool has them yet), the window size after a restart (the driver sets its own), the clipboard's content, and links that open the browser. I did not look for log files.

## Findings of round 3

| Round 3 | Status | What I saw |
|---|---|---|
| 1. Enter together with the editing shortcut | Fixed | `key cmd-shift-e enter` left the question open, with Cancel focused and the project Read-only. |
| 2. Cmd+1 walks past the sign-in page | Fixed | Cmd+1 did nothing when signed out, during a slow check and without gcloud. The Read-only button did nothing after the session expired, like its shortcut. |
| 3. Selected line out of sight at 150% | Partly | Correct once everything has loaded. It still happens when results arrive while the list is open, now at every size. See 2. |
| 4. Two places disagree about the login | Fixed where tried | Not signed in, expired, no connection and waiting for the browser each used matching words at the top. I did not repeat signing out while working. |
| 5. Project button half grey | Not repeated | The saved name was not known in my signed-out runs, so only the id showed, in grey. |

## Findings

1. **Medium: the shortcut list cannot be scrolled with the keyboard.**
   - Steps: open `northwind-prod-4481`, press Cmd+/. Then press End, Page Down and Down, also after Tab. I tried 1000x700 at 100% and at 150%.
   - Happened: the list never moved. The focus stayed on the close button. At 1000x700 only the first 17 Spanner lines can be read. The mouse wheel does scroll it.
   - What makes it worse: the part "Everywhere" (Cmd+K, Cmd+P, the tools) comes after about 40 Spanner lines, so it is out of sight at 1440x900 too. The shortcuts for the whole app are the hardest to find.
   - Should: scroll with the arrow, Page and End keys, and put "Everywhere" where it is seen first, or offer a search field.

2. **Medium: in Cmd+K the selected line slides out of sight when results arrive late.**
   - Steps: `!fault storage slow=1500`, open `northwind-prod-4481`, press Cmd+K straight away and Down 11 times. "Cloud Storage" is selected and visible. Wait until the buckets appear.
   - Happened: the buckets were put in above the selected line, the list did not follow, and no selected line was on screen. Enter would act on something unseen. One more Down selected "Switch editing on…", and Enter opened that question (it is a question, so nothing was changed). It also happened once without any added slowness, right after the start at 150%.
   - Should: keep the selected line in view when the list changes.

3. **Medium: the database name disappears from the path with large text in a small window.**
   - Steps: mark `northwind-prod-4481` as production, open the database `warehouse`, resize to 1000x700, press Cmd+= nine times. With `harbour-booking-widget-integration-eu-w1` seven times is enough.
   - Happened: after PRODUCTION only a database icon and an arrow were left. Nothing else on the page named the database. There was still free space in the bar.
   - Should: always keep a shortened name, as the project has. Someone must be able to see which database they are touching.

4. **Medium: after a failed refresh the list of databases contradicts itself.**
   - Steps: open `northwind-prod-4481`, `!fault googleapis quota`, Cmd+R, wait 8 seconds. The same when offline.
   - Happened: the bar says "Showing what was loaded just now", which is good. But under each instance it also says "The databases did not load", directly above the databases that did load. Under "Migration target" that line stands above "No databases yet". One problem gives four warnings and four times Try again.
   - Should: one message for one cause. Where old data is shown, say that it is old, not that it did not load.

5. **Small: Settings and Components have no visible way out.**
   - Steps: start signed out, open the "…" menu and choose Settings.
   - Happened: the page has no close or back button, and the rail is not there. Choosing Settings again keeps it open, and so does Cmd+1. Escape is the only way back I found, and nothing on the page says so. Signed in, a click on the Settings icon does not close it either, but choosing a tool does.
   - Should: a close button on the page.

6. **Small: on the first screen, Enter can open a project from the middle of the list.**
   - Steps: start signed in without a project, don't touch the mouse, press Enter when the list is there.
   - Happened: "Compass Services Production", the eleventh line, was selected and opened, in both runs. When I first moved the pointer to the search button, the first line was selected. So the resting pointer probably chooses the line.
   - Should: only a pointer that moves may change the selection.

7. **Small: a click on a star moves the list under the pointer.**
   - Steps: Cmd+P, click the star of "Beacon Services CI".
   - Happened: the new group on top pushed the lines down. The pointer now stood on the star of "Atlas Services Production", which also became the selected line. A second click would mark the wrong project, and Enter would open it.
   - Should: keep the order until the switcher is opened again.

8. **Small: details that differ from the design rules or from each other.**
   - Headings such as Tables, Views and Manage are in normal letters. The rules and the Components screen show capitals.
   - "Files / Access"-like choices: the Components screen shows a raised pill for `segments`, while Settings shows joined buttons for the same kind of choice.
   - A favourite star is amber, although the Settings page says that amber is kept for warnings.
   - "Gcloud not installed" at the top, "gcloud is not installed" on the page.
   - "Waiting for the browser… Cancel" is one button with two messages in it. Only "Cancel" should be the button.
   - "Copy the project id" in Cmd+K closed the list, and a moment later (0.2 seconds) nothing on screen said that it was copied.

## What works well

- The path at the top answers "where am I" at once, and every part is also a way to switch.
- Cmd+K puts the best match first: "orders" gives the table, then the database, then what belongs to it.
- Coming back after a restart: the same table or query, with editing off again.
- An expired session: the query text stays, one bar offers Sign in, and the page goes on by itself.
- The production question: strong words, Cancel first, and no key combination I tried got past it.
- One look for both tools, in four accents, with red kept for production and danger.

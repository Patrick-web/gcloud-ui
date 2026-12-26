# Foundation, review round 5

## TL;DR

- This was a small round: the eight findings of round 4, the one score below 4, and what lies next to the fixes.
- Seven of the eight are fixed. Keyboard now passes: the shortcut list scrolls and has a search field, and Cmd+K keeps its selected line in view.
- One is not fixed, and it holds the review back: with larger text in a small window, the name of the open database still disappears from the top. The name of an open bucket does too.
- Clarity therefore scores 3. Fix that first.
- Three small new things were found. None of them can change data.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Cmd+K opened the database `warehouse` and the bucket `northwind-backups-archive` by name. Cmd+P opened another project with keys only. The shortcut list is now searchable: "delete" left two lines. The table search of round 4 and very deep use were not repeated. |
| Clarity | 3 | At normal text size the path always named project, production and database. In 1000x700 with larger text, the database or bucket is only an icon, next to free space (1). This was reported in round 4, and which database you are touching is the core of this row. Settings and Components now have a close button. |
| States | 4 | Quota and a server problem after Cmd+R each gave one bar, "Showing what was loaded just now", one Try again, and the old list without contradictions. Not signed in, gcloud missing, waiting for the browser and a slow login check are clear, and the top bar uses the same words as the page. No permission, API off and offline were not repeated. |
| Speed | 4 | Lists and layers were there at the next picture. Cmd+K was usable while the buckets were still loading and said so. Old data stayed during a failed refresh. Very large lists were not judged. |
| Keyboard | 4 | Page Down, End, Home and Down move the shortcut list, at 100% and with larger text. With late buckets the selected line stayed selected and in view at 1440x900 and at 150% in 1000x700. Settings closes with Tab and Enter. Not 5: key presses that arrive together can get lost (2), and Escape does not do in the shortcut list what that list says (3). |
| Look | 4 | Headings are in capitals, the choices in Settings look like those on the Components screen, and a favourite star has the accent colour. Settings and the shortcut list looked right in light and dark. |
| Safety | 5 | `key cmd-shift-e enter` left the question open and the project Read-only, both marked as production and not. In a production project Cancel has the focus, and Enter kept it Read-only. After switching editing on and restarting, it was Read-only again. Typing a name before a delete was not repeated. |

Not judged: secret values (no tool has them yet), the window size after a restart, and links that open the browser.

## Findings of round 4

| Round 4 | Status | What I saw |
|---|---|---|
| 1. Shortcut list cannot be scrolled with the keyboard | Fixed | It scrolls from the search field, which has the focus. "Everywhere" is first. |
| 2. Selected line in Cmd+K slides out of sight | Fixed | `!fault storage slow=1500`, eleven times Down one by one: "Cloud Storage" stayed selected and visible when the buckets came. The next Down went to the line below it. The same at 150% in 1000x700, with slow=2500. |
| 3. Database name disappears from the path | Not fixed | The same steps give the same result. See 1. |
| 4. Contradicting messages after a failed refresh | Fixed | One bar and one Try again, with quota and with a server problem. |
| 5. No visible way out of Settings and Components | Fixed | Both have a close button, and Settings has it when signed out too. |
| 6. Enter opens a project from the middle of the list | Fixed | In two starts "Atlas Services CI", the first line, was selected and opened. |
| 7. A star moves the list under the pointer | Fixed | The order stayed until the switcher was opened again. Clicking the star off and on hit the same project. |
| 8. Small differences | Fixed | Capitals, equal choices, star colour, "gcloud is not installed" in both places, a button with only "Cancel", and "Copied northwind-prod-4481" at the bottom right after copying. |

## Findings

1. **Medium: the database or bucket name still disappears from the path with larger text in a small window.**
   - Steps: mark `northwind-prod-4481` as production, open the database `warehouse`, resize to 1000x700, press Cmd+= six times or more. With five times the name is still there.
   - Happened: after PRODUCTION come only a database icon and an arrow, with free space to their right. With nothing open in the database, nothing else on the page names it. The same with `orders` in `harbour-booking-widget-integration-eu-w1`, and with the bucket `northwind-backups-archive` at nine times.
   - At 1440x900 with the same text size the name `orders` was there.
   - Should: always keep a name there, shortened if needed, as the project has.

2. **Small: arrow presses that arrive together get lost in Cmd+K and Cmd+P.**
   - Steps: open `northwind-prod-4481`, Cmd+K, then `key down down down` as one command.
   - Happened: the second line, "warehouse", was selected instead of the fourth, "scratch". Waiting and then Enter opened `warehouse`, so what is shown and what opens agree. But `key down down down enter` as one command opened `scratch`. In Cmd+P three presses also moved one line. After eleven presses the list had scrolled, but the selection was on the second line.
   - The driver sends these faster than a person types. Sent one by one, every press counted. I could not test a held key or a busy Mac, where presses may also come together.
   - Should: count every press.

3. **Small: Escape in the shortcut list does not do what the list says.**
   - Steps: Cmd+/, type "delete", press Escape once.
   - Happened: the whole list closed. Its own line says "Clear the search, then close the top layer", and Cmd+K does exactly that.
   - Should: the first Escape clears the search, as in Cmd+K.

4. **Small: the editing question does not start on Cancel when a project only looks like production.**
   - Steps: open `northwind-prod-4481` without marking it, press Cmd+Shift+E.
   - Happened: "Mark as production" has the focus, and Enter marks the project. This is the safe direction and editing stays off, but Enter changes a setting where every other question I saw does nothing.
   - Should: focus Cancel, or keep this on purpose and write it down.

## What works well

- The shortcut list went from the weakest part to a good one: general shortcuts first, search ready to type in, and a clear line when nothing matches.
- One failure now gives one message, and the old data stays readable.
- The star keeps its place under the pointer.
- No key combination I tried switched editing on by accident.

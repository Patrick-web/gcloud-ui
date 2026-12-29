# Logs: independent review, round 4

## TL;DR

- The Logs screen does not pass yet: 4 of 7 marks are good enough, and three (being clear, using the keyboard, looks) are not.
- The worst faults of round 3 are fixed: a pasted error with a colon or an apostrophe now searches, and an open entry can be worked with the keyboard.
- Some pasted error messages are still refused, or quietly searched as something else and reported as "no lines".
- After clicking a time or severity button, the keyboard shortcuts stop working.
- This was the last of the 4 rounds, so whatever is not fixed should be written down as open.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | The five jobs can be done: source menu by keyboard, search, Around it, show only or hide a value, live, export. |
| Clarity | 3 | Pasted messages are refused or silently misread (findings 1 and 2). |
| States | 4 | A slow wider read is hatched with "still reading" and Stop. Failures, permission, expired session, partial and stopped export are clear. |
| Speed | 4 | Lists of 1,000 to 2,400 lines answered at once, and old lines stay during a slow read. I did not try 100,000 lines. |
| Keyboard | 3 | The open entry and the row menu now work by keyboard, but shortcuts die after a toolbar button is used (finding 3). |
| Look | 3 | Wrapped text is cut off under the panel, wrap makes every row tall, and zoom hides the list (findings 4 to 6). |
| Safety | 4 | Project, production mark and Read-only are always on screen. An export that is not complete says so, also in the file name. |

## Findings

1. **Medium: some pasted error messages are refused.** Steps: paste `Error: ENOENT: no such file or directory, open '/tmp/x'` or `GET /cart: 500 <nil>` into the search and press Enter. Happened: "The search can't be read" at `,` or at `<`, and nothing is offered. Should: search the pasted text as words, or offer "Search for this text" in one click.

2. **Medium: a pasted message with `=` is silently searched as fields.** Steps: paste `rpc error: code = DeadlineExceeded desc = context deadline exceeded` and press Enter. Happened: it became the fields `code=DeadlineExceeded` and `desc=context`, then "No lines ... Every line of this time was looked at, and none matches the search". Should: keep it as text, or say that it was read as fields that no line has and offer to search the text.

3. **Medium: shortcuts stop working after a toolbar button.** Steps: open Logs, click "15 min" (or "Errors+"), press `E`, then `Esc` and `E`, then `↓` and `Enter`. Happened: nothing at all; the button keeps the focus ring. `⌘F` still works. Should: these keys keep working, or `Esc` returns focus to the list.

4. **Medium: wrapped text is cut off under the open panel** (open since round 3). Steps: View, "Wrap long lines", size 1000x700, `E`, `↓`, `Enter`. Happened: the Message column runs under the panel and shows "provider did not" with half a letter; the rest cannot be read. Should: wrap to the width that is visible.

5. **Medium: wrap makes every row tall** (open since round 3). Steps: View, "Wrap long lines" at 1440x900 with all lines. Happened: one-line rows such as `GET 200 /cart 152 ms` are more than twice as high, so under half as many lines fit. Should: only a row that needs more than one line grows.

6. **Medium: zoom in a small window hides the list** (open since round 3). Steps: size 1000x700, open an entry, press `⌘=` three times. Happened: only the search bar and the panel remain; the list, the time buttons and the chart are gone. Should: the list stays usable, or the panel is clearly a full view with a named way back.

7. **Small: View, "Filters" does nothing in a small window with an entry open** (open since round 3). Steps: size 1000x700, open an entry, View, "Filters". Happened: the screen does not change and no message appears. Should: show the filters, or close the panel, or say why not.

8. **Small: the message about a bad search contradicts the screen.** Steps: with a search that found no lines, type `couldn't connect to 'db': (timeout) -retry` and press Enter. Happened: "The lines are from the search before it" while no lines are shown, under "This search can't be read". Should: leave out the sentence about older lines when there are none.

9. **Small: focus leaves the open entry and can be hard to see.** Steps: open an entry, Tab to the Message field, use its "…" menu, press `↓`, then `Tab`. Happened: after `↓` the row has only a faint background and no focus ring, and `Tab` jumps to the project switcher in the header. Should: the ring stays visible and Tab stays in the entry until it is closed.

10. **Small: opening Logs puts the focus in the search box.** Steps: press `⌘4`, then `E`. Happened: "e" is typed and suggestions open; `Esc` is needed first. Should: either the list has focus, or this is made clear.

11. **Small: the severity counts read as totals but are not.** Steps: click "Errors+". Happened: the buttons read "All 36, Info+ 36, Warnings+ 36, Errors+ 36", although "All" holds far more. Should: keep the counts without the severity filter, or hide the counts that cannot be known.

12. **Small: in "Around it" at 1000x700 the chosen line sits on the bottom edge** (seen in the photo `panel-around-dark-1000.png`). Should: the chosen line is in the middle, with lines before and after it.

13. **Small: ⌘K lists other tools before Logs actions.** Steps: on Logs press `⌘K` and type nothing. Happened: "Go to database, bucket, account, role, project" come before the Logs actions. Should: actions of the current screen come first.

## What works well

- Pasting `DeadlineExceeded: the payment provider did not answer in 10 s` finds the 36 lines and marks the words.
- Inside an open entry, a value can be shown only, hidden, added as a column or copied without the mouse.
- Text typed but never searched is now thrown away with `Esc`.
- The slow read of a wider time is honest about what has not been read yet.
- The export dialog says how many lines it will write and whether that is everything.

# Logs, independent review, round 3

## TL;DR

- Reading logs is quick and pleasant, and failures mostly say plainly what happened.
- Searching for an ordinary error message can go wrong: one with a colon finds nothing, and one with an apostrophe is refused.
- The values of an open line still can't be used without a mouse.
- Wrapped lines waste space, and a slow read can look as if nothing was logged.
- Not ready yet: four scores are below 4.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 3 | Filtered, searched, opened lines, followed a request, went live, exported 2,425 lines. Searching a pasted message fails (findings 1 and 2). |
| Clarity | 3 | Labels, chips and the production badge are clear. A misread search is reported as "none matches" with no hint. |
| States | 3 | Forbidden, switched off, slow first read, empty and stopped export are good. A slow read of a wider time leaves a blank, unmarked chart. |
| Speed | 4 | Lists, sorting and the panel reacted at once; skeletons and Stop or Cancel during slow reads. |
| Keyboard | 3 | List, search, Cmd+K, source menu and export work. Field actions can't be reached; the row menu can get stuck. |
| Look | 3 | Clean in light and dark. Wrap mode and the 1000x700 window are weak. |
| Safety | 4 | Read-only; the copied gcloud command was quoted safely with `$()`, backticks and an apostrophe; a partial export is named as such. |

## Findings

1. **Serious. A pasted error message with a colon finds nothing.** Open Logs, type `DeadlineExceeded: the payment provider did not answer in 10 s`, press Enter. It says "No lines in the last hour … none matches the search", although 36 lines contain that exact text (the same search without the first word finds them). The copied gcloud command shows it was read as `DeadlineExceeded:the AND payment AND …`, a field that does not exist. It should search the text, or say that `DeadlineExceeded` was read as a field and offer the text search.
2. **Serious. An apostrophe breaks a plain search.** Type `it's here` (no quotation marks), press Enter. It says `The search can't be read at "'s": A quote is opened here and never closed`, and Live greys out. Messages such as "couldn't connect" can't be searched as typed. An apostrophe inside a word should be ordinary text.
3. **Serious. The values of an open line can't be used with the keyboard.** Escape, Down, Enter, then Tab repeatedly. Focus goes through the buttons, the tabs and the Message block, then leaves for the side bar. Show only, Hide, Add as column and Copy for Severity, Source and the other fields are never reached, and Cmd+K offers none of them. Each field should be reachable and have its menu on a key.
4. **Medium. A slow read of a wider time looks like silence.** With reads made slow, click "6 hours" and wait about 4 seconds. The chart is empty from 07:27 to 13:03, with no hatching and no "Not read yet". The footer does say "still reading". Unread time should be hatched at once, as it is after a failure.
5. **Medium. The row menu can get stuck.** Down, Shift+F10, Tab. Focus moves to the project switcher behind the menu, the menu stays open, and Escape does not close it; only a mouse click did. Tab should stay in the menu and Escape should always close it.
6. **Medium. "Wrap long lines" makes every row tall.** Turn it on at 1440x900: one-line rows are about 76 px and only 8 fit. A row should be as tall as its own text.
7. **Medium. Wrap with the panel open is unreadable at 1000x700.** The Message column is about 120 px, the text stops mid-sentence after three lines and the stack lines are lost behind "+1 line". Give the message more width, for example by hiding other columns while the panel is open.
8. **Small. Text left in the search field is applied later.** Type `payment`, don't press Enter, press Escape, then E. The list was unfiltered, but now the search is "Errors and worse" plus `payment`. Escape should restore the field, or the text should apply at once.
9. **Small. "Around it" is still tight.** At 1440 the time gaps (`+5.9 s`, `+116 ms`) sit under the scroll bar. At 1000x700 the chosen line is at the very bottom edge instead of the middle.
10. **Small. View > Filters does nothing visible at 1000x700 with a line open.** It shows a check mark but no filters appear and nothing says why.
11. **Small. Zoom in a small window hides the list.** At 1000x700 with a line open, press Cmd+= three times: the panel replaces the list and most toolbar rows.
12. **Small. A bad search changes the wording around the kept lines.** With no lines before it, the screen says "Nothing was read yet" while the banner says the lines are from the search before. With lines before it, "36 lines in the last hour" becomes "At least 36 lines".
13. **Small. An expired session warns twice.** A top banner with Sign in and a second bar "The log could not be read again" appear together. One would do.
14. **Small. The key list is misleading for Logs.** It says Escape clears "the filter of a list", but on Logs Escape never clears the search.

## What works well

- Severity and time buttons, source chips and Cmd+K actions are fast and obvious.
- Live keeps the list still and offers "new lines" instead of jumping.
- Forbidden and switched-off states name the permission and offer Try again.
- Export says how many lines, how long it takes, and whether the file is complete.
- UTC changes the list, chart and panel together.

## Not checked

- Dragging on the chart was judged from the existing photos only.
- Nothing outside the app was opened, including console links and "Show in Finder".

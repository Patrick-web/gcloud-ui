# Review of IAM, round 4

## TL;DR

- It does not pass yet, because of one problem. Six of the seven scores are 4 or higher.
- All five findings of round 3 are fixed in the exact cases described there. A refresh, a longer time and an emptied search now keep every change that was known.
- What is left: when Google can't read a log and you search or pick a kind on Changes, the changes that were on screen a moment ago go away. In one case the page then says "Nothing yet in the last 7 days", although the break-in was on screen just before.
- Two small things: the page of an account forgets a role that the Access page had just shown, and one keyboard shortcut does nothing in a small window.
- Next: fix finding 1. The other two are small.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Followed `quiet.fox.8841`, `203.0.113.77` and `ci-deployer` in `northwind-prod-4481` through Access, Service accounts, Changes and the page of the account: new Owner from outside, a new account with a key, a failed try on the organisation, the whole log entry. The Access panel now says that a key was found in public. The page of an account covers 48 projects and names those it could not read. |
| Clarity | 4 | One bar names what is missing or old, since when, and the permission. "Not known" and "No recorded use" are kept apart: the panel of `100000-compute` says "Google's answer does not name it". Counts during a search are now right. "Nothing yet in the last 7 days" beside an error is not (finding 1). |
| States | 3 | First loads without permission, with an API switched off, with a limit on requests or with no organisation were honest, and failed refreshes kept roles, accounts, keys and changes. But narrowing Changes while a log fails removes changes that were already known (finding 1), and the page of an account drops a known role (finding 2). |
| Speed | 5 | With 5,004 roles the result of a search was there at my first look, 150 ms after typing, and so was the change to "By account". A quick change between two projects with slow answers ended with the right 26 roles. A slow log search names the logs it is still reading. |
| Keyboard | 4 | Search, arrows, panel, account page, back, refresh, export and the palette worked without the mouse, with a clear ring. The row menu does not open beside an open panel in a small window (finding 3). |
| Look | 4 | Calm and aligned in dark at 1440x900 and in light and dark at 1000x700. Opening the panel no longer moves the table at 1440x900. The warning on the page of an account grows to four lines when much fails, and repeats "Google Cloud had a problem". |
| Safety | 5 | The project, the production mark and "Read-only" were on every page of the production project I opened. The commands I read name their project, are quoted, say what stops working and that the app does not run them. Exports with old or missing data say "not complete" in the file name and the message. |

## Findings

1. **Medium. Searching or picking a kind on Changes drops known changes while a log can't be read.** All in `northwind-prod-4481`, Changes, 7 days, starting with "9 changes".
   - Only the log of the project fails: `!fault projects/northwind-prod-4481 unavailable`, type `quiet.fox`. The page shows only "Google Cloud had a problem", the top right says "**Nothing yet in the last 7 days**" and the bottom right "Read just now". Five changes by that account were on screen just before. Typing `203.0.113.77` instead gives "At least 1 matching change", where 7 were known.
   - All logs fail: `!fault entries:list unavailable`, search for `quiet.fox` or press the kind "Keys". Only the error is left. Escape after a search brings all 9 back, so the app still has them.
   - The session has expired: `!fault entries:list expired`, `!login expired`, search for `203.0.113.77`. The page is empty except for "What is already loaded stays here", said twice.
   - Slow answers hide them too: with `!fault entries:list slow=4000`, a new search shows only grey lines until Google answers.

   What should happen: show the known changes that match at once, with the bar "could not be read again and are from …", as a refresh and a longer time already do. If nothing known matches, say that the search is not complete and name the log that failed. Never say "Nothing yet" beside an error. This is the same problem as round 3, finding 1, reached another way.

2. **Small. The page of an account forgets a role that Access had just read.** Steps: Access, search for `quiet`, which shows Owner on this project. `!fault getIamPolicy unavailable`, then Cmd+Enter. The page says "Roles not known" and "Not known" for `northwind-prod-4481`, with "Read just now" although no role could be read. "Person" has become "Person or group". The bar is honest about what failed, so nothing false is said about the roles. It should show the known Owner role with its time, and not say "Read just now".

3. **Small. The row menu does not open from the keyboard beside an open panel in a small window.** Steps: 1000x700, Access, search for `quiet`, Down, Enter, Shift+F10. Nothing happens. The same on Changes. At 1440x900 the menu opens. In a small window the panel covers the table, so the menu should open on the panel.

### The findings of round 3

1. Changes drops entries after a failed refresh, a change of time or an emptied search: **gone** in those three ways, also on the page of an account. The new finding 1 is a fourth way.
2. A search without a match says there were no changes: **gone**. It now says "No matching changes in the last 7 days" and "7 matching changes in the last 7 days".
3. Three bars on Service accounts: **gone**. One bar, one "Try again", with the accounts, permissions and time.
4. The panel moves the table: **gone** at 1440x900.
5. The Access panel does not mention the exposed key: **gone**. After Service accounts was read, it is the first line under "To check".

### The findings of rounds 1 and 2

What I tested again did not come back, except the loss of known changes in finding 1: missing levels, unreadable role names ("7+" with the permission), unknown last use ("0+"), exports that are not complete, the search for `100000`, moving between pages with an expired session (Access kept its 26 roles), and leaving a page that failed with Cmd+[. I did not repeat every small finding of round 1.

## What works well

- "At least", "0+" and "Not known" are used with care. No first load that failed looked like an empty project.
- "No changes in the last 7 days" says which logs were searched and offers the next longer time.
- Commands that tell you what will break before you copy them.

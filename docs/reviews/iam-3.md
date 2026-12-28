# Review of IAM, round 3

## TL;DR

- The two serious problems of round 2 are gone. Of its eight problems, seven are gone, and one is still there on one page.
- It does not pass yet. When Google can't read one of the logs again, Changes drops entries that were on screen a moment ago. In the break-in I followed, the line that shows an outsider becoming Owner disappeared that way.
- A bar does say which log is missing, and the count says "At least", so nobody is told something false. But the evidence is gone from the screen until the log can be read again.
- Two smaller things in the same area: a search that finds nothing says "No changes in the last 7 days" while there are nine, and Service accounts can stack three warnings, two with the same words.
- Next: fix findings 1 to 3. The other two are small.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Followed `203.0.113.77` and `ci-deployer` in `northwind-prod-4481` through Access, Service accounts, Changes and the page of the account: a new Owner from outside, a new account with a key, a failed try on the organisation. "Who can act as it" lists owners too. The Access panel still only points to the keys and does not say that one was found in public. |
| Clarity | 4 | Plain words, and most bars name the missing part, the permission and the time of the old data. "Not told" and "No recorded use" are kept apart and explained. The count in Changes says something untrue during a search (finding 2), and some bars don't say what failed (finding 3). |
| States | 3 | Roles, access and keys now survive a failed refresh, and an expired session no longer hides anything. First loads without permission or with an API switched off were honest. Changes still loses known entries when one log fails (finding 1), and Service accounts stacks three bars (finding 3). |
| Speed | 5 | With 5,004 roles a search was on screen at my first look, 300 ms after typing. A slow search of 400 days showed what it had so far and which logs it was still reading. A quick change between two projects with slow answers ended with the right 26 roles. |
| Keyboard | 4 | Search, arrows, panel, row menu, account page, back, refresh, export and the palette worked without the mouse. Escape closes the panel, Tab reaches the filters with a clear ring, and Cmd+[ leaves a page that failed. |
| Look | 4 | Calm and aligned in light and dark, and account names now keep their project beside an open panel. Opening the panel pushes one filter to a second line and moves the table (finding 4). |
| Safety | 5 | The project, the production mark and "Read-only" stood on every page. Each command names its project, is quoted, says what stops working and that the app does not run it. An export with old data has "not complete" in its name and in the message. |

## Findings

1. **Medium. Changes drops entries it already had when one log can't be read again.** Three ways to see it, all in `northwind-prod-4481`, Changes, 7 days, which starts with "9 changes".
   - Refresh: `!fault organizations forbidden`, Cmd+R. The count becomes "At least 8 changes", and the failed try on `northwind.example` of 25 Dec, 05:17 is gone. On the Changes tab of `ci-deployer`, 2 becomes "At least 1".
   - Range: `!fault projects/northwind-prod-4481 unavailable`, press "30 days", then "7 days" again. The count becomes "At least 1 change". "Gave Owner to quiet.fox.8841@mailbox.example" and seven others are gone.
   - Search: type `203.0.113.77`, set the same fault, empty the field. Again "At least 1 change".

   The bar says which log could not be read, but not that its entries were on screen before, and the bottom right says "Read just now". The entries that were read should stay, with "could not be read again and are from …", as Access, roles and keys already do. A plain refresh in which only the log of the project fails does keep all 9, so the behaviour also differs from case to case. This is the last place with the problem of round 1, finding 3.

2. **Medium. A search without a match says that there were no changes.** Steps: Changes, 7 days, "9 changes". Search for `priya`. The top right says "No changes in the last 7 days". The middle of the page says it correctly: "No change matches in the last 7 days". With `203.0.113.77` the top says "7 changes in the last 7 days", also without a hint that a search is on. It should say "0 of 9" or "No match", as Access does with "2 of 26 roles".

3. **Medium. Three bars on Service accounts, two with the same words, and none of those two says what failed.** Steps: open Service accounts and wait for the keys. Set `!fault policyanalyzer unavailable` and `!fault serviceAccounts/ci-deployer unavailable`, press Cmd+R. Two bars say "Google Cloud had a problem. Showing what was loaded 2 minutes ago.", a third names the keys of `ci-deployer`, and each has its own "Try again". Nothing says that the last use is what is old. The same words without a name appear on Access when only the levels above fail (`!fault getAncestry unavailable`), and two bars stand on the Keys tab of an account and in Changes. One bar that names each old part would do, as the page of an account already has for its roles.

4. **Small. Opening the panel moves the table.** Steps: Access at 1440x900, select a row, press Enter. "Deleted accounts" goes to a second line, and the header and all rows move down by one row, away from where the eye was. Closing the panel moves them back.

5. **Small. The Access panel does not name the exposed key, even when the app knows it.** Steps: open Service accounts and wait until `ci-deployer` says "On, with an exposed key". Go to Access and open its panel. "To check" says "look at its keys under Service accounts", in the same words as for an account whose keys are fine. Once the keys were read, it should say that one was found in public.

### The findings of round 2

| Round 2 | Now |
|---|---|
| 1. Failed refresh of roles lost what was known | Gone. The 9 and the names stay, and a bar says from when they are. An expired session on the access list gets a bar too. |
| 2. Expired session hid loaded data | Gone. The tabs stay, only the page that was not read asks for the login, and Access and the account page stay readable. |
| 3. "0+" without a reason | Gone. One bar names the permission and offers "Try again". Owner and Editor are counted: "7+". |
| 4. Panel cut the account first | Gone. The account shows its name and its project beside the panel. |
| 5. Exposed key not at the top | Gone on Service accounts and on the Keys tab. Access points to the keys as asked. Finding 5 is what could still be better. |
| 6. More than one bar for one refusal | Gone on Access and on the Roles tab of an account. Still there on Service accounts, see finding 3. |
| 7. Row menu said the same twice | Gone. "Show details" and "Open the account". |
| 8. "At least 0 keys" | Gone. "Keys not known". |

### The findings of round 1

- Number 3, known facts lost when a refresh fails in part, is still there in Changes (finding 1).
- Checked again and still gone: failed refresh of an account page (1), age of the data (2), the panel of another account (4), export of service accounts (5, I did not repeat that of changes), back from an error page (6), the small window (7), the row menu (8), search by project number (11).
- Not tried again on purpose: cut role names (9), the way to the domains in Settings (10), and the quota bars (12). I saw no sign that they came back.

## What works well

- A failed first load never looked like "nothing here". "At least", "0+" and "Not known" stood where they should, also in projects without permission or with the API switched off.
- An old key list keeps its numbers and says from which minute it is and which permission is missing.
- Changes tells the story of the break-in in a few lines, and a search for the address brings its lines together.
- An export of old data says so in the name of the file and in the message, which points to the reason in the last line. I did not open the file.
- "Not in this list" says on each page what the tool can't see.

# Review of IAM, round 2

## TL;DR

- The tool answers the five questions of a security incident well: who can get in, which keys exist, what changed, how far one account reaches, and what a role allows.
- Ten of the twelve problems of round 1 are gone. Two are mostly gone: what a failed refresh loses, and the cut names in a small window.
- It does not pass yet. When a refresh partly fails, the count of who can act as another account falls from 9 to "0+", and nothing says that the refresh failed.
- When the login runs out, opening a page that was not read before hides everything that was already on screen, although the app promises that it stays.
- The two serious findings need fixing, and then another round.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Did all five jobs in `northwind-prod-4481`, and followed the address `203.0.113.77` through 400 days of changes to a new Owner, a new service account and its key. All pages export, and a file that is not complete says so. The Access panel of `ci-deployer` does not say that one of its keys was found in public (finding 5). |
| Clarity | 4 | Plain words throughout. "No recorded use" gives the period that Google looked at and says that it is no proof. The text for roles that can't be judged is long, stands twice and ends in "And 16 other reasons" (finding 3). |
| States | 3 | First loads with missing permission, switched-off APIs, empty logs and partial levels were honest. A refresh in which only the roles fail loses known facts without a word (finding 1), and an expired session hides loaded data (finding 2). |
| Speed | 5 | With 5,004 roles, a search and both groupings were on screen in 100 ms. Answers that took 2.5 seconds showed outlines and never blocked the window, and the page of an account can be stopped at any moment. |
| Keyboard | 4 | Search, panel, row menu, account page, back and the palette worked without the mouse, with a clear focus ring. Back works on an error page now. After the session expired, no key led back to the loaded list (finding 2). |
| Look | 4 | Calm and aligned in light and dark, and the small window is much better. With the panel open at the normal size, the account names are cut while an empty column keeps its width (finding 4). |
| Safety | 5 | Project, production mark and "Read-only" stood on every page. Each command names its project, is quoted and says what stops working, even that a short login can outlive a key that was switched off. The app runs none of them. The panel closes when the search leaves its account out. |

## Findings

1. **Serious. A refresh in which the roles can't be read loses what was known, and says nothing.** Steps: open Access in `northwind-prod-4481` and wait until "Can act as service accounts" says 9. Let the reads of roles fail (`!fault /roles unavailable`) and press Cmd+R. After 9 seconds the filter says "0+", "Owner" has become `owner`, "Cloud Spanner Database User" has become `spanner.databaseUser`, and the bottom right says "Read just now". There is no bar. Pressing the filter gives "0 of 26 roles" with two Owners and two Editors in the project. The names and the 9 should stay, with a bar that says that the roles could not be read again and from when they are, as the tool already does for access and keys. A related case: when only the access list answers that the session has expired (`!fault getIamPolicy expired`), Cmd+R also leaves the old list without any word that the refresh failed.

2. **Serious. After the session expires, one click hides everything that was loaded.** Steps: load Access, let the session expire (`!login expired` and `!fault googleapis expired`), press Cmd+R. A bar says "Sign in again to continue. What is already loaded stays here." Now press Service accounts, which was not read before. The whole tool, tabs included, is replaced by the sign-in page. Cmd+3 did not bring Access back, and in a second run with Changes neither did Cmd+[ or going to Spanner and back. The 26 roles can't be seen until the person signs in again. The tabs should stay, only the page that could not be read should ask for the login, and Access should stay readable.

3. **Medium. When the roles can't be read from the start, "0+" gives no reason.** Steps: start with `!fault /roles forbidden` and open Access. "Can act as service accounts 0+" stands beside a list with Owners and Editors, with no bar. The reason and the missing permission `iam.roles.get` appear only after pressing the filter. Then the table is empty, the same long text stands twice, it ends in "And 16 other reasons", and there is no "Try again". One bar above the table should say once that the permissions of the roles could not be read, which permission is missing, and offer "Try again". Owner and Editor are known to allow this and could be counted anyway.

4. **Medium. With the panel open, the most important column is cut first.** Steps: at 1440x900 search for `ci-deployer` in Access and open the row. The account reads "ci-deployer@northwind…", so the project it belongs to is gone, while the empty Condition column and Kind keep their width. The same happens to "etl-runner@atlas-servic…", which belongs to another project, and to "quiet.fox.8841@mailbox…" in Changes. At 1000x700 it happens without a panel. Empty or less important columns should give way first.

5. **Small. The exposed key is not where the eye goes first.** Steps: open the panel of `ci-deployer` in Access, without having opened Service accounts. "To check" names Editor and says that whoever has a key has this role too, but not that a key was found in public. In the panel of Service accounts and on the Keys tab of the account, the first screen says "State: On", and "Found in public" is only visible after scrolling. The warning should stand at the top of both, and "To check" should at least point to the keys.

6. **Small. Two bars with two buttons for one refusal.** Steps: refuse the access list of the project and of the levels above it. Two bars stand on top of each other, each with its own "Try again". On the page of an account a stopped refresh gives three bars before the table. One bar with one button would do.

7. **Small. The row menu offers the same words twice.** Steps: select `ci-deployer` in Access and press Shift+F10. "Open ci-deployer@…" and "Open the account" stand two lines apart, and nothing says how they differ. Say "Show details" for the one that opens the panel, if that is what it does.

8. **Small. "At least 0 keys".** Steps: start with `!fault /keys forbidden` and open Service accounts. The count says "8 service accounts, at least 0 keys". "Keys not known" is clearer, and the rows already say it.

### The findings of round 1

| Round 1 | Now |
|---|---|
| 1. Failed refresh of an account page dropped roles | Gone. The roles stay, and a bar says what is old and from when. |
| 2. Old data showed no age | Gone. "Read 2 minutes ago" stands at the bottom right of each page. |
| 3. Partly failed refresh dropped known facts | Gone for access and keys. The same kind of loss is still there for roles, see finding 1. |
| 4. Panel for another account than the one searched | Gone. The panel closes. |
| 5. No export of changes and service accounts | Gone. |
| 6. Back did nothing on an error page | Gone. |
| 7. Small window cut the main column | Mostly gone. Service accounts is good, Access still cuts the account, see finding 4. |
| 8. Row menu from the search field | Gone. |
| 9. Role names cut | Gone in what I saw, except beside an open panel. |
| 10. No hint about the domains | Gone. Pressing the filter says which domain counts and opens Settings. |
| 11. Search by project number | Gone. |
| 12. Two bars for a used-up quota | Gone for that case, see finding 6 for refusals. |

## What works well

- "At least", "Not known" and "0+" are used with care. On a first load I never found a plain "nothing here" that was not true.
- "Not in this list" at the bottom of each page says what the tool can't see, in one line.
- The page of an account names each project that could not be read, with the reason, and its count says "At least".
- Changes reads like a story: who, what, on what and from which address, with failed attempts marked.
- "Who can act as it" in the panel of a service account shows a role given on that account alone, which is easy to miss elsewhere.
- Deleted roles and roles that no longer exist are explained instead of left blank.

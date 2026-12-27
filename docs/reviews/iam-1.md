## TL;DR

- The tool answers all five questions of an incident: who can get in, which keys exist, what changed, what one account reaches, and what a role allows. It never changes anything.
- When something can't be read the first time, it says so every time, and says what is missing. That is its strongest side.
- It is weaker when data was read before. A failed refresh can wipe what you already knew, and an old list does not say how old it is.
- Three of the seven scores are below 4: states, keyboard and look. So this round does not pass.
- Nothing for you to do. The two serious findings should be fixed first, then a second review.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Did all five jobs in `northwind-prod-4481`: access with the level it was given on, keys with the command to switch them off, changes followed by address, one account over 48 projects, roles down to each permission. Changes and service accounts can't be exported (finding 5). |
| Clarity | 4 | Plain words, "Given on" always shown, "No recorded use" explained, "This is what the program said of itself". The panel can show another account than the one searched for (finding 4). |
| States | 3 | First loads with missing permission, a switched-off API, slow answers, empty logs and partial levels were all said on screen. Failed refreshes drop known data (findings 1 and 3), and old data shows no age (finding 2). |
| Speed | 5 | With 5,004 roles, search, grouping and sorting were on screen in pictures taken 100 to 150 ms later. Slow answers never blocked the window. |
| Keyboard | 3 | Search, panel, account page, back, project switch and palette worked without the mouse, with clear focus. Back stops working on an error page (finding 6), and the row menu does not open from the search field (finding 8). |
| Look | 3 | Calm and aligned in light and dark at 1440x900. At 1000x700 the most important column is cut and "Last used" disappears (finding 7). |
| Safety | 4 | The project, the production mark and "Read-only" were visible on every page. Commands are quoted, name the project, and say "This app does not run it". A command for the wrong account can stay on screen (finding 4). |

## Findings

1. **Serious. A failed refresh of an account page wipes its roles and says "No roles so far".**
   - Steps: Access, search `backup-sync`, Down, Cmd+Enter, wait until all projects are read. Make every access list fail (`!fault getIamPolicy unavailable`), press Cmd+R, wait 12 seconds.
   - What happened: "At least 2 roles in 1 of 48 projects" became "No roles so far in 48 projects". Both known roles were gone and every project said "Not known". A bar does say that 48 of 48 projects could not be read. The same happens with a missing permission.
   - What should happen: the roles read before stay, with a bar that says how old they are, as the tool document promises. When nothing could be read, the count says "Not known", never "No roles so far".

2. **Serious. Old data does not say that it is old.**
   - Steps: open Access and let it load. Then refuse all access lists (`!fault getIamPolicy forbidden`). Wait 200 seconds, open Service accounts, go back to Access. Also: switch to `northwind-dev-9913` with Cmd+P and back.
   - What happened: both times "26 roles, 24 accounts" stood there like a fresh answer. No age, no bar, no "Refreshing", also 4 to 5 seconds after coming back. An age appears only after a refresh that failed.
   - What should happen: the page always shows when it was read ("Read 3 minutes ago"), or reads again on return. In an incident, a role given two minutes ago would be missing without a word.

3. **Medium. A refresh that fails in part drops facts that were known.**
   - Steps: (a) Access, `!fault 480011223344:getIamPolicy unavailable`, Cmd+R. (b) Service accounts, `!fault serviceAccounts/ci-deployer unavailable`, Cmd+R.
   - What happened: (a) 26 roles became "At least 22", and the organisation's roles disappeared. (b) `ci-deployer` went from "On, with an exposed key" to "On, keys not known", and "Exposed keys 1" became "0+". A bar names what could not be read.
   - What should happen: the earlier rows of that level, and above all the exposed-key warning, stay and are marked as older.

4. **Medium. The side panel keeps showing another account than the one searched for.**
   - Steps: Access, search `ci-deployer`, Down, Enter. Then Cmd+F, Cmd+A, type `nobody@nowhere.example`.
   - What happened: the table says 0 of 26 roles, but the panel still shows `ci-deployer`, with its command to take the role away.
   - What should happen: the panel closes, or says that its account is not in the list. A command copied here would hit the wrong account.

5. **Medium. Changes and service accounts can't be exported.**
   - Steps: open Changes (400 days) or Service accounts, press Cmd+Shift+S.
   - What happened: nothing, without a message. Neither page has an Export button; only Access has one.
   - What should happen: both export like Access does, with "not complete" in the name when that is so. The timeline and the key list are what an incident report needs. Until then the shortcut should say why it does nothing.

6. **Medium. Going back by keyboard stops working when the keys can't be read.**
   - Steps: `!fault serviceAccounts forbidden`, open the page of `ci-deployer` with Cmd+Enter, click Keys, press Cmd+[.
   - What happened: nothing; also after Tab. It worked again after clicking Roles. Without the fault, Cmd+[ works on Keys.
   - What should happen: Cmd+[ always goes back.

7. **Medium. In a small window the main column is cut and "Last used" is out of sight.**
   - Steps: 1000x700, Service accounts, search `backup-sync`, Down, Enter.
   - What happened: the account reads "backup-sync@no…", the "Last used" column is out of view, and the filters wrap. On Access with the panel open, "Given on" is cut to a few letters.
   - What should happen: the account and the answer of the page keep their space; less important columns or the filters give way first.

8. **Small. Shift+F10 does nothing while the search field has the focus.** Access, Cmd+F, Down, Down, Shift+F10: the row is selected but no menu opens. The page starts in the search field, so this is the usual way in. After clicking a row the menu opens.

9. **Small. Role names are cut although there is room.** `beacon-services-prod`, Access: the Role column shows "Cloud…" and "Logs V…" while about 40% of the window beside it is empty. The column should fit its longest name when there is space.

10. **Small. Colleagues are marked as outsiders without a hint how to change that.** Signed in as `ada@example.com`, "Outside your domains" counts 16 of 26, and the Owner `mara.lindqvist@northwind.example` is red. The filter does not say that your own domains can be set in Settings. With the domain set, the count is 3 and the real outsider stands out.

11. **Small. A search can match something that is not shown.** Service accounts, search `100000`: all 8 accounts match, only one has it in its name. The others seem to match on their unique number, which only the panel shows.

12. **Small. Two bars with the same button.** Access, `!fault getIamPolicy quota`, Cmd+R: two bars above each other say that Google limits requests, each with its own "Try again". One bar is enough.

## What works well

- First-time failures are never shown as "nothing here": `locked-analytics` and `fresh-start-731` name the exact permission or API on each page, and an empty search says which level was not read.
- "At least", "0+" and "Searched back to 3 Mar 2026" are used consistently. An incomplete export has "not complete" in its file name.
- "Who can act as it" says "Not known" with the permission it needs, next to the people it did find.
- Stopping the account page says "Read 4 of 48 projects, so roles can be missing here", with "Go on".
- Searching Changes for `203.0.113.77` puts the whole break-in on one screen, with the failed attempt shown as failed.

Not checked in this round: the content of the exported file, a real screen reader, and light at 1000x700 beyond the account page, Service accounts and Changes.

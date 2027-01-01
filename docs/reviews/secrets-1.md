# Secret Manager: review, round 1

## TL;DR

- All five jobs can be done with the mouse. Values are handled carefully, failures are explained well, and the list of who can read a secret is very good.
- The keyboard is the weak part. After opening a secret by keyboard, the keys for "show the value" and "copy the value" type into the search box or do nothing.
- Several actions can't be found in the "Find anything" box, and the focus ring disappears at some steps.
- In a small window, or zoomed in, names and roles are cut so much that you can't tell who has which access.
- Fix findings 1 to 3 first.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Did all five jobs: read, add a version and switch off the old one, filter by name and by `team=payments`, saw access from the secret, project and organisation, found old enabled versions. Sorting and export work. Finding old versions is weak in columns (finding 6). |
| Clarity | 4 | State, "latest", aliases, "latest is disabled" and lost answers are said plainly. Gaps: findings 5, 9 and 10. |
| States | 4 | Tried loading, empty, no match, not allowed, API off, quota, 503, expired session, slow and lost answers. Old data stayed visible and messages named the permission. |
| Speed | 4 | Skeleton on refresh, a spinner and a cancel button on a slow refresh, a spinner on a slow reveal, switching secrets during slow calls showed no wrong value. |
| Keyboard | 2 | Jobs 3 and 4 work by keyboard. Job 1 needs ten Tab presses because R and ⌘C fail (findings 1 to 3). |
| Look | 3 | Tidy and consistent at 1440x900 in light and dark. Badly cut text at 1000x700 and when zoomed (findings 4 and 7). |
| Safety | 4 | Value hid after 31 s and on leaving, stayed off other secrets, was not found in the app's data folder. Read-only by default, Cancel focused, typed name for destroy. Gaps: findings 5 and 8. |

## Findings

1. **Serious. R and ⌘C do not work after opening a version by keyboard.**
   - Steps: ⌘7, type `payments`, ↓, Return, ↓, Return, then R. Or ⌘C instead of R.
   - Happened: focus stayed in "Find a version or alias". R typed "r" there, the list said "No version matches" and the version panel went away. ⌘C did nothing and showed no message. The same happens in the List layout. The only way found to reveal was Tab ten times.
   - Should: opening a version moves focus to the list or the panel, so R and ⌘C act on that version.

2. **Medium. "Find anything" (⌘K) does not reach most actions.**
   - Steps: open `payments-api-key`, choose a version, ⌘K, type `reveal`, then `disable`, then `access`.
   - Happened: "reveal" and "disable" gave "Nothing matches". "access" showed only IAM entries and lessons, not this secret's access view. Copy value, Enable and Destroy are not listed either.
   - Should: every action on the open secret and version is there, with its shortcut. The buttons should show R and ⌘C too; today they show no shortcut.

3. **Medium. The focus ring disappears.**
   - Steps: open a secret and a version, press Tab repeatedly.
   - Happened: two Tab stops after "Add version" show no focus anywhere, and two more appear later in the panel.
   - Should: every stop is visible, or is not a stop.

4. **Medium. At 1000x700 you cannot read who has which access.**
   - Steps: window at 1000x700, open `payments-api-key`, Access, columns layout.
   - Happened: "Who" shows `mara.lindqvist@northwind...`, and "Role" shows `Secret Manage...` for different rows, so Accessor and other Secret Manager roles look the same. "Outside, Delete..." is cut. The secret column keeps its full width.
   - Should: the secret column gives up room in this view (or the layout becomes the list), and roles are shortened where they differ ("Secret Accessor").

5. **Medium. Disabling a version does not mention its alias.**
   - Steps: switch editing on, open version 3 of `payments-api-key` (alias `stable`), Disable.
   - Happened: the question says only "Programs that read this version fail until it is enabled."
   - Should: say that programs reading `stable` will fail too. The same for Destroy.

6. **Medium. Columns layout hides how old versions are.**
   - Steps: open `database-url` or `payments-api-key` in columns.
   - Happened: each version shows only number and state. To learn an age you click each version. The List layout does show "Created".
   - Should: show the age on the version row, so "old and still on" is visible at once.

7. **Medium. Zoomed in, the secret names are pushed out of sight.**
   - Steps: 1000x700, open `payments-api-key`, press ⌘= three times.
   - Happened: the title reads `paymen...` and the secret column is scrolled to a strip of arrows and `pe...`, with no names.
   - Should: keep a readable column, or show only the levels that fit.

8. **Medium. Destroy in production asks for the project name, not for what is destroyed.**
   - Steps: switch editing on in `northwind-prod-4481`, choose a version, Destroy.
   - Happened: "Type northwind-prod-4481 to go on". The text is the same for every secret, so it does not stop a destroy of the wrong one. The brief (section 6) asks for the resource name.
   - Should: ask for the secret name (with the version in the title, as now).

9. **Small. The "Copied" message does not say what was copied, and stays.**
   - Steps: Copy value, then go to the Access view or another secret.
   - Happened: "Copied. It leaves the clipboard in 45 seconds" is still shown beside something that was not copied (also in the `value-binary` and `value-large` photos).
   - Should: "Copied version 3 of payments-api-key."

10. **Small. At first almost everyone is marked "Outside".**
    - Steps: open Access on `payments-api-key` with no domains set.
    - Happened: your own company's owners and admins (`@northwind.example`) are marked "Outside", because only the login's domain counts. A banner explains it, but the column is mostly noise.
    - Should: until domains are set, count the organisation's domain as yours, or show no "Outside" marks.

11. **Small. Return does not submit the "New secret" form.**
    - Steps: ⌘N, type a name, Return (⌘Return too).
    - Happened: nothing. You must Tab to "Continue".
    - Should: Return in the name field continues.

12. **Small. After adding a version, the next step is left to you.**
    - Steps: add a version to `payments-api-key`.
    - Happened: version 4 appears, nothing is chosen, focus is in the search box, and the old version stays on with no hint.
    - Should: choose the new version, and offer "Disable version 3" in the message.

13. **Small. Cut text with free space beside it.**
    - Steps: columns layout, open any secret; look at `database-url`. Or open Access at 1440x900.
    - Happened: `europe-west1, europe...` in the secret column, and service account addresses end in `...iam.gserviceaccou...`.
    - Should: let the column or "Who" take the free room.

14. **Small. The reveal error for an outage is unclear.**
    - Steps: Reveal while the service answers 503.
    - Happened: "The value could not be read. It answered with status 503. Trying again usually helps." "It" has nothing to refer to.
    - Should: "Google Cloud had a problem. Try again."

Not checked: whether the clipboard really empties after 45 seconds, "Show in Finder" and console links (not allowed to press them), and hundreds of secrets or versions.

## What works well

- The Access view: inherited access, "Given on", public and deleted accounts, sorting, filtering, "Reads in Logs", and a footer that says what is not shown.
- Value safety: hidden until asked, hides itself, never appears on another secret after a slow call.
- A lost answer says "may or may not have been disabled" and reads the version again.
- A refused change names the permission and the role that gives it.
- The List layout with labels, dates and sorting, and the filter that finds `team=payments`.

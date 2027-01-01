## TL;DR

- This is the fourth and last review of the Secret Manager screen. All seven scores are 4 out of 5, so it passes.
- The cut-off text and the message that covered buttons, both found last time, are fixed.
- The main open point: the question before switching off the newest value does not warn that programs asking for "the latest one" will stop working.
- Smaller open points: old values can only be switched off one at a time, and people from outside the company do not stand out in the access list.
- The app was not run for this review. It is judged from the photos and parts of the code, so speed is the least certain score. Nothing for you to do.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Photos show the main jobs: find, reveal and copy, add a version, create a secret, disable, enable and destroy, and who has access including grants from the project and organisation. Cleaning up several old versions still takes one round per version. |
| Clarity | 4 | States use icon, word and colour. "Latest is disabled", "destroyed in 20 days", refused value and binary value are said in plain words. The secrets column states no order, and the disable question leaves out `latest`. |
| States | 4 | Seen: empty, no match, no versions, loading, refreshing, API off, quota, signed out, a failed refresh, barred and refused. Offline is not shown: the photo named "offline" shows a server error ("Google Cloud had a problem"), because the script injects "unavailable". |
| Speed | 4 | Not timed and not run. Photos show old data staying during a refresh and after a failure, and a loading skeleton. |
| Keyboard | 4 | Ten Tab stops each show a clear ring in light and dark. Reveal and copy show their keys on the buttons. A test name and its body say the disable question starts on Cancel. |
| Look | 4 | No cut text and no covered button seen at 1440x900 or 1000x700 in the photos opened. List and column layouts are calm and aligned. Not every one of the 248 photos was opened, mainly dark ones. |
| Safety | 4 | Production is marked, the project is read-only until switched on, destroy needs the secret's name and keeps its button off until typed, aliases that will fail are named, and no value is read until asked. |

## Findings

1. **Medium. The disable question does not say that `latest` will fail.** Steps: in the production project open `payments-api-key`, choose version 3 (latest, alias `stable`), press Disable (photos `change-disable-*`). What happened: the question says "Programs that read this version fail" and that programs reading it as "stable" fail too. Only after the change does a banner say that programs reading "latest" fail (`change-done-*`). What should happen: when the version is the latest one, the question for Disable and Destroy names `latest` together with the aliases, because it is the most common way programs read a secret.
2. **Medium. Several old versions cannot be switched off together.** Steps: open a secret with several versions and try to mark more than one (`versions-*`, `layout-list-versions-*`). What happened: neither layout offers a way to mark several, and Disable is only in the panel of one version. What should happen: mark several and answer one question that lists them. This is job 5 in the tool's document. Open since round 3.
3. **Small. "Outside" does not stand out, and "Public" has no icon.** Steps: open Access on `public-feature-flags` (`access-public-light-1440`). What happened: "Public" is a red word without an icon. "Outside" and "Outside, Deleted account" look like ordinary text, although the code gives them a warning tone. What should happen: icon, word and colour together, as the design rules ask for a status. Open since round 3.
4. **Small. The column of secrets says no order and cannot be sorted.** Steps: open the tool in column layout (`columns-none-*`). What happened: it says "10 secrets" only, while the versions say "newest first". What should happen: say the order, or offer sorting by name. The list layout can sort. Open since round 3.
5. **Small. The photographed questions show no focus ring on Cancel.** Steps: look at `change-disable-*`, `change-editing-*`, `new-create-ask-*` and `new-value-ask-*`. What happened: no button shows which one Enter or Space would press, though the code puts focus on Cancel. What should happen: the ring is visible when the question opens, however it was opened. The photos do not show whether it appears when opened by keyboard.
6. **Small. During a refresh at 1000x700 the header shows the project id in place of its name.** Steps: look at `state-refreshing-light-1000`. What happened: the header reads `northwind-prod-4481` in bold where other photos read "Northwind Production", and the refresh is only a spinner and a cross. What should happen: the name stays during a refresh.
7. **Small. The search everywhere does not mention secrets.** Steps: press ⌘K in the tool (`keys-palette-*`). What happened: the field says "Find a table, bucket, job, queue, account or action". What should happen: "secret" is in that list.

## What works well

- Values are handled carefully: hidden until asked, and the footer says so.
- The destroy question in production is clear and hard to answer by accident.
- The access list now fits at both sizes, with shortened addresses and grants from above told apart.
- The column layout keeps secrets, versions and the value side by side without crowding.

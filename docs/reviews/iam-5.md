# Review of IAM, round 5

Reviewer: a fresh agent that did not build the tool. Branch `supabase-style`, the app as built on 28 Dec 2026, driven only through `python3 scripts/drive.py` against the stand-in. I read the README of the reviews, the brief, `docs/tools/iam.md` and the reviews 1 to 4. I did not read the commit history, `docs/PROGRESS.md`, `docs/HANDOVER.md` or the handover for this round. Of the code I read only about thirty lines of `crates/app/src/config.rs`, to be sure that driving the app could not reach a real Google login. No gcloud command was run and no test was run.

## TL;DR

- All three faults of round 4 are fixed, and they stay fixed in every variation I tried: what was read before stays on screen during a failed or slow refresh, and one bar says how old it is.
- One new fault of medium weight: on the Changes page, a search for a role by the name the page itself shows, when that name has more than one word (such as "Storage Object Viewer"), answers "No change matches" although the matching rows are in the list. In an incident that is a wrong "nothing here".
- Three small faults: the number of changes is one lower than the rows shown, nothing tells you that a double click or Enter opens the details, and the notices of exports pile up.
- Missing permission, switched-off services, partial results and "no recorded use" were said on screen in every case I tried, in words, with the permission that is needed.
- Six scores are 4 or higher. States is 3 because of the search fault. The builder has one thing to fix.

## Scores

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | All five jobs can be done: who has what and from which level, service accounts with keys, age and last use, changes back to 400 days with kind and address, one account across 48 projects, and what a role allows. The panel of the exposed key starts with what to check and gives commands to copy. Groups are not opened and say so ("Members: Not listed here"). |
| Clarity | 4 | Plain words everywhere, each bar names the thing, the cause and the permission. Deductions: "13 changes" above 14 rows (finding 2), nothing says how a row opens (finding 3), "Keys without recorded use: at least 0" reads oddly, and the bar on the page of one account runs to four lines when much is missing. |
| States | 3 | Every failed, slow, expired, forbidden, switched-off and partial case I tried was honest, and old data stayed with its age. But the search on Changes gives a confident "No change matches in the last 400 days" for a role name that stands in 40 visible rows (finding 1). That is the kind of mistake the brief calls the worst. |
| Speed | 5 | In the project with 5,004 roles the list, a search, a sort, a jump to the last row and both groupings were each finished inside the 300 to 400 ms I waited. Slow answers never blocked: rows stayed, with "Refreshing" or "Still being read". |
| Keyboard | 4 | Cmd+F, arrows, Enter, Cmd+Enter, Cmd+[, Escape in the right order, Cmd+R, Cmd+Shift+S and Shift+F10 beside an open panel at 1000x700 all worked. Cmd+K finds the IAM pages and single accounts. Cmd+K does not find a filter such as "exposed", and I did not manage to check that every button inside the panel can be reached with Tab. |
| Look | 4 | Calm and aligned in dark and light, at 1440x900 and 1000x700. The toolbar wraps into a second row at 1000 without cutting. Contrast of warnings is good in both. Small things: the panel covers the whole table at 1000x700, and notices pile up (finding 4). |
| Safety | 5 | Project name, the red PRODUCTION mark and "Read-only" are always in the title bar. The app changes nothing. Commands are quoted, name the project, say what stops working and say "This app does not run it." Exports of partial lists are named "…, not complete.csv" and the notice says so. |

## Findings

1. **Medium. Searching Changes for a role name of several words says "No change matches", though the rows are there.** Steps: project `northwind-prod-4481`, Cmd+3, Changes, "400 days", press "Load more" until the count reads "54 changes in the last 400 days". Click the search field and type `Cloud Run Developer`. What happened: "No matching changes in the last 400 days", and in the middle "No change matches in the last 400 days. Searched: the logs of this project, the folder Products and the organisation northwind.example." Export is switched off. Yet 40 rows read "Took Cloud Run Developer from …" or "Gave Cloud Run Developer to …". The same empty answer came for `Storage Object Viewer` (a row of 25 Dec reads "Gave Storage Object Viewer to Everybody…") and for `Token Creator`. Single words work: `Developer` and `run.developer` both give "40 matching changes", `Owner` and `Viewer` give 1 in 7 days, `tomas.okafor` gives 15. `Took` gives nothing as well. What should happen: the field says "Find an account, an address or a role", so the name of a role as the What column shows it must find its rows; a search of several words should match rows that hold all of them. Until then the empty page must not say with such certainty that nothing matches.

2. **Small. The count of changes is one lower than the rows.** Steps: same project, Changes, "30 days", wait until reading ends. What happened: "13 changes in the last 30 days" above 14 rows (two rows share 19 Dec, the same minute and the same person: one gave a role, one took a role). The export then says "Exported 13 changes". With "7 days" the count and the rows agree (9 and 9). What should happen: the number counts what the table shows, or the words say what is counted.

3. **Small. Nothing says how a row opens.** Steps: Access, click a row once. What happened: the row is selected and nothing else. A double click or Enter opens the panel, a right click opens the menu. No hint on screen says so, and `docs/tools/iam.md` says "a row opens the panel". What should happen: one click opens the panel, or the selected row offers a visible way in.

4. **Small. Notices of exports pile up and stay.** Steps: with the organisation unreadable, press Cmd+Shift+S on Access, then on Service accounts, then on Changes, within about twenty seconds. What happened: three notices stood on top of each other at the bottom right, each four to five lines high, and covered the last rows of the table. What should happen: a newer notice replaces the older one, or they go away sooner.

5. **Small. Three places where the words wobble.** (a) With the log of the project unreadable, one search gives "At least 6 matching changes" and a bar "…was read before, at the latest on…", another gives "7 matching changes" and a bar "…could not be read again and are from…": two wordings for the same situation. (b) In `locked-analytics` the Changes page says the same sentence twice, once in the bar and once in the middle. (c) On the page of one account, the two rows of `northwind-prod-4481` stand apart, with the two unreadable projects between them.

## The findings of round 4, repeated

1. **Known changes dropped by a search or a kind while a log could not be read: fixed.** Tried with the log of the project unavailable, all three logs unavailable, an expired session and a slow answer of four seconds, each with a search, a kind, a change of period, Cmd+R and Escape. The rows stayed every time, the count said "At least …" or "… in what was read", and one bar named the logs and the time of the last reading. After the fault was cleared, "Try again" brought everything back.
2. **The page of an account forgot a role that Access had just read: fixed.** With the roles of the project forbidden, Cmd+Enter on the account showed Owner on the project, "At least 2 roles in 1 of 48 projects", and "Not known" with the needed permission for the others. After two minutes and a failed refresh the corner said "Read 2 minutes ago" and the bar gave the time of the reading.
3. **Shift+F10 beside an open panel at 1000x700: fixed.** The menu opened with all six entries, and Escape closed menu, panel and search in that order.

## What works well

- A failure never looked like an empty list in Access, Service accounts or the page of an account. `locked-analytics` and `fresh-start-731` name the permission or the switched-off service; `empty-sandbox` says plainly that there is nothing.
- Partial numbers say so: "At least 22 roles", filters with "at least", "0 of at least 22 roles" with "No match in what was read", and the unused-keys filter explains that 4 keys of unknown use are left out.
- "No recorded use" is never sold as proof: the footer explains it, and a switched-off key says "Not told. Google does not tell the last use of a key that is switched off."
- Find anything shows what is missing at the top of its own list, so a search there cannot mislead either.
- The panel of a risky account leads with what to check, in order of weight.

## Not checked

The contents of the exported files (the driven app removes them when it ends), the zoom levels, quick switching between projects with slow answers, and Tab order through every button of the panel.

## The seven scores

Depth 4, Clarity 4, States 3, Speed 5, Keyboard 4, Look 4, Safety 5.

Most serious finding: on Changes, a search for a role name of several words, as the page itself shows it, answers "No change matches" while the matching rows are loaded (finding 1, medium).

## After the review

The user asked the reviewer to fix the five findings in the same session. They are fixed, each with a test that failed first; the builder's notes are in `docs/PROGRESS.md`, decisions 137 to 143. The scores above are of the app as it was reviewed and were not changed. No independent review has seen the fixes.

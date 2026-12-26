# Progress

**Now:** the interface is being rebuilt in the Supabase style, on the branch `supabase-style`. The plan has steps 0 to 7: rules, colours and themes, shared pieces, frame, Spanner, Cloud Storage, finish, review. The rules are in `docs/DESIGN.md`.

**Just finished:** the fixes for the first review of the new look (`docs/reviews/foundation-4.md`, `spanner-5.md`, `storage-4.md`). None of the three passed: Keyboard 3 in foundation, Safety 3 in Cloud Storage, Clarity 3 and Keyboard 3 in Spanner. Every fix has a test, and a break in `scripts/mutants/` that the test catches. All app and client tests and the lint pass.

**Next action, in this order:**

1. Look at the new photos. They were all taken after the fixes, but **nobody has looked at them yet**, so they are not committed. Use sheets (`zsh scripts/sheet.sh`), and first the ones that changed: `git status --short docs/screens`. Look especially for:
   - Spanner: the open tab in light mode (the tab strip got a darker ground), tabs after the window got smaller, the value fields of a query (`query-params`), the filter line under the toolbar (`filter-column`), the question with the statement (`run-question`), selected and sorted rows of a result (`result-selected`, `result-sorted-part`), the tick box (`row-tick`), and the transaction bar at 150% text (`small-150-change`).
   - Foundation: the shortcut list with its search (`shortcuts-found`).
   - The uneven spacing at the foot of the question "Switch editing on" (Spanner's review, finding 10) was not worked on by itself.
2. Fix what they show, take those photos again, and commit the photos.
3. `zsh scripts/check.sh` has to end with "CHECK PASS", apart from the reviews. It has not run since the fixes.
4. A review by fresh agents, kept small: only the findings of the last round and the scores below 4. Foundation is round 5, Cloud Storage 5, Spanner 6. The rule was four rounds, so after this one write down what is open instead of starting another.
5. A short last round on Bridge (`a-design-system-for-the-google-cloud-app`), then `agent-progress finish`.

## State of the tools

| Tool | Step |
|---|---|
| foundation | fixes of round 4 done, photos to look at, then round 5 |
| spanner | fixes of round 5 done, photos to look at, then round 6 |
| storage | fixes of round 4 done, photos to look at, then round 5 |

## Decisions for the user to check

1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.
5. After signing in again, a query that only reads runs again by itself. A change never does: you run it yourself.
6. An open transaction does not stop you from opening another project. The title bar then says "Not saved" and leads back to it.
7. A signed link works for one hour unless another time is chosen, and is signed by the first service account of the project unless another is chosen.
8. The public address of a file can be copied also when the file is not public. The app then says that it opens only for people with access. Where the bucket prevents public access, it is not offered.
9. Restoring an older version never overwrites a live file that changed after you were asked: it stops and says so.
10. In a folder with more than 5,000 versions below it, the list of deleted files says that folders "may hold deleted files", because looking into all of them would take too long.
11. A new lifecycle rule first counts what it would delete or move now, in at most 20,000 files. Rules that delete need the bucket's name typed in a production project.
12. The Access page shows the roles given on the bucket itself. Roles given on the whole project are only mentioned, not listed.
13. After "Switch editing on" the app goes on with the action you asked for. A delete or an overwrite still has its own question. Commit in Spanner is the exception: you press it once more, because often no question would follow.
14. Replacing a file in a bucket always asks first. Replacing a file on this Mac asks too, since the fourth review: it goes for good.
15. In production you type the name of the folder you delete, not of its bucket. For several rows at once it is the folder they are in.
16. After a delete the next row is selected, so that you can go on with the keyboard. Nothing happens to it without a new question.
17. Making a project read-only while a change is still running asks whether to stop it, starting on "Stop it". The change waits while the question is open, and closing the question means "Stop it". "Let it finish" is there too, because stopping half way can be worse.
18. Replacing and restoring only take the file that the question showed. If it changed meanwhile, it is left alone and you are asked again.
19. Trying a failed delete again asks no second question, unless the project was read-only in between, or is a production project.
20. Copying, moving or renaming a folder to a name that a folder has already is allowed, after a warning and a second press. If the app can't find out whether the folder exists, it goes on without the warning; files are still never replaced without a question.
21. Cmd+Shift+R restores the selected deleted files.
22. Green is the theme at the start. The others are in the settings.
23. The column with buckets goes, and Cmd+B in Cloud Storage with it. Cmd+O finds a bucket.
24. The status bar goes. The account and work that runs move to the top right.
25. Closing a query tab still doesn't ask, although Supabase asks: Cmd+Shift+T brings it back with its text.
26. Spanner gets no "Delete row" or "Duplicate row", which Supabase has. That would be a new way to change data, and needs your own decision.
27. Sizes and distances are tokens in rem, not the toolkit's own pixel scale, because that one doesn't follow Cmd +.
28. With little room the project shows only its id, then the instance is cut, then it goes. The project, the production mark and the editing switch stay last.
29. Who is signed in shows as an icon with a tip. The words appear when something is wrong with the login.
30. In a narrow window the tab "Protobuf types" is called "Types", so that all tabs fit. A screen reader still says the whole name.
31. A selection of rows starts at two. One selected row keeps the normal toolbar, because every click selects one.
32. Exporting selected rows writes only those rows; the question doesn't offer the whole table there.
33. The path of Cloud Storage has a step "Buckets" that leads to the page with all of them. Inside a bucket, its first folder step is an icon, because its name stands right above it.
34. Whether a bucket is public is asked for the buckets on screen, and for all of them only when one sorts by it: each needs a request of its own.
35. A tick box shows under the pointer, in the place of the icon. One ticked file is a selection already, unlike one that was only clicked.
36. The word "Public" stands once, in the path at the top, instead of a second time above the files.
37. Names in lists are plain text and underlined under the pointer, because 42 green underlined names were hard to read. Links in other columns keep the colour.
38. A line of data is 32px high in every table, as the design rules say. It was 28px before, so slightly fewer lines fit on the screen.
39. The width of the row panel in Spanner and the height of the SQL follow the size of the text, like the other panels did already.
40. Switching editing on for a statement also runs it. The question shows the statement, and its button says "Switch on and run". Nothing is saved until you commit.
41. A new order or a new filter starts a table at its first row, with nothing selected. A refresh keeps the place and the selected rows.
42. What failed because something changed meanwhile is listed, but not offered under "Try again": it would only fail again.
43. Turning off the last protection of a bucket (soft delete without versions, or versions without soft delete) asks for the bucket's name in a production project.
44. Cmd+J goes from the table list to the rows and back, as it does between the SQL and its rows.

## Open problems

Small leftovers of Spanner's last review, none of them loses data:

1. At 1000x700 with the text at 150%, a tab with unsaved changes has little room: its name and "not saved" are cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.

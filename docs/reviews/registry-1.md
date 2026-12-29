# Review of Artifact Registry, round 1

## TL;DR

- Looking through repositories, images and versions is quick and clear, and the fetch commands are easy to read.
- The tool does not pass: keyboard use and depth are below 4.
- The export shortcut does nothing, the global search cannot find an image, and copying the main command gives no sign that it worked.
- Failures are mostly handled well: old rows stay visible and nothing broken looks empty.
- Fix findings 1 to 5, then have it reviewed again.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 3 | All four jobs can be done, and three pages with a side panel beat the console. Finding a tag or digest inside an image is instant. The global search finds repositories only, not images or tags (finding 3), and the row menu has no pull command or digest (finding 6). |
| Clarity | 4 | Project, production mark and path bar are always there, the counts read well ("1 of 214 versions"), and "By tag / By digest" is plain. The heading keeps saying "newest first" after sorting by size (finding 7). |
| States | 4 | Saw empty project, empty repository, no match, no permission, API off, expired login, offline, 503, cancelled load, and a failed refresh that kept the old rows with a bar. Smaller gaps in findings 8 to 10. |
| Speed | 4 | 214 versions filter and sort at once, rows stay during a refresh, and switching quickly between images never showed the wrong one. No large list was available to test scrolling. |
| Keyboard | 2 | Moving, opening, `Esc` and `⌘R` work. `⌘E` does nothing, the global search does not reach images or this tool's export, and the arrows stop working once focus is in the panel (findings 1, 2, 3, 5). |
| Look | 4 | Aligned columns, right-aligned sizes, light and dark both clean, and the panel takes the whole width at 1000×700 and stays readable. Very long names are cut sensibly. |
| Safety | 4 | Production is unmistakable, the tool offers no change of any kind, and each command names the project, location and repository. The Go command may not run as written (finding 11). |

## Findings

1. **Serious. `⌘E` does not export.** Steps: open Artifact Registry and press `⌘E`; repeat inside `services`, then inside `checkout-api`, with the search box or the panel focused. What happened: nothing, no file and no message, after waiting 2.5 to 3 seconds. The "Export" button does work ("Exported 214 versions to …"). Should happen: `⌘E` exports the list, as the tool's document says.

2. **Serious. Choosing "export" in the global search leaves the tool.** Steps: on the repositories page press `⌘K`, type `export`, press `Enter`. What happened: the app switched to Logs and opened "Export the lines". The only export offered was "Export lines…", marked `⌘E`. Should happen: the current tool's "Export" comes first, and another tool's export does not look like the one for this page.

3. **Serious. The global search does not find images, packages or tags.** Steps: open `services` (so its four images are loaded), open `checkout-api`, press `⌘K` and type `invoice`; then type `v2.41`. Also: from the repositories page type `backoffice`, and type `pull`. What happened: `invoice` offered only a Cloud Storage bucket; `v2.41`, `backoffice` and `pull` said "Nothing matches"; `checkout-api` offered only a Logs filter. Repository names are found. Should happen: the brief says `⌘K` reaches every resource and action, so at least the images and packages already read, plus "Copy pull command" for the open version.

4. **Medium. "Copy pull command" gives no sign that it worked.** Steps: open a version of `checkout-api`, click "Copy pull command" (or focus it and press `Space`). What happened: at 0.1 and 1 second the button and screen looked the same. The only change was a "Copies" icon appearing at the bottom of the side rail the first time; later copies change nothing. Copying a row with `⌘C` does show "Copied the row". Should happen: the same kind of confirmation for the command, which is the point of job 2.

5. **Medium. The arrows stop moving between versions once you touch the panel.** Steps: open a version, then click "By digest", "Copy pull command" or the down button in the panel, or `Tab` to a panel button, and press `↓`. What happened: the selection and the panel stayed where they were. Before touching the panel `↓` works. Should happen: `↑` and `↓` move to the next version whenever the panel is open, so you can copy, press `↓`, and copy again.

6. **Medium. No quick way to copy the command or the digest from the list.** Steps: right-click `hotfix-timeout` in the versions of `checkout-api`. What happened: "Show details", "Copy tags", "Copy the row". Should happen: also "Copy pull command" and "Copy digest", which are what people come for.

7. **Small. "newest first" is shown when the list is not.** Steps: in the versions of `checkout-api` click "Size". What happened: the rows are ordered by size (first `hotfix-timeout`, 17 days old) and the heading still says "214 versions, newest first". Should happen: drop "newest first" once another column sorts the list.

8. **Small. A slow first load of versions is called "Refreshing" and has no Cancel on the page.** Steps: make the version reads very slow, open `notify`, wait 9 seconds. What happened: grey bars, "Refreshing ×" in the top bar, and no "This is taking longer than usual" with "Cancel", which the repositories page does show. Should happen: the same slow-load message on every level, and "Loading" when there is nothing to refresh.

9. **Small. "Refreshing" stays after leaving the slow page.** Steps: in `checkout-api`, make the version reads very slow, press `⌘R`, then click `services` in the path bar. What happened: the packages page, which is fully shown and not being read, still says "Refreshing ×". Should happen: stop the read that was left behind, or say what is still being read.

10. **Small. Offline says everything twice.** Steps: drop the connection, then open or reload a list that has no rows yet. What happened: a bar "Can't reach Google Cloud … Try again" at the top and the same title, sentence and button again in the middle of the page. Should happen: one of the two.

11. **Small. The Go command has a version without "v".** Steps: open `libs-go`, then `northwind.dev/money`, then version 1.9.0. What happened: `… go get northwind.dev/money@1.9.0`. From how Go names module versions (I did not run the command), it needs `@v1.9.0`. The made-up data may simply lack the "v". Should happen: check the version names the real service returns, make the stand-in match, and make sure the command has the "v".

## What works well

- The panel with "By tag" and "By digest", the full digest and one clear button is better than the console.
- Search inside an image finds any part of a tag or digest, with or without `sha256:`.
- A refresh that fails keeps the rows and says how old they are.
- "Cleanup: None. Nothing is ever deleted" answers the space question in plain words.
- Python and npm commands are complete and ready to paste.

## What I did not check

- Resizing columns, and scrolling a very large list (the biggest here had 214 rows).
- What is inside the exported file, and what the Mac clipboard holds. I saw the command in the "Copies" card only in part.
- "Show in Finder" and console links, which I did not press.

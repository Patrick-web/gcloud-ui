# First public release, review 4 (the last round)

## TL;DR

- All four problems from the last review are fixed. The app now asks before a restart throws away unsaved database changes or stops a file transfer.
- One score is below 4: Safety. If you turn automatic updates off and then try the sample data, the app downloads and installs a new version anyway.
- The sample data also forgets your look and text size, even ones you chose a minute earlier on the welcome.
- Three small things: switching to sample data stops an update download without a word, the problem report window hides the last lines of the text, and the front page of the project says updates are only "offered".
- To do: make the sample data keep your update and look settings.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Walked the welcome at both ways in (signed out, sample data), a pretended update through check by hand, download, ready and restart question, What's new (by hand and by itself after an update), the problem report and the note after a crash. |
| Clarity | 4 | Dialogs name the thing and the action ("Roll back and restart?", "Stop and restart?", "Restart to use 0.0.2?"). The promise about IAM now matches what the app does. One sentence on the project's front page is off (finding 5). |
| States | 4 | Saw signed out, not checked yet, available, downloading with a percentage, installed, a build that does not update itself, automatic updates off, and the crash note, which shows once. A failed or "newest" check was not shown to me. |
| Speed | 4 | Welcome, Settings, Cmd+K and the dialogs answered without a wait I could notice. The download shows progress and the app stays usable. |
| Keyboard | 4 | Tab reaches every choice on the welcome. Cmd+K finds "own account" and "sample" and Enter runs the command. The restart warnings start on "Keep it open" and Escape closes every window I opened. |
| Look | 4 | Welcome in light at 1000x700, and Settings, What's new and the report in dark and light: nothing crowded or unreadable. The report text is cut mid-way (finding 4). |
| Safety | 3 | Unsaved changes and file transfers are now protected. A person's "don't update by yourself" is not kept in the sample data (finding 1). |

The bar is 4 or higher on every score, so the release does not pass this round.

## Findings from review 3

1. **Restart loses unsaved database changes: fixed.** With 19 changed rows not committed, the Settings button, Cmd+K "sample" and "Use your own account" all ask "Roll back and restart?" and name the query. A running file download asks "Stop and restart?". An update download is not covered (finding 3 below).
2. **Promise of IAM changes: fixed.** What's new, the README and the release notes say "see who has access to what, and what changed".
3. **Cmd+K "own account" opened a service account: fixed.** "Use your own account" is first, and Enter leaves the sample data.
4. **"You're ready" sentence: fixed.** "No tracking. The app talks only to Google Cloud, and to GitHub for new versions."

## Findings

1. **Medium. The sample data updates the app even when automatic updates are off.** Steps: with `GCLOUD_UI_PRETEND_UPDATE=1`, Settings, Updates, switch "Update automatically" off, then About, "Try with sample data", and wait about ten seconds. What happened: in the restarted app the switch was on again, and 0.0.2 was downloaded and installed without any click ("0.0.2 is installed. It starts when the app restarts.", "Update ready" in the top bar). What should happen: sample data keeps the person's update choice, or never looks for updates at all. Seen with the pretended update; from the code, a release build does the same with a real one.

2. **Medium. The sample data forgets your look and text size.** Steps: start signed out with `GCLOUD_UI_ONBOARDING=1`, on the welcome choose Light and Blue and press Cmd+= , finish, then "Try with sample data" on the sign-in screen. What happened: the app came back dark, green and at the normal text size. What should happen: it looks as you just set it. Likely the same cause as finding 1: the sample data starts from fresh settings.

3. **Small. Switching to sample data stops an update download without asking.** Steps: Settings, Updates, "Download and install", then "Try with sample data" while it shows a percentage. What happened: the app restarted at once. What should happen: it asks as it does for a file transfer, or says the download will start over. Nothing of yours is lost, only the download.

4. **Small. The problem report window hides the end of what will be sent.** Steps: after a crash, "Report a problem", at 1440x900 or 1000x700. What happened: the text box ends half-way through the crash lines; the last line and the line saying where it broke are below the edge, although the window has empty room under it. What should happen: since "Anyone can read it once it is sent", the whole text is visible without scrolling, or the box is taller.

5. **Small. The README says updates are offered, but by default they are installed.** `README.md` says "The app looks for new versions and offers to install them." With the default settings it downloads and installs by itself and only asks about the restart, as the Settings screen itself says.

## What works well

- The restart warnings are clear: they list exactly which query or file is affected, and start on "Keep it open".
- The update flow is calm: progress in Settings, a small "Update ready" button, and "Later" changes nothing.
- The crash note appears once, and the report shows its text before anything leaves the app.

## Not checked

- The real updater: a real release from GitHub, the signature check, replacing the app, and a failed or "you have the newest version" check.
- Every button that opens a browser or Finder, including "Open on GitHub", "Open the download page", "Sign in" and "Licences". The website was not reviewed.
- The Mac menu bar, the signed app, Windows and Linux.
- A database change across the whole table (partitioned) still running during a switch to sample data.
- No tests, build or `gcloud` command were run, as asked.

# Review of the first public release additions, round 1

## TL;DR

- This looks at what a new person sees first, how they get a new version, and how they report a problem.
- Restarting for an update is careful: it asks before undoing unsaved database changes or stopping a download, and a typed query is still there afterwards.
- Two serious keyboard faults: on the welcome, Enter on "Skip" or "Back" moves forward instead; in Settings, the Tab key moves to controls that are off the screen.
- The sample data can be tried only from the welcome, so a person who skips it and has no Google tool installed cannot get back to it.
- It does not pass yet: every score should be 4 or higher, and three are lower.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 3 | Welcome to sample data and to the project list both worked. Check, download (automatic and manual), ready and restart worked. But sample data is offered in one place only, and Cmd+K knows nothing about updates. |
| Clarity | 3 | Update and restart wording is plain and exact. "Report a problem" does not say what it shares or that it opens a browser. "Try with sample data" looks like a line of text. |
| States | 4 | Saw signed in, signed out, gcloud missing, slow gcloud, checking, available, downloading, ready, a build that doesn't update itself, sample data and the note after a crash. "Newest" and "failed" updates could not be produced. |
| Speed | 4 | Every screen answered at once. The download shows a percentage and a bar, and the app stays usable meanwhile. |
| Keyboard | 2 | Enter on Skip and Back does the wrong thing. In Settings the focus leaves the screen. Size keys do nothing on the welcome. |
| Look | 4 | Calm, aligned and readable in light and dark, at 1440×900 and 1000×700. A few small faults below. |
| Safety | 4 | "Roll back and restart?" and "Stop and restart?" have "Keep it open" focused. The open metadata editor blocks the update button. Query text survives the restart. Sample data is labelled on every screen seen. |

## Findings

1. **Serious. Enter on "Skip" or "Back" goes forward.**
   - Steps: open the welcome. Press Tab until "Skip" has the focus ring, then press Enter. Separately: go to step 3, click "Back", press Shift+Tab twice until "Back" is focused, then press Enter.
   - Happened: "Skip" went from step 1 to 2, 2 to 3 and 3 to 4. "Back" on step 2 went to step 3.
   - Should: Enter presses the focused button. It should continue only when nothing else is focused.

2. **Serious. In Settings, Tab moves to controls you cannot see.**
   - Steps: 1000×700, Cmd+, then press Tab 13 times.
   - Happened: "Check now" had the focus, but the page still showed the top (Look, Queries). The Updates section was off the screen. Enter started a check and a download with nothing visible changing except, later, a small icon in the top bar.
   - Should: the page scrolls so the focused control is always visible.

3. **Medium. The sample data cannot be reached again.**
   - Steps: on a Mac without gcloud, open the welcome and press "Skip" (or finish it, or try the sample data and then press "Use your own account").
   - Happened: the screen "gcloud is not installed" offers no sample data. Settings has none. Cmd+K "sample" says "Nothing matches". The right arrow key on the last step also closes the welcome for good.
   - Should: "Try with sample data" is also on the setup and sign-in screens, in Settings and in Cmd+K.

4. **Medium. A person cannot tell what a problem report shares.**
   - Steps: look at Settings, About, and at the note "Something went wrong last time".
   - Happened: "Report a problem" is a plain button. Nothing says it opens GitHub in the browser, or what is filled in (version, system, where the app crashed). "Sends no report by itself" does not answer this. The button was not pressed.
   - Should: show the exact text first, with "Open on GitHub" and "Cancel", and say that the report will be public. At least add one sentence and the outside-link icon.

5. **Medium. Cmd+K cannot find the update actions.**
   - Steps: Cmd+K, type "update", then "restart".
   - Happened: "Nothing matches. Try fewer letters." both times.
   - Should: "Check for updates" always, and "Restart to update" when one is ready. "What's new" and "Report a problem" are already there.

6. **Small. The sign-in step points the wrong way.**
   - Steps: welcome step 3, signed out or without gcloud.
   - Happened: "Try with sample data" looks like a centred line of text until it gets focus. "Continue" stays the green primary button, and nothing says that signing in can be done later.
   - Should: give sample data a visible button border. When not signed in, say "You can sign in later" or make signing in the primary action.

7. **Small. The size keys do nothing on the welcome.**
   - Steps: welcome, press Cmd+= several times.
   - Happened: nothing grew. The same keys enlarge the main window.
   - Should: the welcome grows too. A person who needs larger text needs it first here.

8. **Small. In a narrow window the update button reads as "download".**
   - Steps: let an update finish, make the window 1000 wide.
   - Happened: the top bar shows only a down-arrow icon, the same kind used for downloading files.
   - Should: keep the words "Update ready", or use a restart icon with a dot.

9. **Small. The download line has a colour that matches nothing.**
   - Steps: dark, green theme, Settings, Updates, while downloading.
   - Happened: "Downloading 0.0.2: 12%" is violet, like a link, above a green bar.
   - Should: ordinary text colour.

10. **Small. The crash note stays on top of the page.**
    - Steps: start after a crash (made here with a test crash file), then open Settings.
    - Happened: the note was still there after more than 15 seconds and covered the text of the "Time" setting. After an update it also appears together with "What's new". It was gone after the next start.
    - Should: keep it clear of page content, or show it as a line in About once it has been seen.

## What works well

- The restart questions name the query, the project and the number of rows, or the file being downloaded.
- A typed, unsaved query was still there after the update restart.
- "The app never restarts by itself" is said where the switch is, and the manual way ("Download and install") works.
- The welcome updates from "Not signed in yet" to "Signed in as …" with "Check again", and the missing-gcloud step gives the command with a copy button.
- "Sample data: nothing here is real" with "Use your own account" is clear and always in view.

## Not checked

- The real updater, its signature check and a failed or "newest" result.
- The buttons that open a browser: "Sign in", "How to install", "Other ways to install", "Open the download page", "Report a problem", "Licences".
- The Mac menu bar.

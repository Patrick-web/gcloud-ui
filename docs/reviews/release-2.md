## TL;DR

- This is the second review of what was added for the first public release. All ten findings of the first review are fixed, as far as I could try them.
- Look scores 3. In a small window on a production project, the waiting update pushes the menu button at the top right half off the screen.
- The other points are smaller: the problem report window does not show which button Enter presses, and leaving sample data is not in Cmd+K.
- Restarting for an update with unsaved changes is done very well.
- To do: fix finding 1, then ask for another review.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Walked the five welcome steps, signed in, signed out and without gcloud. Opened sample data, ran a pretended update through download, ready and restart, switched automatic updates off and installed by hand, read What's new, opened the problem report and saw the note after a crash. |
| Clarity | 4 | Every screen says what it is and what happens next. Sample data is marked on each screen I visited, the report says that anyone can read it, and the restart question names the query and rows that would be lost. |
| States | 4 | Saw not checked, downloading with a percentage, available, installed, and a build that cannot update itself. Signed out and no gcloud each have their own welcome step. A failed update was not shown to me. |
| Speed | 4 | Dialogs, Settings, Cmd+K and the welcome steps reacted without a wait I could notice. The download shows progress and leaves the app usable. |
| Keyboard | 4 | Tab, Enter, Escape and Cmd+K did the jobs, focus was visible in the welcome, and Settings scrolls to the focused control. The report window is the exception (finding 2), and finding 3 is a missing command. |
| Look | 3 | Calm and even in light and dark at 1440 and 1000 wide, and the welcome still fits after zooming three times. The top bar is cut off at 1000 by 700 once an update is ready (finding 1). |
| Safety | 4 | Restart with an open transaction asks twice, with "Keep it open" focused, and Escape leaves the transaction as it was. Sample data is read-only. The report shows its exact text and sends nothing itself. |

## Findings

1. **Medium. The menu button is cut off when an update is ready.** Steps: a window of 1000 by 700, a production project, open Spanner database `orders`, switch editing on, with an update downloaded. What happened: the top bar holds the project, "PRODUCTION", the instance, the database, the account button, "Update ready", "Editing on" and search; the "⋯" menu button at the far right is cut off by the window edge, and the account button sits tight against the database arrows. It should stay whole, for example by shortening "Update ready" to its icon or the breadcrumb names when space runs out.

2. **Small. The problem report window does not show what Enter will do.** Steps: Settings, "Report a problem". What happened: no button has a visible focus ring, in light or dark, yet Enter presses "Open on GitHub" and closes the window. A person who presses Enter to close it gets their browser opened. It should show the ring on the button Enter presses, or start on "Cancel".

3. **Small. Leaving sample data is not in Cmd+K.** Steps: in sample data, press Cmd+K and type "use your", "leave" or "sample". What happened: "Nothing matches". Typing "own account" lists only service accounts. "Use your own account" should be a command there too. The button in the strip is always visible, so nobody is stuck.

4. **Small. "Try with sample data" looks like plain text on the setup screen.** Steps: start without gcloud, press Skip. What happened: under "Check again" and "Other ways to install", it has no border or other sign that it can be pressed. On the welcome step it is a bordered button, and it should look the same here.

5. **Small. The last welcome step still offers "Skip".** Steps: go to "You're ready". What happened: "Skip" sits opposite "Open GCloud UI" although there is nothing left to skip. It should be gone on this step.

6. **Small. The step dots are faint.** Steps: any welcome step, mostly in dark. What happened: the four dots that are not current are barely visible against the page, so it is hard to see how many steps are left. They should have more contrast.

## What works well

- The restart question for unsaved work: it names the query, the project, the row count and the table, and the safe answer is focused.
- The welcome works with the keyboard, zooms, and lets a person try the app before signing in.
- "Update ready" says it in words, and the app does not restart while something is unsaved without asking.
- The report window shows the whole text before anything leaves the Mac.
- The note after a crash is short, covers nothing important and goes away by itself.

## Not checked

- The real updater, the signature check, and what a failed or "you have the newest version" result looks like.
- Restarting into sample data and back from a real click: it starts a new copy of the app, which the driver cannot follow. I started sample data directly instead.
- Buttons that open the browser or Finder, and the Mac menu bar. One exception: while testing finding 2, I pressed Enter on the report window, which probably opened an unsent report page in the browser. Nothing is sent unless someone submits it.

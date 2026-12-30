# Review of the first public release additions, round 3

## TL;DR

- This is the third review of what was added for the first public release. The six findings of round 2 are fixed.
- One serious fault: switching to sample data, or back to your own account, restarts the app at once and throws away database changes that were not saved. It does not ask first.
- The "What's new" window says the access tool can change who has access. It cannot, and the app should not promise it.
- It does not pass yet: Safety scores 2 and Clarity 3, and every score should be 4 or higher.
- To do: fix findings 1 and 2, then ask for another review.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Walked the welcome signed out and without gcloud, the setup screen, sample data, a pretended update through download, ready and restart, What's new, the problem report and the note after a crash. |
| Clarity | 3 | Update, restart and report wording is plain and exact, and sample data is marked. "What's new" promises a way to change access that does not exist (finding 2). |
| States | 4 | Saw signed out, gcloud missing, downloading with a percentage, installed, a build that does not update itself, automatic updates off and the crash note, which goes away by itself. A failed or "newest" check was not shown to me. |
| Speed | 4 | Welcome, Settings, Cmd+K and the dialogs answered without a wait I could notice. The download shows progress and the app stays usable. |
| Keyboard | 4 | Tab and Enter press the focused button in the welcome ("Skip" closes it), size keys work there, Cmd+K finds update, restart and sample data commands, and the restart question has "Keep it open" focused. |
| Look | 4 | Calm and aligned in light and dark at 1440 and 1000 wide. The fullest top bar at 1000 by 700 stays whole, also after zooming three times. |
| Safety | 2 | Restarting for an update asks before undoing changes, from all the places I tried. The restarts for sample data and own account do not ask (finding 1). |

## Findings

1. **Serious. Changing between sample data and your own account loses unsaved database changes without a word.** Steps: project `northwind-prod-4481` marked as production, database `orders`, run `UPDATE Orders SET Note = 'x' WHERE Status = 'LATE' AND Total > 890`, choose "Switch on and run", and leave the 19 changed rows not committed. Then do any one of: (a) Settings, About, "Try with sample data"; (b) Cmd+K, "sample", Enter; (c) while in sample data, with such a transaction open, click "Use your own account". What happened: in all three the app quit and started again at once, with no question, and the transaction was gone with it. (a) and (b) happened on a production project; (c) in the sample data's copy of it. What should happen: the same question as for an update, "Roll back and restart?", naming the query and rows, with "Keep it open" focused. The same should hold for a running download; I did not try that one.

2. **Medium. "What's new" promises something the app does not do.** Steps: Settings, "What's new". What happened: it says "IAM: see who has access to what, and change it with care." With editing on, the IAM Access list offers no way to add, remove or change anything, and the tool is meant to be read-only. It should say what the tool does, for example "see who has access to what, and what changed". The same sentence is in `README.md`.

3. **Small. Cmd+K "own account" opens a service account on Enter.** Steps: in sample data, on IAM, press Cmd+K, type "own account", press Enter. What happened: IAM matches are listed above the command and the first of them is selected, so Enter opened the account `legacy-export` instead of leaving sample data. When the typed words match a command's name, the command should be first.

4. **Small. One sentence on the last welcome step is hard to read.** Steps: welcome, "You're ready". What happened: "No tracking. Only Google Cloud, and GitHub for new versions, hear from the app." has to be read twice. It should say, for example, "No tracking. The app talks only to Google Cloud, and to GitHub to look for new versions."

## What works well

- The restart question for an update, from Cmd+K and from Settings: it names the query, the project and the row count, and Enter keeps the work.
- The problem report shows its whole text, says that anyone can read it, starts on "Cancel", and Escape closes it.
- The top bar with an update waiting keeps every button in a small window.
- The welcome works with the keyboard and lets a person try the app before signing in.

## Not checked

- The real updater, the signature check, and a failed or "you have the newest version" result.
- Buttons that open the browser or Finder, and the Mac menu bar.
- How the newly started app looks after a real restart: the driver cannot follow it. I saw that a new process started, stopped it, and looked at sample data by starting the app with it directly.

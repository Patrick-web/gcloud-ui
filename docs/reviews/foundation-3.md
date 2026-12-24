# Foundation, review round 3

## TL;DR

- The shell passes: all seven scores are 4. None is 5.
- Of the 11 findings of round 2, 10 are fixed and 1 is partly fixed. I found no serious problem.
- Fix finding 1 first. If Enter arrives in the same instant as the editing shortcut, editing goes on in a production project without a real answer. I could only cause it with scripted keys. With separate key presses it never happened.
- One shortcut still walks past the sign-in page into the project, and from there editing can be switched on while signed out.
- At the largest text size in a small window, the selected line in Cmd+K can be out of sight.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Cmd+P, a name and Enter showed the new project's answer in 0.18 to 0.23 seconds with the stand-in cloud. Cmd+P then Enter goes to the previous project, also with a favourite set. Words in any order and typed ids work. Finding resources in Cmd+K is still open and known (F026), so 5 is not possible yet. |
| Clarity | 4 | Project, production word and editing state stay visible at 1000x700 and at 150%. Long names keep their end, so "(Europe West)" stays readable. The status bar now says "session expired" or "no connection". Two sign-in messages disagree with each other (4). |
| States | 4 | I caused no permission, quota, offline, expired, signed out, no gcloud, slow login, slow load, cancelled load and an empty project. Each had its own words and next step, and old data stayed. Cmd+1 replaces the sign-in and login-check pages with the work area (2). |
| Speed | 4 | Layers opened in 0.04 to 0.07 seconds. A slow project's late answer did not appear under the next project. Twelve quick switches ended on the right project with the right data. A refresh keeps the data and can be cancelled. Very large lists could not be judged in the shell. |
| Keyboard | 4 | Project switching, sign-in help, settings and the editing question work without a mouse, and the focus ring is clear. Cmd+K now has appearance, size, favourite, copy id and cancel. The selected line can leave the screen at 150% (3). |
| Look | 4 | One calm system in light and dark, with aligned lists and a strong production bar. Settings, questions and lists fit at 150% in 1000x700, except the cut list in 3. One title bar detail is uneven (5). |
| Safety | 4 | Read-only by default and after a restart. Questions start on Cancel or on "Mark as production". Marking a project switches editing off. The settings file is readable only by its owner and did not contain the made-up login token. Not 5 because of 1 and 2. |

Not judged, because no tool can change anything yet: previews of changes, typing a name to delete, and secret values. The window size and position after a restart could not be seen, because the driver sets its own size. I did not check the clipboard or where browser links lead.

## Findings of round 2

| Round 2 | Status | What I saw |
|---|---|---|
| 1. Enter twice marks as production and switches editing on | Fixed | After marking, a new question starts on Cancel, and the second Enter closes it. The same after clicking "Mark as production" with the mouse. A different, much narrower case is finding 1 below. |
| 2. Editing can be switched on while signed out | Partly | The shortcut does nothing on the sign-in page now. After Cmd+1 the Read-only button still does it, but the state is then visible. See 2 below. |
| 3. Sign in shows no reaction in a project with nothing loaded | Fixed | "Waiting for your browser" with Cancel. The first project shows the same login as waiting. |
| 4. A hanging login check has no way out | Fixed | After a few seconds: "gcloud is slow to answer", with Check again. Cmd+R also worked once gcloud answered. |
| 5. Palette misses actions and offers one that cannot work | Fixed | Sign in is offered when the session expired (seen in the photo) and left out without gcloud. `dark`, `larger`, `favourite` and `cancel` all work. |
| 6. A favourite takes away the quick way back | Fixed | The previous project was selected, below the favourite. |
| 7. Marking as production leaves editing on | Fixed | Editing went back to Read-only. |
| 8. Title bar cuts names where they differ | Fixed | Names and ids are cut in the middle. |
| 9. Messages | Fixed | No raw gcloud text, connection state in the status bar, the age of the data ("just now"), the permission named after a 403, and the rule about spaces and capitals. |
| 10. "Not in the list" gets in the way | Fixed | `northwind` no longer offers it. `northwind-prod` still does, but below the real match, which is reasonable. The stand-in cloud answers for any id, so I could not see a wrong id being kept out of Recent. |
| 11. Names for screen readers | Fixed | Stars name their project, and the switch is called "Keep query history". |

## Findings

1. **Medium: Enter in the same instant as the editing shortcut switches editing on in a production project.**
   - Steps: open `northwind-prod-4481`, marked as production. Send both keys in one driver command: `key cmd-shift-e enter`.
   - Happened: "Editing on", 10 times out of 10. The question took Enter as yes before Cancel had the focus. It also happens in `atlas-services-staging`, which is not marked.
   - Limits: two separate commands, sent together or 1, 8 or 16 milliseconds apart, were safe in all 50 tries. The question for removing the production mark and the way through Cmd+K were also safe when I sent Enter twice in one command. I have not shown that a person can cause it by hand; a key macro might.
   - Should: Enter must do nothing in this question until a button has the focus, and mean yes only when "Switch editing on" has it.

2. **Medium: Cmd+1 walks past the sign-in page and the login check.**
   - Steps: (a) start signed out and press Cmd+1. Click Read-only, then "Switch editing on", then sign in. (b) `!login slow`, start the app, press Cmd+1 and wait 7 seconds. (c) Start without gcloud and press Cmd+1.
   - Happened: (a) the project opened around the sign-in message, with working buttons. Editing went on while signed out and was still on after signing in. In the same place Cmd+Shift+E did nothing, so the button and its shortcut disagree. (b) The page about the login was replaced by loading lines and "This is taking longer than usual", with only Cancel. The words about gcloud and Check again were gone. (c) The project opened, and Cmd+K offered Switch editing on.
   - Should: ignore Cmd+1 until the login works, as Cmd+P does there. The Read-only button and its shortcut should follow the same rule.

3. **Medium: at the largest size in a small window, the selected line in Cmd+K is out of sight.**
   - Steps: 1000x700, Cmd+= until 150%. Press Cmd+K, then Down 11 times. The same with Cmd+P and Down 12 times.
   - Happened: in Cmd+K no selected line was visible, so Enter would run something unseen. In Cmd+P the selected line was cut in half, and the help line at the bottom was missing. At five steps of Cmd+= the palette was still correct.
   - Should: make the list as high as the space that is left, so the selected line and the help line always show.

4. **Small: two places disagree about the login.**
   - Start with an expired session: the page says "Your Google Cloud session has expired", the status bar says "Not signed in".
   - Sign out while working, then refresh: the bar says "You are not signed in to Google Cloud", the status bar says "session expired".
   - While waiting for the browser in an open project, the status bar still says "session expired", although the first sign-in page says "Waiting for your browser" there.
   - Should: use the same words in both places.

5. **Small: the switched-off project button is only half grey.** Start with an expired session in a project whose name is known. The name is grey but the id beside it is bright, so the less important text stands out. Both should be grey.

## What works well

- Marking a project as production from the editing question: it asks again with the stronger words and starts on Cancel.
- One login for the whole app: every project shows the same waiting state, with a way to cancel.
- Late answers stay with their own project, also when switching quickly.
- Failed refreshes: the reason, the permission, the age of the data and Try again in one line, with the data still there.
- Middle cuts in long names keep regional copies apart.
- Cmd+K now reaches the small actions too, and shows their shortcuts.

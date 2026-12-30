# Scheduler and Tasks: review, round 2

## TL;DR

- The four daily jobs all work, with the mouse and with the keyboard, and most problems from round 1 are fixed.
- One safety rule is not met: a secret that you choose to show stays on screen and never hides itself. This puts Safety at 3.
- Smaller problems: old messages pile up, some text is cut in a small window, and the command menu (Cmd+K) is still awkward in places.
- Next: fix finding 1, then review again.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Found the failed night run in the first row with its reason and time, ran and paused and resumed jobs and queues, sent one task, opened a queue of 1,284 tasks, followed "Earlier runs in Logs" to the right filters, exported both views. |
| Clarity | 4 | Schedules are in words with the cron line and time zone below, times in the panel name their zone, paused queues say "Not while paused", late tasks say how late. Some text is cut in a small window (finding 3). |
| States | 4 | Saw first load with Cancel, refresh with stop, refresh failure with the old rows kept and "Try again", one location failing ("At least 4 jobs"), no permission, API switched off, expired session, empty project, filtered to nothing, a lost answer and a refused change. |
| Speed | 4 | Lists and the 1,284-task queue opened at once. A slow run or pause says "Asking Google to…" and greys the buttons until it ends. |
| Keyboard | 4 | Did each job with the keyboard only: arrows, Enter, Esc in three steps, Cmd+F, Cmd+R, Cmd+E, Cmd+K, Shift+Tab to the view switch. Gaps in findings 4 to 7. |
| Look | 4 | Calm and even in light and dark, at 1440 and 1000 wide. State is icon, word and colour. Cut text and stacked messages in narrow cases (findings 2 and 3). |
| Safety | 3 | Read-only by default, each change says what will happen, production asks for the project name, lost answers say "may or may not have been sent", exports held no bodies or tokens. But a revealed secret does not hide itself (finding 1). |

## Findings

1. **Serious. A revealed secret stays on screen for good.** Steps: open the queue `payment-capture`, open the task `capture-ord_77188`, press "Show secrets", wait 90 seconds. What happened: the bearer token was still shown in full, and there is no "Hide secrets" button. Only leaving the task and opening it again hides it. What should happen: it hides itself after a short time (brief, section 6: secrets "hide themselves again"), and a "Hide secrets" button hides it at once.

2. **Medium. Old messages pile up and follow you to other pages.** Steps: switch editing on, run or resume something, then open other jobs and queues. What happened: up to three messages stood on top of each other, such as "Resumed payment-capture" and two "Sent capture-…". A message about the job `expire-baskets` was still there on a queue page and on the queue list more than a minute later, covering part of the open panel. What should happen: success messages leave by themselves, and a new page is not covered by messages about something else.

3. **Small. The reason and the schedule are cut in a small window.** Steps: make the window 1000 wide, or 1000 by 700 and zoom in three times (Cmd+=); open a queue or the job list. What happened: "Failed: Resource exhausted: HTTP 429 Too…", "Failed: Deadlin…" and "Every 30 minutes from 09:00 t…". The same happens at 1440 wide with a panel open. What should happen: the reason for a failure is never cut; wrap it or give it more width.

4. **Small. Cmd+K puts other tools first.** Steps: on Scheduled jobs press Cmd+K with nothing open. What happened: "Choose a database…", "Open another bucket…", "Find an account" and "Find a role" stand above this tool's entries, and Enter goes to "Switch project". What should happen: jobs, queues and this tool's actions come first while you are in this tool.

5. **Small. Cmd+K cannot switch between jobs and queues, and its empty answer misleads.** Steps: press Cmd+K and type "task queues", or type "run now" with no panel open. What happened: "Nothing matches" with "Try fewer letters. Tasks are found once their queue was opened." What should happen: "Task queues" and "Scheduled jobs" are commands, and the hint about tasks shows only when someone may be looking for a task.

6. **Small. Enter does nothing in the find box.** Steps: press Cmd+F, type "weekly" (or "mail-01200" in the queue `emails`), press Enter. What happened: one row is left and nothing opens; you need the down arrow and then Enter. What should happen: Enter opens the first match.

7. **Small. Focus jumps to the find box after a question.** Steps: with the mouse, confirm "Switch editing on" or "Run now". What happened: the focus ring was then in the find box, not on the button or row you were using. What should happen: focus returns to where it was.

8. **Small. The revealed body loses its layout.** Steps: as in finding 1. What happened: the hidden view shows the body over several indented lines, and "Show secrets" turns it into one unbroken line that wraps in the middle of the token. What should happen: the same layout, with only the hidden value filled in.

## What works well

- The job list answers "did last night's run happen?" without a click: failed runs come first, with the reason and how long ago.
- Questions are exact: running a task in a paused queue says that it is sent even so, and Cancel has the focus outside production.
- A refused change names the missing permission and the role that gives it.
- The footer says when the list was read, the header says how many and in which locations, and it says "At least" when a location failed.
- Since round 1: first load can be stopped, a queue leads back to the queue list, paused and late times read correctly, and tokens are hidden until asked for.

## Not checked

- Copy actions (including "Copy body" and whether a copied secret is cleared later), so as not to overwrite the clipboard of this Mac.
- A real loss of network, 100,000 rows, very long names (none in the made-up data), column resizing, right-click menus.
- Console links, "Enable in the console" and other buttons that leave the app.

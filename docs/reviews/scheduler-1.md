# Scheduler and Tasks: review, round 1

## TL;DR

- All four main jobs work, and the questions before a change are careful and clear.
- When Run or Pause is slow, or the first load is slow, the screen does not say what is happening or let me stop it.
- From inside a queue there is no obvious way back to the list of queues with the mouse.
- Some things are hard to read right: one common timetable is shown as code, times have no time zone, and a paused queue still promises a next try.
- Clarity, States and Speed scored 3, below the 4 needed, so these need fixing and a second round.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | The failed job is first, in red, with its answer and age. Ran and paused a job, paused a queue and sent one task, each in a few steps. Sorting, filtering and export work, and the tool kept its place when I switched tools. |
| Clarity | 3 | Lists and questions read well. One cron line is shown raw, panel times have no zone, a paused queue shows future tries, and there is no crumb back to the queues. |
| States | 3 | Empty, filtered to nothing, no permission, API off, failed refresh, expired sign-in, lost answer and a refused run are all well designed. A change that is still waiting for its answer has no state at all, and the first load has only grey bars. |
| Speed | 3 | A queue of 1,284 tasks opened without trouble, and old rows stay during a refresh. A slow first load could not be stopped, and a slow run gave no feedback. I did not measure 100,000 rows. |
| Keyboard | 4 | Ran a job with the keyboard only, including the typed project name. Esc goes back step by step and Cmd+K offers the actions of what is open. Focus jumps to the search box after dialogs. |
| Look | 4 | Calm and consistent in light, dark, 1000 by 700 and zoomed. Small faults: stacked notices, a cut sidebar name, a very wide first column. |
| Safety | 4 | The production badge is always there, read-only is the default, each change says what it will do and needs the project name, and a lost answer is not sent again. A token in a task body is shown in clear. |

## Findings

1. **Medium: a slow Run or Pause shows nothing.** Switch editing on, open `nightly-invoice-run`, press "Run now", type the project name and confirm, with the run answer delayed by 9 seconds. The dialog closes, "Run now" and "Pause" turn grey, and nothing else changes: no spinner, no "Running…", no way to stop. It looks the same as read-only. It should say at once that the run is being sent, and keep saying so until the answer arrives.

2. **Medium: the first load cannot be stopped.** Delay the job list by 20 seconds and open the tool (Cmd+6), or open the project `slow-archive-19`. After 4 and 7 seconds there are only grey bars, with no text and no stop button. A refresh of loaded rows does show "Refreshing" with a cross. The first load should offer the same, as the tool's document says it does.

3. **Medium: no visible way from a queue back to the queues.** Open Task queues, then `payment-capture`. The path bar shows the project and `payment-capture`, with no "Task queues" step, and the page has no back control. Clicking "Scheduler and Tasks" in the sidebar leaves me in the queue. Clicking the project name takes me to Scheduled jobs, the wrong view. Only Esc goes to the queues. The path should read `Project / Task queues / Queue`, with "Task queues" clickable.

4. **Medium: a common timetable is not put in words.** Look at `rebuild-search-index`. The list shows `0,30 9-17 * * 1-5`, and the panel has no "When" line. It should say something like "Every 30 minutes from 09:00 to 17:30, Monday to Friday".

5. **Medium: tries are promised that will not happen, or are already past.** With editing on, pause `payment-capture`. The page says "Paused: nothing is sent", while the tasks still show "in 1 minute" and "in 2 minutes" under "Next try". Jobs correctly say "Not while paused". Also, every task I saw in `emails` shows a "Next try" about 14 minutes ago. A paused queue should say "Not while paused", and a late task should say "due" or "overdue".

6. **Medium: panel times carry no time zone.** Open `nightly-invoice-run`. "Time zone Europe/Berlin" and "Every day at 02:00" sit next to "Next run 30 Dec 2026, 18:54". I cannot tell which zone the date is in, and it does not look like 02:00 anywhere I would expect. Each date should name its zone, and the next run should show the job's own time too.

7. **Small: a token in a task body is shown in clear.** Open `payment-capture`, select `capture-ord_77188` and press Enter. The body shows `"auth": "Bearer ya29.…"` in full, ready to be seen on a shared screen. Values that look like tokens should be masked until revealed.

8. **Small: focus is lost after a dialog.** Open a job's panel, switch editing on or confirm "Run now". When the dialog closes, focus is in "Find a job". It should return to the button or row I came from.

9. **Small: the job list does not show the location.** Jobs sit in different locations (the panel says `europe-west1` for one), but the list has no location column, and the line under the list does not say which locations were read, as the tool's document promises.

10. **Small: Cmd+K puts other tools first and hides why tasks are missing.** In this tool, press Cmd+K. "Choose a database…" and "Open another bucket…" are listed first, so Enter opens one of them, and the hint text does not mention jobs or queues. Typing `capture-ord` before opening its queue says nothing matches. This tool's actions should come first, and the empty result should say that only tasks of opened queues are searched.

11. **Small: old notices pile up and cover the panel.** Run a task with the answer lost, then with permission refused, then successfully. Three notices are stacked, and "The answer was lost" and "Could not run" still show beside "Sent". A success for the same task should replace them.

12. **Small: the sidebar cuts the tool's name.** Press Tab into the sidebar. It reads "Scheduler and Ta…". The name should fit.

13. **Small: rough wording and numbers.** `reindex` reads "1000 at once" (the table says 1,000) and "1 s to 1 s apart". Empty queues read "0 of 0 tasks, next first", and an empty project reads "0 jobs, failed first". These should read "1,000", "1 s apart", "No tasks" and "No jobs".

## What works well

- The failed job is at the top with the reason and when, so "did last night's job run?" is answered without a click.
- Each question says what will really happen ("Runs that are missed are not made up"), keeps the button off until the project name is typed, and Enter on a wrong name does nothing.
- A lost answer says the task "may or may not have been sent", and a refused run names the permission and the role.
- A failed refresh or an expired sign-in keeps the rows and offers "Try again" or "Sign in".
- The empty, no permission and API off pages say what to do next.

## Not checked

Right-click copy and column resizing (the driver has no command for them), very long names (the test data has none), offline, and 100,000 rows.

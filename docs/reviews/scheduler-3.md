# Review of Scheduler and Tasks, round 3

## TL;DR

- The tool passes: every score is 4.
- The worst fault of last time is fixed: a secret that was shown now hides itself again.
- Two medium faults are left: the small box with a queue's settings can get stuck open, and an empty paused queue does not say that it is paused.
- Three small faults are left, about where the keyboard goes, cut-off text and a reason that needs a mouse to read.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Ran, paused and resumed jobs and queues, opened a queue with 1,284 tasks, found one by its number, read bodies, exported jobs and tasks. |
| Clarity | 4 | Failed job comes first with its reason and age, schedules read as words with time zones. One empty paused queue does not say it is paused. |
| States | 4 | Saw first load with Cancel, slow refresh, failed refresh with old rows kept, switched-off API, expired session, lost answer, and no permission for both lists. |
| Speed | 4 | Opening another queue while one was still loading showed the right tasks, with no late overwrite. A slow run left the rest of the app usable. |
| Keyboard | 4 | Arrows, Enter, Esc, find then Enter, Cmd+K actions and export with ⌘E work. The queue settings box can block Esc (finding 1). |
| Look | 4 | Calm and aligned in the photos at both sizes, in light and dark. Some text is cut in the narrow window. |
| Safety | 4 | Read-only blocks changes, production asks for the typed name, a shown secret hides within 35 seconds, a lost answer is not sent again. |

## Findings

1. **Medium. The queue's "Details" box gets stuck and Esc stops working.** Steps: Task queues → `payment-capture` → click "Details" → press Tab → press Esc three times. What happened: Tab moved the focus behind the box to the project button in the title bar, the box stayed open over the "Answer" column, and none of the three Esc presses closed it or did anything else. Without the Tab, Esc closes it. What should happen: Tab stays in the box or closes it, and Esc always closes it.

2. **Medium. A paused queue with no tasks does not say it is paused.** Steps: Task queues → `reindex` (shown as "Paused" in the list). What happened: the page says "reindex, No tasks" and "Nothing waits in this queue now". The only hint is that the button reads "Resume queue". What should happen: the header says "No tasks, paused", as `payment-capture` says "3 tasks, paused" after it is paused.

3. **Small. After a question is answered, the keyboard lands in the find box.** Steps: Scheduled jobs → select the first job → Cmd+K "run now" → type the project name → Enter. What happened: the job ran and its panel stayed open, but the focus was in "Find a job". The down arrow still moved the selection, but typed letters would go into the find box. The second review reported this. What should happen: the focus goes back to where it was before the question.

4. **Small. Text is cut in the narrow window and beside the panel.** Steps: Scheduled jobs at 1000 wide, or at 1440 wide with a job open; then 1000×700 and Cmd+= three times. What happened: "Every 30 minutes from 09:00 to 17:30..." and the job descriptions are cut. Zoomed in, the failure reason reads "Failed: Deadli" at the window edge and the State column is off screen. What should happen: the failure reason and the state stay readable, for example by wrapping or by dropping a less important column.

5. **Small. A keyboard user cannot read why a button is off.** Steps: a read-only project → open a job → press Tab through the panel. What happened: Tab skips "Run now" and "Pause", and the reason shows only when the mouse is over them. The title bar does say "Read-only", and Cmd+K "resume" does offer to switch editing on. Little text above the lists was the user's choice, so this is not a reason to bring the line back. What should happen: the disabled buttons can take focus and show the same tip.

## What works well

- Revealed bodies keep their layout and hide again by themselves.
- Find and then Enter opens the first match, also among 1,284 tasks.
- A lost answer says plainly that the job may or may not have changed, and asks you to look before trying again.
- Switching editing on from "run now" leads straight to the question about that job.
- A failed refresh keeps the old rows and says what went wrong.

## Not checked

- Copy actions, column resizing and right-click menus.
- Lists with 100,000 rows, very long names, and no network.
- Whether clicking outside the "Details" box closes it.
- Buttons that open the browser or Finder, and "Sign in", which were not pressed.
- No code was reviewed and no tests were run. Everything ran against the stand-in, never against real Google Cloud.

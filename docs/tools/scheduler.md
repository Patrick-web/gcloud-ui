# Scheduler and Tasks

## TL;DR

- This tool shows the jobs a project runs on a timetable, and the queues of requests that wait to be sent.
- A failed job stands at the top, with what the other side answered.
- It can run, pause and resume a job, pause and resume a queue, and send one task now.
- In a production project each of these asks for the project name. Nothing can be created, edited or deleted.

The approved mock-up is `../prototypes/schedule.html`. The plan is `registry-scheduler-plan.md`. Where the mock-up and `../DESIGN.md` differ, `DESIGN.md` wins.

## The jobs, ranked

1. **Did last night's job run?** See at once which job failed, when, and what the answer was.
2. **Run it again.** One job, now, without changing its timetable.
3. **Is something stuck?** Which queue is paused or filling up, and what its tasks were answered.
4. **Stop the bleeding.** Pause a job or a queue, and resume it later.

## What the web console does today, and where it wastes time

- The schedule is shown as a cron line with no words.
- The result of the last run is one word; the answer is in Logs.
- Scheduler and Tasks are two products with two location pickers.
- A task's details take three pages.

## Screens and how you move between them

Two views in one tool: "Scheduled jobs" and "Task queues". The path bar says where you are: `Project / Task queues / Queue`.

- **Columns** (the default): jobs, or queues then tasks, with the details filling the rest. "List" in the header shows the tables below.
- **Jobs:** name with its description below; the schedule in words with the cron line and time zone below; next run; last run (result and how long ago); state. Failed jobs first.
- **Job panel:** "Run now", "Pause" or "Resume"; the last run with result, answer and start; "Earlier runs in Logs"; the schedule; what it sends.
- **Queues:** name, waiting, oldest task, sends at most, at once, state.
- **One queue:** "Details" with its rate and retries, "Pause queue" or "Resume queue", and its tasks, next first: name, next try, tries, answer.
- **Task panel:** "Run now", next try, tries, last answer, what it sends, the body and "Copy body".

Below each list: how many, in which locations, and when it was read.

## Changes and their safety

| Action | What the question says | Button |
|---|---|---|
| Run a job | It sends the request once, straight away. The schedule does not change. | Run now |
| Pause a job | No runs until someone resumes it. Runs that are missed are not made up. | Pause job |
| Resume a job | It runs again at its next scheduled time. | Resume job |
| Run a task | It sends this task straight away, even if the queue is paused. If it succeeds, the task is gone. | Run task |
| Pause a queue | New tasks are still accepted and wait. Nothing is sent until someone resumes it. | Pause queue |
| Resume a queue | The waiting tasks are sent, up to the rate of the queue. | Resume queue |

- Read-only: the buttons are off and say why.
- Production: the project name is typed. Cancel has the focus.
- A lost answer is never sent again by itself. The page says that it may or may not have happened, and reads the job or queue again.

## Every state

| State | What is shown |
|---|---|
| Loading | Grey bars, with a button to stop |
| No jobs or no queues | What the service is for, and the command that creates one |
| No permission | The role to ask for and Google's permission name |
| API switched off | The usual page with the button that turns it on. Scheduler and Tasks are two APIs: one can be off alone |
| One location failed | The others, and a bar that names it and offers to try again |
| Queue numbers not readable | The queues, with a bar, and the two columns empty |
| Task body not readable | The task, and the permission that shows the body |
| Task already gone | Says it has run or was removed, and reads the list again |
| Refresh failed | Old rows stay, with a bar that says how old they are |

## Keyboard

`↑` `↓` move, `Enter` opens, `Esc` closes the panel, clears the search, then goes one level up. `⌘F` find, `⌘R` read again, `⌘E` export the list. Cmd+K finds jobs, queues and tasks that were read, and offers the actions of what is open.

## What a mistake would cost

High: a job run twice can bill twice or mail twice, and a paused queue stops real work. Hence the typed project name, the sentence that says what will happen, and no retry of a lost answer.

## Left out, and why

- Delete a task and purge a queue: the approved choice.
- Earlier runs of a job: Google keeps only the last one. The button leads to Logs.
- Creating and editing jobs and queues: rare, and usually done in code.

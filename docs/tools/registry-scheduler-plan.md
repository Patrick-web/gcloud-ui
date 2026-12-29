# Plan: Artifact Registry, then Scheduler and Tasks

## TL;DR

- Two new tools get built, the image and package browser first, then scheduled jobs and task queues, following the mock-ups you approved.
- The first tool only looks. The second can run, pause and resume things, so its safety checks are built and tested before its buttons.
- Three details are not confirmed in Google's documents yet. They are checked first and can change a column in the mock-ups.
- Each tool is finished, including one independent review, before the next one starts.
- For you: say whether I should commit the unfinished work already in the folder before this starts.

## 1. Rules for every step

1. Test first, see it fail, write the code, break it once to see the test fail.
2. After each group, run only the touched tests. At the end of each step, run all tests and the lint.
3. Drive the app, photograph light and dark at both sizes, and look at every photo.
4. Only made-up data and the stand-in cloud. No commit unless you ask.
5. One review per tool, at its end.

## 2. Step 0: check what Google really offers

| Question | What is known | If the answer is no |
|---|---|---|
| Does each image list show a version count and total size? | Size per image version and per repository is documented. Package and version fields are not read yet | Work them out from the image list, and say when the number is partial |
| Can queues show waiting tasks and the oldest task? | The stable Tasks API documents no such numbers. The beta one is not read yet | Use the beta API for these two numbers, or drop the two columns |
| Can we list across all locations at once? | Not stated on the pages read | Ask for the locations, then read each one |

Already confirmed: Scheduler keeps only the last attempt and has no list of earlier runs, so the "Earlier runs in Logs" button stays. Running a task that succeeds removes it. Seeing a task's body needs an extra permission (`cloudtasks.tasks.fullView`), so the panel needs a "you can't see the body" state.

## 3. Tool 1: Artifact Registry (only reads)

1. **Think.** `docs/tools/registry.md` and the behaviours in `docs/tools.json`, from the approved mock-up.
2. **Stand-in data.** Repositories of several formats, many versions, untagged images, long names, an empty project, a project with no permission.
3. **Client.** `crates/gcp/src/registry.rs`: repositories, packages, versions, images, with paging.
4. **Repositories page,** wired into the rail, the path bar, the palette and session restore.
5. **Packages, then versions,** with find, sort, refresh and the repository settings view.
6. **Version panel:** details, pull or install command by tag or digest, copy.
7. **States and keyboard:** loading, empty, no access, one location failing, arrows and Escape.
8. **Close:** all checks, photos, one independent review, fixes.

## 4. Tool 2: Scheduler and Tasks

1. **Think.** `docs/tools/scheduler.md` and behaviours.
2. **Stand-in data.** Failed, paused and never-run jobs; full, empty and paused queues; tasks with and without a visible body.
3. **Client.** `crates/gcp/src/scheduler.rs` and `tasks.rs`.
4. **Jobs list and panel,** reading only: schedule in plain words, time zones, last run, the jump to Logs.
5. **Queues and tasks,** reading only.
6. **Safety:** read-only switch, the question that asks for the project name in production, and what to say when the answer is lost on the way. A lost answer is never retried by itself, because a second send could run a job twice.
7. **Actions:** run, pause and resume for jobs; pause and resume for queues; run for a task.
8. **Close:** as for tool 1.

## 5. Risks

1. About 170 files and folders have uncommitted changes. New work mixed into them will be hard to separate.
2. The interface improvements plan still lists steps 10 and 11 as open. This plan assumes they wait.
3. Nothing is proved against real Google Cloud. Short checks for you go into `docs/VERIFY_WITH_REAL_GCP.md`.

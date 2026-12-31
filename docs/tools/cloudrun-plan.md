# Plan: Cloud Run

## TL;DR

- This is the plan for a tool that shows a project's services and jobs: what is running, what is broken, which version gets the visitors, and what changed between two versions.
- One click takes you from a service or a job run to its logs.
- The first version only looks. Running a job and moving visitors between versions come later, if you want them.
- A few points are not confirmed in Google's documents yet and are checked first. The biggest one is whether all regions can be listed in one request.
- Nothing is built by this plan. Section 10 has five choices with a default each; change any you disagree with.

## 1. The jobs, ranked

1. **Is my service healthy?** And if not, why did the last deploy fail?
2. **Get to its logs.** In the web console this means finding the service, its region and the Logs tab.
3. **What changed?** Compare the settings of two revisions (a revision is one deployed version).
4. **Which revision gets the traffic**, and what are the test addresses (tags)?
5. **Did the job run**, and how many of its tasks failed?

## 2. First version

| In | Out, and why |
|---|---|
| Services and jobs from all regions in one list | Deploying and editing settings: done by deploy tools |
| Status and the reason when not ready | Moving traffic, running or cancelling a job: see choice 1 |
| Revisions, traffic split and tags | Deleting anything |
| Compare two revisions | Worker pools and instances: a different kind of thing, seen less |
| Job runs and their tasks | |
| Settings, with secret-looking values covered | |
| Health graphs: requests, errors, response time, instances | Alerts and dashboards: Monitoring's job |
| Who can call the service | Changing who can call it |
| Open logs, copy address, open in the web console | |

## 3. Layout

| | A: list, then a page per service | B: tree of regions, detail on the right |
|---|---|---|
| Looks like | Registry and Scheduler | Spanner's explorer |
| Good | One list you can sort by status or last deploy | Shows where each thing lives |
| Bad | Region is only a column | Regions are not how people look for a service; the detail gets less width |

**Chosen: A.** The top page has two tabs, **Services** and **Jobs**. A service page has **Overview** (status, address, traffic, health), **Revisions**, **Settings** and **Access**. A job page has **Runs** and **Settings**.

Shortcuts: `⌘F` filter, `Return` open, `⌘L` logs of what is selected, `⌘C` copy the address, `⌘R` refresh, `Esc` back. `⌘K` finds every service and job.

States to design: loading, refreshing, no services, no jobs, filtered to nothing, one region that did not answer (the others still shown, the missing one named), no permission, API disabled, signed out, offline, quota reached, a deploy still running, a service that never became ready, a service with hundreds of revisions, a revision that was removed.

## 4. Step 0: facts to confirm

Read in Google's documents on 31 December 2026:

- Lists exist for services, revisions, jobs, runs and tasks, with pages.
- A service says which revision is latest and ready, and how traffic is split.
- A setting is either a plain value or a pointer to a secret.
- Google keeps at most 1,000 unused revisions per service and 1,000 finished runs per job.
- Reading needs the Cloud Run Viewer role.
- Per region and minute: 3,000 reads.
- Logs are found by service, revision or job run name.

Not confirmed. Check each before the step that needs it:

| Question | If the answer is no or different |
|---|---|
| Can all regions be listed at once (`locations/-`)? Google's page says no; the earlier app used it | Ask every region, as Scheduler does today |
| Do the graph names (request count and so on) match Google's list? | Read the list first; hide a graph that has no data |
| Is reading graph data billed? | Read it only when the Overview is open, and never refresh it by itself |
| What is the largest page size? | Follow page tokens, assume nothing |

## 5. Reuse

| Already there | Used for |
|---|---|
| "Ask every location and name the ones that failed" in `gcp/src/scheduler.rs` | Listing regions. It moves to a shared file first |
| Opening Logs from another tool (`Visit`, used by Scheduler) | Logs of a service, revision or run |
| Secret-name detection and `copy_field` | Covering and copying settings |
| "Reveal for a while", planned in the Secret Manager plan | Showing a covered value. Whichever tool is built first makes it |
| IAM client and grant logic | The Access tab. The IAM tool is not edited |
| Registry and Scheduler screen pieces | Lists, pages, facts, side panel |

Two new things: a **comparison view** of two sets of settings, and a **line graph**. Both are shared pieces on the Components screen, because other tools will want them.

## 6. Steps

1. Part A, no change in what the app does: move the "every location" code to a shared file. Its tests pass unchanged.
2. `crates/core/src/run/`: status in plain words, traffic split, the difference between two revisions, the log filters. Plain tests.
3. `crates/gcp/src/run.rs`: a `RunApi` trait, read only.
4. `crates/fakecloud/src/run.rs` (section 8).
5. `crates/app/src/tools/run/`: the services list.
6. Service page: Overview and Revisions, then logs links.
7. Settings and comparison.
8. Jobs, runs and tasks.
9. Access, then health graphs (a `MetricsApi` trait of its own).
10. Photos, `⌘K`, mutants, then one independent review.

Tests are in `crates/app/tests/run.rs`. Each step follows the loop in `AGENTS.md`.

A link to the image in Artifact Registry is added only if it can be done without editing that tool.

## 7. Behaviours

Added to `docs/tools.json` only when the build starts.

| Ids | What they prove |
|---|---|
| R001–R012 | Lists: all regions and pages, sort, filter, a region that failed is named, a failure never looks empty, `⌘K` |
| R020–R029 | Overview: status and reason, address, traffic split, tags, deploy in progress, who last changed it |
| R040–R048 | Revisions and comparison: newest first, traffic marked, only the differences, added and removed values told apart |
| R050–R056 | Settings: secret-looking values covered, hide again, pointers to secrets shown as names, never read |
| R060–R067 | Jobs: last run, task counts, failed tasks first, reason |
| R070–R074 | Logs: the right filter for service, revision and run, correct project and region |
| R080–R087 | Access and graphs: open to everyone is marked, units, time range, no data is said plainly |

## 8. The stand-in cloud

Invented data only: 120 services in four regions, a failed deploy with a long reason, traffic split three ways with tags, a service open to everyone, 300 revisions, settings with secret-looking names, jobs that passed, failed and are running, one region that answers with an error, an empty project, a project without permission.

## 9. Risks

1. **A secret in a plain setting** is shown or copied. Covered by default, and never kept in Copies. A name can fail to look like a secret; the plan does not claim to catch all.
2. **Many regions make the list slow** if the one-request listing does not work. Show each region as it answers.
3. **Comparison noise**: Google fills in default values that hide the real change. Compare only what a person can set.
4. **Real Google cannot be tried here.** Checks for the user go in `docs/VERIFY_WITH_REAL_GCP.md`.

## 10. Choices for the user

| # | Choice | Default |
|---|---|---|
| 1 | Run a job and move traffic in the first version | No: read only. Add both afterwards, with their own questions before acting |
| 2 | Health graphs in the first version | Yes, last 1, 6 or 24 hours |
| 3 | Cover settings values | Only those whose name looks secret |
| 4 | When to build it | Next, before Secret Manager: the order in the brief |
| 5 | Logs inside the Cloud Run page | No: open the Logs tool, which already filters and follows |

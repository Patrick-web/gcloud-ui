# Trying again after a failure

Scheduler and Tasks, level 2, lesson 2 · 4 minute read

## Failure is ordinary

The mail service is down for two minutes. A queue can try the task again, waiting longer each time. This growing wait is called **backoff**.

> **Diagram 1.** Shows: attempts on a timeline with gaps that grow, the last one succeeding. Highlighted: the gaps.

**Your turn.** Why wait longer each time?

- To save money.
  - That is not the point.
- **To give a struggling service room to recover.** ✓
  - Yes.

## Set the limits

You choose how many attempts and how long to keep trying. Check what a job or queue is set to: a Scheduler job may not retry at all unless you ask.

A task that can never succeed, such as an email to a bad address, should not be tried for ever.

**Your turn.** A queue allows unlimited attempts, and one task always fails. What happens?

- It gives up after a while.
  - Not if you told it not to.
- **It keeps coming back and fills your logs.** ✓
  - Right. Set a limit, and record what gave up.

## Keep this one idea

Retry with growing waits, and decide when to stop.

---

Sources, checked 2026-12-31:

- [Configure queues](https://cloud.google.com/tasks/docs/configuring-queues)
- [Retry Scheduler jobs](https://cloud.google.com/scheduler/docs/configuring/retry-jobs)

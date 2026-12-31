# Fix it: the report is wrong by an hour

Scheduler and Tasks, level 1, lesson 3 · 3 minute read

## Summer arrives

The report was meant for 06:00 in London. Since the clocks went forward, it arrives at 07:00. The schedule is `0 6 * * *`.

**Your turn.** What do you check?

- Whether the program got slower.
  - A whole hour, on the day the clocks changed, points elsewhere.
- **The job’s time zone.** ✓
  - Yes. It is UTC, and London is now one hour ahead of it.

**Your turn.** What is the lasting fix?

- Change the hour to 5 every spring.
  - And back every autumn, if you remember.
- **Set the job’s time zone to Europe/London.** ✓
  - Right.

## What you used

A time without a time zone is only half a time.

---

Sources, checked 2026-12-31:

- [Cron format and time zones](https://cloud.google.com/scheduler/docs/configuring/cron-job-schedules)

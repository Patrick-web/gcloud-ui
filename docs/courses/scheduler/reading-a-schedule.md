# Reading a schedule

Scheduler and Tasks, level 1, lesson 2 · 4 minute read

## Five places

A schedule is written in a short form called **cron**, with five places:

`minute  hour  day-of-month  month  day-of-week`

A `*` means every.

| Schedule | Means |
|---|---|
| `0 6 * * *` | every day at 06:00 |
| `*/10 * * * *` | every ten minutes |
| `0 9 * * 1` | Mondays at 09:00 |

> **Diagram 1.** Shows: the five places, each lighting up with its meaning. Highlighted: minute and hour.

**Your turn.** What is `0 0 1 * *`?

- Every night at midnight.
  - The third place is not `*`.
- **Midnight on the first day of each month.** ✓
  - Yes.

**Your turn.** What is `* 6 * * *`?

- Once a day at 06:00.
  - The minute place says every minute.
- **Every minute from 06:00 to 06:59.** ✓
  - Right. Sixty runs, a common mistake.

## Which 06:00?

A job has a **time zone**. The default is UTC. Some places move their clocks in spring and autumn, so a job near that change can be skipped or run twice.

## Keep this one idea

Check the minute place, and check the time zone.

---

Sources, checked 2026-12-31:

- [Cron format and time zones](https://cloud.google.com/scheduler/docs/configuring/cron-job-schedules)

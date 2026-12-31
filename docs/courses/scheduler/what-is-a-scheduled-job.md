# Doing something every night

Scheduler and Tasks, level 1, lesson 1 · 3 minute read

## Work with no one to start it

Northwind wants a sales report every morning. Nobody should have to press a button at 06:00.

**Cloud Scheduler** starts work at times you choose. Each thing it starts is a **job**.

A job says three things: when, what to call, and what to send.

> **Diagram 1.** Shows: a clock reaching 06:00 and sending a message to the shop’s program. Highlighted: the clock.

**Your turn.** What does Scheduler do when 06:00 comes?

- It writes the report itself.
  - It does not know your sales.
- **It calls your program, which writes the report.** ✓
  - Yes. Scheduler only rings the bell.

## Did it work?

A job records whether the last run succeeded. A job that has failed for a week, unnoticed, is a common surprise.

## Keep this one idea

Scheduler decides when. Your program does the work.

---

Sources, checked 2026-12-31:

- [Cloud Scheduler overview](https://cloud.google.com/scheduler/docs/overview)

# Doing something later

Scheduler and Tasks, level 2, lesson 1 · 4 minute read

## Do not make the customer wait

After Sam pays, the shop must send an email. The email service is slow. Sam should not watch a spinning wheel.

So the shop writes down “send Sam’s receipt” and carries on. That note is a **task**, and it waits in a **queue**. **Cloud Tasks** hands each task to your program.

> **Diagram 1.** Shows: Sam getting a quick answer, while a note drops into a line of notes that are handed one by one to the mail program. Highlighted: the line.

**Your turn.** Which needs a task rather than a scheduled job?

- A report every morning.
  - That follows the clock: Scheduler.
- **A receipt for each order.** ✓
  - Yes. It follows an event, one task each.

## Going at a safe speed

A queue can limit how many tasks it sends each second, and how many run at once. A flood of orders then becomes a steady line.

**Your turn.** The mail service accepts 10 messages a second. There are 1,000 orders in a minute. What protects it?

- **A rate limit on the queue.** ✓
  - Yes. The rest wait their turn.
- Send them all and see.
  - Many would be refused.

## Keep this one idea

Scheduler follows the clock. Tasks holds work until it can be done.

---

Sources, checked 2026-12-31:

- [Cloud Tasks](https://cloud.google.com/tasks/docs/dual-overview)
- [Configure queues](https://cloud.google.com/tasks/docs/configuring-queues)

# It may run twice

Scheduler and Tasks, level 3, lesson 1 · 4 minute read

## At least once

Scheduler and Tasks try hard never to lose your work. The price is that, now and then, the same work is delivered twice.

Also: your program may do the work and then fail to answer in time. It looks like a failure, so it is sent again.

> **Diagram 1.** Shows: a task delivered, the work done, the answer lost on the way back, and the task sent again. Highlighted: the lost answer.

## Make twice the same as once

Work that is safe to repeat is called **idempotent**. “Set the order to paid” is safe. “Add £40 to the balance” is not.

**Your turn.** A task charges a customer’s card. What makes it safe?

- Trust that it runs once.
  - It usually does, which is why the fault is found late.
- **Record which order was charged, and check before charging.** ✓
  - Yes.

Tasks in a queue may also run in a different order from the one you added them in.

## Keep this one idea

Write every job as if it will be run twice.

---

Sources, checked 2026-12-31:

- [Common pitfalls of Cloud Tasks](https://cloud.google.com/tasks/docs/common-pitfalls)
- [Cloud Scheduler overview](https://cloud.google.com/scheduler/docs/overview)

# Fix it: charged twice

Scheduler and Tasks, level 3, lesson 3 · 3 minute read

## Two charges, one order

A customer was charged twice for order 512. The log shows the charging task ran twice. The first run took the money but answered too late.

**Your turn.** What caused the second run?

- **The queue saw no success and tried again.** ✓
  - Yes.
- The customer pressed twice.
  - The log shows one task, delivered twice.

**Your turn.** What is the real fix?

- Turn retries off.
  - Then a failed charge is lost for good.
- **Have the task check whether order 512 is already paid before charging.** ✓
  - Right. Retries can then stay.

**Your turn.** What about the customer?

- **Give back the second charge, and search for others like it.** ✓
  - Yes.
- Wait for them to complain again.
  - Others may not have noticed.

## What you used

Retries are right. The job must survive them.

---

Sources, checked 2026-12-31:

- [Common pitfalls of Cloud Tasks](https://cloud.google.com/tasks/docs/common-pitfalls)

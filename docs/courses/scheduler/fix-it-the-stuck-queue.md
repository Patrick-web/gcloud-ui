# Fix it: receipts are not arriving

Scheduler and Tasks, level 2, lesson 3 · 3 minute read

## A growing line

Customers paid an hour ago and have no receipt. The queue holds 3,000 tasks. The logs say the mail program rejects every one: “wrong password”.

**Your turn.** What first?

- Delete the queued tasks.
  - Those customers would never get a receipt.
- **Pause the queue.** ✓
  - Yes. Nothing is lost, and the failing calls stop.

**Your turn.** You correct the password. What now?

- Resume and walk away.
  - Watch the first ones.
- **Resume, with a low rate, and check that they succeed.** ✓
  - Right. Then raise the rate. Tasks that ran out of attempts may need to be made again.

## What you used

Pause, fix, resume gently, then look for what was given up.

---

Sources, checked 2026-12-31:

- [Configure queues](https://cloud.google.com/tasks/docs/configuring-queues)

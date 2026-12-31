# Fix it: the failed order

Logs, level 1, lesson 4 · 3 minute read

## “I was charged, but there is no order”

A customer bought at about 09:15. You filter to that time and see:

| Time | Severity | Message |
|---|---|---|
| 09:15:02 | INFO | Payment taken for order 388 |
| 09:15:03 | ERROR | Could not save order 388: permission denied |
| 09:15:03 | INFO | Page opened |

**Your turn.** What happened?

- The payment failed.
  - The first line says it was taken.
- **The money was taken, then saving the order failed.** ✓
  - Yes.

**Your turn.** Where do you look next?

- **At what the shop’s service account is allowed to do.** ✓
  - Yes. “permission denied” is an IAM answer.
- At the customer’s card.
  - The card worked.

**Your turn.** Is order 388 the only one?

- Surely, only one customer complained.
  - Many never complain.
- **Search for the same error and count them.** ✓
  - Right. Then every one of those customers can be helped.

## What you used

Time first, then the error just after the last thing that worked, then how often.

---

Sources, checked 2026-12-31:

- [Logging query language](https://cloud.google.com/logging/docs/view/logging-query-language)

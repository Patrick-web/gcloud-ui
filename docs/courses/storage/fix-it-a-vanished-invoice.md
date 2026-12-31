# Fix it: an invoice has vanished

Cloud Storage, level 3, lesson 4 · 4 minute read

## Gone

`invoice-0412.pdf` was in `northwind-invoices` last week. Today it is not. A customer is waiting.

**Your turn.** What comes first?

- Find who did it.
  - That matters, but the clock on getting it back is running.
- **Look in the soft-deleted files and restore it.** ✓
  - Yes. First get it back.

## Then ask why

You restored it. Now find out what removed it, or it will happen again. The bucket has this lifecycle rule:

> Delete objects older than 30 days.

**Your turn.** What happened?

- **The rule deleted it when it turned 30 days old.** ✓
  - Yes. And it will delete the restored file’s neighbours too.
- A stranger got in.
  - The rule explains it, and nothing points to a stranger.

## Fix the cause

**Your turn.** Invoices must be kept for years. What do you do?

- Restore files whenever a customer asks.
  - After seven days there may be nothing left to restore.
- **Remove the rule, or change it to move old files to a colder class, and restore what it took.** ✓
  - Right. Hurry: only what was deleted in the last seven days can still come back.

A changed rule can take up to 24 hours to take effect, so check again tomorrow.

## What you used

Restore first, find the cause second, and stop the cause third.

---

Sources, checked 2026-12-31:

- [Soft delete](https://cloud.google.com/storage/docs/soft-delete)
- [Object Lifecycle Management](https://cloud.google.com/storage/docs/lifecycle)

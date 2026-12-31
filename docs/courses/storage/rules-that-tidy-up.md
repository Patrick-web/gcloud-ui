# Rules that tidy up by themselves

Cloud Storage, level 3, lesson 3 · 3 minute read

## Nobody remembers to clean

Northwind makes a report every night. After a month nobody wants it. A year later there are hundreds, all being paid for.

A **lifecycle rule** does the tidying. You say when, and what to do.

- **When:** for example, the file is more than 30 days old.
- **What:** delete it, or move it to a colder storage class.

> **Diagram 1.** Shows: a row of report files along a timeline, the ones older than 30 days fading out. Highlighted: the 30 day line.

**Your turn.** Receipts are opened often for a month, then almost never, and must be kept. Which rule?

- Delete after 30 days.
  - They must be kept.
- **After 30 days, move to a colder class.** ✓
  - Yes. They stay, and keeping them costs less.

## Before you save a rule

A rule acts on files that are already there, not only new ones. A rule that deletes files older than 30 days will soon delete every old file in the bucket.

A new or changed rule can take up to 24 hours to take effect.

## Keep this one idea

Let a rule do the tidying, and read it as if it runs on everything you have today.

---

Sources, checked 2026-12-31:

- [Object Lifecycle Management](https://cloud.google.com/storage/docs/lifecycle)

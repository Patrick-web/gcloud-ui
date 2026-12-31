# Where are logs kept, and for how long?

Logs, level 2, lesson 3 · 4 minute read

## Log buckets

Entries are stored in **log buckets**. These are not the file buckets of Cloud Storage.

Every project starts with two:

| Bucket | Holds | Kept |
|---|---|---|
| `_Required` | records such as who changed access | 400 days, and this cannot be changed |
| `_Default` | most other entries | 30 days unless you change it |

> **Diagram 1.** Shows: entries arriving and sorted into the two buckets, with a calendar on each. Highlighted: 30 days.

**Your turn.** You want to read the shop’s own errors from two months ago. Nothing was changed. Can you?

- Yes, logs are kept for ever.
  - They are removed when their time is up.
- **No, they were kept for 30 days.** ✓
  - Right. Lengthen it before you need it. Keeping longer costs money.

## Sending a copy elsewhere

A **sink** sends matching entries somewhere else: another log bucket, a Cloud Storage bucket, BigQuery, or a message service called Pub/Sub.

A sink works on entries that arrive after it is made.

**Your turn.** A sink is made today. What does it receive?

- Everything from the past month too.
  - It does not go back.
- **Entries from now on.** ✓
  - Yes.

## Keep this one idea

Decide how long you need your logs before the day you need them.

---

Sources, checked 2026-12-31:

- [Log buckets](https://cloud.google.com/logging/docs/buckets)
- [Routing and sinks](https://cloud.google.com/logging/docs/routing/overview)

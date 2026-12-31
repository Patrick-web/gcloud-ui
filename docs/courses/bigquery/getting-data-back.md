# Getting data back

BigQuery, level 3, lesson 2 · 3 minute read

## Time travel

BigQuery lets you read a table as it was in the recent past. By default this reaches back **seven days**; it can be set as short as two.

```sql
SELECT * FROM sales.orders
FOR SYSTEM_TIME AS OF TIMESTAMP_SUB(CURRENT_TIMESTAMP(), INTERVAL 1 HOUR);
```

That reads the table as it was an hour ago.

> **Diagram 1.** Shows: a timeline of seven days with a bad change marked, and a reading taken before it. Highlighted: the earlier reading.

**Your turn.** Rows were deleted yesterday, with default settings. Can you get them?

- **Yes, read the table from before the delete.** ✓
  - Right.
- No, deleted rows are gone.
  - Not yet.

## Keeping longer

A **snapshot** keeps a table as it was at one moment, for as long as you choose.

**Your turn.** You are about to run a risky change on an important table. What is wise?

- **Make a snapshot first.** ✓
  - Yes.
- Nothing, time travel is for ever.
  - It is a few days.

## Keep this one idea

You have days, not for ever. Snapshot before risk.

---

Sources, checked 2026-12-31:

- [Time travel](https://cloud.google.com/bigquery/docs/time-travel)
- [Table snapshots](https://cloud.google.com/bigquery/docs/table-snapshots-intro)

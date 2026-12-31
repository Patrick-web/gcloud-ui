# Fix it: somebody deleted the orders

Spanner, level 3, lesson 5 · 4 minute read

## Five minutes ago

A script ran this on production, at 14:02:

```sql
DELETE FROM Orders WHERE TRUE;
```

It is 14:07. The database has the default settings.

**Your turn.** What do you do first?

- Restore last night’s backup over the database.
  - A restore makes a new database, and last night’s is missing today’s orders.
- **Stop the script from running again, and note the time.** ✓
  - Yes. You will read the data as it was just before 14:02. The clock is running: you have about an hour.

## Get them back

**Your turn.** Which copy of the data is best?

- Last night’s backup.
  - It lacks everything since.
- **The database as it was at 14:01.** ✓
  - Right. Read the orders at that time and write them back.

## New orders since

Customers kept buying after 14:02. Those rows are new and must be kept. Add the old rows back; do not replace the table with the old one.

## Afterwards

**Your turn.** What stops it happening again?

- Ask people to be careful.
  - They were probably trying to be.
- **Fewer people and programs that may delete, and a longer recovery period.** ✓
  - Yes. That is IAM and one setting.

## What you used

Stop it, read the past, add back only what is missing, then close the road.

---

Sources, checked 2026-12-31:

- [Point-in-time recovery](https://cloud.google.com/spanner/docs/pitr)
- [Restore a backup](https://cloud.google.com/spanner/docs/backup/restore-backups)

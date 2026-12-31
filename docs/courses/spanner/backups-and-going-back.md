# Backups, and going back in time

Spanner, level 3, lesson 3 · 4 minute read

## Mistakes are copied too

The three copies keep the shop running when a zone fails. A wrong `DELETE` happens in all three.

## The recent past

Spanner keeps older versions of your data for a while, so you can read it as it was at an earlier moment. This is **point-in-time recovery**. By default it reaches back **one hour**. You can raise that to seven days, which uses more storage.

> **Diagram 1.** Shows: a timeline with a mistake on it, and a reading taken just before. Highlighted: the moment before.

**Your turn.** Rows were deleted ten minutes ago. Settings are the default. Can you read them as they were?

- **Yes, read the data from before the delete.** ✓
  - Right. Then write the rows back.
- No.
  - Ten minutes is within the hour.

## Backups

A **backup** is a saved picture of the database that you keep for as long as you set, up to about a year. Restoring one makes a **new** database. It does not overwrite the old one.

**Your turn.** The mistake is found three days later. The recovery period was one hour. What helps?

- Point-in-time recovery.
  - Too long ago.
- **A backup from before the mistake.** ✓
  - Yes, if one was made.

## Keep this one idea

Set the recovery period and make backups before you need them.

---

Sources, checked 2026-12-31:

- [Point-in-time recovery](https://cloud.google.com/spanner/docs/pitr)
- [Backups](https://cloud.google.com/spanner/docs/backup)
- [Restore a backup](https://cloud.google.com/spanner/docs/backup/restore-backups)

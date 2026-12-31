# Who did that?

IAM, level 3, lesson 3 · 4 minute read

## Something changed

A bucket is gone. Or a stranger is on the list of people with access. The first question is who did it, and when.

Google Cloud writes **audit logs** to answer that: who did what, where and when.

## Two kinds you need to know

- **Admin Activity** logs record changes to how things are set up, such as giving a role or deleting a bucket. They are always written, and you cannot turn them off.
- **Data Access** logs record reading and writing of the data itself. Except for BigQuery, they are **off** until somebody turns them on.

> **Diagram 1.** Shows: two streams of records, one always running and one with a switch turned off. Highlighted: the switch.

**Your turn.** Somebody was made Owner last night. Can you find out who did it?

- **Yes, in the Admin Activity logs.** ✓
  - Right. Changing access is always recorded.
- Only if logging was switched on.
  - This kind cannot be switched off.

**Your turn.** Somebody may have read the payroll file last week. Data Access logs were off. Can the logs tell you?

- Yes, everything is recorded.
  - Reading is not, unless it was switched on.
- **No. Turning them on now does not bring back last week.** ✓
  - Yes. For data that matters, turn them on before you need them. More records also cost more to keep.

## Keep this one idea

Changes are always recorded. Reading is only recorded if you asked for it in time.

---

Sources, checked 2026-12-31:

- [Cloud Audit Logs](https://cloud.google.com/logging/docs/audit)

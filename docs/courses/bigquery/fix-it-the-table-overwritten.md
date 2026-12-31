# Fix it: the table was overwritten

BigQuery, level 3, lesson 4 · 3 minute read

## Empty since this morning

A nightly job replaced `sales.products` with an empty file at 02:00. It is now 09:00. Settings are the default.

**Your turn.** What first?

- **Stop the job from running again.** ✓
  - Yes.
- Type the products in again.
  - Slow, and not needed.

**Your turn.** Where is the old table?

- Gone, it was replaced.
  - Time travel still has it.
- **In time travel: read it as it was before 02:00 and save it.** ✓
  - Right. You have days, so there is no rush to be careless.

**Your turn.** How do you stop it next time?

- **Have the job check that the file has rows before it replaces anything.** ✓
  - Yes.
- Run the job by hand for ever.
  - People forget, too.

## What you used

Stop, read the past, then make the job check its own input.

---

Sources, checked 2026-12-31:

- [Time travel](https://cloud.google.com/bigquery/docs/time-travel)

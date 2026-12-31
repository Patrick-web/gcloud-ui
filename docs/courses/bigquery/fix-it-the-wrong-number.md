# Fix it: the number looks wrong

BigQuery, level 1, lesson 4 · 3 minute read

## Twice the sales

Somebody reports March sales of £80,000. The shop took about £40,000. You look and find that some orders appear twice in the table: the nightly copy ran twice.

**Your turn.** What do you check first?

- Whether BigQuery adds wrongly.
  - It added what was there.
- **Whether the same order number appears more than once.** ✓
  - Yes.

```sql
SELECT order_id, COUNT(*) AS copies
FROM sales.orders
GROUP BY order_id
HAVING COUNT(*) > 1;
```

`HAVING` keeps only the groups that pass a test.

**Your turn.** It lists thousands of order numbers with 2 copies. What now?

- Divide every total by two.
  - Only some rows are doubled.
- **Remove the extra rows, and stop the copy from adding them again.** ✓
  - Right. BigQuery does not refuse a repeated order number by itself.

## What you used

Before you trust a sum, check that each thing is counted once.

---

Sources, checked 2026-12-31:

- [Primary and foreign keys are not enforced](https://cloud.google.com/bigquery/docs/primary-foreign-keys)

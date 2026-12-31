# Fix it: the expensive question

BigQuery, level 2, lesson 4 · 3 minute read

## A dashboard that costs too much

A screen in the office refreshes every minute. Each time it runs:

```sql
SELECT * FROM sales.orders;
```

It shows only today’s total.

**Your turn.** What is wrong?

- **It reads every column of every year, to show one number for today.** ✓
  - Yes.
- BigQuery is too expensive for dashboards.
  - The question is the problem.

**Your turn.** Which change helps most?

- Add `LIMIT 1`.
  - The same data is read.
- **`SELECT SUM(total) … WHERE order_date = CURRENT_DATE()`, on a table partitioned by date.** ✓
  - Right. One column, one day.

**Your turn.** And the refresh every minute?

- **Ask how often it is really looked at.** ✓
  - Yes. Every hour may be plenty.
- Leave it, the query is small now.
  - Small, times 1,440 a day, is still worth a question.

## What you used

Fewer columns, fewer days, fewer runs.

---

Sources, checked 2026-12-31:

- [Estimate and control costs](https://cloud.google.com/bigquery/docs/best-practices-costs)

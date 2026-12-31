# What does a question cost?

BigQuery, level 2, lesson 1 · 4 minute read

## You pay for what is read

With the usual pricing, called **on-demand**, a query is charged by the amount of data it reads. Some is free every month.

Because columns are stored separately, you pay for the columns you name.

> **Diagram 1.** Shows: a table as tall columns; two are read and shaded, the rest are not. Highlighted: the shaded two.

**Your turn.** Which reads less?

- `SELECT * FROM sales.orders`
  - `*` reads every column.
- **`SELECT total FROM sales.orders`** ✓
  - Yes. One column.

## LIMIT does not save you

`LIMIT 10` shows ten rows. On an ordinary table it still reads the whole of each column you asked for.

**Your turn.** You add `LIMIT 10` to `SELECT *` to save money. Does it?

- Yes, only ten rows are read.
  - Ten rows are shown. All were read.
- **No.** ✓
  - Right. Name fewer columns. To peek at a table, use its free preview.

## See the price first

Before you run a query, BigQuery can tell you how much it would read. You can also set **maximum bytes billed**: a query that would go over it fails and costs nothing.

## Keep this one idea

Name your columns, and read the estimate before you press run.

---

Sources, checked 2026-12-31:

- [BigQuery pricing](https://cloud.google.com/bigquery/pricing)
- [Estimate and control costs](https://cloud.google.com/bigquery/docs/best-practices-costs)

# Your first question in BigQuery

BigQuery, level 1, lesson 3 · 4 minute read

## Count and add

```sql
SELECT product, SUM(total) AS sales
FROM sales.orders
GROUP BY product
ORDER BY sales DESC;
```

- `SUM(total)` adds the totals.
- `GROUP BY product` adds them separately for each product.
- `ORDER BY sales DESC` puts the biggest first.

> **Diagram 1.** Shows: many order rows falling into one pile per product, each pile with its sum. Highlighted: the tallest pile.

**Your turn.** What would you change to see sales per town?

- `SUM(total)` to `SUM(town)`.
  - Towns are not numbers to add.
- **`product` to `town`, in both places.** ✓
  - Yes. Pick the town, and group by it.

## How many

`COUNT(*)` counts rows.

```sql
SELECT COUNT(*) FROM sales.orders WHERE total > 100;
```

**Your turn.** What does that give?

- The money from large orders.
  - That would be `SUM(total)`.
- **The number of orders over 100.** ✓
  - Right.

## Keep this one idea

`GROUP BY` says “one answer for each”.

---

Sources, checked 2026-12-31:

- [Query syntax](https://cloud.google.com/bigquery/docs/reference/standard-sql/query-syntax)

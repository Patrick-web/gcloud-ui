# Reading less: partitions and clusters

BigQuery, level 2, lesson 2 · 4 minute read

## Cut the table by date

A **partitioned** table is divided into parts, often one for each day. A question about one week reads seven parts and skips the rest.

> **Diagram 1.** Shows: a long table cut into days; only seven slices are lit. Highlighted: the seven.

The question has to say which dates:

```sql
SELECT SUM(total)
FROM sales.orders
WHERE order_date >= '2026-03-01' AND order_date < '2026-03-08';
```

**Your turn.** The table is partitioned by `order_date`. A query filters only by town. What is read?

- Only that town’s parts.
  - The parts are days, not towns.
- **Every day.** ✓
  - Yes. Filter by the date as well.

## Sort inside the parts

A **clustered** table keeps rows with similar values close together, for example by town. Questions about one town can then skip much of the data.

**Your turn.** You usually ask about one month and one town. What fits?

- **Partition by date and cluster by town.** ✓
  - Yes.
- Make one table for each town.
  - Then questions across towns become hard.

## Keep this one idea

Partition by the date you filter on, cluster by what you filter on next.

---

Sources, checked 2026-12-31:

- [Partitioned tables](https://cloud.google.com/bigquery/docs/partitioned-tables)
- [Clustered tables](https://cloud.google.com/bigquery/docs/clustered-tables)

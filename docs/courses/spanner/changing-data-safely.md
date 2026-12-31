# Changing data safely

Spanner, level 2, lesson 1 · 4 minute read

## Three words that change things

- `INSERT` adds rows.
- `UPDATE` changes rows.
- `DELETE` removes rows.

```sql
UPDATE Orders SET Sent = TRUE WHERE OrderId = 102;
```

Spanner insists that `UPDATE` and `DELETE` have a `WHERE`, so that you do not change every row by forgetting it. `WHERE TRUE` still means every row.

## All of it, or none of it

Sam pays. Two things must happen: the order is saved, and the stock goes down by one. If the power fails between them, the shop is wrong either way.

A **transaction** is a group of changes that all happen, or none do. Finishing it is called a **commit**.

> **Diagram 1.** Shows: two changes inside one box, with “commit” at the end. A second copy of the box breaks halfway and both changes vanish. Highlighted: the box.

**Your turn.** Inside one transaction, the order is saved and then the stock change fails. What is in the database?

- The order, without the stock change.
  - That is the half-done state a transaction prevents.
- **Neither.** ✓
  - Yes. All or nothing.

## Before you change production

First run a `SELECT` with the same `WHERE`. It shows the rows you are about to change.

**Your turn.** The `SELECT` shows 4,000 rows, and you expected one. What now?

- Run the `DELETE` anyway.
  - 4,000 rows would go.
- **Stop and fix the condition.** ✓
  - Right.

## Keep this one idea

Group changes that belong together, and look before you change.

---

Sources, checked 2026-12-31:

- [Transactions](https://cloud.google.com/spanner/docs/transactions)
- [Data changes in SQL](https://cloud.google.com/spanner/docs/reference/standard-sql/dml-syntax)

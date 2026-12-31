# Fix it: the slow page

Spanner, level 2, lesson 4 · 4 minute read

## “My orders” takes ten seconds

It was quick when the shop opened. There are now millions of orders. The page runs:

```sql
SELECT OrderId, Total FROM Orders WHERE CustomerId = 7;
```

The primary key is `OrderId`.

**Your turn.** Why is it slow?

- Spanner is slow with many rows.
  - Finding rows the right way stays quick.
- **It may read every order to find customer 7’s.** ✓
  - Yes.

## Check before you guess

A query has a **plan**: the steps the database takes. The plan shows a full scan of `Orders`.

**Your turn.** What is the fix?

- **An index on `CustomerId`.** ✓
  - Yes. `CREATE INDEX OrdersByCustomer ON Orders(CustomerId);`
- Make `CustomerId` the only primary key.
  - Then each customer could have just one order.

## Check after

Run it again and look at the plan. It should use the index. It can be worth storing `Total` in the index as well, so the table is not read at all.

## What you used

Look at the plan, then index what the question searches by.

---

Sources, checked 2026-12-31:

- [Query execution plans](https://cloud.google.com/spanner/docs/query-execution-plans)
- [Secondary indexes](https://cloud.google.com/spanner/docs/secondary-indexes)

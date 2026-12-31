# Tables that belong together

Spanner, level 2, lesson 2 · 4 minute read

## Do not write it twice

If every order held the customer’s address, a move would mean changing hundreds of rows, and missing one.

Instead, keep the address once, in `Customers`, and have each order hold the customer’s number.

> **Diagram 1.** Shows: the customers table and the orders table, with lines from several orders to one customer. Highlighted: the lines.

## Putting them back together

A **join** reads two tables at once, matching rows that belong together.

```sql
SELECT Orders.OrderId, Customers.Address
FROM Orders
JOIN Customers ON Orders.CustomerId = Customers.CustomerId;
```

## A rule the database keeps

A **foreign key** tells the database that every order’s customer must exist. It refuses an order for a customer who is not there.

## Stored side by side

Spanner can also **interleave** a child table in its parent: each customer’s orders are stored next to that customer. Reading them together is then quicker. The child’s key starts with the parent’s key.

**Your turn.** Sam moves house. Addresses are kept in `Customers`. How many rows change?

- One per order.
  - Orders only hold Sam’s number.
- **One.** ✓
  - Yes.

## Keep this one idea

Keep each fact once, and join the tables when you need them together.

---

Sources, checked 2026-12-31:

- [Schemas and data model](https://cloud.google.com/spanner/docs/schema-and-data-model): interleaving and foreign keys

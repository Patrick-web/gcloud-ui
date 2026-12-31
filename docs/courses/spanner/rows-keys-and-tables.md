# Rows, columns and keys

Spanner, level 1, lesson 3 · 4 minute read

## Which row do you mean?

Sam has two orders. “Change Sam’s order” is not clear enough.

So each table has a **primary key**: the column, or columns, whose value is different in every row. For orders, it might be the order number.

| **OrderId** | Who | Total |
|---|---|---|
| 102 | Sam | £40 |
| 103 | Sam | £8 |

> **Diagram 1.** Shows: the orders table with the OrderId column marked as the key. Highlighted: the key column.

## Two rows cannot share a key

The database refuses a second order 103. That protects you from saving the same order twice.

**Your turn.** Which makes a good primary key for customers?

- Their name.
  - Two customers can have the same name, and names change.
- **A customer number that never changes.** ✓
  - Yes. One per customer, for good.
- Their town.
  - Many customers live in the same town.

## Each column has a type

A column says what kind of thing it holds: text, a whole number, a date, and so on. A column of dates will not accept “next Tuesday”.

## The order of the rows

Spanner keeps rows sorted by their key. That is why finding one row by its key is quick, and it matters later, when a table grows.

## Keep this one idea

The key is how a row is named. Choose one that is unique and does not change.

---

Sources, checked 2026-12-31:

- [Spanner schemas and data model](https://cloud.google.com/spanner/docs/schema-and-data-model)

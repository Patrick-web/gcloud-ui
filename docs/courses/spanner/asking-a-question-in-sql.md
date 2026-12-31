# Asking a question in SQL

Spanner, level 1, lesson 4 · 4 minute read

## A sentence with a shape

**SQL** is the language for asking a database about its tables. A question is called a **query**.

```sql
SELECT OrderId, Total
FROM Orders
WHERE Who = 'Sam';
```

Read it as: show me the number and total, from the orders, where the person is Sam.

- `SELECT` says which columns.
- `FROM` says which table.
- `WHERE` says which rows.

> **Diagram 1.** Shows: the orders table. The chosen columns light up, then the chosen rows. Highlighted: where they cross.

**Your turn.** What does leaving out `WHERE` do?

- It returns nothing.
  - No condition means nothing is left out.
- **It returns every order.** ✓
  - Yes. With millions of rows, that is slow and rarely what you want.

## Order and limit

```sql
SELECT OrderId, Total
FROM Orders
ORDER BY Total DESC
LIMIT 3;
```

This sorts by total, largest first, and stops after three.

**Your turn.** What does it show?

- The first three orders ever made.
  - It sorts by total, not by date.
- **The three largest orders.** ✓
  - Right.

## Looking is safe

`SELECT` reads. It does not change your data. Changing it uses other words, which come in level 2.

## Keep this one idea

Which columns, from which table, which rows.

---

Sources, checked 2026-12-31:

- [Spanner SQL](https://cloud.google.com/spanner/docs/reference/standard-sql/query-syntax)

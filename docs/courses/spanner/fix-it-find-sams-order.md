# Fix it: find Sam’s order

Spanner, level 1, lesson 5 · 3 minute read

## A phone call

Sam rings: “I bought something for about £40 and it has not arrived.” You have the `Orders` table with `OrderId`, `Who`, `Total` and `Sent`.

**Your turn.** Which query do you run?

- `SELECT * FROM Orders;`
  - It shows everybody’s orders. (`*` means every column.)
- **`SELECT * FROM Orders WHERE Who = 'Sam';`** ✓
  - Yes. Only Sam’s rows, with every column.
- `SELECT Who FROM Orders WHERE Total = 40;`
  - It lists names, and tells you nothing about sending.

## The answer

| OrderId | Who | Total | Sent |
|---|---|---|---|
| 102 | Sam | £40 | no |
| 103 | Sam | £8 | yes |

**Your turn.** What do you tell Sam?

- **Order 102 has not been sent yet.** ✓
  - Right.
- Nothing was ordered.
  - The row is there.

## What you used

A key names a row, and `WHERE` narrows a question to the rows you need.

---

Sources, checked 2026-12-31:

- [Spanner SQL](https://cloud.google.com/spanner/docs/reference/standard-sql/query-syntax)

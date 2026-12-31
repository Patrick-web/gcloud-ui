# What is an index for?

Spanner, level 2, lesson 3 · 4 minute read

## Finding without reading everything

The index at the back of a book lists words with their pages. You do not read the whole book to find one.

Spanner keeps rows sorted by the primary key, so finding an order by its number is quick. Finding by `Who` is not: it may have to read every row. That is a **full table scan**.

## Make a second way in

```sql
CREATE INDEX OrdersByWho ON Orders(Who);
```

An **index** is a second copy of some columns, sorted another way.

> **Diagram 1.** Shows: the orders table sorted by number, and beside it a small list sorted by name pointing back to the rows. Highlighted: the path from “Sam” to two rows.

**Your turn.** The shop often asks for orders by date. What helps?

- A bigger machine.
  - It reads everything faster, and still reads everything.
- **An index on the date column.** ✓
  - Yes.

## It is not free

Every index takes space, and every change to the table must change the index too.

**Your turn.** Why not index every column?

- **Writes get slower and storage costs more.** ✓
  - Right. Add the ones your questions use.
- A table can only have one.
  - It can have more.

## One warning

A date or time that only grows makes a poor first column for an index too. Level 3 shows why.

## Keep this one idea

Index what you search by, and no more.

---

Sources, checked 2026-12-31:

- [Secondary indexes](https://cloud.google.com/spanner/docs/secondary-indexes)

# What is a database?

Spanner, level 1, lesson 1 · 3 minute read

## A file is not enough

Northwind could write its orders into one long file. Then two customers buy at the same moment, and both try to write. One order can overwrite the other.

And to find Sam’s orders, somebody has to read the whole file.

## What a database does

A **database** is a program whose job is keeping information safely and finding it quickly. It lets many people read and write at once without losing anything.

## Tables

Many databases keep information in **tables**. A table is about one kind of thing: customers, or orders.

- A **row** is one thing: one order.
- A **column** is one fact about each: who, total, date.

> **Diagram 1.** Shows: an orders table with three columns and three rows. Highlighted: one row, then one column.

**Your turn.** Northwind wants to record the phone number of each customer. What does it add?

- A row.
  - A row would be another customer.
- **A column in the customers table.** ✓
  - Yes. One more fact about each customer.

## A database or a bucket?

A bucket keeps whole files. A database keeps facts you want to search and change one at a time.

**Your turn.** Where does the PDF of an invoice go, and where its total?

- **The PDF in a bucket, the total in a database.** ✓
  - Right. The database can also remember the PDF’s name, so you can find it.
- Both in the database.
  - It can, but files belong in a bucket.

## Keep this one idea

A database keeps facts in tables, where many people can find and change them safely.

---

Sources, checked 2026-12-31:

- [Spanner schemas and data model](https://cloud.google.com/spanner/docs/schema-and-data-model)

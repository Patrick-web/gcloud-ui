# What is BigQuery?

BigQuery, level 1, lesson 1 · 3 minute read

## A different kind of question

The shop’s database answers small questions fast: where is order 214?

Northwind’s owner asks another kind: which products sold best, month by month, for three years? That means reading millions of rows.

**BigQuery** is Google Cloud’s service for big questions over a lot of data. It is called a **data warehouse**. You write SQL, and there is no machine for you to set up.

> **Diagram 1.** Shows: the shop’s database answering one order, and BigQuery reading a whole stack of years. Highlighted: BigQuery.

## Columns, not rows

BigQuery stores each column separately. A question about totals reads the totals and leaves the addresses alone.

**Your turn.** Which question suits BigQuery?

- Save the order a customer just placed.
  - That is a job for the shop’s database.
- **Sales by town over the last three years.** ✓
  - Yes.
- Show one customer their basket.
  - Small and urgent: use the database.

## Keep this one idea

A database runs the shop. BigQuery answers questions about it.

---

Sources, checked 2026-12-31:

- [BigQuery introduction](https://cloud.google.com/bigquery/docs/introduction)

# What is Spanner?

Spanner, level 1, lesson 2 · 4 minute read

## A shop has to remember

Sam buys something from an online shop. The shop has to remember that order: today, tomorrow and next year.

The program that runs the shop cannot just hold it in its head. Programs stop and restart, and whatever they were holding is gone. The order has to be written somewhere that lasts. That place is a **database**.

## A database that holds tables

**Spanner** is one of Google Cloud’s databases. It keeps information in tables. The shop has a table of orders, with one row for each order:

| Order | Who | Total |
|---|---|---|
| 101 | Ana | £12 |
| 102 | Sam | £40 |
| 103 | Sam | £8 |

To get something back, you ask in **SQL**, a language for asking questions about tables. When Sam opens “My orders”, the shop asks Spanner for the rows where Who is Sam. Rows 102 and 103 come back, and Ana’s order stays where it is.

> **Diagram 1.** Shows: Sam, the shop’s program and Spanner in a row, with the table of orders under Spanner. Highlighted: rows 102 and 103, on their way back.

## It shares out the work as the shop grows

One machine can only hold so much, and answer so many questions a second.

So when a table gets big or busy, Spanner cuts it into parts called **splits**. Each split is a run of neighbouring rows, and different machines can look after different splits. Spanner decides where to cut. Your program still sees one table.

> **Diagram 2.** Shows: the orders table divided into three splits, each a run of order numbers, on three machines. Highlighted: the cuts.

## What if a building loses power?

Databases run on real computers, in real buildings. Buildings lose power.

**Your turn.** The shop’s database loses power where it is running. What happens to a shop that uses Spanner?

- The shop stops until the power is back.
  - That is what happens to a single database in a single place. Spanner is built to avoid it.
- **The shop keeps working.** ✓
  - Yes. Spanner has more copies of the orders, somewhere else.

## It keeps three copies

Google Cloud is spread over **regions**, such as London. Each region has separate parts called **zones**, and a problem in one zone should not take down the others.

When you set up Spanner in one region, it keeps a full copy of your data in each of three zones.

> **Diagram 3.** Shows: a box for the London region holding three zones, A, B and C, each with the same table. Highlighted: all three copies.

## Two copies must agree

When Sam places an order, Spanner does not count it as saved until at least two of the three copies have it.

That is why losing one zone is all right. Two copies are left, they can still agree, and the shop carries on.

> **Diagram 4.** Shows: zone A with no power. A new order reaches zones B and C. Highlighted: the two ticks that make it saved.

**Your turn.** Now two zones are off, and only zone C has power. Sam places another order. Is it saved?

- Yes, one copy is enough.
  - No. One copy cannot make a majority of three, so Spanner will not call the order saved.
- **No, two copies must agree.** ✓
  - Right. The shop has to tell Sam to try again later. That is better than saying “saved” when it may not be true.

> **Diagram 5.** Shows: zones A and B with no power, and the order waiting at zone C. Highlighted: “1 of 3”.

## Copies are not backups

The three copies protect you when a machine or a zone fails. They do not protect you from mistakes. If somebody deletes an order, it is deleted in all three.

To get back data that was deleted by mistake, you need a **backup**, which is a saved picture of the data from an earlier time.

## When to use it

Choose Spanner when the data must stay correct and the app must stay up while it grows. A bank or a busy shop are good examples.

It is not free to leave running. You pay for the computing power you set aside for it, even in a quiet hour. For a small project, a simpler database often costs less.

And it is not the place for files such as photos or invoices. Those go in a bucket.

## Keep this one idea

Spanner is a database that keeps several copies of your data and makes sure they agree. That is why it can lose a zone and carry on.

---

Sources, checked 2026-12-31:

- [Spanner replication](https://cloud.google.com/spanner/docs/replication): copies, majority to save
- [Instance configurations](https://cloud.google.com/spanner/docs/instance-configurations): three zones in a region
- [Schemas and data model](https://cloud.google.com/spanner/docs/schema-and-data-model): splits
- [Geography and regions](https://cloud.google.com/docs/geography-and-regions): regions and zones
- [Spanner pricing](https://cloud.google.com/spanner/pricing): paying for computing power over time
- [Backups](https://cloud.google.com/spanner/docs/backup): copies of the data from a point in time

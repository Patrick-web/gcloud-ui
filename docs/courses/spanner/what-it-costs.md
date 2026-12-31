# What it costs, and when to choose something else

Spanner, level 3, lesson 4 · 4 minute read

## You rent capacity

A Spanner **instance** is the computing power your databases run on. It is measured in **processing units** or in nodes, where 1,000 units make one node. The smallest instance is 100 units.

You pay for what you set aside, for as long as it exists, and for the data you store.

> **Diagram 1.** Shows: a meter running on an instance while no questions arrive. Highlighted: the meter.

**Your turn.** A test instance was made on Friday and not used all weekend. Does it cost money?

- No.
  - The capacity was set aside the whole time.
- **Yes.** ✓
  - Right. Delete test instances you no longer need, after checking nobody else uses them.

## Size

Too little capacity and questions wait. Too much and you pay for idle machines. Spanner can raise and lower it for you, if you turn that on.

## When something else fits

**Your turn.** Which job suits Spanner best?

- A list of guests for one party.
  - A spreadsheet does that.
- A million photos.
  - Files go in a bucket.
- **Orders for a busy shop that must never lose or double one.** ✓
  - Yes.

For a small app with modest traffic, another database such as Cloud SQL often costs less. To ask big questions across years of history, BigQuery is made for that.

## Keep this one idea

Spanner is for data that must stay right while it grows. You pay for readiness, not only for use.

---

Sources, checked 2026-12-31:

- [Compute capacity](https://cloud.google.com/spanner/docs/compute-capacity)
- [Spanner pricing](https://cloud.google.com/spanner/pricing)

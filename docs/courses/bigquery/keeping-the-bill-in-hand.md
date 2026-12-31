# Keeping the bill in hand

BigQuery, level 3, lesson 3 · 4 minute read

## Two charges

- **Storage:** keeping the data. A table left unchanged for 90 days is charged at a lower rate.
- **Compute:** answering questions.

## Two ways to pay for compute

- **On-demand:** by the data each query reads.
- **Capacity:** for computing power, measured in **slots**, over time.

> **Diagram 1.** Shows: a meter counting bytes, beside a row of rented seats ticking by the hour. Highlighted: each in turn.

**Your turn.** A small team asks a few questions a week. Which usually fits?

- **On-demand.** ✓
  - Yes. They pay only when they ask.
- Capacity, all day every day.
  - Paid for, and mostly idle.

## Limits

A **custom quota** limits how much data can be queried in a day, for a project or for each person. It stops one mistake from running up a large bill.

**Your turn.** A new analyst is learning. What protects the bill?

- **A daily limit, and maximum bytes billed on their queries.** ✓
  - Yes.
- Telling them to be careful.
  - Good, and not enough.

## Keep this one idea

Know which way you pay, and set a limit before somebody needs it.

---

Sources, checked 2026-12-31:

- [BigQuery pricing](https://cloud.google.com/bigquery/pricing)
- [Custom quotas](https://cloud.google.com/bigquery/docs/custom-quotas)

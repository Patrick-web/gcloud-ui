# Who can read the data?

BigQuery, level 3, lesson 1 · 4 minute read

## Two permissions, not one

To run a query you need to be allowed to **run jobs** in a project, and to **read the data** asked about.

- **BigQuery Job User** lets you run queries.
- **BigQuery Data Viewer** lets you read tables.

> **Diagram 1.** Shows: two keys, one to the machine that runs questions and one to the dataset. Highlighted: both.

**Your turn.** Ana has Data Viewer on the `sales` dataset only. Ana’s query is refused. Why?

- **Ana may read, but may not run a query.** ✓
  - Yes. Ana also needs Job User on a project.
- The dataset is empty.
  - An empty table gives an empty answer, not a refusal.

## Smaller than a dataset

Access can also be given on one table. For parts of a table there are rules for rows and for columns, so that somebody sees sales but not names.

**Your turn.** An outside agency needs sales figures, never customer names. What do you do?

- Give them the dataset and ask them not to look.
  - Asking is not a control.
- **Give them only what has no names, such as a view or a table made for them.** ✓
  - Right. A **view** is a saved question that people can read like a table. It must be set up so they cannot read the table behind it.

## Keep this one idea

Running and reading are separate. Share the smallest set of data that answers the need.

---

Sources, checked 2026-12-31:

- [BigQuery roles](https://cloud.google.com/bigquery/docs/access-control)
- [Authorized views](https://cloud.google.com/bigquery/docs/authorized-views)

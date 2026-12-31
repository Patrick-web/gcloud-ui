# Datasets and tables

BigQuery, level 1, lesson 2 · 3 minute read

## Three levels

A **table** holds rows and columns. Tables are grouped in a **dataset**. A dataset belongs to a project.

So a table’s full name has three parts:

`northwind-prod-4481.sales.orders`

Project, dataset, table.

> **Diagram 1.** Shows: a project box, a dataset box inside it, two tables inside that. Highlighted: the path to `orders`.

## Why group them

Access can be given on a dataset, and each dataset has a location. Keep together what the same people may read.

**Your turn.** Salaries and product sales are both to be analysed. How do you arrange them?

- Both in one dataset.
  - Whoever may read the dataset could read both.
- **In two datasets.** ✓
  - Yes. Then each can be shared with different people.

## Keep this one idea

Project, dataset, table. The dataset is a good place to decide who reads.

---

Sources, checked 2026-12-31:

- [Datasets](https://cloud.google.com/bigquery/docs/datasets-intro)

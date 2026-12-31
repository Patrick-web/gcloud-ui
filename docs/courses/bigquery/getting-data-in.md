# How does data get in?

BigQuery, level 2, lesson 3 · 3 minute read

## Three common ways

- **Load** a file, such as a CSV from Cloud Storage.
- **Stream** rows in as they happen.
- **Transfer** on a schedule from another service.

> **Diagram 1.** Shows: a file, a stream of rows and a clock, each with an arrow into one table. Highlighted: each arrow in turn.

**Your turn.** The owner looks at yesterday’s sales each morning. Which is enough?

- Stream every order the instant it happens.
  - It works, and it is more than the job needs.
- **Load once a night.** ✓
  - Yes.

## Check what arrived

Count the rows after a load and compare with the source. A date read in the wrong format or a heading taken as data spoils every answer later.

## Keep this one idea

Bring data in only as often as somebody needs it, and count it when it lands.

---

Sources, checked 2026-12-31:

- [Loading data](https://cloud.google.com/bigquery/docs/loading-data)

# Cheap to keep, costly to fetch

Cloud Storage, level 2, lesson 3 · 4 minute read

## Not all files are used alike

Product photos are fetched all day. Last year’s receipts are kept in case somebody asks, and hardly ever opened.

A **storage class** lets the price match that.

| Class | Good for | Shortest stay you pay for |
|---|---|---|
| Standard | files used often | none |
| Nearline | about once a month or less | 30 days |
| Coldline | about once a quarter or less | 90 days |
| Archive | about once a year or less | 365 days |

The further down the list, the less it costs to keep a file, and the more it costs to read it.

> **Diagram 1.** Shows: four shelves from near to far. Keeping gets cheaper going right; fetching gets dearer. Highlighted: Standard and Archive.

## Colder is not slower

An Archive file still opens straight away. What changes is the price.

## The shortest stay

Delete or replace a file before its shortest stay is over, and you pay as if it had stayed that long.

**Your turn.** A report is rebuilt every night and read all day. Which class?

- Archive, to save money.
  - You would pay to read it all day, and pay for a year each time it is replaced.
- **Standard.** ✓
  - Yes. It is used often and does not live long.

## Keep this one idea

Choose the class by how often you read the file and how long you keep it.

---

Sources, checked 2026-12-31:

- [Storage classes](https://cloud.google.com/storage/docs/storage-classes)
- [Cloud Storage pricing](https://cloud.google.com/storage/pricing)

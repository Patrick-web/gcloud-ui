# What is IAM, and why does it exist?

IAM, level 1, lesson 1 · 3 minute read

## Many people, many things

Northwind has files, a database and the program that runs its shop. Several people work there, and they do different jobs.

If everybody could do everything, a new starter could delete the orders on the first day. A stranger with one stolen password could take it all.

So something has to decide who may do what. In Google Cloud that is **IAM**, short for Identity and Access Management.

## It asks one question

Every time anybody tries to do something, IAM asks: may **this one** do **this** to **that**?

- **Who:** Sam.
- **What:** read a file.
- **Which thing:** the invoices bucket.

If something says yes, it happens. If nothing does, it is refused.

> **Diagram 1.** Shows: Sam, then a gate, then a bucket. Highlighted: the gate, with the question “May Sam read this?”.

**Your turn.** Northwind hires Ana today. Nobody has set anything up for Ana. What can Ana do with the shop’s files?

- Everything, because Ana works there.
  - Working there does not count. IAM only knows what it has been told.
- **Nothing yet.** ✓
  - Yes. Somebody has to allow Ana first.
- Read, but not change.
  - Not even that, unless somebody has allowed it.

## It is not only for people

Programs ask the same question. When the shop’s program saves an order, IAM checks that the program is allowed to.

## Keep this one idea

IAM decides who can do what, on which thing. Without a yes, the answer is no.

---

Sources, checked 2026-12-31:

- [IAM overview](https://cloud.google.com/iam/docs/overview)

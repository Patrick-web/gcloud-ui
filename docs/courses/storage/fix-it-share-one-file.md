# Fix it: share one file

Cloud Storage, level 1, lesson 4 · 3 minute read

## The accountant asks

Northwind’s accountant, who does not work there, needs one file: `year-end.pdf`. It sits in `northwind-invoices` with every other invoice. The accountant has a Google Account.

**Your turn.** What do you do?

- Give the accountant Storage Object Viewer on `northwind-invoices`.
  - They could then read every invoice, not one.
- Make the bucket public and send the name.
  - Everybody on the internet could read it.
- **Put a copy in a bucket made for this, and give the accountant Storage Object Viewer there.** ✓
  - Yes. They can read what is in that bucket, and nothing else of yours.

## When they are done

**Your turn.** The accountant has what they need. What now?

- Leave it, it is only one file.
  - Access that nobody remembers is how files leak.
- **Remove the role, and the bucket if it is no longer needed.** ✓
  - Done.

## What you used

A role is usually given on a whole bucket, so what you put in a bucket decides who can share it. (Level 2 shows a second way: a link that stops working.)

---

Sources, checked 2026-12-31:

- [IAM roles for Cloud Storage](https://cloud.google.com/storage/docs/access-control/iam-roles)

# Fix it: “permission denied”

IAM, level 2, lesson 5 · 4 minute read

## The shop stops saving receipts

The shop has been selling all morning, but no receipts are arriving. Its program reports:

> `shop@northwind-prod-4481.iam.gserviceaccount.com` does not have `storage.objects.create` access to the bucket `northwind-receipts`.

## Read the message

It tells you all three parts.

**Your turn.** Which is the “who”?

- Sam, who looks after the shop.
  - Sam is not the one asking.
- **The shop’s service account.** ✓
  - Yes. The program is what was refused.
- The receipts bucket.
  - That is the thing it was asking about.

**Your turn.** What was it trying to do?

- **Add an object.** ✓
  - Yes. That is what `storage.objects.create` means.
- Read a bucket’s name.
  - The words are `objects.create`: add an object.

## Choose the fix

**Your turn.** What do you give?

- Editor on the project.
  - The error stops, and the program can now delete almost anything.
- Storage Object Creator on the project.
  - It could then add files to every bucket in the project.
- **Storage Object Creator on `northwind-receipts`.** ✓
  - Right: the smallest role, on the smallest thing.

## If it still says no

Wait a few minutes. Then use Google’s **Policy Troubleshooter**, which takes a who, a permission and a thing, and tells you what allows or blocks it.

## What you used

The message names who, what and which thing. Answer it with the smallest role on the smallest thing.

---

Sources, checked 2026-12-31:

- [Troubleshooting access](https://cloud.google.com/iam/docs/troubleshooting-access)
- [IAM roles for Cloud Storage](https://cloud.google.com/storage/docs/access-control/iam-roles)

# A link that works for one hour

Cloud Storage, level 2, lesson 2 · 3 minute read

## A customer wants an invoice

The customer has no Google Account. You do not want the file to be public.

A **signed URL** is a web address that opens one file for a limited time. The longest you can give it is seven days.

> **Diagram 1.** Shows: a link with a clock beside it, opening one object; after the time runs out the same link stops at a shut gate. Highlighted: the clock.

## Whoever has the link has the file

A signed URL does not check who is using it. If the customer forwards it, the next person can use it too.

**Your turn.** You send a signed URL that lasts seven days. The next day you learn it went to the wrong person. What is true?

- Only the person you meant to send it to can open it.
  - The link does not know who is holding it.
- **That person can open the file until the link stops working.** ✓
  - Yes. So make links short, only as long as the job needs.

## Who makes the link

A signed URL is created by somebody, often a program, that already has access to the file. It lends that access for a while.

## Keep this one idea

A signed URL is a temporary key that anybody can carry. Keep its life short.

---

Sources, checked 2026-12-31:

- [Signed URLs](https://cloud.google.com/storage/docs/access-control/signed-urls)

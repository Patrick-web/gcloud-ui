# Getting a deleted file back

Cloud Storage, level 3, lesson 2 · 4 minute read

## Deleted is not always gone

By default, a deleted file is kept for seven more days, where you cannot read it but you can restore it. This is **soft delete**.

The seven days can be made longer or shorter, or soft delete can be switched off. Check your bucket before you rely on it.

It also covers a file that was replaced by a newer one.

> **Diagram 1.** Shows: a file going from the bucket to a waiting area with a seven day clock, and a road back. Highlighted: the road back.

**Your turn.** Somebody deleted an invoice three days ago. The bucket has the default settings. Can you get it back?

- No, deleted is deleted.
  - Not within the seven days.
- **Yes, restore it.** ✓
  - Right.

**Your turn.** And if they deleted it three weeks ago?

- **Not from soft delete.** ✓
  - Yes. The seven days have passed.
- Yes, the same way.
  - It is no longer kept.

## Keeping older versions

**Object Versioning** keeps an old version each time a file is replaced or deleted, until you remove it. It is off unless you turn it on, and every kept version costs money.

## Keep this one idea

Know how long your bucket keeps deleted files, before you need it.

---

Sources, checked 2026-12-31:

- [Soft delete](https://cloud.google.com/storage/docs/soft-delete)
- [Object Versioning](https://cloud.google.com/storage/docs/object-versioning)

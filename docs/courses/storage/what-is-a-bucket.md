# What is a bucket, and what is an object?

Cloud Storage, level 1, lesson 1 · 3 minute read

## Somewhere to keep files

Northwind has invoices, product photos and receipts. They need a home that does not fill up and does not live on one person’s laptop.

That is **Cloud Storage**.

## Two words

A file kept there is called an **object**. It can be any kind of file.

Objects live in a **bucket**. Every object is in exactly one bucket, and every bucket is in a project.

> **Diagram 1.** Shows: a project holding two buckets, each with a few objects. Highlighted: one object inside its bucket.

## You choose where the bucket is

When you make a bucket you choose its **location**: the part of the world where its files are stored.

## Objects are replaced, not edited

You cannot open an object in the bucket and change one line. To change it, you put a whole new version in its place.

**Your turn.** An invoice has one wrong number. How do you fix it in the bucket?

- Edit the number inside the bucket.
  - An object cannot be changed in place.
- **Upload a corrected file with the same name.** ✓
  - Yes. The new one takes the old one’s place.

## Keep this one idea

Files are objects, objects live in buckets, and you replace them whole.

---

Sources, checked 2026-12-31:

- [About Cloud Storage](https://cloud.google.com/storage/docs/introduction)
- [About objects](https://cloud.google.com/storage/docs/objects)

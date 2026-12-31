# Names, and folders that are not really folders

Cloud Storage, level 1, lesson 2 · 3 minute read

## A bucket’s name is one of a kind

No two buckets in Google Cloud can have the same name, even in different companies. `invoices` was taken long ago. Northwind uses `northwind-invoices`.

A bucket cannot be renamed. To get another name, you make a new bucket and move the files.

## The slash is part of the name

You see this and think of a folder inside a folder:

`2026/march/invoice-0412.pdf`

In an ordinary bucket there are no such folders. That whole line, slashes and all, is the object’s name. Apps draw folders from the slashes to make the list easier to read.

> **Diagram 1.** Shows: on the left, a tree of folders as an app draws it; on the right, the same objects as a flat list of long names. Highlighted: the slashes.

(Google also offers buckets with real folders. You have to choose that when you make the bucket.)

**Your turn.** You rename the “folder” `2026/march/` to `2026/april/`. What has to happen in an ordinary bucket?

- One folder changes its name.
  - There is no folder to rename.
- **Every object in it gets a new name.** ✓
  - Yes. With thousands of files, that takes a while.

## Keep this one idea

Pick bucket names carefully, and remember that a folder is usually only part of a name.

---

Sources, checked 2026-12-31:

- [About buckets](https://cloud.google.com/storage/docs/buckets)
- [About objects](https://cloud.google.com/storage/docs/objects)

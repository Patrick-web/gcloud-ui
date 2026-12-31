# How does access flow down?

IAM, level 2, lesson 2 · 4 minute read

## Boxes inside boxes

Google Cloud is arranged in levels: the **organization**, then **folders**, then **projects**, then the **resources** inside them.

A role given at one level reaches everything below it. This is called **inheritance**.

> **Diagram 1.** Shows: organization, folder, project and bucket, one inside the other. A role sits on the folder, and everything inside it is coloured. Highlighted: the folder.

## Access adds up

What you can do on a bucket is everything given on the bucket, plus everything given above it.

So a small role lower down does not shrink a large one higher up.

**Your turn.** Sam has Storage Admin on the project. You give Sam Storage Object Viewer on one bucket, hoping to limit Sam there. Can Sam delete files in it?

- No, the bucket’s role wins.
  - Neither one wins. They are added together.
- **Yes.** ✓
  - Right. To stop it, you must remove or narrow the role on the project.

## Finding where access comes from

Somebody can open a file, and the bucket’s own list does not name them. Look higher: the project, its folders, the organization. Then look at the groups they belong to.

**Your turn.** Ana is not listed on the bucket, yet Ana opens its files. Where could that come from?

- Nowhere, it must be a fault.
  - It is nearly always a grant somewhere else.
- **A role on the project, or a group Ana is in.** ✓
  - Yes. Both are easy to miss when you look only at the bucket.

## Keep this one idea

Access flows downwards and adds up. To take something away, find where it was given.

---

Sources, checked 2026-12-31:

- [Resource hierarchy and access](https://cloud.google.com/iam/docs/resource-hierarchy-access-control)

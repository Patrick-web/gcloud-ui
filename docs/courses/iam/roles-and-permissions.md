# How do I pick the smallest role?

IAM, level 2, lesson 1 · 4 minute read

## A permission has a shape

A permission is written as three words: the service, the kind of thing, and the action.

`storage.objects.get` means: in Cloud Storage, on an object, read it.

You do not give a permission by itself. You give a role that holds it.

## Three kinds of role

- **Basic roles** are Owner, Editor and Viewer. Each reaches across almost every service.
- **Predefined roles** are made by Google for one service, such as Storage Object Viewer.
- **Custom roles** are lists of permissions that you choose yourself.

Basic roles are easy, and far too wide. An Editor can create and delete things all over the project. Google advises against them in production.

> **Diagram 1.** Shows: three circles of different sizes over a project. The large one is Editor, the small one Storage Object Viewer. Highlighted: the small one.

## Start from the job

Do not start from the list of roles. Start from one sentence: what must this person do, to which thing?

**Your turn.** “The shop’s program adds a new receipt to a bucket. It never reads or deletes one.” Which role?

- Editor on the project.
  - It could delete the database too.
- Storage Admin on the bucket.
  - It could delete every receipt.
- **Storage Object Creator on the bucket.** ✓
  - Yes. It can add, and it cannot read or remove.

## When nothing fits

If every predefined role does too much, make a custom role. You then have to look after it: when a service gains new permissions, your list does not change by itself.

## Keep this one idea

Say the job in one sentence, then pick the smallest predefined role that does it.

---

Sources, checked 2026-12-31:

- [Roles and permissions](https://cloud.google.com/iam/docs/roles-overview)
- [IAM roles for Cloud Storage](https://cloud.google.com/storage/docs/access-control/iam-roles)

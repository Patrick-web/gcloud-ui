# Who can see my files?

Cloud Storage, level 1, lesson 3 · 3 minute read

## Nobody new, until you say so

A new bucket is not open to the world. People reach it because they have a role on it, or on something above it such as the project.

That is IAM, the same rule as everywhere else in Google Cloud.

> **Diagram 1.** Shows: a bucket with a gate, and two roads to it: a role on the bucket and a role on the project. Highlighted: both roads.

**Your turn.** You make a bucket. Ana has a viewer role for files on the whole project. Can Ana read what you put in it?

- No, it is your bucket.
  - A bucket belongs to the project, not to the person who made it.
- **Yes.** ✓
  - Right. The role on the project reaches the new bucket too.

## One way to give access, or two

There is an older way, called **access control lists** or ACLs, which sets access file by file. It is easy to lose track of.

Google recommends **uniform bucket-level access**, which turns ACLs off. Then IAM is the only answer to “who can see this?”.

## Keep this one idea

To know who can see a file, look at the roles on the bucket and everything above it.

---

Sources, checked 2026-12-31:

- [Access control](https://cloud.google.com/storage/docs/access-control)
- [Uniform bucket-level access](https://cloud.google.com/storage/docs/uniform-bucket-level-access)

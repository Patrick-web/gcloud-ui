# What happens when a key leaks?

IAM, level 3, lesson 1 · 4 minute read

## A password in a file

A program that runs **outside** Google Cloud still has to prove who it is. One way is a **service account key**: a small file holding a secret.

Whoever has the file is the service account. No password is asked, and no one checks where they are.

## How files get out

Keys end up in shared code, in chat messages, in an old laptop. A key that does not expire keeps working until somebody switches it off.

> **Diagram 1.** Shows: a key file copied from the shop’s program to a public code store, and a stranger using it. Highlighted: the stranger’s line to the data.

**Your turn.** A key was posted in public by mistake. You delete the post. Are you safe?

- Yes, it is gone.
  - Somebody may have copied it already.
- **No. The key itself must be disabled or deleted.** ✓
  - Yes. Then check the records for what was done with it.

## Safer ways

- Inside Google Cloud, **attach** a service account. There is no file.
- From another cloud or a build system, use **Workload Identity Federation**. It lets a program prove itself with an identity it already has, without a key.
- On your own computer, sign in as yourself.

**Your turn.** The shop runs inside Google Cloud. A guide says to download a key and put it next to the program. What do you do?

- Follow the guide.
  - That creates a secret you do not need.
- **Attach the service account instead.** ✓
  - Right. Nothing to store, so nothing to leak.

## Keep this one idea

The safest key is the one that was never made.

---

Sources, checked 2026-12-31:

- [Managing service account keys](https://cloud.google.com/iam/docs/best-practices-for-managing-service-account-keys)
- [Workload Identity Federation](https://cloud.google.com/iam/docs/workload-identity-federation)

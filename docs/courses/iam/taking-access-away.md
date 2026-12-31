# How do I take access away?

IAM, level 2, lesson 4 · 3 minute read

## Remove the grant

The list of who has which role on a thing is called its **allow policy**. Taking access away means removing a line from that list.

## One line may not be enough

A person can have access by more than one road: a role on the bucket, a role on the project, and a group they belong to.

Remove one road and the others still work.

> **Diagram 1.** Shows: Sam with three paths to the same bucket: directly, through a group, and through the project. One path is cut. Highlighted: the two that remain.

**Your turn.** Sam moved to another team. You removed Sam’s role on the invoices bucket. Sam still opens invoices. Why?

- IAM is broken.
  - It is doing what it was told.
- **Sam still has another road, such as the finance group.** ✓
  - Yes. Take Sam out of the group, and check the project too.

## It is not instant

Changes take a little time to reach everywhere, usually a few minutes and sometimes longer. Do not count on an access being gone the second you press the button.

## Before you remove, look

A role you remove from a **service account** can stop a program that needs it. Find out what uses it first.

## Keep this one idea

Find every road, remove each one, then check.

---

Sources, checked 2026-12-31:

- [Grant, change and revoke access](https://cloud.google.com/iam/docs/granting-changing-revoking-access)
- [How long access changes take](https://cloud.google.com/iam/docs/access-change-propagation)

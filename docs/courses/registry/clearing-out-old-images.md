# Clearing out old images

Registry, level 2, lesson 2 · 3 minute read

## They pile up

Every build adds an image. Storage costs money, and a thousand old images are hard to read.

A **cleanup policy** removes them for you. A **delete** rule says what may go. A **keep** rule says what must stay.

> **Diagram 1.** Shows: a long shelf of boxes, old ones fading, the latest few held in place. Highlighted: the held ones.

**Your turn.** You delete everything older than 90 days. The shop has not been released for four months. What is the risk?

- **The image that is running now gets deleted.** ✓
  - Yes. A new server could not fetch it.
- None, old means unused.
  - Old and in use is common.

**Your turn.** What protects it?

- **A keep rule for the most recent versions or the released tags.** ✓
  - Right.
- Hoping someone notices.
  - The rule runs without asking.

## Try first

A policy can run as a **dry run**, which reports what it would delete and deletes nothing.

## Keep this one idea

Say what to keep, not only what to delete, and try it dry.

---

Sources, checked 2026-12-31:

- [Cleanup policies](https://cloud.google.com/artifact-registry/docs/repositories/cleanup-policy-overview)

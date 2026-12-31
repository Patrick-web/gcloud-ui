# Who can add and take images?

Registry, level 2, lesson 1 · 3 minute read

## Push and pull

Putting an image into the registry is a **push**. Taking one out is a **pull**.

Two roles cover most needs:

- **Artifact Registry Reader:** pull.
- **Artifact Registry Writer:** pull and push.

> **Diagram 1.** Shows: a shelf with a one-way arrow out to the server and a two-way arrow to the build program. Highlighted: the arrows.

**Your turn.** The server only runs the shop. Which role?

- Writer.
  - A broken-into server could then replace your program.
- **Reader.** ✓
  - Yes.

**Your turn.** Who should be able to push?

- Everybody, to move fast.
  - Whoever can push can change what runs.
- **The program that builds, and very few people.** ✓
  - Right.

## Keep this one idea

Whoever can push can change your shop.

---

Sources, checked 2026-12-31:

- [Artifact Registry access control](https://cloud.google.com/artifact-registry/docs/access-control)

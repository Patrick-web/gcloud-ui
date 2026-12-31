# What is a registry?

Registry, level 1, lesson 1 · 3 minute read

## From a laptop to a server

A developer writes the shop’s program on a laptop. It has to run somewhere else, the same way, with everything it needs.

So it is packed into one bundle, called a **container image**. A **registry** is where those bundles are kept until something runs them.

Google Cloud’s is **Artifact Registry**. It can also keep other kinds of packages that programs are built from.

> **Diagram 1.** Shows: a laptop packing a box, the box going onto a shelf, and a server taking it from the shelf. Highlighted: the shelf.

**Your turn.** The server running the shop is replaced. Where does the new one get the program?

- From the developer’s laptop.
  - The laptop may be off, or changed since.
- **From the registry.** ✓
  - Yes. The same bundle as before.

## Repositories

Inside the registry, images are sorted into **repositories**, each in a location you choose.

## Keep this one idea

Build once, keep it in the registry, run that same bundle everywhere.

---

Sources, checked 2026-12-31:

- [Artifact Registry overview](https://cloud.google.com/artifact-registry/docs/overview)

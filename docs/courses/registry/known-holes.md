# Known holes in your image

Registry, level 3, lesson 1 · 3 minute read

## Borrowed parts

Your program is built on other people’s code. Some of it has faults that attackers know about. These are **vulnerabilities**.

Google’s **Artifact Analysis** can scan each new image as it is pushed. It has to be switched on, and it has its own price.

> **Diagram 1.** Shows: a box being checked as it goes on the shelf, with one part inside marked. Highlighted: the marked part.

**Your turn.** An image was clean in January. It is running unchanged in June. Is it still clean?

- Yes, nothing changed.
  - What people know has changed.
- **Not necessarily: new faults are found all the time.** ✓
  - Yes.

**Your turn.** A scan lists 80 findings. What first?

- Fix all 80 before anything else.
  - Some may not matter for your program.
- **The serious ones that have a fix available, in programs open to the internet.** ✓
  - Right.

## Keep this one idea

Rebuild now and then, and fix the serious, reachable holes first.

---

Sources, checked 2026-12-31:

- [Container scanning](https://cloud.google.com/artifact-analysis/docs/container-scanning-overview)

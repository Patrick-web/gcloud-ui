# Fix it: the release broke the shop

Registry, level 3, lesson 2 · 3 minute read

## Since ten minutes ago

The new release, `v13`, crashes at payment. `v12` worked.

**Your turn.** What first?

- Find the bug and write a fix.
  - Customers wait while you do.
- **Run `v12` again.** ✓
  - Yes. Go back first, study later.

**Your turn.** The tag `v12` was moved last week. What do you deploy?

- The tag `v12` anyway.
  - It may not be the image that worked.
- **The digest that was running before the release.** ✓
  - Right.

**Your turn.** How do you stop tags moving again?

- **Turn on immutable tags for the repository.** ✓
  - Yes. A tag then stays on its image.
- Ask people to remember.
  - A setting does not forget.

## What you used

Go back by digest, then make tags mean one thing.

---

Sources, checked 2026-12-31:

- [Create repositories](https://cloud.google.com/artifact-registry/docs/repositories/create-repos)

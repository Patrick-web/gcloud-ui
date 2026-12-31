# Fix it: which version is running?

Registry, level 1, lesson 3 · 3 minute read

## A bug that was fixed

The fix was pushed yesterday, tagged `latest`. The shop still shows the bug.

**Your turn.** Why might that be?

- The registry lost the fix.
  - Possible, and very unlikely.
- **The running server still has the image it started with.** ✓
  - Yes. Moving a tag does not change what is already running.

**Your turn.** How do you know for sure what is running?

- Look at which image has `latest` now.
  - That is what is on the shelf, not what is running.
- **Compare the running service’s digest with the digest of the fix.** ✓
  - Right.

**Your turn.** They differ. What next?

- **Deploy the fixed image by its digest, or by a tag made only for it.** ✓
  - Yes. Then check the digest again.
- Push the fix again.
  - It is already there.

## What you used

The shelf and the server are two places. Check the digest on both.

---

Sources, checked 2026-12-31:

- [Image names](https://cloud.google.com/artifact-registry/docs/docker/names)

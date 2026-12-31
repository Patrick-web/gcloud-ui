# Fix it: the bill from one loud program

Logs, level 3, lesson 3 · 3 minute read

## Ten times the usual

After Friday’s release the shop writes ten times as much as before. Nearly all of it is one line: `checking stock…`, at DEBUG, many times a second.

**Your turn.** What is the cause?

- More customers.
  - Orders are the same as last week.
- **The release left detailed logging switched on.** ✓
  - Yes.

**Your turn.** What do you do?

- Exclude everything from the shop.
  - You would be blind to its errors.
- **Exclude that line now, and fix the program.** ✓
  - Right. The exclusion stops the cost today; the fix removes the cause.

**Your turn.** The fix is released. What about the exclusion?

- Leave it for ever.
  - One day somebody may need that line and wonder where it went.
- **Remove it and check the volume.** ✓
  - Done.

## What you used

Find the line, stop the cost narrowly, fix the source, tidy up.

---

Sources, checked 2026-12-31:

- [Exclusions](https://cloud.google.com/logging/docs/exclusions)

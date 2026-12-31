# Fix it: the shop failed and nobody knew

Logs, level 2, lesson 4 · 3 minute read

## Seven hours

Payments failed from midnight until a customer rang at seven. The errors were in the log the whole time.

**Your turn.** What was missing?

- More logging.
  - The errors were already there.
- **Something that told a person.** ✓
  - Yes. An alert.

**Your turn.** Which alert?

- Every entry with any severity.
  - Thousands of messages that nobody reads.
- **More than a few payment errors in five minutes.** ✓
  - Yes.

**Your turn.** You made the alert. How do you know it works?

- It was saved, so it works.
  - A wrong filter saves just as well, and stays silent.
- **Cause a matching error in the test project and see the message arrive.** ✓
  - Right. Also check that it reaches somebody who is awake.

## What you used

Count what matters, send it to a person, and test the bell.

---

Sources, checked 2026-12-31:

- [Log-based metrics](https://cloud.google.com/logging/docs/logs-based-metrics)

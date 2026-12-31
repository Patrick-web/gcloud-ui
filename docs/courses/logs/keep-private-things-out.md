# What must never be logged?

Logs, level 3, lesson 2 · 3 minute read

## Logs are read by many

People who help with problems can often read logs, even when they may not read the database. Whatever the program writes there, they see.

## Never write

- Passwords, keys and tokens.
- Card numbers.
- More about a person than the problem needs.

> **Diagram 1.** Shows: a database behind a gate, and a log beside it with no gate, holding a copied password. Highlighted: the copy.

**Your turn.** Which line is safe?

- `Login failed for ana@example.com with password “spring2027”`
  - Now everybody who reads logs has the password.
- **`Login failed for customer 7`** ✓
  - Yes. Enough to investigate, and little to leak.

**Your turn.** A key was written to the logs yesterday. What matters most?

- Exclude such lines from now on.
  - Needed, but the key is already written and readable.
- **Treat the key as leaked: replace it, then stop the logging.** ✓
  - Right.

## Keep this one idea

Write logs as if a stranger will read them.

---

Sources, checked 2026-12-31:

- [Access control for logs](https://cloud.google.com/logging/docs/access-control)

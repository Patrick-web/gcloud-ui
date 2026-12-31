# Logging in, or being allowed?

IAM, level 1, lesson 2 · 3 minute read

## Two questions, not one

When you go to a hotel, the desk first checks who you are. Then your key card opens your room, and only your room.

Google Cloud does the same two things, and each has its own word.

- **Authentication** is checking who you are. Signing in with your password does this.
- **Authorization** is checking what you may do. IAM does this.

> **Diagram 1.** Shows: two gates in a row. The first says “Who are you?”, the second “May you do this?”. Highlighted: the second gate.

## Passing the first does not pass the second

Sam signs in with the right password. Google Cloud now knows it is Sam. That alone does not let Sam open anything.

**Your turn.** Sam signs in without trouble, then sees “permission denied” on a file. What went wrong?

- Sam’s password is wrong.
  - Sam got in, so the password worked.
- **Sam is known, but not allowed to read that file.** ✓
  - Right. This is authorization. Somebody has to give Sam a role.
- The file is damaged.
  - A damaged file is a different message. This one is about access.

## Why the difference helps

It tells you where to look. If you cannot sign in, look at the account and the password. If you are signed in and refused, look at what you have been given.

## Keep this one idea

Authentication: who are you? Authorization: what may you do?

---

Sources, checked 2026-12-31:

- [Authentication at Google](https://cloud.google.com/docs/authentication)

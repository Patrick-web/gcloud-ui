# Fix it: the new starter

IAM, level 1, lesson 5 · 3 minute read

## Monday morning

Ana joined Northwind’s finance team today. Ana can sign in, but opening any invoice says “permission denied”. Everybody else in finance can open them.

**Your turn.** Which question is failing?

- Authentication: who is Ana?
  - Ana signed in, so that part works.
- **Authorization: what may Ana do?** ✓
  - Yes.

## Look before you change

You check the bucket `northwind-invoices`. One role is there:

| Who | Role |
|---|---|
| The finance group | Storage Object Viewer |

**Your turn.** What is most likely wrong?

- **Ana is not in the finance group.** ✓
  - Yes. The others get in through the group, and Ana has not been added.
- The role is too small to open files.
  - Then nobody in finance could open them.
- The bucket needs a new role just for Ana.
  - It would work, but it repeats what the group already does.

## Fix it

**Your turn.** What do you do?

- Give Ana Storage Admin on the bucket.
  - Ana could now delete every invoice. That is far more than reading.
- Give allAuthenticatedUsers Storage Object Viewer.
  - That opens the invoices to every Google Account in the world.
- **Add Ana to the finance group.** ✓
  - Done. Ana can read what the team reads, and nothing more.

A change like this can take a few minutes to start working. If it still says no at once, wait and try again.

## What you used

Sign-in is not permission. Groups carry access. The smallest fix is often not a new role at all.

---

Sources, checked 2026-12-31:

- [Principals](https://cloud.google.com/iam/docs/principals-overview)
- [How long access changes take](https://cloud.google.com/iam/docs/access-change-propagation)

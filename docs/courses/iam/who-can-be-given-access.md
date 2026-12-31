# Who can be given access?

IAM, level 1, lesson 4 · 4 minute read

## The “who” has a name

IAM calls whoever is asking a **principal**. There are a few kinds you will meet often.

- A **person**, signed in with a Google Account, such as Sam.
- A **group**, which is a list of people with one address, such as the finance team.
- A **service account**, which is an account for a program.
- A whole **domain**, which means everybody at a company.

## Groups save work and mistakes

Five people in finance need to read invoices. You could give each of them the role. Or you could give it once to the group.

With the group, a new starter gets access by joining, and a leaver loses it by being taken out.

> **Diagram 1.** Shows: five people inside a group, and one line from the group to the invoices bucket. Highlighted: the single line.

**Your turn.** A sixth person joins finance. The role was given to the finance group. What do you do?

- Give the new person the role as well.
  - It would work, but now it is in two places and easy to forget.
- **Add them to the group.** ✓
  - Yes. They get what the group has, and nothing needs to change in IAM.

## Two that mean “the whole world”

There are two special names. **allUsers** means anybody on the internet, signed in or not. **allAuthenticatedUsers** means anybody signed in to a Google Account.

The second one sounds safe. It is not your company: it is any Google Account at all, including a stranger’s.

**Your turn.** Payroll should be read by Northwind’s staff only. Is allAuthenticatedUsers right?

- Yes, they have to sign in.
  - Anybody can make an account and sign in.
- **No, that lets in every Google Account.** ✓
  - Right. Give the role to a group of staff instead.

## Keep this one idea

Give access to groups where you can, and read “all” as “the whole world”.

---

Sources, checked 2026-12-31:

- [Principals](https://cloud.google.com/iam/docs/principals-overview)

# Rules that say no, and access that ends

IAM, level 3, lesson 2 · 4 minute read

## Usually, only yes

Most of IAM adds up: each role gives more. Sometimes a company needs a rule that no role can get past.

## Deny policies

A **deny policy** says that certain people may not use certain permissions, whatever roles they have.

> **Diagram 1.** Shows: Sam holding a large role, and a bar across the path to “delete”. Highlighted: the bar.

**Your turn.** A deny policy stops Sam deleting buckets. Later somebody makes Sam Owner of the project. Can Sam delete a bucket?

- Yes, Owner can do anything.
  - Not past a deny rule.
- **No.** ✓
  - Right. The deny rule is checked whatever the role says.

## Access for a while

A role can carry a **condition**: an extra test that must pass. A common one is a time limit.

Sam needs to fix a problem in production today. Give the role with a condition that ends it tonight. Nobody has to remember to remove it.

**Your turn.** A contractor needs to read invoices for one week. What is best?

- Give the role and make a note to remove it.
  - Notes get lost.
- **Give the role with an end date.** ✓
  - Yes. It stops by itself.

## Keep this one idea

A deny rule beats any role. A time limit removes access that would otherwise be forgotten.

---

Sources, checked 2026-12-31:

- [Deny policies](https://cloud.google.com/iam/docs/deny-overview)
- [Conditions](https://cloud.google.com/iam/docs/conditions-overview)

# Copies, zones and regions

Spanner, level 3, lesson 2 · 4 minute read

## One copy leads

In one region, Spanner keeps three full copies, one in each of three zones. For each split, one copy is the **leader**, and changes go through it.

A change is saved once a majority has it: two of the three.

> **Diagram 1.** Shows: three zones, one marked as leader, a write going to it and on to the others. Highlighted: two ticks.

**Your turn.** The leader’s zone loses power. What happens?

- Nothing can be written again until it returns.
  - The other two are a majority.
- **The others choose a new leader and carry on.** ✓
  - Yes.

## Why two copies are not enough

With two, losing one leaves one, and one is not a majority. Three is the smallest number that can lose one.

## A whole region

A **multi-region** setup keeps copies in several regions, so that one region can fail. It costs more. A write may also take longer, because agreement travels further.

**Your turn.** A small shop with customers in one country needs to survive a zone failing. Which setup?

- **One region.** ✓
  - Yes. Three zones already cover that.
- Multi-region.
  - It protects against more than was asked, and costs more.

## Keep this one idea

A majority must agree. Where you put the copies decides what you can lose.

---

Sources, checked 2026-12-31:

- [Replication](https://cloud.google.com/spanner/docs/replication)
- [Instance configurations](https://cloud.google.com/spanner/docs/instance-configurations)

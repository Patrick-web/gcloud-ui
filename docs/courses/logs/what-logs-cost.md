# What do logs cost?

Logs, level 3, lesson 1 · 4 minute read

## You pay mostly for volume

Cloud Logging charges mainly for how much you send into storage. Each project has a free amount every month; past that, more entries cost more. Keeping them longer than 30 days adds a charge.

## Noise

One part of a program that writes every small step can produce most of the bill and help nobody.

> **Diagram 1.** Shows: a stacked bar of log volume, one huge block of DEBUG lines. Highlighted: that block.

**Your turn.** The bill doubled. Where do you look first?

- At the number of errors.
  - Possible, but see what is actually large.
- **At which part of the system writes the most.** ✓
  - Yes.

## Writing less

The best fix is in the program. You can also set an **exclusion**, which stops matching entries from being stored.

An excluded entry is not kept for you to read later.

**Your turn.** Which is safe to exclude?

- All entries with severity below CRITICAL.
  - That throws away your errors.
- **The routine DEBUG lines from the noisy part.** ✓
  - Yes. Narrow exclusions are safer.

## Keep this one idea

Find the loudest source, and remove only what you would never read.

---

Sources, checked 2026-12-31:

- [Exclusions](https://cloud.google.com/logging/docs/exclusions)
- [Observability pricing](https://cloud.google.com/stackdriver/pricing)

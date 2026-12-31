# Being told when something breaks

Logs, level 2, lesson 2 · 4 minute read

## Do not wait for the phone

You should not learn from a customer that the shop is failing. An **alert** sends you a message when something you described happens.

## Two ways to watch

- A **log-based alert** tells you when a matching entry appears.
- A **log-based metric** counts matching entries. An alert can then tell you when the count goes too high.

> **Diagram 1.** Shows: a stream of entries, one path ringing a bell at a single line, another counting lines into a rising graph with a limit. Highlighted: the limit.

**Your turn.** A few cards are declined every hour. That is normal. What should wake somebody?

- Every declined card.
  - People soon ignore a bell that always rings.
- **Far more declines than usual in a short time.** ✓
  - Yes. Count them, and alert on the count.

**Your turn.** The database says it has deleted a table. Which watch?

- **Tell me at once, the first time.** ✓
  - Yes. Once is already serious.
- Tell me after a hundred.
  - That is ninety-nine too late.

## Keep this one idea

Alert at once on what should never happen, and on the count for what sometimes does.

---

Sources, checked 2026-12-31:

- [Log-based alerts](https://cloud.google.com/logging/docs/alerting/log-based-alerts)
- [Log-based metrics](https://cloud.google.com/logging/docs/logs-based-metrics)

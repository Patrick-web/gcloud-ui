# What a log line says

Logs, level 1, lesson 2 · 3 minute read

## Four things to look for

Here is one entry, made easy to read:

`03:00:12  ERROR  shop  Payment failed for order 214: card declined`

- **When:** 03:00:12.
- **How bad:** ERROR. This is called the **severity**.
- **From where:** the shop.
- **What:** the message.

> **Diagram 1.** Shows: the line split into four labelled parts. Highlighted: each part in turn.

## Severity

From mild to serious, the common ones are DEBUG, INFO, WARNING, ERROR and CRITICAL. A program chooses which to use, so a badly written one can call a disaster INFO.

## Times

Your screen may show your own time or UTC, the world’s shared clock. Check which before you compare it with what a customer told you.

**Your turn.** Which line do you read first when customers cannot pay?

- `INFO  shop  Page opened`
  - Everyday news.
- **`ERROR  shop  Payment failed`** ✓
  - Yes. It is serious, and it is about paying.
- `DEBUG  shop  Cart has 3 items`
  - Fine detail, useful later at most.

## Keep this one idea

When, how bad, from where, and what.

---

Sources, checked 2026-12-31:

- [Log entry](https://cloud.google.com/logging/docs/reference/v2/rest/v2/LogEntry)

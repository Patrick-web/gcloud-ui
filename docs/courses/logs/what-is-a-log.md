# What is a log?

Logs, level 1, lesson 1 · 3 minute read

## Nobody is watching

Northwind’s shop runs all night. At 03:00 a customer tries to pay and it fails. No person saw it.

A **log** is what a program writes down as it works, so that somebody can read it later. Each thing it writes is one **log entry**.

> **Diagram 1.** Shows: the shop’s program, and a list of lines growing beneath it, each with a time. Highlighted: the line at 03:00.

## Where they go

In Google Cloud, entries are collected by **Cloud Logging**. Many services write there by themselves, and your own program can write there too.

**Your turn.** A customer says payment failed last night. What helps most?

- Try to pay yourself today.
  - It may work today. That tells you little about last night.
- **Read what the shop wrote at that time.** ✓
  - Yes. The log is the record of what happened.
- Restart the shop.
  - That changes things before you know what was wrong.

## Keep this one idea

A log is your program’s diary. It is how you find out what happened when you were not there.

---

Sources, checked 2026-12-31:

- [Cloud Logging overview](https://cloud.google.com/logging/docs/overview)

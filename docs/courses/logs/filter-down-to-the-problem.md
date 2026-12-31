# Filter down to the problem

Logs, level 1, lesson 3 · 4 minute read

## Too much to read

The shop writes thousands of entries an hour. You do not read them. You **filter**: you say what you are looking for, and see only that.

## Narrow by three things

1. **Time.** Start with the minutes around the problem.
2. **Severity.** Show errors and worse.
3. **Words.** Look for something you know, such as the order number.

```
severity>=ERROR
"order 214"
```

The first line means errors and anything more serious. The second finds entries that contain those words. Written one under the other, both must be true.

> **Diagram 1.** Shows: a wide funnel of lines, narrowed three times until two remain. Highlighted: the two.

**Your turn.** A customer says order 214 failed “around three”. What do you do first?

- Read the whole day.
  - That is thousands of lines.
- **Set the time to around 03:00 and search for “order 214”.** ✓
  - Yes.

## Nothing found?

An empty result can mean nothing happened, or that your filter is wrong. Widen one thing at a time: first the time, then the severity.

**Your turn.** `severity>=ERROR` and “order 214” show nothing. What next?

- Decide nothing went wrong.
  - The program may have logged it as a warning.
- **Remove the severity line and look again.** ✓
  - Right.

## Keep this one idea

Narrow by time, severity and words. When you find nothing, widen one step.

---

Sources, checked 2026-12-31:

- [Logging query language](https://cloud.google.com/logging/docs/view/logging-query-language)

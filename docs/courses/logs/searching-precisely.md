# How do I search precisely?

Logs, level 2, lesson 1 · 4 minute read

## Entries have fields

An entry is not only a sentence. It has named parts, called **fields**: severity, time, what wrote it, and often details of its own.

A program can write those details as named values, such as an order number and a total. That is a **structured** log.

## Ask a field

```
severity=ERROR
jsonPayload.orderId="388"
jsonPayload.message:"denied"
```

`=` means exactly this. `:` means contains this.

> **Diagram 1.** Shows: one entry opened up into its fields, and each filter line pointing to a field. Highlighted: `orderId`.

**Your turn.** You search for the words `388`. What else might turn up?

- Nothing else, numbers are exact.
  - Words are looked for wherever they appear.
- **A total of £388, or another number that contains it.** ✓
  - Yes. Ask the field, and you get only the order.

## Or, and not

Lines are joined with AND. You can also write `OR` and `NOT`, in capitals.

```
severity>=ERROR AND NOT jsonPayload.message:"card declined"
```

**Your turn.** What does that show?

- Only declined cards.
  - `NOT` leaves them out.
- **Errors other than declined cards.** ✓
  - Right. Removing the expected errors makes the odd ones visible.

## Keep this one idea

Ask fields, not only words, and take out what you already understand.

---

Sources, checked 2026-12-31:

- [Logging query language](https://cloud.google.com/logging/docs/view/logging-query-language)

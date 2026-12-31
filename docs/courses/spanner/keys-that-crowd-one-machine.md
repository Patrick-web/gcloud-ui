# Keys that crowd one machine

Spanner, level 3, lesson 1 · 4 minute read

## Rows live in order

Spanner keeps rows sorted by key and cuts the table into **splits**, which different machines can look after.

## Always writing at the end

Now let the key be the time the order was made. Every new order is later than the last, so every new order goes to the same end, to the same split.

One machine does all the work while the others wait. This is a **hotspot**.

> **Diagram 1.** Shows: three splits. All new rows pile into the last one. Highlighted: the crowded split.

**Your turn.** Which key causes this?

- A random identifier.
  - New rows land all over the table.
- **Order numbers that count 1, 2, 3.** ✓
  - Yes. A number that only grows is the same trouble as a time.

## Spread the writes

- Use a random identifier, called a **UUID**.
- Or use a sequence whose numbers are scrambled by reversing their bits, so neighbours land far apart.
- Or put something that varies first in the key, such as the customer.

**Your turn.** The shop needs newest orders first for each customer. Which key is better?

- Time, then customer.
  - All new orders still crowd one end.
- **Customer, then time.** ✓
  - Right. Writes spread across customers, and each customer’s orders stay together.

## Keep this one idea

Do not start a key with something that only grows.

---

Sources, checked 2026-12-31:

- [Schema design best practices](https://cloud.google.com/spanner/docs/schema-design)

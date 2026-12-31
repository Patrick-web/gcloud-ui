# What is a public bucket?

Cloud Storage, level 2, lesson 1 · 4 minute read

## Open to anybody

A **public bucket** is one whose files anybody on the internet can read. No account, no password.

It happens when a role is given to **allUsers**, which means everybody.

## Sometimes that is right

The photos of Northwind’s products are on its shop page. Every visitor has to see them.

Payroll is not like that.

> **Diagram 1.** Shows: two buckets. The photos bucket has its gate open to a crowd; the payroll bucket’s gate is shut. Highlighted: the open gate.

**Your turn.** Which of these may be public?

- Customer invoices, because the file names are hard to guess.
  - A hidden name is not a lock. Names get shared and logged.
- **The product photos on the shop page.** ✓
  - Yes. They are meant for everybody.
- A backup of the orders database.
  - That is every customer’s details.

## A lock over the whole bucket

**Public access prevention** is a setting that stops a bucket being made public, whatever roles somebody tries to give. An organization can require it for all buckets.

**Your turn.** It is turned on for `northwind-payroll`. Somebody gives allUsers a viewer role there. What happens?

- The files become public.
  - The setting is there to stop exactly that.
- **The files stay private.** ✓
  - Right.

## Keep this one idea

Public means the whole world. Make only what you would print on a poster public, and lock the rest.

---

Sources, checked 2026-12-31:

- [Make data public](https://cloud.google.com/storage/docs/access-control/making-data-public)
- [Public access prevention](https://cloud.google.com/storage/docs/public-access-prevention)

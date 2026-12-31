# Who pays, and for what?

Google Cloud from zero, lesson 4 · 3 minute read

## You pay for what you use

There is no one price for Google Cloud. Each service counts something and charges for it.

Keeping files counts how much you keep, and for how long. A database may count the computing power you set aside, even while nobody is asking it anything.

So two questions are worth asking about anything you make: what does it count, and does it stop counting when I stop using it?

## Where the bill goes

Each project that costs money is linked to a **billing account**. That account says who pays.

> **Diagram 1.** Shows: three projects, each with a line to one billing account. Highlighted: the lines.

**Your turn.** You made a database to try something, and then went home. Nobody is using it. Can it still cost money?

- No, nothing is happening.
  - Some things are charged for existing, not only for working.
- **Yes, if it is charged for what you set aside.** ✓
  - Right. Delete the things you made to try something, when you are done.

## A warning is not a stop

You can set a **budget**, which sends a message when spending reaches an amount you choose.

An ordinary budget alert only warns you. The spending carries on until somebody does something about it.

## Trying it for free

A new Google Cloud account can start with a free trial credit, and some services have a small free amount every month. Read what is covered before you count on it.

## Keep this one idea

Know what each thing counts, delete what you no longer need, and remember that an alert only tells you.

---

Sources, checked 2026-12-31:

- [Cloud Billing overview](https://cloud.google.com/billing/docs/concepts): billing accounts and projects
- [Budgets and alerts](https://cloud.google.com/billing/docs/how-to/budgets): alerts do not cap spending
- [Free features and trial](https://cloud.google.com/free/docs/free-cloud-features)

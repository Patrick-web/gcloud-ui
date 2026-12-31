# What is “the cloud”?

Google Cloud from zero, lesson 1 · 3 minute read

## Somebody else’s computers

Northwind runs an online shop. The shop is a program, and a program needs a computer that is always on.

Northwind could buy that computer, put it in a cupboard and look after it. Or it could use computers that somebody else looks after, and reach them over the internet. That second way is **the cloud**.

**Google Cloud** is Google’s version of it. Google owns the buildings and the machines. Northwind asks for what it needs, and pays for it.

> **Diagram 1.** Shows: on the left, one computer in a cupboard at Northwind; on the right, rows of computers in a Google building, reached over the internet. Highlighted: the right side.

## You ask for things, not machines

You rarely ask Google Cloud for a whole computer. You ask for a **service**: a ready-made thing that does one job.

- **Cloud Storage** keeps files.
- **Spanner** keeps information in tables.
- **Cloud Logging** keeps a record of what your programs did.

Each thing you make with a service is called a **resource**. A place for files is a resource, and so is a database.

**Your turn.** Northwind wants somewhere to keep its invoices. Which sentence fits the cloud?

- Buy a bigger computer for the office.
  - That is the other way. Northwind would have to look after it.
- **Ask Cloud Storage for a place to keep them.** ✓
  - Yes. Google looks after the machines. Northwind looks after the files.
- Email them to Google.
  - No. You ask a service for a resource; no person at Google files them for you.

## Three ways to ask

You can ask by clicking on a website, called the **console**. You can type commands in a tool called **gcloud**. Or a program can ask for you, through an **API**, which is the way one program talks to another.

All three end in the same place. This app is one more way to ask.

## Keep this one idea

The cloud is computers that somebody else looks after. You ask them for services, and each thing you make is a resource.

---

Sources, checked 2026-12-31:

- [Google Cloud overview](https://cloud.google.com/docs/overview): services, resources, ways to interact

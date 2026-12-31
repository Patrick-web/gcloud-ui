# Sam can’t open a file

IAM, level 1, lesson 3 · 3 minute read

## Sam is told no

Sam works at a company called Northwind. Today Sam needs one invoice, `invoice-0412.pdf`.

The file is in a **bucket**. A bucket is Google Cloud’s name for a container that holds files. This one is called `northwind-invoices`.

Sam tries to open the file, and Google Cloud says no.

> **Diagram 1.** Shows: Sam, a closed gate, and the bucket `northwind-invoices` with the file inside. Highlighted: Sam’s request, stopped at the gate.

**Your turn.** Why did Google Cloud stop Sam?

- The file is broken.
  - Not this. Nothing is wrong with the file. Other people at Northwind open it.
- **Nobody has allowed Sam to open it.** ✓
  - Yes. Google Cloud says no until something says yes.
- Sam asked for the wrong file.
  - Not this. `invoice-0412.pdf` is the file Sam needs.

## Every action needs a permission

Before Google Cloud does anything, it checks who is asking and what they are allowed to do. Reading a file is one **permission**. Deleting a file is another.

Sam has no permission to read this file, so the answer is no. This is the normal starting point: a new person can do nothing until somebody lets them.

The part of Google Cloud that does this checking is called **IAM**, short for Identity and Access Management.

## Permissions come in bunches

You do not hand out permissions one at a time. You hand out a **role**, which is a bunch of permissions with a name.

Think of a ring of keys. Giving Sam a role gives Sam every key on the ring, including the ones Sam will never need. So the ring you pick matters.

Here are three roles for files:

| Role | What it lets Sam do |
|---|---|
| Storage Object Creator | Add new files. Not open them. |
| Storage Object Viewer | See the list of files, and open them. Change nothing. |
| Storage Admin | Everything, including deleting files and the bucket itself. |

Google calls a file in a bucket an **object**. That is why the word appears in two of the names.

**Your turn.** Sam only needs to read invoices. Which role do you give Sam, on this bucket?

- Storage Admin
  - It works, but Sam could now delete every invoice, and the bucket too. That is far more than Sam needs.
- **Storage Object Viewer** ✓
  - Sam can list and read the files, and change nothing. It is the smallest of the three that does the job.
- Storage Object Creator
  - Sam could add files, but still could not open one.

> **Diagram 2.** Shows: the gate open, and Sam’s request arriving at the file. Beside Sam, the role Storage Object Viewer with its two keys: “See the list of files” and “Read a file”. Highlighted: the role.

## A role counts where you give it

You did not give Sam “Storage Object Viewer” everywhere. You gave it **on one bucket**.

Northwind has a second bucket, `northwind-payroll`, with everybody’s pay in it.

**Your turn.** Nothing else gives Sam access to it. Can Sam now open a file in `northwind-payroll`?

- Yes, Sam has the role.
  - No. The role was given on `northwind-invoices`, so it says nothing about payroll.
- **No, not in that bucket.** ✓
  - Right. Sam can read invoices, and payroll stays closed.

> **Diagram 3.** Shows: two buckets side by side, each with a gate. The role is attached to `northwind-invoices`, whose gate is open. The gate of `northwind-payroll` is shut. Highlighted: the payroll gate.

## It also reaches everything inside

Buckets live in a **project**, which is a container for one piece of work and everything it uses.

If you give a role on the project, it reaches every bucket inside it. Give Sam “Storage Object Viewer” on Northwind’s project, and Sam can read invoices, payroll and every other bucket there.

So before you give a role, ask how much is inside the thing you are giving it on.

> **Diagram 4.** Shows: a box for the project around both buckets, with the role attached to the box. Both gates are open. Highlighted: the project box.

## Keep this one idea

Access is always three things: **who** can do **what**, on **which thing**.

| Who | Can do what | On which thing |
|---|---|---|
| Sam | Storage Object Viewer | `northwind-invoices` |

Give the smallest role that works, on the smallest thing that needs it.

---

Sources, checked 2026-12-31:

- [IAM overview](https://cloud.google.com/iam/docs/overview): permissions, roles, the three parts
- [IAM roles for Cloud Storage](https://cloud.google.com/storage/docs/access-control/iam-roles): what the three roles allow
- [Resource hierarchy and access](https://cloud.google.com/iam/docs/resource-hierarchy-access-control): roles reach what is inside

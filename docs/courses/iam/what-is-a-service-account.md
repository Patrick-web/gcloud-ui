# What is a service account?

IAM, level 2, lesson 3 · 4 minute read

## A program needs a name too

Northwind’s shop saves a receipt at three in the morning. No person is there to sign in. Yet IAM still asks who is asking.

A **service account** is an account for a program. It has an address that looks like an email address:

`shop@northwind-prod-4481.iam.gserviceaccount.com`

It has no password, and nobody types anything.

## Two things at once

You give a service account roles, just as you give them to Sam. So it is a **who**.

You can also control who may use it. So it is also a **thing** that people can be allowed to act as.

> **Diagram 1.** Shows: the shop’s program wearing a badge named “shop”, and the badge having one line to the receipts bucket. Highlighted: the badge.

## Attach it to the program

When a program runs inside Google Cloud, you **attach** a service account to the place it runs. Google then gives the program short-lived proof of who it is. There is no secret for you to store.

**Your turn.** The shop’s program and the reporting program both need access. One writes orders, the other only reads them. How many service accounts?

- One, shared by both.
  - The reporting program could then write orders, and you could not tell which one did what.
- **Two, one each.** ✓
  - Yes. Each gets only what it needs, and the records show which program acted.

## Acting as one

If you may act as a service account, you get everything it can do. A person with little access who may act as a powerful account is not a person with little access.

## Keep this one idea

One program, one service account, only the roles it needs. Be careful who may act as it.

---

Sources, checked 2026-12-31:

- [Service accounts](https://cloud.google.com/iam/docs/service-account-overview)
- [Best practices for service accounts](https://cloud.google.com/iam/docs/best-practices-service-accounts)

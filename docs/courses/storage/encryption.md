# Encryption: who holds the key?

Cloud Storage, level 3, lesson 1 · 4 minute read

## Scrambled on the disk

**Encryption** scrambles data so that only somebody with the key can read it.

Cloud Storage always encrypts your files before they are written to disk. You do nothing, and you cannot turn it off. When you are allowed to read a file, it is unscrambled for you.

## What it protects, and what it does not

It protects the data if somebody gets hold of the disk. It does not protect a file from a person who has a role that reads it.

**Your turn.** `northwind-payroll` is encrypted, and allUsers can read it. Is payroll safe?

- Yes, it is encrypted.
  - Google unscrambles it for anybody who is allowed, and here that is everybody.
- **No.** ✓
  - Right. Access decides who reads. Encryption does not replace it.

## Holding the key yourself

Some companies must control the keys, often because a law or a customer says so.

- **Google’s keys** (the default): Google creates and looks after them.
- **Customer-managed keys (CMEK):** you keep the key in Cloud Key Management Service and decide when it changes or stops.
- **Customer-supplied keys (CSEK):** you keep the key yourself and send it with each request.

> **Diagram 1.** Shows: the same locked file three times, with the key held by Google, by you inside Google Cloud, and by you outside. Highlighted: who holds the key.

**Your turn.** With your own key, what is the new risk?

- **Lose or destroy the key, and the files cannot be read.** ✓
  - Yes. With control comes the job of keeping it safe.
- The files are no longer encrypted.
  - They are, with your key.

## Keep this one idea

Your files are always encrypted. Choose your own key only when you must, and then guard it.

---

Sources, checked 2026-12-31:

- [Data encryption options](https://cloud.google.com/storage/docs/encryption)

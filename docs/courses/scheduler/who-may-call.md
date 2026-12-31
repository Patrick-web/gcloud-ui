# Who may ring the bell?

Scheduler and Tasks, level 3, lesson 2 · 3 minute read

## An open door

A scheduled job calls an address in your program. If anybody on the internet can call it too, anybody can start your nightly work, as often as they like.

## Prove who is calling

The job can call **as a service account**, sending proof of identity with each request. Your program accepts only that account.

> **Diagram 1.** Shows: two callers at a gate, the scheduler with a badge and a stranger without. Highlighted: the badge.

**Your turn.** The address is long and secret. Is that enough?

- Yes, nobody can guess it.
  - Addresses end up in logs and messages.
- **No. Require the caller to prove who it is.** ✓
  - Right.

**Your turn.** Which account should the job use?

- One with Owner on the project.
  - Far more than calling one program needs.
- **One that may only call that program.** ✓
  - Yes.

## Keep this one idea

Every door a job uses should ask who is there.

---

Sources, checked 2026-12-31:

- [Scheduler authentication](https://cloud.google.com/scheduler/docs/http-target-auth)
- [Cloud Tasks HTTP targets](https://cloud.google.com/tasks/docs/creating-http-target-tasks)

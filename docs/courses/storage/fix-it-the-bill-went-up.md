# Fix it: the bill went up

Cloud Storage, level 2, lesson 4 · 4 minute read

## This month costs more

Nothing seems new. Cloud Storage charges mainly for what you keep, what you ask it to do, and what you send out.

**Your turn.** The number of files has not changed. The charge for sending data out has grown ten times. What do you look at?

- Who is making new files.
  - Keeping is not the part that grew.
- **Who is downloading, and whether something is public.** ✓
  - Yes.

## Found it

`northwind-videos` is public, and another website shows Northwind’s videos on its own pages. Northwind pays for every view.

**Your turn.** What stops it?

- Move the videos to Archive.
  - Each download would cost more, not less.
- **Stop the bucket being public, and give the shop’s own pages another way in.** ✓
  - Right. The shop’s program can hand out short signed URLs.
- Delete the videos.
  - It stops the bill and the shop’s videos too.

## What you used

Read the bill by its parts. Keeping, asking and sending have different causes and different fixes.

---

Sources, checked 2026-12-31:

- [Cloud Storage pricing](https://cloud.google.com/storage/pricing)
- [Signed URLs](https://cloud.google.com/storage/docs/access-control/signed-urls)

# Fix it: somebody has too much access

IAM, level 3, lesson 4 · 4 minute read

## A review

You look at the production project and find this:

| Who | Role on the project |
|---|---|
| Sam | Owner |
| The shop’s service account | Editor |
| allAuthenticatedUsers | Storage Object Viewer |

Sam only reads invoices. The shop’s program only adds receipts.

**Your turn.** Which line do you fix first?

- Sam is Owner.
  - Too wide, and it must be fixed. Still, it is one known person.
- The shop’s account is Editor.
  - Also too wide. One other line lets in strangers.
- **allAuthenticatedUsers can read files.** ✓
  - Yes. Anybody with a Google Account can read every file in the project, right now.

## Narrow, do not only remove

If you delete the shop’s Editor role and give nothing back, the shop stops.

**Your turn.** What is the safe order for the shop’s account?

- Remove Editor, then see what breaks.
  - Your customers find out before you do.
- **Give Storage Object Creator on the receipts bucket, then remove Editor, then watch for errors.** ✓
  - Right. Give what it needs before you take away the rest. Check what else the program does: saving receipts may not be its only job.

## Let Google point

IAM can suggest smaller roles by looking at which permissions were used over the past 90 days. Treat it as advice: a job done once a year may not show.

## What you used

Close what is open to the world first. Then give the small role, remove the large one, and watch.

---

Sources, checked 2026-12-31:

- [Principals](https://cloud.google.com/iam/docs/principals-overview)
- [Role recommendations](https://cloud.google.com/iam/docs/recommender-overview)

# Handover: the final review of IAM, round 5

## TL;DR

- IAM shows who has access to a Google Cloud project, which keys exist and what changed. It is built, but no review has passed it yet.
- This page starts one more independent review, by someone who did not build it and has not seen how it was built.
- To pass, every one of the seven scores has to be 4 or higher. In round 4, six were, and one was a 3.
- What you do: open a new session in this folder and paste the text of section 1.
- The review changes nothing in the app and never touches the real Google Cloud.

## 1. Paste this into a new session

> You are the independent reviewer of the IAM tool of gcloud-ui, round 5, on the branch supabase-style. You did not build it.
>
> Read `docs/reviews/README.md` and follow it exactly. Then read `docs/BRIEF.md` in full, `docs/tools/iam.md`, and the earlier reviews `docs/reviews/iam-1.md` to `iam-4.md`. Don't read the code, the commit history, `docs/PROGRESS.md` or `docs/HANDOVER.md`: they hold the reasoning of the builder.
>
> Everything is built already. Build nothing and run no tests. Use the app only through `python3 scripts/drive.py`, against the stand-in. Never use a Google login, and run no gcloud command. Never press "Show in Finder", "Open with another app", "How to install gcloud" or a link to the console.
>
> Do the ranked jobs, try to break it, and look at the photos in `docs/screens/iam/`. Repeat the steps of every finding of round 4, and try variations of them. Then look for faults that no earlier review names. The worst mistake is a wrong "nothing here": missing permission, partial results and "no recorded use" must always be said on screen.
>
> Give the scores that the evidence supports, high or low. Write only `docs/reviews/iam-5.md`, in the form of the README. Change no other file, fix nothing and commit nothing. End with the seven scores and the most serious finding.

## 2. Before it starts

- Use a new session, not the one that built IAM.
- Let no build or test run at the same time: it slows the app down and spoils the score for speed.
- The photos are only on this Mac, not in Git, so the review has to run here.

## 3. After it, for the session that builds

1. Commit `docs/reviews/iam-5.md` as it is. Never edit it.
2. Run `python3 scripts/evidence.py`. It reads the scores and says whether IAM passes.
3. **Passed:** write that in `docs/PROGRESS.md` and `docs/HANDOVER.md`, then go on with `docs/tools/logging-plan.md`. The full check still ends with "CHECK FAIL", because of the old scores of Foundation and Spanner.
4. **Not passed:** fix the findings with the loop in `AGENTS.md`, and write down that no reviewer has seen those fixes. The rules allow four rounds and the user asked for this fifth one, so a sixth is again the user's choice.

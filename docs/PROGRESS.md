# Progress

**Now:** stage 1, Spanner, step 6 "Independent review", round 4.

**Just finished:** round 3 (`docs/reviews/spanner-3.md`) scored Keyboard 3 and the rest 4. Its nine findings are fixed test-first, and every fix was broken on purpose to see its test fail.

**Next action:** read `docs/reviews/spanner-4.md` when it is there. It is the last round: fix what it finds, write down what stays open, close Spanner (step 7), then start Cloud Storage with step 1.

The foundation closes together with Spanner and Cloud Storage: F024, F026 and F027 need real tools.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3 |
| spanner | 6 of 7, round 4 under way |
| storage | not started |

## Decisions for the user to check

1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.
5. After signing in again, a query that only reads runs again by itself. A change never does: you run it yourself.
6. An open transaction does not stop you from opening another project. The title bar then says "Not saved" and leads back to it.

## Open problems

None yet.

# Progress

**Now:** stage 1, Spanner, step 6 "Independent review", fixing round 2 before round 3.

**Just finished:** round 2 (`docs/reviews/spanner-2.md`) scored Keyboard and Safety 3, the rest 4. Its nine findings are fixed test-first. Most important: a list that stopped goes on from the statement that failed and never repeats a change.

**Next action:** take the Spanner photos again, refresh `target/review-build`, and start review round 3 with a fresh subagent. When every score is 4 or higher: close Spanner (step 7), then start Cloud Storage with step 1.

The foundation closes together with Spanner and Cloud Storage: F024, F026 and F027 need real tools.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3 |
| spanner | 6 of 7, round 3 next |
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

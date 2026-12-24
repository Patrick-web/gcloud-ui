# Progress

**Now:** stage 0 (foundation), step 6 "Independent review", round 2.

**Just finished:** all 16 findings of review 1 are fixed, each with a test. Orchestrator note 4 is handled: a behaviour that a review disproves goes back to not passing until a test reproduces the finding.

**Next action:** fix what review 2 finds, then design Spanner. F024, F026 and F027 stay open until Spanner and Cloud Storage exist.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7 |
| spanner | not started |
| storage | not started |

## Decisions for the user to check

1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.

## Open problems

None yet.

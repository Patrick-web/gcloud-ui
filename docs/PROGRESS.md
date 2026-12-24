# Progress

**Now:** stage 1, Spanner, step 4 "Build test-first".

**Just finished:** the foundation passed review round 3 (all scores 4); its five findings are fixed, each with a test that failed first. The stand-in Spanner (SQL, sessions, transactions, backups, operations) and the real client against it are done and tested.

**Next action:** the Spanner screen: state and view for the explorer, table browser and query tabs, interaction tests first.

The foundation closes together with Spanner and Cloud Storage: F024, F026 and F027 need real tools.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3 |
| spanner | 4 of 7 |
| storage | not started |

## Decisions for the user to check

1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.

## Open problems

None yet.

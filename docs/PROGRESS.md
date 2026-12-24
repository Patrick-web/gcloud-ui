# Progress

**Now:** stage 1, Spanner, step 4 "Build test-first".

**Just finished:** group 3, the query tabs: the kit's Editor with completion and hover, typed parameters, several statements, streaming, stop, plans, history, saved queries, export (77 interaction tests).

**Next action:** changes and transactions (S074 to S085), then schema views and the database page (S049 to S053), backups and operations (S087 to S093), the rest (S094 to S102). Then `scripts/emulator-test.sh` on its own ports, and the reviews.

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

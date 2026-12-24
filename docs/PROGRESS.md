# Progress

**Now:** stage 1, Spanner, step 6 "Independent review", round 1.

**Just finished:** all 102 behaviours of Spanner have a test: schema and DDL, database and instance pages, backups, operations, Cmd+K, console links, kept state, an expired login, work without a mouse, and 1000 by 700 with 150% text.

Of 51 deliberate breaks the tests caught 50. The missed one was code that did nothing, and is removed. `scripts/emulator-test.sh` passes against Google's Spanner emulator: schema, transactions, paging with NULLs, filters, copied INSERTs, partitioned runs and schema changes.

**Next action:** review round 1 of Spanner is under way (`docs/reviews/spanner-1.md`). Fix every serious finding and every score below 4 test-first, then round 2 by another fresh subagent. Cloud Storage starts only when that review passes.

The foundation closes together with Spanner and Cloud Storage: F024, F026 and F027 need real tools.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3 |
| spanner | 6 of 7, round 1 under way |
| storage | not started |

## Decisions for the user to check

1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.
5. After signing in again, a query that only reads runs again by itself. A change never does: you run it yourself.

## Open problems

None yet.

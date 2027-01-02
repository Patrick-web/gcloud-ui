# Build: Pub/Sub, then BigQuery (started 2027-01-02, unattended)

The user asked for both to be built to the end without supervision. Independent reviews come after, not during: the user decided on 2027-01-02 that they wait until the tools are built. This file is the coordinator's state: one fresh agent per stage, one at a time.

Sources: `docs/tools/pubsub-plan.md`, `docs/tools/bigquery-plan.md`, `AGENTS.md`. Choices in the plans take their defaults; new choices go in `docs/PROGRESS.md` under "Decisions for the user to check". Mock-ups that a plan wants approved are made, decided by the builder and left for the user to check.

| # | Stage | State |
|---|---|---|
| 1 | Pub/Sub: facts, design `docs/tools/pubsub.md`, behaviours, core, client, stand-in | done |
| 2 | Pub/Sub: lists, topic and subscription pages, Access | done |
| 3 | Pub/Sub: peek, publish, replay, Cmd+K, faults, photos | done |
| 4 | BigQuery part A, steps A1-A3 (shared grid and row panel) | done |
| 5 | BigQuery part A, steps A4-A6 (export, query screen, history) | done |
| 6 | BigQuery: facts, design, behaviours, client, stand-in | done |
| 7 | BigQuery: explorer, table page, editor (Q001-Q027) | done, except Q023 (needs Run, stage 8) |
| 8 | BigQuery: running, export, history, fitting in (Q030-Q073) | done |
| 9 | Full tests, `scripts/check.sh`, handover notes | done |

Disk was full on 2027-01-02: `target/debug/incremental` (31 GB) was removed. Check `df -h .` before long builds and remove it again when under 5 GB.

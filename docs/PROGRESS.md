# Progress

**Now:** stage 1, Spanner, step 4 "Build test-first".

**Just finished:** group 2, the table browser: rows by key, sorting, filters, columns, menus, row panel, copies, protobuf types, export to a file (53 interaction tests, 43 behaviours passing, `scripts/mutants/spanner.toml` proves that the tests notice breaks). First look at the real screen in both modes and sizes (`scripts/drive/spanner-table.txt`, `docs/screens/spanner/`): column widths, the statement line and a false "0 rows" after a failure are fixed.

**Next action:** group 3: query tabs with the kit's own Editor (S054 to S072, note 5). Then schema views and the database page (S049 to S053), changes and transactions (S073 to S085), backups and operations (S087 to S093), the rest (S009, S015, S047, S048, S094 to S102).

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

# Progress

**Now:** stage 1, Spanner, step 4 "Build test-first".

**Just finished:** group 1 of the Spanner screen: database picker, explorer and tabs, with keyboard and restart (15 interaction tests). The shared logic for showing, unfolding and copying a value (`core/src/spanner/cell.rs`).

**Next action:** group 2, the table browser (S011, S017 to S048): `grid.rs`, `table_doc.rs`, `filters.rs`, `row_panel.rs`, `export.rs`, interaction tests first. Then schema views (S049 to S053), query tabs with the kit's own Editor (S054 to S072, note 5), changes (S073 to S086), backups and operations (S087 to S093), the rest (S094 to S102).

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

# Progress

**Now:** stage 1, Cloud Storage, step 1 "Think".

**Just finished:** Spanner is closed. Round 4 (`docs/reviews/spanner-4.md`) scored 4 on everything, its medium findings are fixed test-first, 135 of 135 behaviours pass, and the client agrees with Google's own emulator.

**Next action:** write `docs/tools/storage.md`, then list its behaviours in `docs/tools.json`.

`scripts/check.sh` still ends in CHECK FAIL, only because foundation F027 (switching between two tools) needs a second tool.

## State of the tools

| Tool | Step |
|---|---|
| foundation | 6 of 7, review passed in round 3, F027 waits for Cloud Storage |
| spanner | closed, review passed in round 4 |
| storage | 1 of 7 |

## Decisions for the user to check

1. The app follows the one active gcloud account, instead of managing several accounts itself.
2. Editing is switched off again at every start, for every project.
3. Marking a project as production is immediate; taking the mark away asks first and switches editing off.
4. A tool only appears in the tool rail once it is finished.
5. After signing in again, a query that only reads runs again by itself. A change never does: you run it yourself.
6. An open transaction does not stop you from opening another project. The title bar then says "Not saved" and leads back to it.

## Open problems

Small leftovers of Spanner's last review, none of them loses data:

1. At 1000x700 with the text at 150%, a tab with unsaved changes has little room: its name and "not saved" are cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.

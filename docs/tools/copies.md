# Copies

A history of what was copied in the app, built in step 7 of `docs/ui-improvements-plan.md`. The approved mock-up is `docs/prototypes/copies.html`.

## What is kept

- Every copy made through `ui::copy`, and text selected and copied with Cmd+C, with the time, tool, project, what it is of and what it is.
- 7 days, in `copies.json` in the app's data folder, readable only by your user. Pinned copies never expire.
- At most 200 copies of 256 KB each. A longer text is cut and its card says so.
- Never kept: signed links, private keys, tokens, addresses with a password, and fields named like a password or secret.
- Production data that you copy stays on disk for those 7 days, and longer if pinned.

## Where it is

- A side bar icon above Settings, only when there are copies. Cmd+K, "Copies", always.
- Cards with the start of the text: a table as cells, JSON one value in a line.
- An opened copy: read and change, lay out JSON, compare with another, copy again (kept as a new copy), open the tool it is from.

# Handover

## TL;DR

- The whole interface has a new look, after the design of Supabase, in four colour themes, light and dark. It is built from shared pieces that are all on one screen of the app: press Cmd+K and type "Components".
- Everything the app could do before, it still does. The app shell, Spanner and Cloud Storage passed their independent reviews in the old look. In the new look, Cloud Storage passed its last review. The app shell and Spanner each had one score just below the pass mark. The causes are fixed and tested since, but no reviewer has looked again.
- IAM is new: who has access and where it comes from, service accounts with their keys, and who changed what. It only reads. Its fourth and last review did not pass, by one score of seven. What it found is fixed since, but nobody independent has seen those fixes.
- Cloud Storage does everything with files: finding, looking, downloading, uploading, copying, moving, deleting, links, older versions and bringing deleted files back, and it shows and changes the settings of a bucket. Every listed behaviour is proven.
- Five ideas from Supabase that the user chose are built: messages that form a deck, Restore after a delete, a path where every name can be opened and switched, a palette with second pages, and a picture of the schema. Nobody has reviewed them yet.
- Logs is new and all its features are built: the list, search, time and chart, one line in a side panel, following new lines, copying and export, columns and keys, and clear messages when something cannot be read. It only reads. Nobody independent has reviewed it, and four of its search behaviours are not proven yet.
- No agent has tried anything against real Google Cloud, only against a stand-in. The short checks to do with a real login are listed in a separate document.
- The next agent starts with `AGENTS.md`, then this page.

## How to run it

- See the app with made-up data and no login: `zsh scripts/build-drive.sh`, then `python3 scripts/drive.py --socket`.
- Start the real app with your own login: `cargo run --release -p gcloud-ui`. Only you do this, never an agent.
- The icon: open `docs/icon/index.html` in a browser, choose, press "Download SVG", then run `zsh scripts/icon.sh ~/Downloads/gcloud-ui-icon.svg` and build again. `zsh scripts/bundle.sh` makes "GCloud UI.app" in `target/`.
- The full check: `zsh scripts/check.sh`.

## Where each tool stands

The photos are only on this Mac, not in Git. In a fresh clone, make them with the scripts in `scripts/drive/`.

| Tool | State | Latest review | Photo |
|---|---|---|---|
| Foundation | New look, findings fixed, not reviewed again | `docs/reviews/foundation-5.md`: Clarity 3 before the fixes, the rest 4 or more | `docs/screens/foundation/production-light-1440.png` |
| Spanner | New look, findings fixed, not reviewed again | `docs/reviews/spanner-6.md`: Clarity 3 before the fixes, the rest 4 | `docs/screens/spanner/query-result-light-1440.png` |
| IAM | All parts built, last findings fixed, not reviewed again | `docs/reviews/iam-4.md`: States 3 before the fixes, the rest 4 or 5 | `docs/screens/iam/access-light-1440.png` |
| Logs | All features built, not reviewed, L001, L002, L004 and L010 not proven | None yet | `docs/screens/logging/` |
| Cloud Storage | New look, passed, small findings fixed since | `docs/reviews/storage-5.md`: 4 everywhere | `docs/screens/storage/toolbar-light-1440.png` |

The fixes were made after those reviews. Tests and breaks cover them, and all new photos were looked at, but no reviewer has seen the fixes. The rule was four rounds, so there is no further one, and the full check therefore still ends with "CHECK FAIL" for the three old scores. `docs/PROGRESS.md` has the next steps in order. Its rules are in `docs/DESIGN.md`, and the work is on the branch `supabase-style`, which was never pushed.

## What to build next

Finish Logs (stage 2 in `docs/BRIEF.md`). The design is `docs/tools/logging.md`, the behaviours are L001 to L075.

1. Prove L001, L002, L004 and L010 (the search language and the Enter keys): a test in `crates/app/tests/logging.rs` and a photo each, then `python3 scripts/behaviours.py pass logging …`. Check that Shift+Enter and Cmd+Enter do what the behaviours say.
2. Step 9 of 9: the independent review by a fresh agent (`docs/reviews/README.md`), then the fixes. No build or test run during the review.

The user decided on one review at the end of the whole tool (decision 162), one full step at a time (decision 166), and no commit unless asked. After each group run only the touched tests, and the full suite at the end of a step.

The reviews of the newest parts of the other tools are still postponed by the user. `docs/PROGRESS.md` says which part belongs to which tool.

Small things seen in Logs and not fixed:

- After stopping and starting Live, the "Other time" button shows "Last hour".
- The foot says "At least 36 lines" after a search that could not be read.
- After stopping a re-read that had every line, the chart says "Not read yet before" the start of the time range.
- Times under the chart bars drop the seconds for ranges of hours.
- The severity icon differs between the panel and the list.
- Long JSON values are cut at the edge of the panel, and a note can cover the menu button of a field.
- `scripts/mutants/iam.toml` has not been run in full since the stand-in changed how IAM answers `testIamPermissions`.

## Known small problems

1. At 1000x700 with the text at 150%, the name of a query tab with unsaved changes is cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.
3. While a preview covers the list of files, Tab starts at the tools on the left instead of inside the preview.

## For the user

- Decisions to check are in `docs/PROGRESS.md`.
- The checks with a real login are in `docs/VERIFY_WITH_REAL_GCP.md`.
- During one review, up to two browser tabs may have opened (help for installing gcloud, and the console for an invented project). The reviews may also have replaced what was on your clipboard.
- **The rule "never call real Google Cloud" was broken twice.** During the third review of Cloud Storage, a helper script of the reviewer sent two upload requests to the real `storage.googleapis.com`. They held an invented bucket and file name, a dummy token and a few made-up characters, and no login of yours. Google answered "not found" both times and stored nothing. The cause was that the stand-in handed out real Google upload addresses. It now hands out only addresses on this Mac, and a test checks that.

## Every behaviour that is not passing

Written by `python3 scripts/handover.py`. Run it again after recording proof.

<!-- open -->

### Foundation: 76 of 76 recorded as passing

Nothing open.

### Spanner: 151 of 151 recorded as passing

Nothing open.

### Cloud Storage: 146 of 146 recorded as passing

Nothing open.

### IAM: 86 of 86 recorded as passing

Nothing open.

### Logging: 71 of 75 recorded as passing

- L001 A bare word in the search field finds lines that hold the text anywhere, in any letter case
- L002 A query in Google's language pasted into the search field runs unchanged
- L004 Precedence is NOT, then OR, then AND; a space means AND; a leading minus means NOT; text after two dashes is a comment
- L010 Enter runs the search, also in query text; Shift+Enter makes a new line; Cmd+Enter runs too

<!-- /open -->

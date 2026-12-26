# Handover

## TL;DR

- The app shell and the Spanner tool are finished and passed their independent reviews.
- Cloud Storage does everything with files: finding, looking, downloading, uploading, copying, moving, deleting, links, older versions and bringing deleted files back, and it shows and changes the settings of a bucket. Every listed behaviour is proven. Its first two independent reviews found ways to lose files without a clear enough question; all are fixed, and it passed the third.
- Nothing was ever tried against real Google Cloud, only against a stand-in. The short checks to do with a real login are listed in a separate document.
- The next agent starts with `AGENTS.md`, then this page.

## How to run it

- See the app with made-up data and no login: `zsh scripts/build-drive.sh`, then `python3 scripts/drive.py --socket`.
- Start the real app with your own login: `cargo run --release -p gcloud-ui`. Only you do this, never an agent.
- The full check: `zsh scripts/check.sh`. It ends in CHECK FAIL until Cloud Storage is finished and reviewed.

## Where each tool stands

| Tool | State | Latest review | Photo |
|---|---|---|---|
| Foundation | Finished | `docs/reviews/foundation-3.md`, all seven scores 4 | `docs/screens/foundation/` |
| Spanner | Finished | `docs/reviews/spanner-4.md`, all seven scores 4 | `docs/screens/spanner/` |
| Cloud Storage | Finished | `docs/reviews/storage-3.md`, all seven scores 4 | `docs/screens/storage/toolbar-light-1440.png` |

## Next steps for Cloud Storage, in order

Everything in `docs/tools/storage.md` is built and photographed.

### 7. Review, fix, close
Review rounds by fresh agents (`docs/reviews/README.md`), each fix with a test, at most 4 rounds. Then `scripts/check.sh`.

### 8. The whole app
A session on consistency between the tools: remove duplication, compare photos side by side, fix drift. Take the foundation and Spanner photos again, since the rail now shows two tools.

## Known small problems

1. At 1000x700 with the text at 150%, the name of a query tab with unsaved changes is cut.
2. An export that is broken off can leave a file ending in `.part` next to the chosen name.

## For the user

- Decisions to check are in `docs/PROGRESS.md`.
- The checks with a real login are in `docs/VERIFY_WITH_REAL_GCP.md`.
- During one review, up to two browser tabs may have opened (help for installing gcloud, and the console for an invented project). The reviews may also have replaced what was on your clipboard.
- **The rule "never call real Google Cloud" was broken twice.** During the third review of Cloud Storage, a helper script of the reviewer sent two upload requests to the real `storage.googleapis.com`. They held an invented bucket and file name, a dummy token and a few made-up characters, and no login of yours. Google answered "not found" both times and stored nothing. The cause was that the stand-in handed out real Google upload addresses. It now hands out only addresses on this Mac, and a test checks that.

## Every behaviour that is not passing

Written by `python3 scripts/handover.py`. Run it again after recording proof.

<!-- open -->

### Foundation: 46 of 46 recorded as passing

Nothing open.

### Spanner: 135 of 135 recorded as passing

Nothing open.

### Cloud Storage: 131 of 131 recorded as passing

Nothing open.

<!-- /open -->

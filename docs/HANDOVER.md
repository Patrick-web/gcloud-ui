# Handover

## TL;DR

- The whole interface has a new look, after the design of Supabase, in four colour themes, light and dark. It is built from shared pieces that are all on one screen of the app: press Cmd+K and type "Components".
- Everything the app could do before, it still does. The app shell, Spanner and Cloud Storage passed their independent reviews in the old look. In the new look, Cloud Storage passed its last review. The app shell and Spanner each had one score just below the pass mark. The causes are fixed and tested since, but no reviewer has looked again.
- Cloud Storage does everything with files: finding, looking, downloading, uploading, copying, moving, deleting, links, older versions and bringing deleted files back, and it shows and changes the settings of a bucket. Every listed behaviour is proven.
- Five ideas from Supabase that the user chose are built: messages that form a deck, Restore after a delete, a path where every name can be opened and switched, a palette with second pages, and a picture of the schema. Nobody has reviewed them yet.
- Nothing was ever tried against real Google Cloud, only against a stand-in. The short checks to do with a real login are listed in a separate document.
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
| Cloud Storage | New look, passed, small findings fixed since | `docs/reviews/storage-5.md`: 4 everywhere | `docs/screens/storage/toolbar-light-1440.png` |

The fixes were made after those reviews. Tests and breaks cover them, and all new photos were looked at, but no reviewer has seen the fixes. The rule was four rounds, so there is no further one, and the full check therefore still ends with "CHECK FAIL" for the two old scores. `docs/PROGRESS.md` has the next steps in order. Its rules are in `docs/DESIGN.md`, and the work is on the branch `supabase-style`, which was never pushed.

## What to build next

IAM, by the approved plan in `docs/tools/iam-plan.md`. After IAM: the independent reviews of the newest parts, by a fresh agent that did not build them; the user postponed them. `docs/PROGRESS.md` says which part belongs to which tool.

Stages 0 and 1 of the brief are done. The next tool is IAM, then Logging (the user's decision; stage 2 in `docs/BRIEF.md`), with the same seven steps. Look in `crates/app/src/ui/` before drawing anything new.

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

### IAM: 29 of 86 recorded as passing

- I003 Access is always asked for in version 3, so that conditions are never lost
- I011 Cloud Storage and IAM use the same words for the same kinds of members, from one shared place
- I013 Roles are shown by their title, and the exact name can be seen and copied
- I027 The table sorts by every column, and columns can be resized
- I028 Rows can be copied as text, and the address of an account by itself
- I029 The table can be exported to CSV with what is on screen, and the file says when a part could not be read
- I030 A cell of the CSV that a spreadsheet would run as a formula is written as text
- I037 Service accounts are listed, every page of them, with on or off, number of keys, oldest key and last use
- I038 Only keys that people made are counted, and the panel says that Google's own keys are not shown
- I039 When the keys of some accounts can't be read, those rows say "Not known" and a bar names the accounts
- I040 A project without service accounts says so, and one that can't be read shows the error
- I041 Each key shows its number, how old it is, when it ends, whether it is on, and when it was last used
- I042 A key that Google marked as exposed or misused is marked in the list and in the panel, with Google's reason
- I043 "No recorded use" stands with its limits beside it, and is never called "never used"
- I044 A key that is switched off says that Google does not tell its last use, not "No recorded use"
- I045 When last use can't be read, it says "Not known" with the reason and how to switch it on, and the keys still show
- I046 The filter for old keys finds keys that are on and older than 90 days
- I047 The filter for keys without recorded use leaves out keys whose use is not known, and says how many those are
- I048 The filter Exposed keys finds the keys that Google marked
- I049 The panel of a service account shows its roles and who can act as it, from the account itself and from the levels above
- I050 When who can act as an account can't be read, the panel says so
- I051 The command that switches a key off can be copied, says what stops working, and is never run
- I052 The command that switches a service account off, and the one that takes a role away, can be copied and are never run
- I053 A name with special characters can't change what a copied command does
- I054 Changes to access, service accounts, keys and roles are listed, the newest first, with who, what, on what and from which address
- I055 A change to access says which role was given to whom or taken from whom, one line for each
- I056 A change that Google does not describe says so, and never shows as nothing
- I057 Attempts that failed are shown and marked as failed, with the reason
- I058 The last 7 days show first, and 24 hours, 30 days and 400 days can be chosen
- I059 An answer without entries but with a next page is read on, and the screen says how far back it has searched
- I060 More changes load at the end of the list, and a page that fails keeps the rows and offers Try again
- I061 No changes in the chosen time says which time was searched, and offers a longer one
- I062 When the log can't be read the error with the permission shows, never an empty timeline
- I063 Changes on the folder and the organisation above are included, and a log that can't be read is named
- I064 Changes can be narrowed down to one account, one address or one kind of change
- I065 A change opens in a panel with the whole entry, which can be copied, and what the program said of itself is marked as such
- I066 The key that was used for a change is shown when Google tells it, and leads to that key
- I067 Times are in local time, with the exact time on pointing
- I068 Opening an account shows its roles in every project that can be opened, with the project and where it was given
- I069 It says how many projects have been read while it goes on, and can be stopped
- I070 Projects that could not be read are counted and named, with a button to try only those again
- I071 Access through a level above several projects is shown for each of those projects
- I072 Access for everybody, or for the whole domain, that also reaches this account is mentioned on its page
- I073 The page of a service account shows its keys and who can act as it
- I074 The page of an account shows what it changed and what was changed about it
- I075 Any address can be typed or pasted to open its page, also when it has no access in this project
- I076 A role opens in the panel with its title, what it is for, and every permission, with a search
- I077 A role that was deleted, is a custom role, or can't be read says so
- I078 The panel of a role shows who has it here
- I079 The command palette finds accounts, service accounts and roles, and says when something may be missing
- I080 The pages can be used with the keyboard alone, and every shortcut is in the list of shortcuts
- I081 The place in the tool, with page, filter and way of looking, comes back after a restart
- I082 A slow answer for a project that was left never shows in the next project
- I083 A project with 5,000 roles given scrolls and searches without the interface waiting
- I084 Long names and addresses are cut in the middle or shortened, and can be read whole
- I085 "Open in the web console" leads to the same page there
- I086 Nothing in the tool sends a request that changes something at Google

<!-- /open -->

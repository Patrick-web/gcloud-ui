# Plan: Secret Manager

## TL;DR

- This is the plan for a tool that shows a project's secrets, lets you reveal a value for a short time, and add, switch off, switch on or permanently remove versions of it.
- A secret value is read only when you ask for it. It hides again, leaves the clipboard shortly after, and is never saved on this Mac.
- It can also show who can read each secret, which is the question people ask after an incident.
- A few points are not confirmed in Google's documents yet and are checked first.
- Nothing is built by this plan. Section 11 has five choices with a default each; change any you disagree with.

## 1. The jobs, ranked

1. **Read the value of one secret.** In the web console this takes a list, a secret, a versions tab, a menu and a dialog.
2. **Replace a value** (add a version), then switch off the old one.
3. **Find a secret** among many, by name or label.
4. **Find who can read it**, including access that comes from the project.
5. **Clean up**: see old versions that are still switched on, which cost money and can still be read.

## 2. First version

| In | Out, and why |
|---|---|
| List of secrets, filter by name and label | Regional secrets: a separate address per region. A note says they are not shown |
| Versions of a secret with state and age | Editing replication, rotation, notifications, expiry, encryption keys: rare, set once. They are shown, not edited |
| Reveal and copy one version | Comparing two values: puts two secrets on screen |
| Add a version, from typing, paste or a file | Changing who has access: IAM here is read-only |
| Disable, enable, destroy a version | Delete a whole secret: see choice 3 |
| Create a secret | Reading many values at once: one click should not read many secrets |
| Who can access | Who did read it: that is in Logs, so the tool links there |

## 3. Layout

| | A: list, then a secret's page | B: list with a side panel |
|---|---|---|
| Looks like | Registry: a table, a click opens the versions page | A table on the left, versions and value on the right |
| Good | Full width for versions and access, matches the other tools | Fewer clicks to move between secrets |
| Bad | One more step back and forth | Narrow at 1000 points, and a value shown beside a long list is easier to overlook |

**Chosen: A.** The secret's page has the facts at the top and two tabs, **Versions** and **Access**. The revealed value opens in a panel on the right of Versions.

Shortcuts: `⌘F` filter, `Return` open, `R` reveal the selected version, `⌘C` copy the value of the selected version, `⌘N` add a version, `Esc` hide the value, then go back. `⌘K` finds every secret by name (names only).

States to design: loading, refreshing, no secrets (with Create), filtered to nothing, no permission for the list, permission to list but not to reveal, API disabled, signed out, offline, quota reached, a secret with no versions, newest version switched off, a value that is not text, an expired or deleted secret.

## 4. Rules that protect the values

These come first and each has a test before any screen shows a value.

1. A value is fetched only by Reveal or Copy, for one version, chosen by its number (never by `latest`, so the screen says which one it is).
2. A revealed value hides after 30 seconds, and at once on leaving the page, switching tool or project, or closing the window. Hiding drops it from memory.
3. A copied value is never put in Copies, and is cleared from the clipboard after 45 seconds, only if the clipboard still holds it.
4. A value never goes into settings, the restored window state, history, logs, error messages, notices or crash text.
5. Old data stays visible during a refresh for lists, never for values: a value is not kept for that.
6. Reveal works in read-only mode, because it changes nothing. In a production project the panel carries the production treatment. Every change needs editing switched on.
7. The accessibility label of the value panel says "Secret value, shown", not the value. The value itself stays readable to a screen reader inside the panel.

Limits of this: a clipboard history app can keep what was copied before it is cleared, and the screen can be photographed. The plan does not claim to stop either.

## 5. Step 0: facts to confirm

Read in Google's documents on 31 December 2026:

- Lists of secrets and versions come newest first, with pages.
- `latest` means the newest **created** version.
- A value is at most 64 KiB, sent as base64 with a CRC32C checksum.
- Destroy, disable and delete accept an `etag`, so a change can be refused if someone else changed the item first.
- Reading values needs `secretmanager.versions.access`, which Viewer and Editor do not have.
- Per project and minute: 600 reads (lists included), 600 writes, 90,000 value reads.
- The first 6 active versions and 10,000 value reads a month are free.

Not confirmed. Check each before the step that needs it:

| Question | If the answer is no or different |
|---|---|
| Is there a delayed destroy, and what are its fields? (The page was not found) | Treat destroy as immediate and permanent. If delayed, show "Will be destroyed on …" |
| Does reading `latest` fail when the newest version is off or destroyed? | We never use `latest`; still warn on the list that programs using it may fail |
| Does a secret's own access policy include what the project grants? | Assume not: read both and merge, as planned |
| What does a stale `etag` return, and does enable accept one? | Handle any conflict by reading again and asking again |
| Does the list include regional secrets, and what is their address? | Keep the "regional secrets are not shown" note |
| Which permission does each change method need? | Show the permission named in Google's refusal |

## 6. Steps

### Part A: shared pieces (no change in what the app does)

1. **Reveal for a while.** The 30-second timer in `tools/scheduler/task.rs` becomes a shared piece in `ui/`, used by the task panel and then by secrets. Its existing tests must still pass unchanged.
2. **Secret copy.** `ui::copy_secret`: copies, refuses Copies, clears the clipboard later. A test moves the clock and checks both cases: still ours, and replaced by something else.

### Part B: the tool

3. `crates/core/src/secrets/`: names, version states, what can be done in each state, checksum, text or binary, warnings. Plain tests.
4. `crates/gcp/src/secrets.rs`: a `SecretsApi` trait with list, get, versions, access, add, create, enable, disable, destroy, get policy. A test proves that no error or log line carries a payload.
5. `crates/fakecloud/src/secrets.rs` (section 8).
6. `crates/app/src/tools/secrets/`: the list, then the secret's page with Versions.
7. Reveal and copy.
8. Changes: add, disable, enable, destroy, create.
9. Access tab, using the existing `gcp` IAM client and `core` grant logic. The IAM tool is not edited.
10. Photos, `⌘K`, the Components screen for new shared pieces, mutants, then one independent review.

Tests are in `crates/app/tests/secrets.rs`. Each step follows the loop in `AGENTS.md`.

One design limit from step 0: the list must not read the versions of every secret. 500 secrets would use most of the 600 reads a minute. The list shows only what the list call returns; versions are read when a secret is opened.

## 7. Behaviours

Added to `docs/tools.json` only when the build starts.

| Ids | What they prove |
|---|---|
| V001–V010 | List: all pages, sort, filter by name and label, filtered to nothing, expiry and rotation shown, a failure never looks empty, `⌘K` |
| V020–V027 | Versions: newest first, state as icon, word and colour, ages, aliases, note when the newest version is off, "latest" marked |
| V030–V042 | Reveal and copy: only on request, hides after 30 seconds and on leaving, binary values offered as a file, checksum mismatch refused, not in Copies, clipboard cleared, nothing on disk or in logs, no permission named |
| V050–V062 | Changes: need editing on, say what will happen, typed name for destroy in production, size limit, file input, `etag` conflict asks again, the value field is emptied after use |
| V070–V076 | Access: direct and inherited grants told apart, public or outside members marked, a level that cannot be read is named, link to Logs |

## 8. The stand-in cloud

Invented data only: a project with 400 secrets, one with none, one with no permission, one where listing works and revealing is refused. Versions in every state, a newest version that is switched off, a binary value, a 64 KiB value, multi-line JSON, unicode, labels and aliases, a secret readable by everyone. Faults: slow, 403, 429, expired login, a wrong checksum, a changed `etag`.

Test values are obviously false (`example-value-not-a-secret`), so nothing in the repository looks like a real key to a scanner.

## 9. Changes, and what each one asks

| Change | The question says | Typed name in production |
|---|---|---|
| Add a version | Programs that read `latest` get this value from now on | No |
| Disable | Programs that read this version fail until it is enabled | No |
| Enable | This value can be read again | No |
| Destroy | The value is removed for good and cannot be brought back | Yes |
| Create | The name and where it is stored, which cannot be changed later | No |

Disable or destroy of the newest version that is switched on gets an extra warning.

## 10. Risks

1. **A value leaks through a side path**: an error message, the restored window, a photo, a test report. Section 4 has a test for each.
2. **The clipboard is cleared when the user wanted to paste later.** The notice after copying says when it will be cleared.
3. **Quota** in large projects: the limit in section 6.
4. **Trying this against real Google** is not possible here. Checks for the user go in `docs/VERIFY_WITH_REAL_GCP.md`, using a throwaway secret only.

## 11. Choices for the user

| # | Choice | Default |
|---|---|---|
| 1 | When to build it | After Cloud Run, the order in the brief |
| 2 | How long a value shows and stays on the clipboard | 30 and 45 seconds |
| 3 | Delete a whole secret in the first version | No: it removes every version at once. Add it later if missed |
| 4 | Create a secret in the first version | Yes |
| 5 | Ask before each reveal in a production project | No: the click is already deliberate |

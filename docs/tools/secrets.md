# Secret Manager

## TL;DR

- This tool shows a project's secrets, reveals one value for a short time, and adds, switches off, switches on or destroys versions.
- A value is read only when asked for. It hides again, leaves the clipboard shortly after, and is never kept.
- It also shows who can read each secret.
- The plan is `secret-manager-plan.md`. It was approved with every default in its section 11.

## The jobs, ranked

1. **Read the value of one secret.**
2. **Replace a value** (add a version), then switch off the old one.
3. **Find a secret** among many, by name or label.
4. **Find who can read it**, including access that comes from the project.
5. **Clean up**: see old versions that are still on. They cost money and can still be read.

## What the web console does today, and where it wastes time

- Reading a value takes the list, the secret, the versions tab, a menu and a dialog.
- The value dialog stays open until it is closed.
- Who can read a secret is split between the secret's panel and the project's IAM page.
- It does not say which version number `latest` is when you read it.

## Screens and how you move between them

The path bar says where you are: `Project / Secret`. `Return` opens a secret, `Esc` hides a value first and then goes back.

It opens in columns, like the other tools where one drills down: the secrets, then the versions of the picked one, then the picked version, which fills the rest. One click picks a line. Return on a version moves the keyboard into it. In a narrow window, or with large text, the secrets give up their room. Until a version is picked, the rest says what the secret is. The Access view takes the room of the versions and the version, because its table is too wide for a column. "List" in the header gives the two pages described below, and the choice is kept for each project.

- **Secrets:** name, where it is stored, labels, when it expires or rotates, when it was created. A filter for name and labels. "Create secret" is the primary action. A line says that regional secrets are not shown.
- **One secret:** its facts at the top, then two views.
  - *Versions:* number, state (icon, word, colour), created, what it is called (`latest`, aliases), and when it will be destroyed. A panel on the right has one version: its facts, "Reveal", "Copy value", and "Disable" or "Enable" and "Destroy". "Add version" is the primary action.
  - *Access:* who can read, add or manage this secret, and whether the grant is on the secret or comes from the project, folder or organisation. A link leads to Logs for who did read it.

## Shortcuts

| Key | What it does |
|---|---|
| `⌘F` | Filter |
| `↓` `↑` | Move in the list |
| `Return` | Open the secret, or show the version |
| `R` | Reveal the chosen version, or hide it |
| `⌘C` | Copy the value of the chosen version |
| `⌘N` | Create a secret on the list, add a version on a secret |
| `⌘E` | Export the list (names and facts, never values) |
| `Esc` | Hide the value, close the panel, clear the filter, go back |
| `⌘K` | Find every secret by name |

## Rules for the values

These are section 4 of the plan, and each has its own test.

1. A value is fetched only by Reveal or Copy, for one version chosen by its number, never by `latest`.
2. A revealed value hides after 30 seconds, and at once on leaving the version or page, switching tool or project, or closing the window. Hiding drops it from memory.
3. A copied value is never put in Copies, and leaves the clipboard after 45 seconds, only if the clipboard still holds it.
4. A value never goes into settings, window state, history, logs, error messages, notices or crash text.
5. Lists stay visible during a refresh. A value is never kept for that.
6. Reveal works while the project is read-only. In a production project the panel carries the production treatment. Every change needs editing on.
7. The panel is labelled "Secret value, shown". The label never holds the value.

A value that is not text can only be saved to a file that the user picks. That is the one way a value reaches the disk.

A clipboard history app can keep what was copied, and a screen can be photographed. The tool does not claim to stop either.

## States

Loading, refreshing, no secrets (with Create), filtered to nothing, no permission for the list, may list but not reveal (the permission is named), API switched off, signed out, offline, quota reached, a secret with no versions, newest version switched off or destroyed, a value that is not text, an expired or deleted secret, a destroy that is waiting.

## What can go wrong, and what it costs

| What | Cost | What the tool does |
|---|---|---|
| The wrong version is destroyed | The value is lost for good | Names the secret and number, asks for the secret's name in production, warns on the newest version that is on |
| Disabling the version programs read | They fail until it is enabled | The question says so; a warning on the newest one that is on |
| Someone else changed the item first | A change on old facts | The `etag` goes with the change; on a conflict the tool reads again and asks again |
| The answer to a change is lost | It may or may not be done | Says so, reads again, does not send again by itself |
| A value leaks by a side path | A real secret exposed | The rules above, each tested |

## Facts read in Google's documents (31 December 2026)

- Lists of secrets and versions come newest first, with pages. `latest` is the newest **created** version.
- A value is at most 64 KiB, base64, with a CRC32C checksum (`dataCrc32c`, a string).
- Destroy, disable and enable take an `etag`. A stale one is refused with `FAILED_PRECONDITION` (400).
- **Delayed destroy exists.** With `versionDestroyTtl` on the secret (1 to 1000 days), destroy switches the version off and sets `scheduledDestroyTime`. Enabling or disabling it before then cancels the destruction.
- Whether a secret's own policy includes the project's grants is not stated, so both are read and merged.
- What `latest` answers for a switched off version is not stated; the tool never reads `latest`.
- Regional secrets have their own address (`/v1/projects/*/locations/*/secrets`). Whether the global list includes them is not stated, so the list says they are not shown.
- Permissions: `secretmanager.secrets.list`, `.secrets.get`, `.secrets.create`, `.secrets.getIamPolicy`, `.versions.list`, `.versions.access`, `.versions.add`, `.versions.enable`, `.versions.disable`, `.versions.destroy`. Viewer and Editor cannot read values.

## Two layouts considered

| | A: columns, with a list one click away (chosen) | B: list, then a secret's page only |
|---|---|---|
| Looks like | Secrets, versions and the version side by side | A table, a click opens the versions |
| Good | One click to another secret, the same as the other tools | Full width for versions and access |
| Bad | Narrow at 1000 points, where the columns scroll | One more step back and forth |

B was built first. The user asked for columns on 1 January 2027. A shown value is dropped when another line is picked, which has its own test.

## Left out

Regional secrets; editing replication, rotation, topics, expiry or encryption keys (they are shown); comparing two values; changing who has access; deleting a whole secret; reading many values at once; who did read a value (the tool links to Logs).

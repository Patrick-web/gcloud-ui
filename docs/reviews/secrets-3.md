# Secret Manager: review 3

## TL;DR

- Six of the seven scores reach 4. Look stays at 3, so the tool does not pass yet.
- The two big problems of the last round are fixed in what I could check: the keyboard no longer jumps to the search box, and the search-everywhere list now says which secret it will act on.
- The list of who has access still cuts off text, including most of a "Deleted account" warning in the small window.
- The app was not run for this round. I judged from the photos and by reading the code and tests, so speed is the least certain score.
- Next: fix findings 1 to 3.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Photos: reading, copying, adding a version, disabling, destroying, creating, and who has access with project and organisation grants, each one or two steps from the secret. Cleaning up old versions is still one at a time. |
| Clarity | 4 | Project, PRODUCTION mark, Read-only or Editing on, secret and version are on screen. Questions name the object and the action. Empty, refused and not-text cases say what happened. |
| States | 4 | Photos: empty, filtered to nothing, no permission to list, reveal refused, disabled, waiting to be destroyed, no versions, not text, too large to fit. Tests read, not run: failed load, API off, quota, login ran out, old list kept on a failed refresh. No photo of loading, refreshing, API off, signed out, offline or quota. |
| Speed | 4 | From code only: requests run off the interface thread, can be cancelled, and old data stays. I could not feel input delay or scrolling. |
| Keyboard | 4 | Tab photos show a clear focus ring on each stop. Shortcuts are on the buttons and in the search-everywhere list. Tests cover R after adding a version, after another tool and after Access, and Cmd+Return in the value box. |
| Look | 3 | Calm and consistent in light and dark. Cut text in the access list at both sizes (findings 1 and 2), and a message over buttons in the small window (finding 3). |
| Safety | 4 | Values only on request; the checksum, hiding, clipboard and nothing-written cases have tests. Production is marked; destroying there needs the secret's name; code and a test start other change questions on Cancel. |

## Findings

1. **Medium. Who has access cuts off text in the small window.** Steps: 1000x700, open payments-api-key, Access. Seen in `access-light-1000` and `access-public-dark-1000`. Addresses end in "…" (`checkout@northwind-prod-4481.iam.gservic…`), so do "Organization Admini…" and "Organisation northw…", and the note "Outside, Deleted account" reads "Outside, Deleted ac…". Should happen: the warning is never cut; shorten the middle of an address, wrap, or give the columns less padding, so that who and why can be read without hovering.

2. **Medium. "Given on" is cut at 1440x900 although there is room.** Steps: 1440x900, payments-api-key, Access (`access-light-1440`). "Organisation northwind.exa…" is cut in two rows while the Who column has a wide empty area. This was raised in both earlier rounds. Should happen: columns take the width their longest text needs before "Who" or "Role" gets the spare room.

3. **Small. The message after copying covers Disable and Destroy.** Steps: 1000x700, reveal a long value and have a message showing (`value-large-light-1000`, `value-large-dark-1000`). The message lies over both buttons under the value. Same as review 2. Should happen: messages stay clear of the panel's buttons.

4. **Small. Old versions can only be switched off one at a time.** Steps: a secret with several enabled versions; job 5 of the tool's document. No row can be ticked or range-selected (photos of the versions column; the code acts only on the open version). Should happen: choose several, then one question that names every number.

5. **Small. The secrets column has an order that it does not state.** Steps: open the tool (`list-dark-1440`). The names run not-yet-filled, public-feature-flags, greeting-unicode and so on. That is newest first, but the header says only "10 secrets", while the versions header says "newest first". Finding a name by eye means reading all of them, and the column offers no sort. Should happen: say the order, and offer sorting by name.

6. **Small. Access warnings are weak.** Steps: Access on public-feature-flags (`access-public-dark-1000`). "Public" is a red word with no icon, and "Outside, Deleted account" is plain text like any other cell. Should happen: icon, word and colour together, as for version states.

## What works well

- The value stays out of sight until asked for, and the panel says in words why a disabled version cannot be read.
- The disable question says it is the newest version that is on, that the project is production, and which alias will stop working.
- The search-everywhere entries read as full sentences: "Reveal the value of version 3 of payments-api-key".
- database-url now says "2 locations" instead of a cut list, and empty or refused pages no longer show two "create" buttons.

## Status of review 2, and what was not checked

- Fixed, judged from photos or tests: 1 (focus), 4 (Cmd+Return), 5 (palette), 6 ("access" search), 9 (awkward sentence), 10 (two buttons).
- Partly fixed: 3 (cut text, see findings 1 and 2).
- Still open: 7 (finding 4) and 8 (finding 3).
- 2 (zoom in a small window): a test covers one step of zoom only. I did not see two or three steps.
- No photo shows the "List" layout: the `list-*` photos show columns. Its sorting, resizing and cut text are unjudged. Add it, and the missing states above, to the photo scripts.

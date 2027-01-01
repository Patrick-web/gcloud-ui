# Secret Manager: review round 2

## TL;DR

- Reading, replacing and switching off a secret's value works well and feels safe. Most problems from the first review are fixed.
- One serious problem is left for keyboard users. After several common steps the typing cursor jumps back into the search box, so the "show the value" key types a letter there and the open version disappears.
- Some text is still cut off, even where there is plenty of room, and zooming in a small window pushes secret names out of view.
- Two areas score 3 out of 5 (keyboard and look), so the tool does not pass yet. The author needs to fix findings 1 to 4.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 4 | Read, copied, added a version, disabled, destroyed, filtered by name and by label, saw who has access including project and organisation grants, exported versions and access, opened reads in Logs. Only weak spot: cleaning up old versions is one at a time. |
| Clarity | 4 | Dialogs name the secret, the version, the alias and what will break. A lost answer and a refused change are explained in plain words. Command palette entries do not name the secret. |
| States | 4 | Tried empty, no permission, API off, slow, quota, 503, expired login, refused reveal, lost answer on destroy, refused enable, binary, large and disabled values. All were distinct from "nothing here" and offered a next step. |
| Speed | 4 | Lists and panels appeared at once against the stand-in, slow loads showed placeholders, and a slow reveal never showed a value under another secret. Not timed, and nothing large was tried. |
| Keyboard | 3 | The main paths, ⌘K, R, ⌘C, Esc and a visible focus ring all work. But focus falls into the search box after adding a version, creating a secret, changing tool or changing tab, and ⌘Return does not continue from the value field. |
| Look | 3 | Tidy and consistent in light and dark. Addresses and locations are cut with free space beside them, one zoom step at 1000x700 cuts the secret names on the left, and three steps cuts the title. |
| Safety | 4 | Values only appear on request, hid after 30 seconds and on leaving, and were not found in any file of the app's data folder. Production marking, read-only default, Cancel focused and typing the secret name all held. One palette path reveals a value without naming it. |

## Findings

1. **Serious. Focus jumps into the search box, so R and ⌘C stop working and typing R hides the version.**
   Steps: (a) Production project, editing on, open `payments-api-key`, add a version by keyboard, confirm, press R. (b) Open a version, press ⌘3, then ⌘7, press R. (c) Open a version, click the Access tab, click Versions, press R. (d) Create a secret and watch where focus lands.
   What happened: in a, b and c the letter "r" went into "Find a version or alias", the list read "0 of 4 versions" (or "0 of 2"), "No version matches" appeared and the version panel was gone. In d the search box had focus.
   What should happen: focus returns to the version list (or the chosen version), so R and ⌘C act on what is on screen. The search box takes focus only on ⌘F or a click. This is the symptom of round 1 finding 1, reached by other routes.

2. **Medium. Zoom in a small window pushes names out of view.**
   Steps: resize to 1000x700, open a version of `payments-api-key` in column layout, press ⌘= once; then twice more.
   What happened: after one step the secrets column is scrolled sideways and names are cut on the left ("lic-feature-flags", "ments-api-key"). After three steps the column is gone, but the title reads "paymen..." on Versions and "pay..." on Access, with "10 grants" wrapped onto two lines.
   What should happen: a column that does not fit is dropped whole, never shown half, and the secret's name stays readable. Round 1 finding 7 is only partly fixed.

3. **Medium. Text is cut although there is room for it.**
   Steps: at 1440 wide, look at `database-url` in the secrets column; open Access on `payments-api-key` and read the Who column.
   What happened: "europe-west1, europe..." with the rest of the window empty. The `checkout@` and `ci-deployer@` addresses are cut while Role and Given on have wide gaps. At 1000 wide, "Organisation northwin..." and "Outside, Deleted acco..." are cut too.
   What should happen: columns take the free space before anything is cut, and the part that tells addresses apart stays visible. Round 1 finding 13 is not fixed.

4. **Medium. ⌘Return does not continue from the new value field.**
   Steps: ⌘N on an open secret, type a value, press ⌘Return.
   What happened: nothing. It took Tab three times to reach Continue.
   What should happen: ⌘Return continues, and the shortcut is shown on the button. (Return in the "New secret" name field does work.)

5. **Medium. The command palette acts on a secret it does not name, also from another tool.**
   Steps: open version 3 of `payments-api-key`, press ⌘3 to go to IAM, press ⌘K, choose "Reveal the value of version 3".
   What happened: the entry is labelled only "The chosen version". The app jumped to Secret Manager and put the value on screen at once. "Disable" from IAM jumps back the same way (it does ask first).
   What should happen: every entry names the secret ("Reveal version 3 of payments-api-key"). Value commands should be offered only while that secret is on screen, or should open it without revealing.

6. **Small. Typing "access" in the palette leaves the tool.**
   Steps: with a secret open, press ⌘K, type "access", press Return.
   What happened: IAM's "Changes to access" was first and opened. "Who has access to this secret" was third.
   What should happen: the action for what is on screen ranks first.

7. **Small. No way to act on several versions at once.**
   Steps: job 5, in list layout, on a secret with several enabled versions.
   What happened: there is no selection control, so each old version is opened, disabled and confirmed separately.
   What should happen: select several versions and disable them with one question that lists them.

8. **Small. A message can cover the version's buttons at 1000x700.**
   Steps: see `docs/screens/secrets/value-large-light-1000.png`: copy a value, then open a long value.
   What happened: the "Copied version 1 of service-config" message sits over Disable and Destroy.
   What should happen: messages do not cover the buttons of the panel.

9. **Small. Awkward sentence when the project's access cannot be read.**
   Steps: fault `cloudresourcemanager forbidden`, open Access on `payments-api-key`.
   What happened: "Not read: the folders and the organisation above the project, This project."
   What should happen: "Not read: this project, and the folders and organisation above it."

10. **Small. Two green buttons, and "Create secret" where it cannot work.**
    Steps: open Secret Manager in `empty-sandbox`, then `locked-analytics` and `fresh-start-731`; open a secret with no versions.
    What happened: "Create secret" (or "Add version") is shown as the primary button twice on the empty screens. In the project without permission and the one with the API off, the header still offers "Create secret".
    What should happen: one primary button per screen, and no offer to create where listing is refused or the service is off.

### Round 1 findings

| # | Finding | Now |
|---|---|---|
| 1 | R and ⌘C fail after opening by keyboard | Fixed on that path; same symptom elsewhere (finding 1 above) |
| 2 | ⌘K lacks actions, no shortcuts on buttons | Fixed (see findings 5 and 6) |
| 3 | Focus ring disappears | Fixed: every Tab stop was visible |
| 4 | Access unreadable at 1000x700 | Mostly fixed (cut text remains, finding 3) |
| 5 | Disable does not mention the alias | Fixed |
| 6 | Version age hidden in columns | Fixed |
| 7 | Zoom hides secret names | Partly fixed (finding 2) |
| 8 | Destroy asks for the project name | Fixed: asks for the secret name |
| 9 | "Copied" does not say what | Fixed |
| 10 | Almost everyone marked "Outside" | Now explained, with a link to Settings; with the stand-in login, own-company people still read "Outside" until a domain is added |
| 11 | Return does not submit "New secret" | Fixed |
| 12 | Nothing chosen after adding a version | Partly fixed: the new version is chosen and the message says the old one is still on; focus still goes to search (finding 1) |
| 13 | Cut text with free space | Not fixed (finding 3) |
| 14 | Unclear 503 on reveal | Fixed |

## What works well

- The value rules hold up: nothing is shown until asked, a slow answer never lands on the wrong secret, and the value hides on its own.
- The dangerous dialogs are very good: production warning, alias named, Cancel focused, and the button stays off until the secret's name is exact.
- A lost answer says the change may or may not have happened, and the list shows the real state.
- Job 1 by keyboard is fast: ⌘7, type, ↓, Return, ↓, Return, R or ⌘C, then Esc steps back out.
- The "latest is disabled or destroyed" warning catches a real cause of outages.

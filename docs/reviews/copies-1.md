# Review of Copies, round 1

## TL;DR

- Copies is fast and simple: what you copy shows up as cards you can search, pin, read and compare.
- It saves many passwords and access keys to this Mac as readable text, although it says it keeps none.
- One click removes a pinned copy for good, and a history file the app can't read is replaced with an empty one, without a word.
- "Open Spanner" does not take you back to what you copied, and can move you into the production project without saying so.
- Fix the first four findings before anyone relies on this.

| Rubric | Score | Evidence |
|---|---|---|
| Depth | 3 | Copied, searched, pinned, deleted, opened, edited and compared. Search and line comparison work. Going back to where a copy came from does not, and comparing is hard to use once there are more than a few copies. |
| Clarity | 3 | Cards are plain and the Clear all question says what will happen. Selected text gets the wrong source, several copies share one name, and nothing says when a copy was not kept. |
| States | 3 | Empty, no match, cut text and expiry are handled. A damaged history file looks like "No copies yet". Edits are lost on leaving. |
| Speed | 4 | With 208 copies, one of them 300,000 characters: the page opened from Cmd+K in about 0.1 s, search was immediate, the compare menu opened in 0.05 s. |
| Keyboard | 3 | Cmd+K "Copies" works and focus is visible on Clear all, search and the card buttons. The search box is not focused on opening, arrows do not move between cards, and no shortcut is shown. |
| Look | 3 | Dark and light are tidy and consistent. Cards fill about two thirds of a 1440 window, "Open" and "Open Logs" read as labels, and compare marks a difference with a faint tint only. |
| Safety | 2 | Signed links and many secrets are refused and the file is readable only by the user. Many common secrets are still written to disk, and copies can be destroyed without warning. |

## Findings

1. **Serious. Secrets are kept on disk in plain text.**
   Steps: press Cmd+K, type one of the texts below, press Cmd+A then Cmd+C, and read `copies.json`.
   Happened: all of these were saved as typed (all invented): a GitHub token (`ghp_…`, `github_pat_…`), a Slack token (`xoxb-…`), an AWS key id (`AKIA…`), `aws_secret_access_key=…`, `Basic YWRtaW46aHVudGVyMg==`, `Cookie: session=…`, `x-goog-api-key: …`, `token: 8f3a…`, `{"credentials":{"private_key":"abc"}}`, `{"pwd":"hunter2"}`, `curl -u admin:hunter2 https://…`, `mysql -u root -phunter2 shop`, `password hunter2`, `the password is hunter2`.
   Should: none of the ones with a clear shape or a secret-like name (`private_key`, `token`, `pwd`, `Cookie`, `-u user:password`) are saved. Since no filter catches everything, the page should say so and not promise "never". Production copies stay 7 days, and pinned ones for ever.

2. **Serious. A history file the app can't read is silently replaced with an empty one.**
   Steps: with 209 copies saved, some pinned, quit; make one entry invalid (I set its `of` field to `null` by hand); start the app and open Copies.
   Happened: "No copies yet". The file was rewritten as an empty list (30 bytes). Every copy, pinned ones too, was gone.
   Should: skip the bad entry, or set the file aside under another name and say so. Never overwrite what could not be read.

3. **Serious. A pinned copy is deleted by one click, with no question and no undo.**
   Steps: Copies, click the bin on the pinned card.
   Happened: it was removed from the list and from the file at once. The bin sits beside the pin button.
   Should: an Undo in the message (for every delete), or a question for pinned copies. "Pinned copies never expire" suggests they are safe.

4. **Serious. "Open <tool>" does not return to the source, and changes project without saying so.**
   Steps: in `northwind-prod-4481`, copy two rows of Orders. Open Customers. Switch the project to `empty-sandbox`. Cmd+K, "Copies", click "Open Spanner".
   Happened: the app went back into `northwind-prod-4481` (production) and showed Customers, not Orders. Nothing announced the change; only the top bar differs.
   Should: open the table, log entry or object the copy came from, as the plan's "Go to source returns to where you copied it" says, and say when this changes project ("Switch to northwind-prod-4481 (production)"). The button names only the tool.

5. **Medium. Edits to an opened copy are thrown away without a word.**
   Steps: open a copy, click in the first line, type `EDITED-`, press Escape, open the same copy again.
   Happened: Escape left the copy at once and the edit was gone. The footer only says that a changed text is kept if you copy it.
   Should: keep the draft, ask, or offer Undo.

6. **Medium. Compare choices can't be told apart.**
   Steps: with many copies, open one and click "Compare with".
   Happened: the menu lists only the short name, such as "Value" over and over, with no time, tool or start of text, and no search. Two copies named "Selected text" give two identical entries and, once compared, two identical column headings ("Selected text, just now").
   Should: show tool, time and the first line in each entry and heading, with a search box.

7. **Medium. Where a copy came from is wrong or too thin.**
   Steps: with Spanner behind, type in the Cmd+K box, select all, copy, open Copies.
   Happened: the card says "Selected text in orders, Spanner" and offers "Open Spanner", though the text was never in Spanner. Other cards say "Rows in orders" or "Payload in checkout-api…" with no field, although the approved mock-up shows one (for example "checkout-api · err"). A long name is cut with no way seen to read it whole.
   Should: no tool source for text typed into the app's own boxes; name the field; show the full name on hover or in the opened copy.

8. **Medium. Production copies look like any other.**
   Steps: copy rows in `northwind-prod-4481`, switch to another project, open Copies.
   Happened: the card shows the project id in grey. No production mark on the card or in the opened copy; the top bar describes the current project only.
   Should: the same PRODUCTION badge on cards and opened copies from a production project.

9. **Medium. Keyboard use is slow.**
   Steps: Cmd+K, "Copies", Enter, then type a word; then try the arrow keys.
   Happened: typing does nothing, the arrows do nothing, and search is three Tabs away (Clear all comes first). No shortcut is shown on the page or the side bar.
   Should: focus the search box on opening, move between cards with arrows, Enter to open, and show the keys.

10. **Small. Nothing says a copy was not kept.** Copying a password shows no different message and the card is just missing. Say "Copied, not kept: it looks like a secret".

11. **Small. The side bar icon has no count,** though the plan asks for one.

12. **Small. The photos don't prove all states.** `empty-light-1440.png` shows one copy, not the empty state. In `list-light-1440.png` the side bar is open over the page and hides the title and part of the first column, and messages cover cards.

13. **Small. Wording:** "They can not be brought back" should read "They can't be brought back".

## What works well

- Signed links are never kept; only the plain `gs://` address was. JSON passwords, bearer tokens, private key blocks, API keys and database addresses with passwords were refused.
- `copies.json` is readable only by the user. Old copies expire, old pinned ones stay, the 200 limit held, and a 300,000-character copy was cut with a clear note on its card.
- Search finds text deep inside a long copy at once, and the no-match message is clear.
- Comparing two long, nearly equal texts marked just the changed line.
- Clear all asks first, says pinned copies go too, and pressing Enter straight away did not delete anything.

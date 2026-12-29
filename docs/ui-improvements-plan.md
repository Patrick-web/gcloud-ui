# Clearer panels, better copying, built-in help and Finder-style columns

## TL;DR

- First come clickable mock-ups of the five new screens: kept copies, explanation cards, access errors, Storage columns and a new time picker. You try them before anything is built.
- Then the small improvements: clearer side panels, hover explanations, rows copied as CSV, hidden JSON laid out, 12 or 24 hour time.
- Last, the approved mock-ups and the big items: density, plain-English dates and columns.
- For you: say "build the prototypes", or what to change.

## Before anything

- The folder holds unfinished, uncommitted Logs work, including fixes for review `docs/reviews/logging-1.md`. Check that no other session is editing, then finish and test those first.
- No commit unless you ask.

## How every step is done

The loop in `AGENTS.md`: failing test, code, break it to see the test fail, lint, photos at 1440×900 and 1000×700, light and dark. Run touched test modules, and the full suite at the end of a step. Add behaviours to `docs/tools.json` and decisions to `docs/PROGRESS.md`. Paths below are under `crates/app/src/`.

The prototypes are not part of this loop: they are throwaway pages, and no app code changes in phase 1.

## Phase 1: prototypes

Clickable HTML pages in `docs/prototypes/`, in the app's colours, light and dark, with invented data. They open in your browser. I stop after them and wait for your reaction.

### P1. Copies

- **Side bar:** a copies icon right above Settings, shown only when there is at least one copy, with a count.
- **Copies page:** a grid of cards. Each card shows a preview (table for CSV, coloured JSON, plain text), the time, a pin, and its **source**: tool, project, resource and field, such as "Logs · northwind-prod-4481 · checkout-api · err".
- **Go to source** on a card returns to where you copied it.
- Opening a card shows the editor, with lay out JSON, copy again and compare. Search and a filter by source stand above the grid.
- Nothing is saved or copied for real beyond what the page itself needs.

### P2. Explanation cards

- **A "?" beside a tab or heading** opens a card: what it is, when to use it, a small picture, and an example from your own data ("6 lines in 240 ms. This one is 4th, and the only error").
- **First-visit strip:** the card's first sentence sits at the top until dismissed.
- **"What is this?" mode:** press `?`, then click anything to get its card. Escape leaves.
- **Guide page:** all cards, searchable, also in Cmd+K, each with **Show me**.
- **Clearer names:** "Around it" becomes "Same time". Other unclear names are listed for you to judge.
- The prototype shows cards for "This request", "Same time", "Principal" and "Severity". Everything works offline; no data is sent anywhere.

### P3. Access errors

- One grouping line with **Details**, the panel with places and permissions, **Copy request for an admin**, and the lock mark beside an incomplete list.
- Both cases: part of the data missing, and all of it missing.

### P4. Storage columns

- The **Columns | List** switch, deep folders with long names, the preview on the right, and a narrow window.

### P5. Time picker

- One card: a box to type in on top, ready ranges on the left, a calendar on the right, start and end times below. Typing and clicking fill in each other.
- The typed box understands the phrases listed in step 10; the mock-up only needs a few of them.

## Phase 2: quick wins

Paths below are under `crates/app/src/`.

### Step 1: panel look, slow message, toast bar

- `ui/details.rs` `Field::draw`: field name in `roles(cx).quiet` (not opacity, `reuse.rs` bans it). Values stay full colour.
- `ui/details.rs` `group()`: more space above each section heading (`space::XXL`) and a clearer line. No spacer children in `fact_list.rs`: they break scroll-to-item.
- `ui/states.rs` `takes_long`: 4 s → 10 s. `loading`: let the text and Cancel wrap.
- `ui/notice.rs`: a thin bar on toasts that dismiss themselves, showing the 5 s left. It already pauses on hover; the bar pauses with it. Failures keep no bar.

### Step 2: full text and time format

- **Full text in the JSON tab:** today a long value is cut at the edge. Clicking a cut value opens a box with the whole text, wrapped and scrollable, with Copy and Close (Escape). JSON inside it is laid out once step 5 exists.
- **24 or 12 hour time:** a setting under Settings → Look, stored in `crates/core/src/settings.rs`. It changes every shown time (lists, panels, charts, tooltips). Copies and exports keep the standard machine format. 24 hour stays the default.

### Step 3: explanations on hover

- Tooltip on the field name (`ui::tip`), also its accessible description.
- `help` on `Field` and `FactLine`; section headings too.
- Sentences in new `crates/core/src/explain.rs`. Logs looks them up by raw path (beside `plain()` in `tools/logging/entry.rs`); IAM and Storage pass theirs.
- Unknown payload fields: "A field your own program wrote into this log line." Spanner columns get none.
- Test: every built-in label has a sentence.

### Step 4: rows copy as CSV

- Cmd+C and "Copy row" give CSV in Storage, Spanner, IAM and Logs, always with a first line of column names.
- A single cell stays plain text. "Copy as JSON" stays.
- One shared CSV writer, reusing the export code and its formula guard. Today Storage writes tabs (`tools/storage/files.rs` `copy_rows`).

### Step 5: JSON inside text

- New pure function in `core`: finds the first complete JSON object or list inside a string, also JSON nested inside that.
- Panel shows the leading sentence, then the JSON opened out, with a button for the original text.
- Text cut short by your program can't be read, so it stays as it is. The "…" in your screenshot is only our shortening, so that value will work.

## Phase 3: approved prototypes and large features

Each follows what you approved in phase 1; the notes below change with your feedback.

### Step 6: access errors that stay small

- **One line** above the data groups the failures: "Roles inherited from 3 folders and 1 organisation are not shown." with **Details**. When everything is missing: one centred message saying what you need.
- **Details** opens a side panel with a table: what could not be read, and each permission named once.
- **Copy request for an admin** copies a ready message with your account, the places, the permissions and a role that grants them. It is recorded in Copies once step 7 exists.
- **A lock mark** ("Inherited roles unknown") beside each list or count the gap affects, so it never looks complete.
- A shared piece in `ui/`, used by every tool. Start with IAM, which also closes open problem 10 in `docs/PROGRESS.md` (the long warning on an account page).
- Test: many failures show as one line, and every place and permission is in the panel.

### Step 7: Copies

- Every copy goes through `ui::copy` (`ui/mod.rs`), so record it there, with time and origin (tool, project, what). Also record Cmd+C on selected text in our editors and fields.
- A **Copies** page: a grid of cards, each with its source, opening into the kit's `Editor`. A side bar icon right above Settings appears only when there are copies; also in Cmd+K. Looks and behaves as approved in P1.
- It can: lay out JSON, search all copies, edit and copy again (kept as a new copy), compare two copies side by side, and pin copies.
- Kept on this Mac for 7 days, readable only by your user. Pinned copies never expire. "Clear all" and delete one.
- Signed links and secrets are never saved. Very large copies are capped, and the list says so.
- Worth knowing: production data you copy stays on disk for those 7 days, and longer if pinned.
- Tests use a temporary folder.

### Step 8: explanation cards

- A shared card in `ui/`, on the Components screen. Card texts sit with the hover sentences in `crates/core/src/explain.rs`, so each thing is explained once.
- The **?** button, first-visit strip, "What is this?" mode and guide page as approved in P2; rename "Around it".
- Dismissed strips are remembered in the settings.
- Test: every tab and main heading has a card, and each card opens by keyboard.

### Step 9: density

- Settings → Look gets **Density**: Standard (today), Comfortable, Spacious (`crates/core/src/settings.rs`, `theme.rs`).
- First a short trial: can the toolkit change control size in one place? If not, one shared helper in `ui/` replaces the fixed size calls (about 200).
- Only row heights, field heights and vertical padding in `ui/tokens.rs` follow the setting.

### Step 10: time picker with plain-English dates

```
┌ Type it: "last friday 2pm to 4pm"      → Fri 25 Dec, 14:00 to 16:00 ┐
│ Today, Yesterday,    │        ‹  December 2026  ›                   │
│ This week, Last week,│        Mo Tu We Th Fr Sa Su                  │
│ This month,          │        … calendar …                          │
│ Last month, Recent   │                                              │
│ From 25 Dec [14:00]   To 25 Dec [16:00]   All day ☐                 │
│ 2 hours                                       Cancel   Show time    │
└─────────────────────────────────────────────────────────────────────┘
```

- **Days:** click a start and an end day, or drag across them.
- **Months:** click the month's name for the whole month; arrows go back month by month.
- **Times:** typed or stepped with arrow keys, with quick picks such as "morning" and "working hours".
- The range is highlighted and its length shown before applying. Arrows move, Enter picks, Escape closes.
- **Typed text:** new `crates/core/src/when.rs`, our own parser, runs on your Mac. Reads `2h`, `last 15 minutes`, `30 min ago`, `yesterday`, `since yesterday 3pm`, `last monday`, `between 9 and 11 yesterday`, `12 dec 14:00 to 13 dec`, `around 3pm`. Unreadable text gets a suggestion and changes nothing.
- A shared component in `ui/`, built on the toolkit's calendar, date picker and time field. Follows the 12 or 24 hour and UTC settings.
- Days older than about 30 days stay clickable, with a note that log lines there may be gone. A month longer than 30 days must work.
- Replaces `Time::typed` and `moment` in `core/src/logging/read.rs` and the three fields; their tests move to the new card and check the same outcomes.

### Step 11: Storage columns

- **Columns | List** switch in the toolbar and Cmd+K, remembered. Columns by default.
- Each column is a folder; a file opens the existing preview on the right. Arrows move, Space previews, Cmd and Shift select within a column.
- Columns can be widened, long names are cut in the middle with the full name on hover, and sorting and search show in List.
- New `ui/columns.rs` and `tools/storage/columns.rs`; `state.rs` keeps one listing per level.
- Existing table tests run in List, unchanged. Update `docs/tools/storage.md`, which records columns as rejected.

## Check at the end

1. `zsh scripts/check.sh`: it already fails for three old review scores; nothing new may fail.
2. `zsh scripts/build-drive.sh && python3 scripts/drive.py --socket`, against the made-up cloud: try each change.
3. Independent review by a fresh agent for Logs, Storage and Copies.

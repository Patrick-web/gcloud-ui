# Design rules

## TL;DR

- The app follows the design system of the Supabase dashboard: flat, quiet, thin lines, and one accent colour.
- You always see where you are at the top: project, then database or bucket. Click a name to go there, or the arrows beside it to switch.
- Where you drill down (Storage, Artifact Registry, Scheduler, Task queues, Secret Manager) each level is a column, and what you picked fills the rest. Elsewhere a row opens in a panel beside the list.
- Every page has one header: tabs or the page's name on the left, search in the middle, actions on the right.
- The user can pick light or dark, and an accent colour. Red always means production or danger, in every theme.
- Status: agreed with the user on 26 December 2026. The app is being rebuilt to follow it.

Sources: the live dashboard, tried out on 26 December 2026 (query editor, storage, tables, settings, logs), and its public code and written rules in `supabase/supabase` (`apps/design-system/content/docs`, `packages/ui/build/css`), under the Apache 2.0 licence. We take over the rules and the values. We don't take over Supabase's name, logo or own icons.

## 1. Where things are

| Place | What is there |
|---|---|
| Top bar, left | One path: Project / tool / page / item, such as Project / Cloud Storage / Buckets / bucket. The project opens the list of projects. Every later part is a button that goes there, with arrows that open a searchable list where there are others. A path too long for the bar folds its first steps into "…", which lists them; the project and the last part stay |
| Top bar, right | Search (Cmd+K), "Prod" with a warning sign in a production project, the lock (words and red only while editing), work that runs elsewhere, account, ⋯. The close, minimise and zoom buttons are in the middle of the bar, above the rail |
| Palette (Cmd+K) | One search over everything. A line that ends in "…" and names a kind of thing opens a page with only those: its name and a back arrow stand above the search. Escape goes back one step at a time |
| Rail | One icon per tool. It widens over the page on hover, with names and shortcuts. Settings at the bottom |
| Side column | What is inside the tool, in groups with a small heading. Spanner: Tables, Views, Queries, Manage. Storage has none |
| Tabs | Open tables and queries together |
| Page header | One strip, 56px. The colour of the page, with a line under it (the user's decision). Left: folder tabs, or nothing: the path in the bar above names the page (the user's decision). Middle: search. Right: actions, the main one last. It never takes a second line: in a small window the search gives way. How many things a list has, and facts about what it belongs to, are said in the line below the list |
| Below a list | How much is loaded (on a page with tabs, the count too), how fresh it is |

What this changed from the app before:

1. The database card leaves the side column and becomes a part of the path at the top.
2. The Tables, History and Saved switch goes. All three are groups in one column.
3. Backups and operations get a fixed place under "Manage", instead of being hidden behind the instance.
4. The column with buckets goes. Storage opens with a list over the full width, and the path switches between buckets. Files and details get the room. Cmd+O still finds a bucket.
5. Settings become a page. The account moves to the top right. The status bar goes: work that runs elsewhere shows in the top bar.

### Page, panel or question

| What | How |
|---|---|
| Something with parts of its own: bucket, instance, settings | A page |
| One of many: row, file, log line | A panel on the right. The list stays usable, and the up and down keys move through it |
| Something you drill down to, in columns | The last column, which takes all the room that is left |

### Columns

Cloud Storage, Artifact Registry, Scheduler and Task queues open in columns. One click on a line shows what is in it in the next one, the way taken stays marked, and the details fill what is left. The list, with sorting and resizing, is one click away in the header, and the choice is kept per project and tool. Columns that don't fit are scrolled to the one being read, and are never drawn under the details.
| A long form | A panel over the page, with the buttons fixed at the bottom |
| A short form or a decision | A question in the middle |

Width follows the content: about 760px for settings, 1240px for lists, everything for tables of data, queries and logs.

### Reuse

1. The order is: a component of the toolkit, then a shared piece in `crates/app/src/ui/`, then the tool. A tool holds only its own content and actions.
2. What is drawn in two places becomes a shared piece, also when both places are in one tool.
3. A toolkit component that fits is used directly. It is not wrapped only to rename it.
4. `crates/app/tests/reuse.rs` reads the source and fails when a tool draws its own version of a shared piece.
5. **A shared piece is designed before it is written** (the user's decision): one job, a small interface, and every state decided, namely at rest, under the pointer, with the keyboard, selected, switched off, waiting, failed, and with very long text.
6. It has tests of its own: what it says to a screen reader, what a click and a key do, and that long text doesn't push anything away.
7. It stands on the **Components screen** of the app (Cmd+K, "Components"), in all those states. A test fails when one is missing there.

### Tokens

Nothing is measured by hand (the user's decision). A view says what a distance is for, and `crates/app/src/ui/tokens.rs` says how big that is. There are three layers:

| Layer | What | Example |
|---|---|---|
| Scale | The only sizes that exist | `space` has seven steps: 2, 4, 8, 12, 16, 24, 32 |
| Purpose | What repeats has a height or a width of its own | `height::ROW`, `width::DIALOG` |
| Style | Size and weight of a text always go together | `.text_heading()`, `.text_small()` |

A lesson is read at length, so it has larger styles of its own, used nowhere else: `.text_lesson()` (36/40) for its title, `.text_chapter()` (24/32) for its parts and `.text_reading()` (16/28) for its text.

| Step | px | For |
|---|---|---|
| `space::XXS` | 2 | moving an icon onto the line of its text |
| `space::XS` | 4 | inside one control |
| `space::SM` | 8 | between controls that belong together |
| `space::MD` | 12 | within one group; from the edge of a panel |
| `space::LG` | 16 | between groups |
| `space::XL` | 24 | between sections; from the edge of a page |
| `space::XXL` | 32 | around something that stands alone |

1. The closer two things belong together, the smaller the step.
2. Padding belongs to the component. The gap between components belongs to what holds them.
3. All are in rem, so they follow Cmd + and Cmd -. The toolkit's own `spacing_tokens` are fixed pixels, so we don't use them.
4. Corners come from the theme (`radius`, `radius_lg`), colours from the theme and `ui::roles`.
5. A size that only one place needs, such as the width of one column, is a named constant at the top of that file.
6. A text style has its line height too: 32 for a page title, 26 for a section, 22 for everything at 14px, 18 for what is small and for code.
7. `reuse.rs` fails when a view writes `.px_3()`, `.text_sm()`, a weight or a colour of its own.

## 2. Showing the details of one thing

- Name on the left with its type below, value on the right, a thin line between fields.
- An empty field stands in its normal place with a grey NULL. Fields are never folded together.
- Nested data gets a heading with its full path as the name, such as `total.currency`.
- Related rows come last, as links with their number.
- Supabase opens a row as an edit form that darkens the table, with 40px between fields. We don't copy that: here, reading comes first.

## 3. Colour

Four layers: **inputs → roles → toolkit keys → views**. A theme changes inputs only. Views ask for roles, never for a colour or an opacity.

| Role | Light | Dark |
|---|---|---|
| `background`, everywhere | `#fdfdfd` | `#131413` |
| `card`, editor and open tab | `#ffffff` | `#181a19` |
| `popup`, menus and panels | `#ffffff` | `#1b1d1c` |
| `text` | `#030303` | `#edefee` |
| `text-muted` | `#464646` | `#bcbdbc` |
| `text-quiet`, icons and types | `#696969` | `#989a99` |
| `line` | black 8% | white 7% |
| `line-control` | black 15% | white 13% |
| `hover` | black 4% | white 5% |
| `selected` | black 5% | white 9% |
| `accent`, links and small marks | `oklch(0.51 0.12 hue)` | `oklch(0.76 0.15 hue)` |
| `accent-fill`, main button | the same | `oklch(0.436 0.11 hue)` |
| `focus` | `oklch(0.70 0.15 hue)` at 55% | `oklch(0.76 0.15 hue)` at 55% |
| `warning` | `#a65400` | `#f2af48` |
| `danger`, text and icons | `#a63d3a` | `#f47d66` |
| `danger-fill` | `#ab413e` | `#b54a46` |

- **Themes:** green (hue 157.5), blue (255), violet (295) and grey (no colour). All use the same lightness, so contrast stays the same. No red, orange or yellow theme.
- **Contrast, measured:** all text is at least 4.69 to 1, also on a selected row; text on filled buttons is at least 5.0. A test must check this for every theme.
- We made four Supabase colours stronger, because on a selected row they fell below 4.5: the accent, the warning and the red in light, and red text in dark.
- **The accent has four uses:** the main button, links, the focus ring, and a chosen option. A selected row or table is grey, not coloured.
- **Red is production or danger, amber is a warning.** Supabase marks production in amber. We keep red, because our app can change real data.
- Values from the user's data are never coloured and never recased.

## 4. Type, icons and sizes

- Google Sans Flex for the interface, monospaced for code (the user's decision). Body text 14px; Supabase uses 12 and 13px, which is too small for us.
- Page title 24px, section title 18px, both medium weight. Small headings, types and badges 12px.
- Our own group headings are in capitals with a little space between the letters. Names from the user's data never are.
- Icons: **Phosphor in two tones** (the user's decision). 16px, in the rail 18px. Arrows and signs have no inside to tint and are plain lines. The code still names them as the toolkit does (`IconName::Table2`): `ui/icons.rs` hands out the Phosphor drawing. A new icon gets a line in `scripts/phosphor.py`, and a test fails when that is forgotten. No second icon set, no coloured icons.
- Heights: button and field 30px, row in the side column 28px, row of data 32px, row in a list page 44px, toolbar 46px, top bar 48px.
- Corners: 8px for buttons and fields, 10px for cards, menus and questions. Pills only for the top bar and badges.
- Shadows only under what floats. Cards belong to pages with lists or settings, never around data or inside each other.

All sizes are written in rem in the code.

## 5. How it behaves

**Buttons.** One filled button per screen. It names the result ("Delete 2 files"). While it works, it shows that and can't be pressed twice.

**Selecting.** A tick box appears on hover, in the place of the row number. With something selected, the toolbar turns into "2 files selected" with its actions, so nothing on the page moves. Escape clears it.

**Menus.** Right-click a row: copying first, then opening, deleting last where the tool can delete, with lines between. Shortcuts stand on the right. Delete is not red in a menu: the question carries the warning.

**Questions,** by how bad a mistake is:

| Level | When | How |
|---|---|---|
| 1. Unsaved | A transaction that is not committed | The safe answer focused, the action in red. Closing a query tab does not ask: Cmd+Shift+T brings it back with its text |
| 2. Changes data | A query that writes | Cancel focused, action in amber |
| 3. Deletes | Files, rows | Cancel focused, a red strip that says whether it can be restored, action in red |
| 4. Deletes in production | The same, there | Also type the project name. The button stays off until it matches |

How every question is built, from top to bottom (`ui::dialog`, `ui::facts`, `ui::files`, `ui::prompt`):

1. The title names the object and the verb. One file is named in the title, several are counted. A line goes below it, and the close button stands at its right.
2. What cannot be undone, in a red box.
3. A picture, 220px high over the whole width, only when something is uploaded or deleted. A film has its length on it. Several uploads stand in three columns. A cloud file shows a picture only when the app has it already: a question never loads one. What has no picture leaves no empty space.
4. Facts: a quiet name in a column of 88px, and what is true beside it. Say it as a fact when it answers "where", "how much" or "what happens to it": To, From, In, Size, Holds, There now, Undo.
5. A sentence only for what no fact can say. Don't tell what the app will ask later.
6. Lists, code, fields. Several files are lines with an icon, a name and a size.
7. The buttons, over a line, share the whole width. Cancel is on the left.

**Messages.** Short lines at the bottom right, clear of toolbars and running transfers: "Deleted 2 files". Long work uses one message that counts up and then says it is done. Failures never go only into a message that disappears.

- Up to three stand one above the other. Four or more form a deck, with "5 messages, 1 failed" above it. The pointer, a click or the keyboard opens it.
- Failures lie in front, then warnings, then the rest. A new message is on top for 2 seconds first.
- The same message again counts: "2 times". Two with a button never become one, because each button does something else.
- One that needs no answer goes after 5 seconds. That time waits while the pointer or the keyboard is there, or another app is in front.
- Every one has a cross that is always in sight. Its button stands below the text.
- Option+T goes to the messages and back, Up and Down go between them, and Escape closes one. After the last one the keyboard is where it was.
- What can be taken back offers it in the message and where the work is shown: "Deleted 2 files. Can be restored until 2 Jan 2027, 14:05", with "Restore". One click does it.
- They lie above a dialog and below an open menu.

**Failures.** In the place where the result would be: what is wrong in plain words, what to do, a button that does it when we can, then Google's own text to copy.

**Waiting.** Grey bars in the shape of the result. The frame, the tabs and the names stay. Old data stays visible during a refresh.

**Nothing there.** The first time: what this is and one button. After a search: the table stays, with one line that says nothing matches.

**Unsaved work.** The tab of an open transaction says "not saved" in amber.

**Two kinds of switch.** The parts of one thing, such as Data, Schema and DDL or Preview, Details and Versions, are words with a line below the open one (`controls::views`). Two ways of looking at the same thing, such as a table and its text, are buttons that touch (`controls::segments`).

**A line that can be dragged** (`ui/split.rs`). The side keeps the size it was given, also when the text gets larger, and never starts with more than half of the window.

**Tables** (`ui/table.rs`). Lines are 32px high everywhere. The focus ring is drawn inside, and only for the keyboard. The name of a line is plain text and gets a line below it under the pointer; a link in another column has the accent colour.

**Preview tabs.** One click opens a table in a tab that the next one replaces. Working in it keeps it.

**A picture of things and their links** (the schema of a database). It fills the page below one bar with Find, the size and what the lines mean. Boxes lie on the ground of the page, lines run in right angles behind them. Colour only says "chosen": what is chosen and its links are green, the rest turns pale. The kind of a link is the line itself, solid or dashed, never a colour. When boxes are too small to read, only the name stays, then only the box. Two fingers move, Cmd with two fingers changes the size, a drag moves too. Everything works from the keyboard, and what lights up is also said in words in a panel.

**Forms.** Label on the left, field on the right, a rule under the label when it helps ("Cannot be changed later"). A mistake turns the label and the edge red, with the reason below, and the focus goes there.

**Keyboard.** The same focus ring everywhere, 2px with a 2px gap; inside the edge for rows. Every tool has a shortcut, shown in the rail, in tooltips and in one searchable list.

**Movement.** 150 ms for menus and questions, 200 ms for colours. Nothing moves when the Mac asks for less movement.

**The first launch** (`shell/welcome.rs`). Five short steps in place of the app, once: what is in it, the look, the Google Cloud login, four keys, ready. Skip is always there, and Enter, Right and Left move. A wash of the chosen theme falls from the top, so picking a theme is seen at once. Each step rises in, and the tiles of the tools follow each other. "Try with sample data" opens made-up projects inside the app, with a strip that says so for as long as it lasts.

**About the app.** The last section of Settings says it is not made by Google, and holds "What's new", "Report a problem" and "Licences". After an update the notes open once in a dialog. After a crash a warning offers the report once. Both are also in Cmd+K.

### Waiting and empty (the user's decision)

- Loading is one piece, `states::turning` and `states::loading`: a spinner and the words, in the middle of the region that waits. No placeholder rows.
- After 30 seconds it says that it takes long and offers to stop: Google Cloud is often slow.
- Every empty state has an icon, without a tile, above its title.
- The first column of a view in columns says only the names.

## 6. What we leave out

- 12px text and 26px buttons: too small for daily use.
- The row as a form, and darkening the page to read one cell.
- Promotions and notices floating over the work.
- A separate tool for tables and for queries: ours share their tabs.

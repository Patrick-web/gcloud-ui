# Foundation: the app shell

The shell is what stays on screen while you move between tools. Its job is to answer three questions at all times: which project am I in, can I break something here, and how do I get to the thing I want.

## The jobs, ranked

1. **Get to a resource in a named project within two seconds.** Several times an hour.
2. **Know which project I am touching, and whether it is production,** without looking for it.
3. **Recover when signed out or when the session expired,** without losing what I was doing.
4. **Switch editing on for one project, deliberately,** and see that it is on.
5. **Come back tomorrow to the same place:** project, tool, tabs, window size.

## What the web console does today, and where it wastes time

- The project picker is a modal with a slow search and forgets context: changing project reloads the page and often drops you on a different page.
- A production project looks exactly like a sandbox. The only difference is a name in a small button.
- An expired login loses the form or query you were writing.
- Every page load is 3 to 8 seconds before the first row.

## Screens and how you move between them

One window:

- **Top bar, left: the path.** Project, then what the tool adds: instance and database, or bucket. Every part is two buttons, each with its own spoken name: the name goes there (the project to where the tool starts, an instance or a database to its page, a bucket to its top folder), and the arrows beside it open a searchable list of the others. After a choice, and after Escape, the keyboard is back on the arrows. The production mark stands beside the project.
- **Top bar, right:** work that runs (uploads, exports, long operations), the editing switch, search (Cmd+K) and the account.
- **Rail** on the left: one icon per tool. On hover it widens over the page and shows names and shortcuts. Settings stand at the bottom. Only finished tools are listed.
- **Work area:** the current tool. Each project and tool pair keeps its own state while the app runs. Settings and the Components screen are pages that take its place until they are closed.

There is no status bar. How much is loaded and how fresh it is stands below the list it is about.

Over it: the project switcher (Cmd+P), the command palette (Cmd+K), the shortcut list (Cmd+/) and questions.

Before a login exists, the work area is replaced by a setup page with the exact step that is missing. If a login expires while working, the tool stays where it was and a bar above it offers the way back.

### Two layouts considered

**A. Tool rail + work area (chosen).**

```
┌──────────────────────────────────────────────────────────────┐
│ ●●●  Northwind PRODUCTION / Commerce / orders  [Read-only] ⌘K│
├──┬───────────────────────────────────────────────────────────┤
│▤ │                                                           │
│⛁ │                 the tool                                  │
│  │                                                           │
│⚙ │                                                           │
└──┴───────────────────────────────────────────────────────────┘
```

**B. One tree for everything.** A single sidebar with project → service → resource, tabs on the right mixing tables, buckets and logs.

A was chosen. Each tool needs its own navigation (300 tables, 40 folders deep), and a single tree makes both harder to scan. B mixes projects in one view, which is how a query ends up in the wrong project. The palette gives A the "everything in one place" part of B.

## States

| State | What you see |
|---|---|
| Checking the login | The window with its last project and a quiet "Checking your Google Cloud login" line. No full-screen spinner |
| gcloud not installed | Setup page: what is missing, the install command with a copy button, Check again |
| Not signed in | Setup page: Sign in (runs `gcloud auth login`, which opens the browser), the command to copy, Check again |
| Session expired while working | A bar above the tool: Sign in again. Data already loaded stays readable |
| No project chosen | The project list in the work area, not an empty tool |
| Projects loading, failed, none, none matching | Four different views in the switcher. A failed list still lets you type a project id |
| Offline | A bar: "Can't reach Google Cloud", Try again. Loaded data stays |
| No permission, API disabled | Shown by the tool where it happened, naming the permission or API and the project |

## Keyboard

| Keys | Does |
|---|---|
| Cmd+K | Command palette: tools, projects, resources, actions. "Open a table…", "Choose a database…", "Open another bucket…" and "Switch project…" open a page with only those. Escape goes back one step at a time: the text, the page, the palette. Backspace in an empty search leaves the page |
| Cmd+P | Switch project |
| Cmd+1, Cmd+2 … | Switch tool |
| Cmd+R | Refresh the current view |
| Cmd+, | Settings |
| Cmd+/ | All shortcuts |
| Option+T | Go to the messages, and back |
| Cmd+Shift+E | Switch editing on or off |
| Cmd+= Cmd+- Cmd+0 | Zoom |
| Escape | Close the top layer |

## What can go wrong, and what it costs

- **Working in the wrong project** costs production data. The project name is always visible; production colours the whole title bar and adds the word, so colour is not the only signal; editing is off by default in every project.
- **A stale answer from the previous project** shown under the new project's name. Every request belongs to the project it was made for, and a project's answers go only to its own state.
- **A token on disk or in a log** costs the whole account. Tokens live in memory only, in a type that prints as `[hidden]`.
- **A test endpoint used with a real token.** The override accepts loopback addresses only, and with it the app never runs the real gcloud unless told which binary to use.

## Left out, with the reason

- **Several accounts at once.** gcloud has one active account; following it keeps the app and the terminal in agreement. The account is shown.
- **Several windows.** Tabs inside each tool cover the need. Two windows with different projects raises the wrong-project risk.
- **Entries for tools that are not built.** A tool appears when it is finished.
- **Creating or editing projects.** Rare, and the console is fine for it.

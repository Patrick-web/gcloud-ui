# IAM

## TL;DR

- This tool shows who can get into a project, which keys exist, and what changed recently, in that order, because of a security incident.
- It opens on one table with everybody who has access, also when that access was given higher up, for the whole company.
- Short filters above the table point at things to check, such as "Public" or "Owner or Editor for a service account".
- When something could not be read, the screen names it. It never shows a shorter list without a word.
- It only looks. It offers commands to copy, and never runs them.

The approved plan is `iam-plan.md`. This document says how it looks and behaves.

## The jobs, ranked

1. **Who can get in now?** Find the account that should not be there, and see where its role was given.
2. **Which keys exist?** Find the key that leaked or that nobody uses, and get the command that switches it off.
3. **What changed, and who did it?** Go back to the hour it happened, and follow one account or one address from there.
4. **What can this one account reach?** In every project, and who can act as it.
5. **What does this role allow?** Look for one permission inside it.

## What the web console does today, and where it wastes time

- Access of the project, service accounts, keys and the log are four pages that do not lead to each other.
- A key's age is on the page of its own service account. With 30 accounts, that is 30 pages to open.
- Inherited roles show, but when you may not read the organisation the list is only shorter.
- What changed is a query in the log, and the answer is JSON.
- One account in several projects means switching the project again and again.

## Screens and how you move between them

Three pages in one bar: **Access**, **Service accounts**, **Changes**. One of many opens in a panel on the right. An account opens as a page, because it has parts of its own.

- **Access:** a table with account, kind, role, where it was given, and condition. "All", "By account" and "By role" are three ways to see the same access. A row opens the panel with Enter, a double click or a click on its first text (a single click elsewhere only selects, and a line below the list then says how it opens): every role this account has here, each condition in full, what to check, and "Open the account".
- **Service accounts:** a table with account, on or off, keys, oldest key, last used. The panel shows each key with its age, end, state and last use, the roles of the account, and who can act as it.
- **Changes:** a timeline, the newest first: when, who, what, on what, from which address. The last 24 hours, 7 days, 30 days, or all 400. The search takes an account, an address or a role; a role is found by its exact name and by the title the list shows ("Cloud Run Developer"), words in any order. The count is of the lines on screen, as is the export. The panel shows the whole entry.
- **One account** (`IAM / ci-deployer`): its roles in every project you can open, its keys, who can act as it, what it did and what was done to it. It says how many projects were read, and names the ones that were not.
- **A role** opens in the panel from wherever its name stands: its title, what it is for, its permissions with a search, and who has it here.

### Worth a look

One line of filters above Access and above Service accounts, each with its count. Pressing one narrows the table, pressing it again gives everything back. A filter that finds nothing stays there with 0, so that you see it was looked at. When a part could not be read, the count says so: "2+".

| Filter | Finds |
|---|---|
| Public | `allUsers` and `allAuthenticatedUsers` |
| Service accounts with Owner or Editor | the basic roles, given to a service account |
| Outside your domains | people, groups and domains that are not yours, and accounts of projects that you can't open |
| Can act as service accounts | roles that let somebody use every service account of the project, also custom roles |
| Deleted accounts | access that still names an account that is gone |
| Exposed keys | keys that Google itself found in public, or saw misused |
| Keys older than 90 days | made by people, and still on |
| Keys without recorded use | Google has no use on record, which is not "never used" |

These are facts to check. The app never says "safe", and never says that something is an attack.

### Two layouts considered

**A. A table over the full width, filters above it, one account beside it (chosen).**

```
┌ Access  Service accounts  Changes │                     [Find] Copy  Export ┐
├──────────────────────────────────────────────────────────────────────────────┤
│ Worth a look: [Public 1] [Service accounts with Owner or Editor 2] [Outside 1]│
│ All  By account  By role                                 31 roles, 19 accounts│
├────────────────────────────────────────────────┬─────────────────────────────┤
│ Account              Role      Given on         │ quiet.fox.8841        ˄ ˅ × │
│ quiet.fox.8841@…     Owner     This project     │ Person, outside your domains│
│ ci-deployer@…        Editor    This project     │ Owner                       │
│ platform-admins@…    Owner     northwind.example│   on this project           │
├────────────────────────────────────────────────┴─────────────────────────────┤
│ Not in this list: the members of groups, deny rules, access to single things │
└──────────────────────────────────────────────────────────────────────────────┘
```

**B. A first page with findings.** Cards for "1 public role", "2 old keys", each leading to its own list. It looks clear, and it is what security products do. But it puts our opinion before the facts, a clean page reads as "you are safe", and every question costs one more step. The filters of A carry the same counts and stay beside the data.

**A was chosen.** During an incident one reads the list itself, sorts it, and copies it.

## Rules for what is said

1. **Where a role was given is always a column:** "This project", or the name of the folder or the organisation. When the name can't be read, its number stands there.
2. **What could not be read is a bar above the table,** and stays until it is read: "Roles from the organisation could not be read. You need `resourcemanager.organizations.getIamPolicy`." The table below is then a part, and its count says "at least".
3. **An empty table never stands alone.** Without a match it says what was searched. When something was not read, it says that instead of "nothing found".
4. **What is left out stands below the table:** members of groups, deny rules, and access given on single things such as one bucket or one secret.
5. **Last use has five different answers:** a date; "No recorded use", with the limits of that beside it; "Not told", for a key that is off, because Google leaves those out; "Not known", when it could not be read, with the reason; and nothing yet, while it loads.
6. **A condition is never hidden.** "Until 3 January", "Has ended", or the title of the condition. The panel has the whole expression. Access that has ended stays in the list, marked.
7. **An unknown kind of member is shown as Google writes it.** Nothing is dropped.
8. **A change that Google does not describe** says "The entry does not say what changed", and opens the whole entry.
9. **An attempt that failed is shown as failed.** It is part of the story.
10. **The name of the program that made a change is what it said of itself.** The panel says so.
11. **Every page says when it was read,** at the bottom right: "Read 3 minutes ago". A page is as old as its oldest part. It counts on by itself, but only Cmd+R reads again.

## Commands to copy

The app only reads. The panel offers a command with "Copy the command": switch a key off, switch a service account off, take a role away. It says in one line what the command does and what stops working. It is never run here.

Names go into a command quoted, so that no name can become a command of its own.

## Your own domains

A setting. It starts with the domain of the signed-in account, so nothing has to be set up. Others can be added and removed. A service account is one of yours when it belongs to the project you look at, or to a project in the same folder or company. It counts as outside when you can't even open its project. A project that you can open but that is not known to belong to your company is "not known", because anybody can give you a role in a project of theirs without asking. The same holds for Google's service accounts that work for one project (such as the one for builds), for workload identities and for "Owners of the project". Google's service accounts that belong to no project are not "outside". What can't be judged, such as a kind of member that the app doesn't know, is counted with a "+" and never as harmless.

## States

| State | What you see |
|---|---|
| Loading | Rows in outline. The project's own roles appear first, and a line says that the levels above are still being read |
| The project can't be read | The error in the place of the table, with the permission and Try again |
| A level above can't be read | The table with what there is, and the bar that names the level and the permission |
| No service accounts | "This project has no service accounts" |
| Keys of some accounts failed | "Not known" in those rows, and a bar that names them |
| Last use is switched off | "Not known", and once above the table how to switch it on |
| Refresh failed | The old rows stay, with a bar that says how old they are |
| Several things failed at once, or are old | One bar that names each of them, with one Try again. Never two bars about this on one page |
| Log: no change in the time | "No changes in the last 7 days", with the next longer time as a button |
| A search while a log fails, is slow or the login expired | The changes read before that match, with a bar that says from when they are. Without a match: "No match in what was read", never "No changes" |
| The page of an account while its roles can't be read | What Access already read of the open project, with its time. Only the rest is "Not known" |
| Log: still searching | "Searched back to 14 December", never "nothing here" while Google has more |
| Log can't be read | The error, with the permission. Never an empty timeline |
| Some of the projects failed | "2 of 14 projects could not be read", both named, with Try these again |

## Shortcuts

| Keys | Does |
|---|---|
| Up, Down | The row above, below. The panel follows |
| Enter, Space | Show the panel |
| Option+Up, Option+Down | The row above, below, also from inside the panel |
| Cmd+Enter | Open the account as a page |
| Cmd+[ | Back from that page |
| Cmd+F | Find |
| Shift+F10 | The menu of the selected row, on the panel when that covers the list |
| Cmd+Shift+C | Copy the address of the account |
| Cmd+Shift+S | Export the list to a CSV file |
| Esc | Close the panel, then clear the search, then the filter |
| Cmd+3 | IAM |

A shortcut that is taken already gets another one, and this table follows.

## What can go wrong, and what it costs

| Risk | Cost | Answer |
|---|---|---|
| A level above is not read, and nobody notices | An intruder stays | Rule 2. The bar can't be dismissed |
| "No recorded use" is read as "never used", and a key is deleted | Something stops working | The limits stand beside the value |
| A key that is off is said to have no use | A wrong end to the search | "Not told", with the reason |
| The policy is read in an old version | Conditions are lost without a word | Always version 3, and a test for it |
| The log says "nothing yet" with a next page | A change is missed | Read on until the time is covered or there are no more pages |
| Reading 50 projects uses up the quota | Others are blocked | A few at a time, and a refusal waits and says so |
| Text from the log is trusted | A name that misleads | Shown as plain text, never as a link or a command |
| CSV cells that a spreadsheet runs | Code from an outsider's name | A cell that starts with `=`, `+`, `-` or `@` is written as text |

## Left out, and why

- **Changing access.** The plan says so. It also can't make an incident worse.
- **Members of groups.** They belong to another service with rights of its own. Groups are marked, with a note.
- **Deny rules.** Not read. The line below the table says so.
- **Google's own analysis of access.** Above 20 questions a day it needs a paid plan.
- **Access to single buckets, secrets and data sets.** Cloud Storage shows it for a bucket. The line below the table says it is not here.

## The invented break-in

`northwind-prod-4481` belongs to the folder Products of the organisation `northwind.example`.

1. `ci-deployer` has Editor and a key that is over a year old. Google marked that key as exposed.
2. Three nights ago somebody used it from `203.0.113.77` and gave `quiet.fox.8841@mailbox.example` the role Owner.
3. The same address tried the organisation too, and was refused.
4. The new Owner made the service account `backup-sync` with a key, let it act as every service account, and gave `allUsers` the right to read every file of the project.

Beside it stand things that look strange and are normal: a partner from another domain with access that ends, a deleted person, a key that is switched off, an account without any use.

## Where the API facts come from

Read on 27 December 2026 in Google's documents.

| Need | Call | Note |
|---|---|---|
| Access | Resource Manager v3 `projects`, `folders`, `organizations`: `getIamPolicy` | POST with `requestedPolicyVersion: 3`. Permission `resourcemanager.<level>.getIamPolicy` |
| Levels above | Resource Manager v1 `projects.getAncestry` | The project first, then upwards |
| Names of levels | v3 `folders.get`, `organizations.get` | An organisation's name is its domain |
| Service accounts | IAM v1 `serviceAccounts` | At most 100 a page |
| Keys | IAM v1 `keys` with `keyTypes=USER_MANAGED` | No pages. `extendedStatus` and `disableReason` carry exposed keys |
| Who can act as one | IAM v1 `serviceAccounts.getIamPolicy` | The version is part of the address, not of the body |
| Last use | Policy Analyzer v1 `activities:query` | A preview. **It leaves out keys that are switched off** |
| Roles | IAM v1 `roles`, also of a project and an organisation | |
| Changes | Logging v2 `entries:list` | At most 60 reads a minute. No entries with a next page means "go on" |

In the log, access to a project is changed by `SetIamPolicy` of `cloudresourcemanager.googleapis.com`; access to a service account by `google.iam.admin.v1.SetIAMPolicy`, with a capital AM. Google documents no other spelling for projects. The search therefore looks for the word in any case and anywhere in the name. Changes on a folder or the organisation are in the log of that folder or organisation, so those logs are read too, and named when they can't be.

What changed is in `serviceData.policyDelta`, which Google calls outdated in favour of `metadata`. Both are read.

# Plan: the IAM tool

## TL;DR

- This tool shows who can get into your Google Cloud projects, how they got that access, and what changed recently.
- Because of the incident, the order is: who has access, then keys, then recent changes. Comfort features come last.
- It only looks. It never changes access, so it can't make an incident worse.
- You could use it on your own projects after the first part. I only ever test it with invented data.
- Approved on 27 December 2026, with the decisions in section 7. Nothing for you to do.

## 1. The questions it must answer

In the order that matters during an incident:

1. **Who can get in now?** Every person, group and service account with access, their roles, and whether the role was given on the project or comes from a folder or the organisation above it.
2. **Which keys exist?** Every key that people made for a service account: its age, when it expires, whether it is switched off, and when it was last used.
3. **What changed, and who did it?** Access given or taken away, keys and service accounts created, in time order.
4. **What can this one account reach?** One person or service account across all your projects, and who can act as that service account.
5. **What does this role allow?** The permissions inside a role, with search.

## 2. The screens

| Screen | What it shows |
|---|---|
| **Access** | A table: who, kind, role, where it was given, condition. Can be grouped by person or by role |
| **Service accounts** | A table: account, on or off, number of keys, oldest key, last used. A row opens its keys, its roles and who can act as it |
| **Changes** | A timeline: when, who did it, what changed, from which address. The last 7 days first, up to 400 days back |
| **One account** | Everything about one person or service account, in every project you can open |

Above the Access and Service accounts tables stands a short line of filters called **Worth a look**, each with a count:

- open to everybody on the internet, or to everybody with a Google account
- Owner or Editor given to a service account
- people from outside your own domains
- roles that let someone act as any service account in the project
- keys older than 90 days, and keys with no recorded use
- access that still names a deleted account

These are facts to check, not verdicts. The app never says "safe".

## 3. Build order

Each part is usable by itself and gets its own tests, photos and commits.

1. **Design and invented data.** The tool's document, the list of behaviours, and an invented company with a believable break-in: a leaked key, a strange new Owner, a public role.
2. **Access,** with inherited roles, search, filters, sorting, copy and export to CSV.
3. **Service accounts and keys,** with age and last use.
4. **Changes,** the timeline.
5. **One account across all projects,** and who can act as it.
6. **Roles explained,** command palette, shortcuts and finish.
7. **Independent review,** then the fixes.

## 4. What it must never get wrong

A wrong "nothing here" is the most dangerous mistake in this tool.

1. **Missing permission is shown as missing.** If you may not read the organisation's access, the screen says "Roles from the organisation could not be read", not a shorter list.
2. **Partial results say so.** If 2 of 14 projects fail, both are named.
3. **"No recorded use" is not "never used".** Google's last-use data leaves out very recent use and some kinds of use. The screen says that beside the value.
4. **Groups are not opened.** A group is shown as a group, with a note that its members are not listed.
5. **Conditions stay visible.** Access that ends on a date, or only applies to some things, is never shown as plain access.
6. **Deny rules are not included,** and the screen says so.

## 5. What it reuses

The tables, filters, side panel, loading and error states, copy menus and the command palette all exist. The words for people, groups, service accounts and public access already exist in Cloud Storage and move to a shared place. The Changes screen reads Google's audit log, so its log client is also the first piece of Logging.

## 6. Where the facts come from

Checked today in Google's documents:

| Need | Source | Note |
|---|---|---|
| Access on a project | Resource Manager, `getIamPolicy` | Must ask for version 3, or conditions are lost |
| Folders and organisation above | `getAncestry`, then the access of each | Often needs permission you may not have |
| Accounts and keys | IAM API | Google gives "valid from", not a creation date. It also marks keys it found exposed |
| Last use | Policy Analyzer API | A preview feature that must be switched on in each project |
| Changes | Admin Activity audit log | Always on, kept 400 days, 60 reads a minute |

Not confirmed yet, and to be settled in part 1: how to read a folder's access (Google's page was missing), and the exact names under which project-level changes are logged.

I leave out Google's own access analysis service: above 20 questions a day it needs a paid security plan.

## 7. Decided by the user (27 December 2026)

1. **The app offers commands to copy,** such as the one that switches a key off. It never runs them and changes nothing itself.
2. **Your own domains are a setting.** It starts with the domain of the signed-in account, and others can be added.
3. **The paused reviews wait until IAM is finished:** foundation round 6, Spanner round 7, Cloud Storage round 6. They stay recorded as open.

## 8. If the incident is still going on

Don't wait for this tool. These three commands only read. Run them yourself, with your project and account filled in:

```sh
# Who has access
gcloud projects get-iam-policy PROJECT --flatten="bindings[].members" --format="table(bindings.role,bindings.members)"

# Keys that people made for one service account
gcloud iam service-accounts keys list --iam-account=ACCOUNT_EMAIL --managed-by=user

# Access changes and new keys in the last 30 days
gcloud logging read 'logName="projects/PROJECT/logs/cloudaudit.googleapis.com%2Factivity" AND (protoPayload.methodName:"SetIamPolicy" OR protoPayload.methodName:"CreateServiceAccountKey")' --project=PROJECT --freshness=30d
```

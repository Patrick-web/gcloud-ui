# Artifact Registry

## TL;DR

- This tool shows the images and packages a project keeps, and gives the command that fetches one version.
- Three pages, one inside the other: repositories, then what is in one, then its versions.
- A version opens in a panel with the pull or install command ready to copy.
- It only reads. Nothing can be deleted, tagged or uploaded.

The approved mock-up is `../prototypes/registry.html`. The plan is `registry-scheduler-plan.md`. Where the mock-up and `../DESIGN.md` differ, `DESIGN.md` wins.

## The jobs, ranked

1. **Is my build there?** Find an image and see when its last version was pushed and with which tags.
2. **Give me the command for this version.** By tag to read it easily, by digest to get exactly this one.
3. **What is taking up the space?** Sizes of repositories and images, and whether anything is ever cleaned up.
4. **Which versions are there?** To roll back to an earlier one, find its tag or digest.

## What the web console does today, and where it wastes time

- Repository, image, digest and tag are four pages, each loading anew.
- The pull command is behind a small icon, and copies either the tag or the digest without saying much.
- A digest is shown in full and pushes the tags off the screen.
- Cleanup rules are on the edit form of a repository.

## Screens and how you move between them

The path bar says where you are: `Project / Repository / Package`. A package name opens the page, `Esc` goes one level up.

- **Repositories:** name with its description below, format, location, size, updated. A row opens the repository.
- **One repository:** two views, "Packages" and "Settings".
  - *Packages:* name, versions, size, last push. The column is called "Image" in a Docker repository. npm, Go and other formats have no sizes or counts, so only name and last push.
  - *Settings:* format, location, size, address, description, cleanup in words.
- **One package:** versions, the newest first: tags (or "untagged"), digest (first 12 characters), size, pushed. Other formats: version, tags, pushed.
- **Columns** (the default): repositories, packages and versions side by side, then the version filling the rest. The table views above are what "List" in the header shows.
- **Version panel** (the last column, or on the right beside the list): for Docker "By tag" or "By digest", the command, "Copy pull command" or "Copy install command", and the details with the full digest. Arrows move to the next version while the panel is open.

Below each list: how many, and when it was read. "This tool only reads."

### Commands

| Format | Command |
|---|---|
| Docker | `docker pull HOST/repository/image:tag`, or `@sha256:…` |
| npm | `npm install @scope/name@version --@scope:registry=https://LOCATION-npm.pkg.dev/PROJECT/REPO/`, or `--registry=` for a name without a scope |
| Python | `pip install --index-url https://LOCATION-python.pkg.dev/PROJECT/REPO/simple/ name==version` |
| Go | `GOPROXY=https://LOCATION-go.pkg.dev/PROJECT/REPO GONOSUMDB=name go get name@version` |
| Others | no command is guessed: the full resource name of the version is copied |

### Two layouts considered

**A. Three pages, one table each, and a panel for one version (chosen).** Full width for long image names, and the same shape as Storage and IAM.

```
Project / Repositories / services / checkout-api
[Find a tag or digest]                                  [Refresh]
TAGS                    DIGEST          SIZE     PUSHED      | v2.41.0
latest  v2.41.0         9f2c41aa7b0e    88.4 MB  12 min      | (By tag)(By digest)
v2.40.3                 1b7de0c49a2f    88.1 MB  Yesterday   | docker pull …
                                                             | [Copy pull command]
214 versions, newest first · Read 20 seconds ago
```

**B. A tree on the left, versions on the right.** Fewer steps between images, but the tree takes the width that tags and names need, and no other tool here works that way.

## Every state

| State | What is shown |
|---|---|
| Loading | Grey bars, with a button to stop |
| No repositories | What the service is for, and "Copy the command that creates one" |
| No permission | The role to ask for, "Copy request for an admin", and Google's permission name |
| API switched off | The usual page with the button that turns it on |
| One location failed | The repositories of the others, and a bar that names the location and offers to try again. Never an empty list without a word |
| Image sizes could not be read | The packages, a bar that says so, and the two columns empty |
| Very many images | Counts and sizes say "at least" |
| Refresh failed | Old rows stay, with a bar that says how old they are |
| Nothing matches the search | Says so, and that any part of a name, tag or digest finds it |
| A repository or package that is gone | Says so, with a button back to the list |

## Keyboard

`↑` `↓` move, `Enter` opens, `Esc` closes the panel, clears the search, then goes one level up. `⌘F` find, `⌘R` read again, `⌘E` export the list.

## What a mistake would cost

Little: the tool only reads. The one risk is a wrong command, such as a tag that has since moved to another build. That is why the panel offers "By digest" and shows the full digest.

## Left out, and why

- Delete, tag and upload: the approved choice is that this tool only reads.
- Vulnerability scan results: another API and another kind of page.
- Creating repositories and editing cleanup rules: rare, and the console does it.

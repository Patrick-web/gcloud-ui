# Cloud Storage

## The jobs, ranked

1. **Find a file and look at it.** Go to a folder, or type the start of a name, and read what is in the file without downloading it first. Dozens of times a day.
2. **Get files in and out.** Download a file or a whole folder, upload what a build made, and see how far it is.
3. **Tidy up safely.** Copy, move, rename and delete, one file or thousands, knowing how many before it happens, and get back what was deleted by mistake.
4. **Give someone a file.** A link that works for an hour, or the `gs://` address for a script.
5. **Answer "why does it behave like that?"** Content type, caching, versions, who has access, what the lifecycle rules delete.

## What the web console does today, and where it wastes time

- A folder is a page load of 3 to 6 seconds, shows 50 rows, and loses its place on the way back.
- A name can only be searched from its start, inside one folder. There is no search below a folder.
- Looking at a JSON or a log file means opening its page, then "Authenticated URL", then a new browser tab.
- A folder cannot be downloaded: the console shows a gsutil command instead.
- Deleting a folder asks for the word "DELETE" and says neither how many files nor whether they can come back.
- Metadata is edited in a window that does not say what changed.

## Screens and how you move between them

A page with all buckets, and a page for one bucket. The path at the top leads from one to the other.

- **Buckets:** a table over the full width with name, location, class and the day it was made. A search field stands above it. A bucket that everybody can read carries the word "Public".
- **Bucket**, with three pages. The bucket's name in the path opens a list to switch to another (Cmd+O).
  - *Files*: a line with where you are (each folder can be clicked), Back and Forward, a search box, and the table of folders and files. One line below it says how many are loaded.
  - *Settings*: location, class, versioning, soft delete, lifecycle rules in words, labels, CORS, retention.
  - *Access*: who has which role, with public access marked.
- **Details** (right of the files, Space or Enter on a file): *Preview*, *Details* (metadata and editing) and *Versions*. Up and Down go to the next file while it is open. Preview can fill the window.
- **Transfers** (a strip at the bottom, only when there is something in it): every upload, download, copy, move and delete with its progress, Cancel, and what failed. After a delete it says until when the files are kept, with Restore.

### Two layouts considered

**A. One folder over the full width, details beside it (chosen).**

```
┌ Files  Settings  Access │ ‹ › invoices-eu / 2024 / 05 [Search]  Upload ┐
├────────────────────────────────────────────┬────────────────────────────┤
│   Name                    Size    Changed  │ invoice-0001.pdf   ˄ ˅ ⤢ × │
│   ▸ drafts                                 │ Preview  Details  Versions │
│ ☑ invoice-0001.pdf        84 KB   2 h ago  │ ┌────────────────────────┐ │
│ ☑ invoice-0002.pdf        91 KB   2 h ago  │ │                        │ │
│ 2 folders, 1,000 files loaded              │ └────────────────────────┘ │
├────────────────────────────────────────────┴────────────────────────────┤
│ ↓ Download 214 files   61%   1.2 of 2.0 GB                       Cancel │
└─────────────────────────────────────────────────────────────────────────┘
```

**B. Columns, as in the Finder.** Each folder opens a column to the right. It shows the way you came, but buckets have deep paths with long names (`year=2024/month=05/day=31/hour=07/`): four columns fill the window with cut names and there is no room for size and date, which are what you sort by. The preview would come last, at the far right.

A was chosen at first, and it is now the List view. A column with all buckets was tried first. It took a fifth of the window for something one chooses once. At 1000 pixels the details lie over the files instead of beside them.

With files selected, the toolbar shows how many, and what can be done with them. A tick box shows on hover, in the place of the icon. The bars stand above files and details together, so nothing moves when the details open. In a window that is less wide they take two lines: the pages and the way first, then the search and the actions.

### Columns, the second view (added 2026-12-29)

The user asked for columns after using the list, so both are there: a two-icon switch (columns, list) in the toolbar, named on hover, and in Cmd+K, remembered per project. Columns are the default. This replaces the rejection of B above; its costs are answered like this:

- Sizes, dates, sorting and search are in List. A search or "Deleted" shows the list by itself, and going to Columns drops a sort.
- A column shows the way here, the folder, and what is in the one folder under the cursor. A file opens the details and preview on the right.
- Long names are cut in the middle, so names that differ only at the end or far inside stay apart. The whole name is on hover and is what is read out. Columns are widened by their right edge.
- A folder made by a leading slash has no name and is shown as `/`.

| Key in Columns | What it does |
|---|---|
| Up, Down | Move in the column |
| Right, Left | Into the folder, back out |
| Shift+Up, Shift+Down, Shift-click | Select a range |
| Cmd-click | Add or take one |
| Space | Show or hide the details |

A column beside the current one shows the first page only, with a "Load more" row that goes to that folder.

## Finding files

- The search box finds names in this folder that **start with** the text: Cloud Storage does that at once, however many files there are.
- **In subfolders too** looks for the text anywhere in the name, below this folder. Cloud Storage goes through all names for it, so it counts what it found and can be stopped. Upper and lower case count, and the screen says so.
- `gs://bucket/path` or a Cloud Storage web address pasted into the box, or into Cmd+K, goes there.

## Rules for the table

- Folders first, then files. Names come in the order of Cloud Storage, 1,000 at a time, and the next ones load while scrolling.
- Sorting by size or date needs every name. It loads the rest first (up to 100,000), says so, and can be stopped; then it sorts what is there and says that it is not everything.
- Several rows can be chosen with Cmd and Shift, as in the Finder.

## Rules for changing things

| Action | What happens first |
|---|---|
| Upload | Shows the files, their size and where they go. A name that exists already is never replaced silently: the rest goes on, and the strip then asks what to do with those names |
| Copy, move, rename | Shows from, to and how many. The same rule for existing names. A move removes the old file only after the copy is complete, and only the version that was copied |
| Delete | Counts what is inside, with the size, and says whether it can come back: "Old versions stay", "Can be restored for 7 days", or "This cannot be undone". Only what was counted is deleted. In production the name has to be typed |
| Edit metadata or settings | Shows old and new values side by side. If someone changed it meanwhile, nothing is saved and it says so |
| Restore | Shows which version comes back, and that the current one stays as an older version, or is replaced |
| Restore, right after a delete | Asks nothing: exactly the files of that delete come back. A name that exists again is left alone, and the strip asks what to do with it. Offered in the strip, and in the message when another screen is open, but never for something gone for good |

All of these need editing to be switched on. Looking, downloading and making a link do not.

## Links

A signed link lets anybody with it read one file until it runs out. Google signs it with a service account that you choose; the app never sees a key. It needs the permission `iam.serviceAccounts.signBlob` on that account. The link is shown, copied, and not kept or logged.

## Preview

| Kind | How |
|---|---|
| Images (PNG, JPEG, GIF, WebP, SVG, BMP, TIFF, HEIC, AVIF) | Fitted into the space, up to 30 MB. macOS unpacks HEIC and AVIF, and turns a photo the way it was taken |
| Text, JSON, CSV, logs, code | The first 256 KB, with "Load more". JSON is indented. Text that is packed with gzip is unpacked. Code has colours, chosen by the end of its name: the list is `language()` in `preview/state.rs`. XML, INI, Terraform, Dockerfiles and logs stay plain, because the toolkit has no colours for them |
| PDF | Page by page, up to 50 MB |
| Audio, video | Plays in place, after loading up to 200 MB |
| Anything else | Says what it is, with Download and "Open with another app" |

The kind comes from the content type, or from the name when the type says nothing (`application/octet-stream`). Files for playing are kept in a private temporary folder and removed when the app closes.

## States

| State | What you see |
|---|---|
| No buckets | That the project has none, and the link that creates one in the console |
| Buckets or folder failed | The error in that place, with Try again. The rest keeps working |
| Empty folder, search without a result | Two different messages; the second offers "Clear the search" |
| The next page failed | What is loaded stays, with a line at the end of it to try again |
| Refresh failed | Old rows stay, with a bar |
| Very large folder | Counts while it loads. The table draws only what is in view |
| File is gone | "This no longer exists", and the folder can be loaded again |
| Transfer partly failed | How many worked, how many did not and why, with "Try these again" |
| Connection lost during a transfer | It goes on where it stopped, up to five times, then waits for you |

## Shortcuts

| Keys | Does |
|---|---|
| Enter | Open the folder, or the details of the file |
| Space | Show or hide the details |
| Cmd+Up, Backspace | The folder above |
| Cmd+[ , Cmd+] | Back, forward |
| Cmd+F | Search this folder |
| Cmd+Shift+F | Search in subfolders too |
| Cmd+D | Download |
| Cmd+U | Upload |
| Cmd+Shift+C | Copy the `gs://` address |
| Cmd+Backspace | Delete |
| Cmd+Y | Preview in the whole window |
| Cmd+O | Switch to another bucket |
| Cmd+1, Cmd+2 | Spanner, Cloud Storage |

## What can go wrong, and what it costs

| Risk | Cost | Answer |
|---|---|---|
| A folder is deleted that holds more than expected | Data loss | Counted first, the name of the folder typed in production, and only what was counted goes |
| An upload or a copy replaces a file | Data loss | Every write says "only if it does not exist". Replacing is a choice of its own: in a bucket it asks first, says whether the old file can come back, and in production wants the name typed when it cannot. Editing has to be on for it, also when it was switched off after the upload |
| A move is interrupted | Files missing or double | Each file is copied, checked, then removed. Never the other way round |
| A damaged download is used | Wrong data | The checksum is compared; the file gets its name only after that |
| A link is shared for too long | Data leak | One hour is the default, the end is shown as a date |
| A public bucket is not noticed | Data leak | A mark in the list of buckets without opening them, beside the bucket's name, and in Access. The list looks up who has access only for the buckets on screen that allow public access at all |
| Two people edit the same metadata | A lost change | Saved only if nothing changed since it was read |

## Left out, and why

- **Creating and deleting buckets.** Rare, and the choices (location, encryption) belong to a review. The console link is there.
- **Editing who has access.** The IAM tool shows access for the project; changing it belongs to infrastructure code.
- **Notifications, retention locks and object holds.** Shown where they explain a refusal, not edited: a lock cannot be undone.
- **Sync of folders.** That is what `gcloud storage rsync` is for.

## Where the API facts come from

Field names and paths were read from Google's own Go client (`google.golang.org/api/storage/v1`, `iamcredentials/v1`) and the signing steps from `cloud.google.com/go/storage`. The documentation site could not be opened in this run. What only real Google Cloud can show is in `docs/VERIFY_WITH_REAL_GCP.md`.

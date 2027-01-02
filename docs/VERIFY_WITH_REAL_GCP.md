# To verify with a real Google Cloud login

This app was built without a login, against a stand-in server. These checks only read. Each takes about a minute.

## Foundation

1. **Sign-in is picked up.** Run `gcloud auth list` in a terminal, then start the app. The status bar shows the same account.
2. **Projects are listed.** Press Cmd+P. The list matches `gcloud projects list`.
3. **A missing permission is named.** Open a project where you have no Spanner access. The message names the permission and the project.
4. **An API that is off is named.** Open a project without Spanner. The message offers "Enable in the console". Do not press it unless you want that.

## Spanner

Use a project that is **not** marked as production, and leave it Read-only: then the app refuses every change by itself.

1. **Tables are complete.** Open a database. The number beside Tables matches the console, and a table with a foreign key or a check shows it under Schema.
2. **Rows and types.** Open a table with a NUMERIC, TIMESTAMP, JSON or ARRAY column, and compare one row with the console. If you have an INTERVAL column, look at that too: its form is not documented.
3. **Protobuf columns.** Open a table with one. The cell shows fields, not a row of letters.
4. **A long answer.** Run `SELECT * FROM <a table with more than 10,000 rows>`. Rows appear before the query is done, and Stop ends it.
5. **A query plan.** Use "Show the plan" on a SELECT with a join. The steps, and after "Run and measure" the times, match the console. The form of the measured numbers is not documented.
6. **Backups and operations.** Open Backups on an instance that has some. State, size and expiry match the console. Operations lists the same work.
7. **An hour without use.** Leave a query tab open for more than an hour, then run it again. It works without a message: Spanner forgets the connection after an hour.
8. **An SQL mistake.** Run `SELECT Nmae` in a query tab. The message names `Nmae`, and the wrong word is marked in the text. Google's emulator leaves the message out, so this was only tested against the stand-in.

Only with a change, so not read-only. Do these in a test database when it suits you: the plan of an UPDATE before it runs, a commit, a partitioned run, a new index with its progress, a backup and its restore.

## Cloud Storage

Use a project that is **not** marked as production, and leave it Read-only.

1. **Buckets and folders.** Open Cloud Storage. The buckets match the console. Open a folder with more than 1,000 files and scroll to its end.
2. **Search below a folder.** Press Cmd+Shift+F and type a part of a name that lies deeper. It is found with its folder.
3. **Deleted files.** Press "Deleted" in a bucket with versioning or soft delete. The files that were deleted appear with the date.
4. **Previews.** Look at a picture, a PDF, a CSV and a film. Text that is stored compressed is readable.
5. **A large download.** Download something over 100 MB and press Cancel half way. Nothing is left in Downloads.
6. **A link.** Make a link for a file, and open it in a private browser window. This needs a service account that may sign (`iam.serviceAccounts.signBlob`); without it the message names the permission.
7. **Settings and access.** Compare both pages of one bucket with the console, above all lifecycle rules and who is public.
8. **A bucket that charges the reader,** if you have one. It opens, and says who pays.

Only with a change, so not read-only. Do these in a test bucket when it suits you: an upload and stopping it half way, copying a file of several GB to another place, editing metadata, restoring an older version and a deleted file, turning versioning on, adding a lifecycle rule and removing it.

## IAM

Everything here only reads. These points come from Google's documents and could not be tried against the real thing.

1. **Access of all levels.** Compare "Access" of one project with the console, with "Include inherited" there. Roles of the organisation and of each folder appear with the name of their level.
2. **A level you may not read.** Without `resourcemanager.organizations.getIamPolicy` a bar says that the organisation is missing. The list never looks complete.
3. **Conditions.** A role with a condition shows its real name, not one with `_withcond_` in it.
4. **Last use.** The last use of a few service accounts and keys agrees with the console. The app asks at the place `global`, which the documents don't confirm. Keys that are off have no last use there.
5. **Changes.** Give and take away a harmless role in a test project; both appear within a few minutes. Google doesn't say under which names newer versions log this, so the app looks for every name that contains `SetIamPolicy`. If a change is missing, this is the first place to look.
6. **Roles named for an admin.** "Security Reviewer" (`roles/iam.securityReviewer`) is offered for missing `getIamPolicy` and `iam.` permissions, and "Logs Viewer" (`roles/logging.viewer`) for `logging.logEntries.list`. Check that each role holds them.

## Artifact Registry

Everything here only reads. These points come from Google's documents and could not be tried against the real thing.

1. **All repositories show.** The list matches `gcloud artifacts repositories list` for a project with repositories in more than one location.
2. **Docker counts and sizes.** Open a Docker repository. Versions and size per image match `gcloud artifacts docker images list <repository> --include-tags`. The size counts shared layers once for each image, so it can be larger than the repository's size.
3. **Versions of an image** show their tags and size. An image with a slash in its name (`team/tool`) opens.
4. **Pull command.** Copy one by tag and one by digest, and run both.
5. **Install command.** For an npm package (with and without a scope), a Python package and a Go module, run the copied command. It must take the package from your repository.
6. **No permission.** With an account that lacks `artifactregistry.repositories.list`, the page names the role to ask for.

## Cloud Scheduler and Cloud Tasks

1. **Jobs of every location.** The list matches `gcloud scheduler jobs list` for each location that has jobs.
2. **Last run.** A job that failed shows the status that its log shows, and "Earlier runs in Logs" finds its runs.
3. **Queue numbers.** Waiting and oldest task are filled in (they come from the v2beta3 API).
4. **Task body.** With `cloudtasks.tasks.fullView` the body shows; without it the panel names the permission.

## Secret Manager

Use one throwaway secret that holds a made-up value. Never test with a real secret. Delete it in the console afterwards.

1. **The list.** Names, locations and labels match `gcloud secrets list`. Regional secrets are not expected to show.
2. **Reveal and copy.** The value matches what you put in, and it passes the checksum (no "damaged" message).
3. **Stale etag.** Disable a version in the app after changing it in the console without reading again. The app must say it changed in the meantime and ask again. The stand-in assumes Google answers 400 `FAILED_PRECONDITION` and names the etag.
4. **Delayed destroy.** On a secret with a destroy delay, Destroy switches the version off and shows the date. Enable cancels it.
5. **Access.** The list matches the secret's own policy plus the project's. Check whether Google's answer for the secret already includes the project's grants.
6. **No permission to read a value.** With Secret Manager Viewer only, Reveal names the missing permission.

## Cloud Run

- The shapes of services, revisions, jobs, executions and tasks of the Run API v2 were written from knowledge, not checked against Google.
- The graphs assume the metrics `run.googleapis.com/request_count`, `request_latencies` and `container/instance_count`, with these aligners and labels.
- `invokerIamDisabled` is taken to mean that anybody who can reach the service can call it.
- Listing jobs and services with `locations/-`, and what is said when one region does not answer.
- The logs filters for a service, a revision, a job and one run find the lines that are meant.

## Pub/Sub

Only on a throwaway topic: looking at messages counts as a delivery, and replay removes messages.

- The names of the dead-letter attributes, and that none names the first topic.
- The backlog metrics when grouped by `resource.labels.subscription_id`.
- What `modifyAckDeadline` with 0 answers with exactly-once delivery, and with an id that has expired.
- A push, BigQuery or Cloud Storage subscription is told apart by its configuration.
- **Peek.** Publish three made-up messages to the throwaway topic and peek at its pull subscription: they show, and all three come again at once on the next peek. With a dead-letter rule, the delivery count goes up by one for each peek.
- **A stopped peek.** Press Stop while receiving: the messages are not hidden from the next peek.
- **Publish.** Data, attributes and ordering key arrive as typed, and the ID shown is the one the reader gets. An ordering key works without a regional endpoint, or the error says what to do.
- **Send again.** Give the throwaway subscription a dead-letter topic with five attempts, let the messages move, then send one back. It arrives on the first topic without the dead-letter attributes and is gone from the dead-letter subscription.

## BigQuery

Use a project that is not production. A query on a public dataset's small table costs the 10 MB minimum.

1. **Estimate and bill.** Type a query: the estimate shows. Run it: the billed bytes are at most that, rounded up to the MB with at least 10 MB per table.
2. **A dry run above the limit.** The app sends the largest possible limit with a dry run. The estimate must still show for a query bigger than the limit setting.
3. **Preview.** Open a large table: rows show, and no new job appears in the history. A view offers no preview.
4. **Nested rows.** Preview a table with nested and repeated columns, a TIMESTAMP, a NUMERIC and a NULL record, and compare a row with the console.
5. **Stop.** Stop a long query: the job history shows it as cancelled. In a region outside `us` and `eu` too.
6. **The same job twice.** Needs a broken connection after Run: the job is found again and the history shows one job. The stand-in answers 409 for a known job id.
7. **History without rights to all jobs.** With only BigQuery Job User, the history shows your own jobs and says so.
8. **Refusals.** Without `bigquery.tables.getData` or `bigquery.jobs.create`, the message names the permission.
9. **Export.** Export a result with more rows than one page to CSV and JSON: every row is there, and the job history shows no second query.
10. **Cancel from the history.** Cancel a running job started elsewhere, by you and by another person: the console shows it cancelled, and without the right to cancel it the message says why.

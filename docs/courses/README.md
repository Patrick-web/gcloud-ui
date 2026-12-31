# Course material

Lessons as writing, in reading order. Level 1: what it is. Level 2: use it. Level 3: when it goes wrong.

## Google Cloud from zero

1. [What is “the cloud”?](start/what-is-the-cloud.md)
2. [What is a project?](start/what-is-a-project.md)
3. [Where does it run?](start/regions-and-zones.md)
4. [Who pays, and for what?](start/who-pays.md)

## IAM: who can do what

### Level 1

1. [What is IAM, and why does it exist?](iam/what-is-iam.md)
2. [Logging in, or being allowed?](iam/logging-in-or-being-allowed.md)
3. [Sam can’t open a file](iam/sam-cannot-open-a-file.md)
4. [Who can be given access?](iam/who-can-be-given-access.md)
5. [Fix it: the new starter](iam/fix-it-the-new-starter.md)

### Level 2

1. [How do I pick the smallest role?](iam/roles-and-permissions.md)
2. [How does access flow down?](iam/how-access-flows-down.md)
3. [What is a service account?](iam/what-is-a-service-account.md)
4. [How do I take access away?](iam/taking-access-away.md)
5. [Fix it: “permission denied”](iam/fix-it-permission-denied.md)

### Level 3

1. [What happens when a key leaks?](iam/keys-that-leak.md)
2. [Rules that say no, and access that ends](iam/rules-that-say-no.md)
3. [Who did that?](iam/who-did-that.md)
4. [Fix it: somebody has too much access](iam/fix-it-too-much-access.md)

## Cloud Storage

### Level 1

1. [What is a bucket, and what is an object?](storage/what-is-a-bucket.md)
2. [Names, and folders that are not really folders](storage/names-and-folders.md)
3. [Who can see my files?](storage/who-can-see-my-files.md)
4. [Fix it: share one file](storage/fix-it-share-one-file.md)

### Level 2

1. [What is a public bucket?](storage/what-is-a-public-bucket.md)
2. [A link that works for one hour](storage/a-link-that-stops-working.md)
3. [Cheap to keep, costly to fetch](storage/storage-classes.md)
4. [Fix it: the bill went up](storage/fix-it-the-bill-went-up.md)

### Level 3

1. [Encryption: who holds the key?](storage/encryption.md)
2. [Getting a deleted file back](storage/getting-a-deleted-file-back.md)
3. [Rules that tidy up by themselves](storage/rules-that-tidy-up.md)
4. [Fix it: an invoice has vanished](storage/fix-it-a-vanished-invoice.md)

## Spanner

### Level 1

1. [What is a database?](spanner/what-is-a-database.md)
2. [What is Spanner?](spanner/what-is-spanner.md)
3. [Rows, columns and keys](spanner/rows-keys-and-tables.md)
4. [Asking a question in SQL](spanner/asking-a-question-in-sql.md)
5. [Fix it: find Sam’s order](spanner/fix-it-find-sams-order.md)

### Level 2

1. [Changing data safely](spanner/changing-data-safely.md)
2. [Tables that belong together](spanner/tables-that-belong-together.md)
3. [What is an index for?](spanner/what-an-index-is-for.md)
4. [Fix it: the slow page](spanner/fix-it-the-slow-page.md)

### Level 3

1. [Keys that crowd one machine](spanner/keys-that-crowd-one-machine.md)
2. [Copies, zones and regions](spanner/copies-zones-and-regions.md)
3. [Backups, and going back in time](spanner/backups-and-going-back.md)
4. [What it costs, and when to choose something else](spanner/what-it-costs.md)
5. [Fix it: somebody deleted the orders](spanner/fix-it-deleted-orders.md)

## Logs

### Level 1

1. [What is a log?](logs/what-is-a-log.md)
2. [What a log line says](logs/what-a-log-line-says.md)
3. [Filter down to the problem](logs/filter-down-to-the-problem.md)
4. [Fix it: the failed order](logs/fix-it-the-failed-order.md)

### Level 2

1. [How do I search precisely?](logs/searching-precisely.md)
2. [Being told when something breaks](logs/being-told-when-it-breaks.md)
3. [Where are logs kept, and for how long?](logs/how-long-logs-are-kept.md)
4. [Fix it: the shop failed and nobody knew](logs/fix-it-the-quiet-night.md)

### Level 3

1. [What do logs cost?](logs/what-logs-cost.md)
2. [What must never be logged?](logs/keep-private-things-out.md)
3. [Fix it: the bill from one loud program](logs/fix-it-the-loud-program.md)

## BigQuery

### Level 1

1. [What is BigQuery?](bigquery/what-is-bigquery.md)
2. [Datasets and tables](bigquery/datasets-and-tables.md)
3. [Your first question in BigQuery](bigquery/your-first-question.md)
4. [Fix it: the number looks wrong](bigquery/fix-it-the-wrong-number.md)

### Level 2

1. [What does a question cost?](bigquery/what-a-query-costs.md)
2. [Reading less: partitions and clusters](bigquery/reading-less-with-partitions.md)
3. [How does data get in?](bigquery/getting-data-in.md)
4. [Fix it: the expensive question](bigquery/fix-it-the-expensive-query.md)

### Level 3

1. [Who can read the data?](bigquery/who-can-read-the-data.md)
2. [Getting data back](bigquery/getting-data-back.md)
3. [Keeping the bill in hand](bigquery/keeping-the-bill-in-hand.md)
4. [Fix it: the table was overwritten](bigquery/fix-it-the-table-overwritten.md)

## Registry

### Level 1

1. [What is a registry?](registry/what-is-a-registry.md)
2. [Tags and digests](registry/names-tags-and-digests.md)
3. [Fix it: which version is running?](registry/fix-it-which-version-is-running.md)

### Level 2

1. [Who can add and take images?](registry/who-can-push-and-pull.md)
2. [Clearing out old images](registry/clearing-out-old-images.md)

### Level 3

1. [Known holes in your image](registry/known-holes.md)
2. [Fix it: the release broke the shop](registry/fix-it-going-back.md)

## Scheduler and Tasks

### Level 1

1. [Doing something every night](scheduler/what-is-a-scheduled-job.md)
2. [Reading a schedule](scheduler/reading-a-schedule.md)
3. [Fix it: the report is wrong by an hour](scheduler/fix-it-the-report-came-early.md)

### Level 2

1. [Doing something later](scheduler/doing-something-later.md)
2. [Trying again after a failure](scheduler/trying-again.md)
3. [Fix it: receipts are not arriving](scheduler/fix-it-the-stuck-queue.md)

### Level 3

1. [It may run twice](scheduler/it-may-run-twice.md)
2. [Who may ring the bell?](scheduler/who-may-call.md)
3. [Fix it: charged twice](scheduler/fix-it-charged-twice.md)

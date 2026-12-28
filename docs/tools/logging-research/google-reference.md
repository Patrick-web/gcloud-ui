# Google Cloud Logging: primary reference facts for a desktop logs explorer

## TL;DR

- This is a fact sheet taken from Google's own reference pages on 2026-12-28, for building a desktop log viewer that feels familiar to people who use Google's Logs Explorer.
- The biggest trap: Google can answer "no entries" while still saying "keep looking". A viewer that stops there shows a false "nothing here".
- Google gives no public way to get the bar chart of counts over time or the counts in the side list; a viewer has to work these out itself or leave them out.
- Reading is slow by quota (60 requests a minute) and live following is capped (10 at a time, 6,000 entries a minute each), so the design must be careful with requests.
- Nothing for you to do. Things that could not be confirmed from Google's pages are marked UNCONFIRMED.

## Sources (short names used below)

All fetched 2026-12-28. `docs.cloud.google.com/...md` is the Markdown form of the same page as `cloud.google.com/...`.

| Short | URL |
|---|---|
| [LIST] | https://docs.cloud.google.com/logging/docs/reference/v2/rest/v2/entries/list |
| [TAIL] | https://docs.cloud.google.com/logging/docs/reference/v2/rest/v2/entries/tail |
| [ENTRY] | https://docs.cloud.google.com/logging/docs/reference/v2/rest/v2/LogEntry |
| [PROTO-ENTRY] | https://github.com/googleapis/googleapis/blob/master/google/logging/v2/log_entry.proto |
| [PROTO-LOGGING] | https://github.com/googleapis/googleapis/blob/master/google/logging/v2/logging.proto |
| [PROTO-SEV] | https://github.com/googleapis/googleapis/blob/master/google/logging/type/log_severity.proto |
| [PROTO-HTTP] | https://github.com/googleapis/googleapis/blob/master/google/logging/type/http_request.proto |
| [PROTO-AUDIT] | https://github.com/googleapis/googleapis/blob/master/google/cloud/audit/audit_log.proto |
| [DISC] | https://logging.googleapis.com/$discovery/rest?version=v2 |
| [RPC] | https://docs.cloud.google.com/logging/docs/reference/v2/rpc/google.logging.v2 |
| [QUOTAS] | https://docs.cloud.google.com/logging/quotas |
| [LQL] | https://docs.cloud.google.com/logging/docs/view/logging-query-language |
| [QLIB] | https://docs.cloud.google.com/logging/docs/view/query-library |
| [EXPLORER] | https://docs.cloud.google.com/logging/docs/view/logs-explorer-interface |
| [BUILD] | https://docs.cloud.google.com/logging/docs/view/building-queries |
| [STREAM] | https://docs.cloud.google.com/logging/docs/view/streaming-live-tailing |
| [APITIPS] | https://docs.cloud.google.com/logging/docs/reference/api-overview |
| [RESLIST] | https://docs.cloud.google.com/logging/docs/api/v2/resource-list |
| [VIEWS] | https://docs.cloud.google.com/logging/docs/logs-views |
| [STORE] | https://docs.cloud.google.com/logging/docs/store-log-entries |
| [SCOPES] | https://docs.cloud.google.com/logging/docs/log-scope/create-and-manage |
| [AUDIT] | https://docs.cloud.google.com/logging/docs/audit |
| [TRACE] | https://docs.cloud.google.com/trace/docs/trace-log-integration |
| [CORR] | https://docs.cloud.google.com/logging/docs/view/correlate-logs |
| [ANALYTICS] | https://docs.cloud.google.com/logging/docs/log-analytics |
| [AIP160] | https://google.aip.dev/160 and https://google.aip.dev/assets/misc/ebnf-filtering.txt |

Pages that returned 404 in every form tried: `logging/docs/reference/tail`, `logging/docs/view/download-logs`, `logging/docs/view/summarize-logs`, `logging/docs/reference/v2/rest/v2/LogSeverity` (severity is inside [ENTRY]).

Naming note: Google's pages now call Log Analytics "Observability Analytics" ([EXPLORER], [ANALYTICS]). The API schema still says "Log Analytics" (`OpsAnalyticsQuery`, [DISC]).

## 1. LogEntry

### 1.1 Fields ([ENTRY] for JSON names and types; [PROTO-ENTRY] for meaning)

| # | JSON field | Type | Meaning |
|---|---|---|---|
| 1 | `logName` | string, required | `projects/[PROJECT_ID]/logs/[LOG_ID]`, also `organizations/…`, `billingAccounts/…`, `folders/…`. `[LOG_ID]` is URL-encoded inside `logName` (example `…/logs/cloudresourcemanager.googleapis.com%2Factivity`), under 512 characters, only letters, digits, `/`, `_`, `-`, `.`. A project number given on write is returned as the project ID. A leading `/` is removed on ingest, and "filtering for a log name with a leading slash will never return any results". |
| 2 | `resource` | MonitoredResource, required | What produced the entry: `{ "type": string, "labels": { string: string } }`. |
| 3 | `timestamp` | Timestamp (RFC 3339 string), optional | When the event happened. Nanosecond accuracy, "trailing zeros in the fractional seconds might be omitted when the timestamp is displayed". If omitted on write, Logging sets the current time. Must be within the retention period in the past and at most 24 hours in the future, else not ingested. |
| 4 | `receiveTimestamp` | Timestamp, output only | When Logging received the entry. |
| 5 | `severity` | enum LogSeverity, optional | Default `DEFAULT`. |
| 6 | `insertId` | string, optional | Unique id. Same project + same `timestamp` + same `insertId` are duplicates "which are removed in a single query result". Assigned by Logging if omitted. "In queries, the `insert_id` is also used to order log entries that have the same `log_name` and `timestamp` values." |
| 7 | `httpRequest` | HttpRequest, optional | See 1.3. |
| 8 | `labels` | map string→string, optional | User or system labels (system form `compute.googleapis.com/resource_name`). Keys over 512 B and values over 64 KB are truncated, shown by an ellipsis. Max 64 labels ([QUOTAS]). |
| 9 | `metadata` | MonitoredResourceMetadata, output only | `systemLabels` (Struct: strings, booleans or lists of strings, e.g. `machine_image`, `vpc`, `subnet_id`, `security_group`, `name`), `userLabels` (map string→string). Present in [ENTRY] and in the field list of [LQL]; not in the current [PROTO-ENTRY]. |
| 10 | `operation` | LogEntryOperation, optional | `id` (string; same id = same operation), `producer` (string; `id`+`producer` globally unique), `first` (bool), `last` (bool). |
| 11 | `trace` | string, optional | REST resource name of the trace, `projects/my-tracing-project/traces/12345`. See section 9 for the two accepted formats. |
| 12 | `spanId` | string, optional | 16-character hex of an 8-byte id, not zero. Examples `000000000000004a`, `7a2190356c3fc94b`. |
| 13 | `traceSampled` | bool, optional | True = the trace was sampled for storage. False = not sampled or unknown. "A non-sampled `trace` value is still useful as a request correlation identifier." |
| 14 | `sourceLocation` | LogEntrySourceLocation, optional | `file` (string), `line` (int64, sent as JSON **string**; 1-based, 0 = none), `function` (string, e.g. `qual.if.ied.Class.method`, `dir/package.func`). |
| 15 | `split` | LogSplit, optional | Entry is one part of an oversized entry: `uid` (string, same for all parts), `index` (int, 0…n-1), `totalSplits` (int). |
| 16 | `errorGroups[]` | LogErrorGroup, output only | `id` (string, e.g. `COShysOX0r_51QE`), set by Error Reporting. Only in Cloud Logging storage; not usable in sink filters, log-based metrics or alerts, and left out of exports. Queryable as `errorGroups.id = "ID"`. In [ENTRY] only, not in [PROTO-ENTRY]. |
| 17 | `apphub` | AppHub, output only | App Hub metadata. "May be empty if there is no associated AppHub application or multiple associated applications (such as for VPC flow logs)". |
| 18 | `apphubDestination` | AppHub, output only | Only for "edge"-like data (VPC flow logs) with a destination. |
| 19 | `apphubSource` | AppHub, output only | Same, for the source. |
| 20 | `otel` | Struct, optional | OpenTelemetry Resource, Instrumentation Scope and Entities attributes, and other OTLP fields with no LogEntry counterpart. |
| 21 | `protoPayload` | Any (object with `@type`) | Payload kind 1. Supported types: `type.googleapis.com/google.cloud.audit.AuditLog`, `type.googleapis.com/google.appengine.logging.v1.RequestLog`. User-defined types are not supported. |
| 22 | `textPayload` | string | Payload kind 2, UTF-8 text. |
| 23 | `jsonPayload` | Struct (JSON object) | Payload kind 3. |

- The three payloads are a `oneof`: exactly one of 21–23 is set ([PROTO-ENTRY]).
- AppHub ([ENTRY]): `application` { `container` (e.g. `projects/management_project`), `location` (e.g. `us-east1`), `id` }, then at most one of `service` { `id`, `environmentType` (e.g. `DEV`), `criticalityType` (e.g. `CRITICAL`) } or `workload` { same three }.
- int64 fields arrive as JSON strings: `httpRequest.requestSize`, `responseSize`, `cacheFillBytes`, `sourceLocation.line` ([ENTRY] shows type `string`).
- The proto in GitHub is behind the REST page: it lacks `errorGroups`, `apphub*`, `otel`, `metadata`. Build the model from [ENTRY] or [DISC].

### 1.2 Severity ([PROTO-SEV], [ENTRY])

| Name | Number | Meaning ([ENTRY]) |
|---|---|---|
| `DEFAULT` | 0 | The log entry has no assigned severity level. |
| `DEBUG` | 100 | Debug or trace information. |
| `INFO` | 200 | Routine information, such as ongoing status or performance. |
| `NOTICE` | 300 | Normal but significant events, such as start up, shut down, or a configuration change. |
| `WARNING` | 400 | Warning events might cause problems. |
| `ERROR` | 500 | Error events are likely to cause problems. |
| `CRITICAL` | 600 | Critical events cause more severe problems or outages. |
| `ALERT` | 700 | A person must take an action immediately. |
| `EMERGENCY` | 800 | One or more systems are unusable. |


### 1.3 HttpRequest ([ENTRY], [PROTO-HTTP])

| Field | Type | Meaning |
|---|---|---|
| `requestMethod` | string | `"GET"`, `"HEAD"`, `"PUT"`, `"POST"`. |
| `requestUrl` | string | Scheme, host, path and query. `"http://example.com/some/info?color=red"`. |
| `requestSize` | int64 as string | Bytes of the request, headers and body. |
| `status` | integer | Response code, e.g. 200, 404. |
| `responseSize` | int64 as string | Bytes of the response, headers and body. |
| `userAgent` | string | |
| `remoteIp` | string | Client IP, IPv4 or IPv6, **can include a port**: `"192.168.1.1"`, `"10.0.0.1:80"`, `"FE80::0202:B3FF:FE1E:8329"`. |
| `serverIp` | string | Origin server IP, same forms. |
| `referer` | string | |
| `latency` | Duration string | Seconds with up to nine fractional digits ending in `s`, e.g. `"3.5s"`. For WebSockets, the whole connection time. |
| `cacheLookup` | bool | A cache lookup was attempted. |
| `cacheHit` | bool | Served from cache. |
| `cacheValidatedWithOriginServer` | bool | Only meaningful if `cacheHit` is true. |
| `cacheFillBytes` | int64 as string | Bytes inserted into cache. |
| `protocol` | string | `"HTTP/1.1"`, `"HTTP/2"`. |

### 1.4 MonitoredResource: type and labels ([RESLIST])

`resource` = `{ "type": "<type>", "labels": { … } }`. Labels listed exactly as on [RESLIST].

| Product | `resource.type` | `resource.labels` keys |
|---|---|---|
| Cloud Run revision | `cloud_run_revision` | `project_id`, `service_name`, `revision_name`, `location`, `configuration_name` |
| Cloud Run job | `cloud_run_job` | `project_id`, `job_name`, `location` |
| GKE container | `k8s_container` | `project_id`, `location`, `cluster_name`, `namespace_name`, `pod_name`, `container_name` |
| GKE pod | `k8s_pod` | `project_id`, `location`, `cluster_name`, `namespace_name`, `pod_name` |
| GKE node | `k8s_node` | `project_id`, `location`, `cluster_name`, `node_name` |
| GKE cluster | `k8s_cluster` | `project_id`, `location`, `cluster_name` |
| Compute Engine VM | `gce_instance` | `project_id`, `instance_id`, `zone` |
| Cloud Function | `cloud_function` | `project_id`, `function_name`, `region` |
| Application Load Balancer | `http_load_balancer` | `project_id`, `forwarding_rule_name`, `url_map_name`, `target_proxy_name`, `backend_service_name`, `zone` |
| Spanner instance | `spanner_instance` | `project_id`, `instance_id`, `location`, `instance_config` |
| Cloud Storage bucket | `gcs_bucket` | `project_id`, `bucket_name`, `location` |
| Cloud SQL | `cloudsql_database` | `project_id`, `database_id`, `region` |
| App Engine | `gae_app` | `project_id`, `module_id`, `version_id`, `zone` |
| Pub/Sub topic | `pubsub_topic` | `project_id`, `topic_id` |
| BigQuery | `bigquery_resource` | `project_id` |
| Audited Resource | `audited_resource` | `project_id`, `service`, `method` |
| Global | `global` | `project_id` |
| Google Project | `project` | `project_id` |
| Logging bucket | `logging_bucket` | `project_id`, `bucket_id`, `location`, `source_resource_container`, `monitored_resource_type` |

- Newer types use a service-style name, e.g. `alloydb.googleapis.com/Instance`, `ftp.googleapis.com/Server` ([RESLIST], [QLIB]); so a resource type can contain `.` and `/`.
- The full list is available from the API: `monitoredResourceDescriptors.list` ([DISC]).
- "Audit logs all use the same log name in a project, but have different resource types" ([LQL]). An audit entry's `resource.type` is the type of the audited thing (e.g. `gce_instance`, `gcs_bucket`, `k8s_cluster`, as in the [QLIB] queries), or `audited_resource`.

### 1.5 Audit logs ([AUDIT], [PROTO-AUDIT])

Log names ([AUDIT]), same for `folders/FOLDER_ID`, `billingAccounts/BILLING_ACCOUNT_ID`, `organizations/ORGANIZATION_ID`:

```
projects/PROJECT_ID/logs/cloudaudit.googleapis.com%2Factivity
projects/PROJECT_ID/logs/cloudaudit.googleapis.com%2Fdata_access
projects/PROJECT_ID/logs/cloudaudit.googleapis.com%2Fsystem_event
projects/PROJECT_ID/logs/cloudaudit.googleapis.com%2Fpolicy
```

`protoPayload` with `@type` = `type.googleapis.com/google.cloud.audit.AuditLog` ([PROTO-AUDIT]; JSON names are the camelCase forms):

| JSON field | Type | Notes |
|---|---|---|
| `serviceName` | string | e.g. `compute.googleapis.com` |
| `methodName` | string | e.g. `storage.buckets.create`, `google.container.v1.ClusterManager.CreateCluster` |
| `resourceName` | string | |
| `resourceLocation` | { `currentLocations[]`, `originalLocations[]` } | e.g. `europe-west1-a`, `us-east1`, `nam3` |
| `resourceOriginalState` | Struct | |
| `numResponseItems` | int64 (string) | |
| `status` | google.rpc.Status { `code`, `message`, `details[]` (Any) } | `details` is `Any`: in filters leave out `.value` ([LQL]) |
| `authenticationInfo` | { `principalEmail`, `authoritySelector`, `thirdPartyPrincipal` (Struct), `serviceAccountKeyName`, `serviceAccountDelegationInfo[]`, `principalSubject` } | "For privacy reasons, the principal email address is sometimes redacted." For third-party identity callers `principalSubject` is set instead. |
| `authorizationInfo[]` | { `resource`, `permission`, `granted` (bool), `resourceAttributes`, `permissionType` } | |
| `policyViolationInfo` | { `orgPolicyViolationInfo` { `payload`, `resourceType`, `resourceTags`, `violationInfo[]` { `constraint`, `errorMessage`, `checkedValue`, `policyType` } } } | |
| `requestMetadata` | { `callerIp`, `callerSuppliedUserAgent`, `callerNetwork`, `requestAttributes`, `destinationAttributes` } | |
| `request`, `response`, `metadata` | Struct | free-form per service |
| `serviceData` | Any | deprecated |

Audit entries can be up to 512 KiB, other entries 256 KiB ([QUOTAS]).

## 2. entries.list

`POST https://logging.googleapis.com/v2/entries:list` ([LIST]). Regional endpoints also exist (the page offers a list: global, each region, and `ca ch eu in sa us`).

### Request ([LIST])

| Field | Type | Facts |
|---|---|---|
| `projectIds[]` | string | Deprecated, use `resourceNames`. |
| `resourceNames[]` | string, required | `projects/[PROJECT_ID]`, `organizations/[ORGANIZATION_ID]`, `billingAccounts/[BILLING_ACCOUNT_ID]`, `folders/[FOLDER_ID]`, or a view `projects/[PROJECT_ID]/locations/[LOCATION_ID]/buckets/[BUCKET_ID]/views/[VIEW_ID]` (same under organizations, billingAccounts, folders). "A maximum of 100 resources may be specified in a single request." Permissions: one or more of `logging.logEntries.list`, `logging.privateLogEntries.list`, `logging.views.access`. |
| `filter` | string, optional | "An empty filter matches all log entries in the resources listed in `resourceNames`. Referencing a parent resource that is not listed in `resourceNames` will cause the filter to return no results. The maximum length of a filter is 20,000 characters." |
| `orderBy` | string, optional | Only `"timestamp asc"` (default) and `"timestamp desc"`. "Entries with equal timestamps are returned in order of their `insertId` values." |
| `pageSize` | int32, optional | "Default is 50. If the value is negative, the request is rejected." Maximum: "up to and including the maximum value of an `int32` (2,147,483,647)" ([APITIPS]). No smaller maximum is documented. |
| `pageToken` | string, optional | "The values of other method parameters should be identical to those in the previous call." Tokens live 30 days ([QUOTAS]). |

### Response ([LIST])

`{ "entries": [LogEntry], "nextPageToken": string }`

The empty-page rule, quoted:

- `entries[]`: "A list of log entries. If `entries` is empty, `nextPageToken` may still be returned, indicating that more entries may exist. See `nextPageToken` for more information."
- `nextPageToken`: "If there might be more results than those appearing in this response, then `nextPageToken` is included. To get the next set of results, call this method again using the value of `nextPageToken` as `pageToken`. If a value for `nextPageToken` appears and the `entries` field is empty, it means that the search found no log entries so far but it did not have time to search all the possible log entries. Retry the method with this value for `pageToken` to continue the search. Alternatively, consider speeding up the search by changing your filter to specify a single log name or resource type, or to narrow the time range of the search."
- `pageSize`: "The presence of `nextPageToken` in the response indicates that more results might be available."

### Time-bounded scanning and advice

- "Set a large deadline: When a query nears its deadline, Logging prematurely terminates and returns the log entries scanned thus far. If you set a large deadline, then Logging can retrieve more entries per query." ([APITIPS]) So a page ends by entry count **or** by time; a short page is not the end.
- "Retry quota errors with exponential backoff … The `pageToken` parameter is still valid after a delay." ([APITIPS])
- "To make queries faster, you can make the filter more selective by using restrictions on indexed fields as well as limit the time range of the query by adding range restrictions on the `timestamp` field." ([LIST])
- "We recommend setting the `orderBy` field to `"timestamp desc"` when listing recently ingested log entries. If not set, the default value of `"timestamp asc"` may take a long time to fetch matching logs that are only recently ingested." ([LIST])
- Fan-out: for a container resource name "all logs ingested into that container will be returned regardless of which `LogBuckets` they are actually stored in - i.e. these queries may fan out to multiple regions. In the event of region unavailability, specify a specific set of `LogViews` that do not include the unavailable region." ([LIST])
- More than 200 candidate buckets: the query fails with `Error: Invalid query` ([EXPLORER], [QUOTAS] "Query fanout | 200 buckets").
- `entries.list` "isn't intended for high-volume retrieval of log entries" ([QUOTAS], [APITIPS]).
- The API does **not** add a time range by itself: the docs describe none. The console adds one from its time-range selector (section 8). `gcloud logging read` defaults are outside the pages read. UNCONFIRMED: whether the server applies any hidden default window.
- UNCONFIRMED: what `entries.list` returns when the caller lacks permission on only some of several `resourceNames` (whole-request error or partial result). No page read says.

## 3. entries.tail (live tail)

- gRPC: `rpc TailLogEntries(stream TailLogEntriesRequest) returns (stream TailLogEntriesResponse)`, bidirectional streaming ([PROTO-LOGGING]). "Streaming read of log entries as they are received. Until the stream is terminated, it will continue reading logs." ([TAIL])
- A REST form is **published**: `POST https://logging.googleapis.com/v2/entries:tail`, "The URLs use gRPC Transcoding syntax" ([TAIL]; `logging.entries.tail` in [DISC]). How it behaves as plain HTTP/JSON (one response, or a stream) is UNCONFIRMED. Google's own CLI needs the `grpcio` package for `gcloud alpha logging tail` ([STREAM]), and all client samples use the gRPC stream; plan on gRPC.
- Launch stage: live tailing in the gcloud CLI and in client libraries is marked **Preview** ([STREAM]).
- OAuth scopes: `logging.read`, `logging.admin`, `cloud-platform.read-only`, `cloud-platform` ([RPC]).

### Request ([TAIL])

| Field | Facts |
|---|---|
| `resourceNames[]` | Required. Same eight formats as `entries.list` (four containers, or "one or more views"). Permissions: `logging.logEntries.list` or `logging.privateLogEntries.list`. (No stated cap of 100 here.) |
| `filter` | Optional. Same language, same 20,000 character limit, empty matches all. |
| `bufferWindow` | Duration string. "The amount of time to buffer log entries at the server before being returned to prevent out of order results due to late arriving log entries. Valid values are between 0-60000 milliseconds. Defaults to 2000 milliseconds." |

### Response ([TAIL], [DISC])

| Field | Facts |
|---|---|
| `entries[]` | "Each response in the stream will order entries with increasing values of `LogEntry.timestamp`. Ordering is not guaranteed between separate responses." |
| `suppressionInfo[]` | `{ "reason": enum, "suppressedCount": int32 }`. "There will be at most one of each reason per response. The counts represent the number of suppressed entries since the last streamed response." `suppressedCount` = "A lower bound on the count of entries omitted due to `reason`." |

Reasons ([PROTO-LOGGING]): `REASON_UNSPECIFIED` (0); `RATE_LIMIT` (1) "suppression occurred due to relevant entries being received in excess of rate limits"; `NOT_CONSUMED` (2) "suppression occurred due to the client not consuming responses quickly enough".

### Behaviour and limits ([STREAM], [QUOTAS])

- Open sessions: **10 per project**, cannot be increased; also per billing account, folder, organization.
- Entries returned: **6,000 per minute per session**, 60,000 per minute per project across 10 sessions; cannot be increased. "If more than 6,000 entries per minute match a filter in a session, then Logging suppresses excess entries and returns the count of suppressed entries in the response."
- Slow client: "Logging limits the total number of entries sent, prioritizing the most recent entries. At the end of the tail session, Logging returns the number of entries that were not displayed due to the limits of the client."
- Buffer window 0–60 s, default 2 s. "If a log entry is written outside of the buffer window, then Logging returns the log entries as they are received." So late entries arrive out of order.
- "Live tailing isn't supported for log buckets with field-level access controls, however you can stream logs for those buckets in the Logs Explorer."
- Tail shows entries "as your applications write them to the Cloud Logging API"; list shows entries "that Cloud Logging has stored" ([STREAM]).
- UNCONFIRMED: maximum lifetime of one tail session (no number on the pages read).

## 4. Quotas and limits (all [QUOTAS] unless noted)

| What | Value | Can change? |
|---|---|---|
| `entries.list` requests | "60 per minute, per Google Cloud project, and 60 per minute, per user" | "Can be increased to 200 per minute". Applies per project and per user per project. |
| Resource names in one `entries.list` | 100 | No |
| Page token lifetime | 30 days for `entries.list`; 24 hours for Observability Analytics results | No |
| Page size | default 50 ([LIST]); up to 2,147,483,647 ([APITIPS]) | — |
| Open live-tailing sessions | 10 per project | No |
| Live-tailing entries | 60,000 per minute per project; "Enforced as 6,000 entries per minute for each session" | No |
| Size of a LogEntry | 256 KiB ("approximate and is based on internal data sizes, not the actual REST API request size") | No |
| Size of an audit log entry | 512 KiB | No |
| Labels per entry | 64; key 512 B; value 64 KiB | No |
| Query length | 20,000 characters (comments count, [LQL]) | No |
| Query fanout | 200 buckets | No |
| Log buckets | 100 per project (to 2,500) | Yes |
| Log views | 30 per bucket (to 1,000) | Yes |
| Log scopes per resource | 100 (to 10,000) | Yes |
| Views + projects in one log scope | 100, of which at most 5 projects | — |
| Custom indexed fields | 20 per bucket | No |
| Restricted fields | 20 per bucket, 800 B each | No |
| Future timestamps | up to 1 day ahead, else `INVALID_ARGUMENT` on write | No |
| Control requests | 600 per minute per project (to 1,200) | Yes |
| `entries.write` request | 10 MB | No |

Retention ([QUOTAS] "Logs retention periods"):

| Bucket | Where | Default | Custom |
|---|---|---|---|
| `_Required` | project, folder, organization | 400 days | Not configurable |
| `_Default` | folder, organization | 30 days | Not configurable |
| `_Default` | project | 30 days | Configurable, 1 to 3650 days |
| User-defined | project | 30 days | Configurable, 1 to 3650 days |

"You can't see log entries that are older than the Logging retention period." ([EXPLORER])

## 5. Scopes

### Buckets ([STORE])

- `_Required`: cannot be deleted or changed, 400 days. Holds Admin Activity audit logs, System Event audit logs, Google Workspace Admin Audit logs, Enterprise Groups Audit logs, Login Audit logs, Access Transparency logs.
- `_Default`: everything "that aren't automatically stored in the `_Required` log bucket"; cannot be deleted; what goes into it can be changed (its `_Default` sink can be disabled or filtered).
- User-defined buckets, in a location, per project. Bucket name: `projects/[PROJECT_ID]/locations/[LOCATION_ID]/buckets/[BUCKET_ID]`.

### Log views ([VIEWS])

- Every bucket gets `_AllLogs` ("You can view all logs in the log bucket"). The `_Default` bucket also gets `_Default` ("all non-Data Access audit logs in the log bucket").
- Automatic views cannot be modified; "however, you can delete the `_AllLogs` view".
- A view has a filter. Basic filter: `source(...)`, `log_id(...)`, `resource.type=`, joined with `AND`, negation of a single item, no `OR`. Flexible filter: also `OR`, resource labels; using one disables the **All resources** and **All log names** menus in the console.
- Access can be granted per view (role `roles/logging.viewAccessor`, permission `logging.views.access`), so a user may read some views of a bucket and not others.
- API: `…buckets.views.list`, `…buckets.views.get`, `…views.logs.list`, `…locations.buckets.list` ([DISC]). Locations accept `-` as wildcard (shown for `savedQueries.list` in [BUILD]; for buckets UNCONFIRMED from the pages read, though it is the standard form).

### Roles ([EXPLORER], [STORE])

- `roles/logging.viewer`: all of `_Required` and the `_Default` view of `_Default` (so **no Data Access audit logs**).
- `roles/logging.privateLogViewer`: all of `_Required` and `_Default`, including Data Access audit logs.
- `roles/logging.viewAccessor`: entries in a log view; can be limited to one view.
- `roles/logging.fieldAccessor`: restricted fields.

### Log scopes ([SCOPES], [DISC])

- A log scope is a saved list of resources to search: `projects/[PROJECT_ID]/locations/global/logScopes/[ID]`, with `resourceNames[]` = projects and/or views ("organizations and folders are not supported"). Only in `global`.
- Every project, folder and organization has a scope `_Default` that lists itself; it can't be edited or deleted.
- Only projects have a *default log scope* setting (which scope the console opens with). Setting it needs `observability.scopes.{get, update}`.
- API: `logScopes.list/get/create/patch/delete` ([DISC]).

### "Refine scope" in the console ([EXPLORER])

- On opening, the page "searches the resources listed in the default log scope". "When the default log scope isn't accessible, the page searches for the log entries that originate in your selected project, folder, or organization."
- The query toolbar shows one of: **Project logs** / **_Default** (entries that originate in the project, plus those "routed to the project by a sink in another project"), **N log view** (the chosen views), or the name of a custom log scope.
- The **Refine scope** flyout: choose the storage location kind (project, **Log view**, **Log scope**), then complete it. For projects the view menu lists views on the project's own buckets; **Import project** adds another project's views; **Manage scopes** opens scope management. To see entries routed by an aggregated sink, choose **Log view**.
- "your selection applies only to your current session."

### How that maps to `resourceNames`

- Project logs → `projects/[PROJECT_ID]`.
- Log views → one `projects/[P]/locations/[L]/buckets/[B]/views/[V]` each.
- A log scope → its `resourceNames` list.
- At most 100 names per request ([LIST]).

## 6. The Logging query language

All from [LQL] unless noted. "For in-depth information about the Logging query language design, see the Google API formal specifications for filtering" → [AIP160].

### 6.1 Shape

- A query is a Boolean expression over `LogEntry` fields. Google's summary grammar: `expression = ["NOT"] comparison { ("AND" | "OR") ["NOT"] comparison }`.
- A comparison is either a single value (a *global restriction*) or `[FIELD_NAME] [OP] [VALUE]`.
- `[VALUE]` "is a number, string, function, or parenthesized expression".
- Max length 20,000 characters, comments included.
- "The Logging query language is case-insensitive, with the exception of regular expressions and logical operators, like `AND` and `OR`. Logical operators must be capitalized."

### 6.2 Comparison operators

```
=           -- equal
!=          -- not equal
> < >= <=   -- numeric ordering
:           -- "has" matches any substring in the log entry field
=~          -- regular expression search for a pattern
!~          -- regular expression search not for a pattern
```

- Meaning depends on the type of the left field: numbers numeric; `bool` with `true` > `false`; `enum` "Inequality uses the underlying numeric values of the enumeration literals"; `Duration` by length (`"1s"` > `"999ms"`); `Timestamp` by instant; `bytes` byte by byte; `string` "Comparisons ignore letter case. Specifically, both operands are first normalized using NFKC_CF Unicode normalization and then use lexicographic comparisons."
- `:` "is applicable to `string` and `bytes`, and is handled like equality except that the right-hand operand need only equal some part of the left-hand field. Substring matches on indexed fields don't take advantage of log indexes."
- "If an attempted conversion fails, then the comparison fails." (No error.)
- Array field: each member is compared and the results are OR-ed (`jsonPayload.shoeSize < 7`).

### 6.3 Boolean operators and precedence

- `AND`, `OR` are short-circuit. "**The `NOT` operator has the highest precedence, followed by `OR` and `AND` in that order.**" So OR binds tighter than AND:

```
"a" OR NOT "b" AND NOT "c" OR "d"
("a" OR (NOT "b")) AND ((NOT "c") OR "d")
```

- `AND` may be omitted (whitespace or newline). `-` replaces `NOT`: `a="b" AND c="d" AND NOT e="f"` is the same as `a="b" c="d" -e="f"`.
- "If a query is written with comparisons on multiple lines … the comparisons are joined together using the Boolean `AND` operator."
- "Lowercase `and`, `or`, and `not` are parsed as search terms."
- Log view filters support only `AND` and `NOT`.
- Right-hand side grouping: "If `[VALUE]` is a parenthesized Boolean combination of comparisons, then the field name and the comparison operator are applied to each element": `jsonPayload.cat = ("longhair" OR "shorthair")`, `jsonPayload.animal : ("nice" AND "pet")`, `textPayload:(unicorn phoenix)`, `labels.env =~ ("^prod.*server" OR "^staging.*server")`.
- Trap Google itself flags: `insertId = "ABC-1" OR "ABC-2"  -- ERROR!?` is not `insertId = ("ABC-1" OR "ABC-2")`; the second term of the first is a global restriction.

### 6.4 Global restrictions (bare text)

- A lone value is matched against "any field in a log entry, or … its payload" with the has (`:`) operator: a case-insensitive **substring** search in every field.
- `unicorn phoenix` = `unicorn` in some field AND `phoenix` in some field. `"cat" AND ("hat" OR "bat")` is three global restrictions.
- Google advises against them: "which can be slow"; use `SEARCH` and indexed fields.

### 6.5 SEARCH

```
SEARCH([query])
SEARCH([field], [query])
```

- `query` must be a string literal; missing → error.
- The string is split into tokens by a text analyzer (BigQuery's "Text analyzer rules"). Always case-insensitive, "even for tokens wrapped with backticks".
- Token match, not substring: `SEARCH("world")` does not match `worldwide`; `SEARCH("Hello Kit")` does not match "Hello Kitty".
- Without a field: all tokens must be present, any order, not necessarily in one field. With a field: all tokens in that field, any order.
- Backticks inside the string force an exact phrase (still case-insensitive): ``SEARCH("`hello world`")``.
- "you can't use the `SEARCH` function to match non-text fields."
- `SEARCH("foo") AND SEARCH("bar")` uses indexes; with `OR` it does not.

### 6.6 Field paths

- First identifier must be a `LogEntry` field. Google's list: `httpRequest` {`cacheFillBytes`, `cacheHit`, `cacheLookup`, `cacheValidatedWithOriginServer`, `latency`, `protocol`, `referer`, `remoteIp`, `requestMethod`, `requestSize`, `requestUrl`, `responseSize`, `serverIp`, `status`, `userAgent`}, `insertId`, `jsonPayload` {variable}, `labels` {variable}, `logName`, `metadata` {`systemLabels`, `userLabels`}, `operation` {`id`, `producer`, `first`, `last`}, `protoPayload` {`@type`, variable}, `receiveTimestamp`, `resource` {`type`, `labels`}, `severity`, `sourceLocation` {`file`, `line`, `function`}, `spanId`, `textPayload`, `timestamp`, `trace`. (The list omits `traceSampled`, `split`, `errorGroups`, `apphub`, which other Google pages do query: `split.uid` is listed as indexed, `errorGroups.id = "ID"` in [ENTRY], `traceSampled` in [EXPLORER].)
- A path component with special characters is double-quoted: `labels."compute.googleapis.com/resource_id"`, `jsonPayload.":name":apple`, `jsonPayload."foo.bar":apple`, `jsonPayload."\"foo\"":apple`.
- `protoPayload.request.@type=…` appears unquoted in [QLIB] (query 5), so `@type` is a valid bare component.
- Case: keys of map and struct fields are case-sensitive (`jsonPayload.end_time` ≠ `jsonPayload.endTime`, `labels.env_name` ≠ `labels.envName`); "when querying the regular protocol buffer field protoPayload, you don't need to preserve case."
- `Any` fields: `value` "is automatically traversed. Therefore, don't include it": `protoPayload.status.details.conditionNotMet.userVisibleMessage =~ "Specified reservation.*"`.
- No field-name shortcuts are documented (no aliases like `sev`). The only shortcuts are `log_id()` for `logName` and `YYYY-MM-DD` for timestamps.

### 6.7 Missing fields and `:*`

- Field in `jsonPayload`, `protoPayload` or `labels` and absent → **missing**: "all comparisons using missing fields fail silently."
- Field defined in `LogEntry` and absent → **defaulted**: compared as if present with its default value (`httpRequest.remoteIp`, `trace`, `operation.producer`).
- Anything else → **undefined**: "an error that is detected before the query is used" (`thud`, `operation.thud`, `textPayload.thud`).
- `operation.id:*` succeeds if the field is explicitly present.
- `NOT missingField=foo` → TRUE. `missingField!=foo` → FALSE. So `!=` and `NOT … =` are **not** the same.
- JSON null: `jsonPayload.field = NULL_VALUE`, `NOT jsonPayload.field = NULL_VALUE`.

### 6.8 Values, quoting, escaping

| Field type | Permitted value |
|---|---|
| `bool` | "True" or "false" in any letter case |
| `bytes` | string of bytes, e.g. `"\377\377"` |
| `Duration` | signed decimal + unit `ns`, `us`, `ms`, `s`, `m`, `h`; e.g. `"3.2s"` |
| `enum` | name of the literal, case-insensitive, e.g. `"WARNING"` |
| `double` | any number, with sign and exponent, or `"NaN"`, `"-Infinity"`, `"Infinity"` (any case) |
| `intNN` / `uintNN` | integer in range; 64-bit values written as a string, `"9223372036854775807"` |
| `string` | UTF-8; embedded quotation marks escaped with a backslash |
| `Timestamp` | RFC 3339 or ISO 8601 string |

- A string **must** be double-quoted if it starts with `+`, `-` or `.`; or contains `~`, `=`, `(`, `)`, `:`, `>`, `<`, `,`, `.`, `*`; or any escape sequence such as `\t`. (So also for spaces: "you can also use a number or unquoted text if they don't contain special characters such as spaces and operators".)
- `insertId = abc:def  -- ILLEGAL!` vs `insertId = "abc:def"`.
- Only double quotes are shown by Google for the Logging language. [AIP160] allows single-quoted strings too; whether Logging accepts them is UNCONFIRMED.
- Unquoted values in Google's own examples include `resource.type=k8s_cluster`, `severity >= ERROR`, `resource.type = (gce_instance OR aws_ec2_instance)`, `textPayload:robot`, `source(folders/folder_123)`, `timestamp, STRING` (type names in `cast`).
- jsonPayload typing: unquoted numbers are `double`, `true`/`false` are `bool`, strings are `string`; 64-bit integers are stored as strings; Duration and Timestamp are recognised only in protocol buffer fields, elsewhere strings.

### 6.9 Regular expressions

- RE2 syntax (https://github.com/google/re2/wiki/Syntax). `=~` matches, `!~` does not match.
- "Only fields of the string type can be matched". "Queries are case sensitive and aren't anchored by default." No normalization.
- The pattern "must be within double quotation marks"; escape inner quotes with a backslash: `jsonPayload.message =~ "field1=\"bar.*\""`.
- Case-insensitive: `labels.subnetwork_name =~ "(?i)foo"`. Anchors: `logName =~ "/my%2Flog$"`, `logName =~ "^foo"`.
- Boolean operators allowed on the right: `labels.env =~ ("^prod.*server" OR "^staging.*server")`.
- Backslashes: [LQL] writes `"\\d+:\\d+:(\\d+)"` inside `REGEXP_EXTRACT`, while [QLIB] writes single backslashes (`"io\.k8s\.core\.v1\.pods\.(create|delete)"`). Both forms must parse. Exact unescaping rules are UNCONFIRMED.

### 6.10 Timestamps

- RFC 3339 with `Z` or `±hh:mm`, nanosecond accuracy: `"2024-08-02T15:01:23.045Z"`, `"2023-06-27T14:40:00-04:00"`.
- Date only: `timestamp > "2023-11-29"`; "Logging interprets query expressions that use the `YYYY-MM-DD` format as `YYYY-MM-DDT00:00:00Z`."
- Relative times (`-1h`, `now`) are **not** part of the language on these pages.
- In the console, a `timestamp` condition in the query fixes the range: "you won't be able to scroll outside of that date range", and the time-range selector is disabled.

### 6.11 Functions

`function = identifier ( [ argument { , argument } ] )`, "where `argument` is a value, field name, or a parenthesized expression". Used "as global restrictions". Names appear in both cases on Google's pages (`cast`/`CAST`, `REGEXP_EXTRACT`, `SEARCH`, `source`/`SOURCE()`, `log_id`/`LOG_ID`), so treat function names as case-insensitive (consistent with "the language is case-insensitive").

| Function | Form | Facts |
|---|---|---|
| `log_id` | `log_id("cloudaudit.googleapis.com/activity")` | Argument is the **non-URL-encoded** log ID. Matches across all parents. A URL-encoded argument "won't match any log entries". Preferred over `logName`. |
| `source` | `source(organizations/ORGANIZATION_ID)`, `source(folders/FOLDER_ID)`, `source(projects/PROJECT_ID)`; quoted form `source("projects/myproject")` in [VIEWS] | Does not match child resources. |
| `sample` | `sample([FIELD], [FRACTION])`, e.g. `sample(insertId, 0.25)` | Fraction > 0.0 and ≤ 1.0. Deterministic hash. A missing payload/label field is never sampled. |
| `ip_in_net` | `ip_in_net(jsonPayload.realClientIP, "10.1.2.0/24")` | False if the field is missing, defaulted or not an IP. IPv4, IPv4 subnet, IPv6, IPv6 subnet (`1:2::/48`). Error if the subnet is not legal. |
| `cast` | `cast([FIELD], [TYPE][, OPTION])` | Types `STRING`, `INT64`, `FLOAT64`, `BOOL`, `TIMESTAMP`, `DURATION`. Option `TIME_ZONE("America/New_York")`. Used on the left of a comparison: `cast(timestamp, STRING, TIME_ZONE("America/New_York")) =~ "^2025-04-02.*"`. |
| `regexp_extract` | `REGEXP_EXTRACT([FIELD], [REGULAR_EXPRESSION])` | Exactly one capture group, else error. Chains: `CAST(REGEXP_EXTRACT(CAST(timestamp, STRING), "\\d+:\\d+:(\\d+)"), INT64) < 30`. |
| `SEARCH` | see 6.5 | |

So a function call can be the **left side** of a comparison and can be nested.

### 6.12 Comments

"Comments start with two dashes (`--`), and any text following the dashes is ignored until the end of the line. Comments can be placed at the beginning of a filter, in between terms, and at the end of a filter." They count toward the 20,000 limit. A parser must tell `--` (comment) from `-` (NOT).

### 6.13 Severity

`severity` is an enum; names are case-insensitive, quoted or not (`severity >= ERROR`, `severity >= "ERROR"`, `severity=ERROR`). Ordering uses the numbers in 1.2, so `severity >= WARNING` covers 400–800 and `severity < INFO` covers DEFAULT and DEBUG. Numbers as values (`severity >= 500`) are implied by "the underlying numeric values" but not shown: UNCONFIRMED.

### 6.14 Indexed fields

Always indexed: `resource.type`, `resource.labels.*`, `logName`, `severity`, `timestamp`, `insertId`, `operation.id`, `trace`, `httpRequest.status`, `labels.*`, `split.uid`. "Queries that use only conjunctive restrictions, `AND`, can make better use of indexes." Substring (`:`) on an indexed field does not use the index.

### 6.15 Formal grammar

Google publishes no full grammar on [LQL], only the two one-line forms quoted in 6.1 and 6.11. The formal grammar is AIP-160's EBNF ([AIP160]), condensed here:

```
filter      : [expression] ;
expression  : sequence {WS AND WS sequence} ;
sequence    : factor {WS factor} ;                 -- implicit AND
factor      : term {WS OR WS term} ;               -- OR binds tighter than AND
term        : [(NOT WS | MINUS)] simple ;
simple      : restriction | composite ;
restriction : comparable [comparator arg] ;        -- no comparator = global restriction
comparable  : member | function ;
member      : value {DOT field} ;
function    : name {DOT name} LPAREN [argList] RPAREN ;
comparator  : <= | < | >= | > | != | = | : ;
composite   : LPAREN expression RPAREN ;
value       : TEXT | STRING ;
field       : value | keyword ;
name        : TEXT | keyword ;
argList     : arg {COMMA arg} ;
arg         : comparable | composite ;
keyword     : NOT | AND | OR ;
```

Logging differs from the AIP grammar in at least these ways (each seen on [LQL]/[QLIB]): operators `=~` and `!~`; `--` comments; a function call as the left side of a comparison (`cast(...) =~ "…"`); `:*` presence test; `NULL_VALUE`; bare `@type` path component.

## 7. Sample queries (verbatim test set)

### 7A. From the Logging query language page ([LQL]), exactly as written

```
A1   resource.type = "k8s_cluster"
A2   resource.type = "k8s_cluster" AND severity = "ERROR"
A3   resource.type = "k8s_cluster" OR resource.type = "gce_instance"
A4   resource.type = ("k8s_cluster" OR "gce_instance")
A5   resource.type = "k8s_cluster" AND (severity = "ERROR" OR "error")
A7   "The cat in the hat"
A8   "a" OR NOT "b" AND NOT "c" OR "d"
A9   ("a" OR (NOT "b")) AND ((NOT "c") OR "d")
A10  a="b" AND c="d" AND NOT e="f"
A11  a="b" c="d" -e="f"
A12  jsonPayload.field = NULL_VALUE      -- includes "field" with null value
A13  NOT jsonPayload.field = NULL_VALUE  -- excludes "field" with null value
A14  jsonPayload.cat = ("longhair" OR "shorthair")
A15  jsonPayload.animal : ("nice" AND "pet")
A16  jsonPayload.":name":apple
A17  jsonPayload."foo.bar":apple
A18  jsonPayload."\"foo\"":apple
A19  resource.type = ("gce_instance" OR "aws_ec2_instance")
A20  operation.id:*
A21  NOT missingField=foo
A22  missingField!=foo
A23  jsonPayload.shoeSize < 7
A24  ("cat" AND ("hat" OR "bat"))
A25  log_id("cloudaudit.googleapis.com/activity")
A26  cast(timestamp, STRING, TIME_ZONE("America/New_York")) =~ "^2025-04-02.*"
A27  CAST(REGEXP_EXTRACT(CAST(timestamp, STRING), "\\d+:\\d+:(\\d+)"), INT64) < 30
A28  logName = "projects/my-project/logs/syslog" AND sample(insertId, 0.25)
A29  field:* AND sample(field, 0.01)
A30  SEARCH("world")
A31  SEARCH("hello world")
A32  SEARCH(textPayload, "hello world")
A33  SEARCH("`hello world`")
A34  timestamp > "2023-11-29"
A35  timestamp >= "2023-06-27T14:40:00-04:00"
A36  jsonPayload.message =~ "regular expression pattern"
A37  jsonPayload.message !~ "regular expression pattern"
A38  sourceLocation.file =~ "foo"
A39  labels.subnetwork_name =~ "(?i)foo"
A40  jsonPayload.message =~ "field1=\"bar.*\""
A41  labels.pod_name =~ "(foo|bar)"
A42  logName =~ "/my%2Flog$"
A43  labels.pod_name !~ "foo"
A44  labels.env =~ ("^prod.*server" OR "^staging.*server")
A45  logName =~ "^foo"
A46  logName =~ "foo$"
A47  logName = "projects/my-project-id/logs/cloudaudit.googleapis.com%2Factivity"
A48  textPayload:"Hello Kitty"
A49  textPayload = "Hello Kitty"
A50  jsonPayload.my_favorite_cat = "Hello Kitty"
A51  resource.type=k8s_cluster
A52  resource.type=k8s_cluster AND logName:request_log
A53  resource.type = (gce_instance OR aws_ec2_instance) AND severity >= ERROR
A54  logName = "projects/[PROJECT_ID]/logs/cloudaudit.googleapis.com%2Factivity"
A55  unicorn
A56  unicorn phoenix
A57  textPayload:(unicorn phoenix)
A58  textPayload:"unicorn phoenix"
A59  NOT textPayload: "unicorn phoenix"
A60  timestamp >= "2023-11-29T23:00:00Z" timestamp <= "2023-11-29T23:30:00Z"
A61  insertId = ("ABC-1" OR "ABC-2")
A62  insertId = "abc:def"
A63  protoPayload.status.details.conditionNotMet.userVisibleMessage =~ "Specified reservation.*"
A64  SEARCH("foo") AND SEARCH("bar")
A65  SEARCH("foo") OR SEARCH("bar")
A66  source(folders/folder_123)
A67  ip_in_net([FIELD], [SUBNET])        -- template form on the page, not a runnable query
```

(The `A` number and the spaces after it are mine; the query starts at the first non-space character after the number. A6 is the multi-line example below.)

Multi-line examples from the same page, exactly as written:

A6:
```
resource.type = "gce_instance" AND
severity >= "ERROR" AND
NOT textPayload:robot
```

A68:
```
logName = "projects/my-project-id/logs/compute.googleapis.com%2Factivity_log" AND
"GCE_OPERATION_DONE"
```

A69:
```
logName = "projects/my_project/logs/my_log" AND
ip_in_net(jsonPayload.realClientIP, "10.1.2.0/24")
```

A70 (two comparisons on separate lines, no operator, then a third):
```
resource.type = "gce_instance" AND
resource.labels.instance_id = "6731710280662790612"
logName = "projects/my-project-id/logs/cloudaudit.googleapis.com%2Factivity"
```

A71 (comments between terms):
```
 -- All of our target users are emitted by Compute Engine instances.
 resource.type = "gce_instance"
 -- Looking for logs from "alex".
 jsonPayload.targetUser = "alex"
```

A72:
```
 resource.type = "gce_instance"
 -- jsonPayload.targetUser = "alex"
 jsonPayload.targetUser = "kiran"
 -- jsonPayload.targetUser = "sasha"
```

A73:
```
timestamp >= "2023-06-27T12:40:00-04:00" AND
timestamp <= "2023-06-27T14:40:00-04:00"
```

Check done: every A, B and N query above was matched by script against the downloaded page text with runs of whitespace treated as one space. So the characters are verbatim; line breaks and leading spaces inside A6 and A68–A73 are not verified (the Markdown form of the page flattens them).

Queries Google marks as wrong, for negative tests:

```
N1  insertId = abc:def  -- ILLEGAL!
N2  insertId = "ABC-1" OR "ABC-2"  -- ERROR!?        (parses, but means: insertId="ABC-1" OR any field has "ABC-2")
N3  thud                 as a field name: operation.thud, textPayload.thud are "undefined" → error before the query runs
N4  log_id("cloudaudit.googleapis.com%2Factivity")   (parses, "won't match any log entries")
```

From the building-queries page ([BUILD]), what the console's search box produces:

```
B1  SEARCH("hello world")
B2  SEARCH("`hello world`")
B3  (SEARCH("`request`") AND SEARCH("`localhost`")) OR SEARCH("`client`")
B4  "response" AND "successful" AND NOT "error"
B5  "response successful" -"error"
B6  -"response successful"
B7  NOT "response successful"
B8  resource.type="gce_instance" AND log_id("cloudaudit.googleapis.com/activity")
```

### 7B. From "Sample queries using the Logs Explorer" ([QLIB]): all 243, verbatim

Taken by script from the `<pre>` blocks of the HTML page, line breaks and trailing spaces kept. Placeholders such as `PROJECT_ID`, `BUCKET_NAME` are Google's.

Known oddity in Google's own text: **query 131 has an unclosed double quote** (`…pods/POD_NAME` with no closing `"`). A strict parser must reject it; decide whether the test set expects an error for 131 or a lenient parse.

#### AlloyDB for PostgreSQL queries

1. AlloyDB Admin Activity audit logs

```
protoPayload.serviceName="alloydb.googleapis.com" AND
log_id("cloudaudit.googleapis.com/activity")
```

2. AlloyDB instance deletion logs

```
protoPayload.serviceName="alloydb.googleapis.com" AND
protoPayload.methodName=
"google.cloud.alloydb.v1.AlloyDBAdmin.DeleteInstance"
```

3. AlloyDB cluster deletion logs

```
protoPayload.serviceName="alloydb.googleapis.com" AND
protoPayload.methodName=
"google.cloud.alloydb.v1.AlloyDBAdmin.DeleteCluster"
```

4. AlloyDB Data Access audit logs

```
protoPayload.serviceName="alloydb.googleapis.com" AND
log_id("cloudaudit.googleapis.com/data_access")
```

5. AlloyDB pgAudit database audit logs

```
resource.type="alloydb.googleapis.com/Instance" AND
resource.labels.cluster_id="CLUSTER_ID" AND
resource.labels.instance_id="INSTANCE_ID" AND
log_id("cloudaudit.googleapis.com/data_access") AND
protoPayload.request.@type=
"type.googleapis.com/google.cloud.alloydb.audit.v1.PgAuditEntry"
```

6. AlloyDB PostgreSQL database logs

```
resource.type="alloydb.googleapis.com/Instance" AND
resource.labels.cluster_id="CLUSTER_ID" AND
resource.labels.instance_id="INSTANCE_ID" AND
log_id("alloydb.googleapis.com/postgres.log")
```

7. AlloyDB PostgreSQL error logs

```
resource.type="alloydb.googleapis.com/Instance" AND
log_id("alloydb.googleapis.com/postgres.log") AND
severity>=ERROR
```

8. AlloyDB in-place major version upgrade logs

```
resource.type="alloydb.googleapis.com/Instance" AND
resource.labels.cluster_id="CLUSTER_ID" AND
log_id("alloydb.googleapis.com/postgres_upgrade")
```

#### App Engine queries

9. App Engine logs from New Year's Eve (in UTC time)

```
resource.type="gae_app" AND
severity>=ERROR AND
timestamp>="2018-12-31T00:00:00Z" AND timestamp"2019-01-01T00:00:00Z" 
```

10. App Engine request logs with server errors

```
resource.type="gae_app" AND
log_id("appengine.googleapis.com/request_log") AND
httpRequest.status>=500 
```

11. Search for App Engine trace ID

```
resource.type="gae_app" AND
trace="projects/PROJECT_ID/traces/TRACE_ID" 
```

12. App Engine logs

```
resource.type="gae_app" AND
resource.labels.module_id="MODULE_ID" AND
resource.labels.version_id="VERSION_ID" 
```

13. Recent App Engine deployments

```
resource.type="gae_app" AND
protoPayload.@type="type.googleapis.com/google.cloud.audit.AuditLog" AND
protoPayload.serviceName="appengine.googleapis.com" 
```

#### API enable and disable queries

14. Audit API enable logs

```
protoPayload.methodName="google.api.serviceusage.v1.ServiceUsage.EnableService"
```

15. Audit API disable logs

```
protoPayload.methodName="google.api.serviceusage.v1.ServiceUsage.DisableService"
```

#### BigQuery queries

16. BigQuery audit logs

```
resource.type=
("bigquery_dataset" OR "bigquery_project") AND
logName:"cloudaudit.googleapis.com" 
```

17. BigQuery audit logs for a project

```
resource.type="bigquery_project" AND
logName:"cloudaudit.googleapis.com" 
```

18. BigQuery audit logs for a dataset

```
resource.type="bigquery_dataset" AND
logName:"cloudaudit.googleapis.com" 
```

19. BigQuery audit logs for BI Engine Model

```
resource.type="bigquery_biengine_model" AND
logName:"cloudaudit.googleapis.com" 
```

20. BigQuery audit logs for a Data Transfer Service Run.

```
resource.type="bigquery_dts_run" AND
logName:"cloudaudit.googleapis.com" 
```

21. BigQuery audit logs for a Data Transfer Service configuration.

```
resource.type="bigquery_dts_config" AND
logName:"cloudaudit.googleapis.com" 
```

22. BigQuery data transfer service jobs

```
resource.type="bigquery_project" AND
protoPayload.requestMetadata.callerSuppliedUserAgent=
"BigQuery Data Transfer Service" AND
protoPayload.methodName=
("google.cloud.bigquery.v2.JobService.InsertJob" OR
"google.cloud.bigquery.v2.JobService.Query") 
```

23. BigQuery transfer run logs

```
resource.type="bigquery_dts_config" AND
labels.run_id="RUN_ID" AND
resource.labels.config_id="CONFIG_ID" 
```

24. BigQuery dataset updates

```
resource.type="bigquery_dataset" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName=
"google.cloud.bigquery.v2.DatasetService.UpdateDataset" 
```

25. BigQuery jobs completed

```
resource.type="bigquery_project" AND
log_id("cloudaudit.googleapis.com/data_access") AND
protoPayload.methodName=
("google.cloud.bigquery.v2.JobService.InsertJob"
OR "google.cloud.bigquery.v2.JobService.Query") 
```

26. BigQuery large queries

```
resource.type="bigquery_project" AND
protoPayload.metadata.jobChange.job.jobStats.queryStats.totalBilledBytes
> 1073741824 
```

27. BigQuery quota exceeded

```
resource.type=
("bigquery_dataset" OR "bigquery_project") AND
protoPayload.status.code=8 AND
severity>=WARNING 
```

28. BigQuery query started

```
resource.type="bigquery_project" AND
protoPayload.metadata.jobInsertion.reason:*
```

29. BigQuery concurrent load/extract jobs

```
resource.type="bigquery_resource" AND
protoPayload.methodName="jobservice.insert" AND
protoPayload.serviceData.jobInsertRequest.resource.jobConfiguration.query.query:
"extract"
```

30. BigQuery audit logs for Row Access Policy

```
protoPayload.methodName="jobservice.insert" AND
protoPayload.serviceData.jobInsertRequest.resource.jobConfiguration.query.query:
"ROW ACCESS POLICY"
```

#### Cloud Deployment Manager

31. Deployment Manager errors

```
resource.type="deployment" AND
severity>=ERROR 
```

#### Cloud Monitoring queries

32. Show all notification channelerrors

```
resource.type="stackdriver_notification_channel" AND
severity>=ERROR 
```

33. Show notification channelerrors due to throttling

```
resource.type="stackdriver_notification_channel" AND
severity>=ERROR AND
jsonPayload.summary="Notification delivery throttled."
```

34. Show logs written bythe uptime resource

```
resource.type="uptime_url"
```

35. Show requests received fromthe uptime-check service

```
"GoogleStackdriverMonitoring-UptimeChecks"
```

36. Alerting policy activity logs

```
(log_id("cloudaudit.googleapis.com/activity") OR
log_id("cloudaudit.googleapis.com/data_access")) AND
protoPayload.methodName=~"google.monitoring.v3.AlertPolicyService" AND
(protoPayload.resourceName="projects/PROJECT_ID/alertPolicies/POLICY_ID" OR
protoPayload.response.name="projects/PROJECT_ID/alertPolicies/POLICY_ID") 
```

37. Dashboard update errors

```
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName=
"google.monitoring.dashboard.v1.DashboardsService.UpdateDashboard" AND
severity=ERROR 
```

38. Alerting policy incident violations

```
log_id("monitoring.googleapis.com/Violation") AND
labels.policy_id="POLICY_ID" 
```

39. Log-based metric configuration logs

```
resource.type="metric" AND
protoPayload.@type="type.googleapis.com/google.cloud.audit.AuditLog" AND
protoPayload.methodName=~"google.logging.v2.MetricsServiceV2" AND
protoPayload.resourceName="projects/PROJECT_ID/metric/METRIC_NAME" 
```

#### Cloud FTP queries

40. All Cloud FTP events for an SFTP server

```
resource.type="ftp.googleapis.com/Server" AND
logName:"logs/ftp.googleapis.com%2Fftp_events" AND
resource.labels.location="LOCATION_ID" AND
resource.labels.server_id="SERVER_ID"
```

41. Cloud FTP warning and error events

```
resource.type="ftp.googleapis.com/Server" AND
logName:"logs/ftp.googleapis.com%2Fftp_events" AND
(severity>=WARNING OR jsonPayload.rpcStatus.code!=0)
```

42. Cloud FTP failed authentication attempts to an SFTP server

```
resource.type="ftp.googleapis.com/Server" AND
logName:"logs/ftp.googleapis.com%2Fftp_events" AND
jsonPayload.eventType="AUTH_ATTEMPT" AND
jsonPayload.rpcStatus.code!=0
```

43. Cloud FTP rejected connections to an SFTP server due to maximum concurrent sessions exceeded

```
resource.type="ftp.googleapis.com/Server" AND
logName:"logs/ftp.googleapis.com%2Fftp_events" AND
jsonPayload.eventType="SESSION_END" AND
jsonPayload.authDetails.disconnectReason="MAX_CONCURRENT_SESSIONS_EXCEEDED"
```

44. Cloud FTP trace an SFTP session end-to-end

```
resource.type="ftp.googleapis.com/Server" AND
logName:"logs/ftp.googleapis.com%2Fftp_events" AND
jsonPayload.sessionId="SESSION_ID"
```

#### Cloud Run functions queries

45. Cloud Run functions errors

```
resource.type="cloud_function" AND
log_id("cloudfunctions.googleapis.com/cloud-functions") AND
severity>=ERROR 
```

46. Cloud Run functions execution logs

```
resource.type="cloud_function" AND
resource.labels.function_name="FUNCTION_NAME" AND
resource.labels.region="REGION" 
```

47. Cloud Run functions pending queue abort errors

```
resource.type="cloud_function" AND
resource.labels.function_name="FUNCTION_NAME" AND
textPayload="The request was aborted because there was no available instance." AND
severity>=WARNING 
```

48. Cloud Run functions org policy violation on upload URL generation

```
resource.type="cloud_function" AND
protoPayload.methodName=
"google.cloud.functions.v1.CloudFunctionsService.GenerateUploadUrl" AND
protoPayload.status.message:"The request has violated one or more Org Policies" AND
severity>=ERROR 
```

49. Cloud Run functions build logs

```
resource.type="build" AND
resource.labels.build_id="BUILD_ID" AND
log_id("cloudbuild") 
```

50. Cloud Run functions VPC Service Controls denials

```
resource.type="audited_resource" AND
protoPayload.serviceName="cloudfunctions.googleapis.com" AND
protoPayload.metadata.@type=
"type.googleapis.com/google.cloud.audit.VpcServiceControlAuditMetadata" 
```

#### Cloud Run queries

51. Cloud Run logs for a specific job

```
resource.type="cloud_run_job" AND
resource.labels.job_name="JOB_NAME"
```

52. Cloud Run logs for a specific revision and service

```
resource.type="cloud_run_revision" AND
resource.labels.service_name="SERVICE_NAME"
```

#### Cloud Source Repositories queries

53. Cloud Source Repository logs

```
resource.type="csr_repository" AND
resource.labels.name="REPOSITORY_NAME"
```

#### Cloud SQL queries

54. Cloud SQL audit logs

```
resource.type="cloudsql_database" AND
resource.labels.database_id="DATABASE_ID" AND
log_id("cloudaudit.googleapis.com/activity")
```

55. Cloud SQL instance deletion logs

```
resource.type="cloudsql_database" AND
resource.labels.database_id="PROJECT_ID:INSTANCE_ID" AND
protoPayload.methodName="cloudsql.instances.delete" 
```

56. Cloud SQL MySQL error logs

```
resource.type="cloudsql_database" AND
log_id("cloudsql.googleapis.com/mysql.err")
```

57. Cloud SQL MySQL-based databases

```
resource.type="cloudsql_database" AND
resource.labels.database_id="DATABASE_ID" AND
log_id("cloudsql.googleapis.com/mysql")
```

58. Cloud SQL Postgres-based databases

```
resource.type="cloudsql_database" AND
resource.labels.database_id="DATABASE_ID" AND
log_id("cloudsql.googleapis.com/postgres.log")
```

59. Cloud SQL SQL Server error logs

```
resource.type="cloudsql_database" AND
log_id("cloudsql.googleapis.com/sqlserver.err")
```

60. Cloud SQL SQL Server-based databases

```
resource.type="cloudsql_database" AND
resource.labels.database_id="DATABASE_ID" AND
log_id("cloudsql.googleapis.com/sqlagent.out")
```

#### Cloud Storage queries

61. Cloud Storage bucket logs

```
resource.type="gcs_bucket" AND
resource.labels.bucket_name="BUCKET_NAME"
```

62. Cloud Storage bucket audit logs

```
resource.type="gcs_bucket" AND
logName:"cloudaudit.googleapis.com" 
```

63. Cloud Storage bucket creation logs

```
resource.type="gcs_bucket" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName="storage.buckets.create" 
```

64. Cloud Storage bucket deletion logs

```
resource.type="gcs_bucket" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName="storage.buckets.delete" 
```

65. Cloud Storage bucket IAM policy changes

```
resource.type="gcs_bucket" AND
resource.labels.bucket_name="BUCKET_NAME" AND
protoPayload.serviceName="storage.googleapis.com" AND
protoPayload.methodName="storage.setIamPermissions" 
```

#### Google Cloud Armor queries

66. Google Cloud Armor security policy logs

```
resource.type="http_load_balancer" AND
jsonPayload.enforcedSecurityPolicy.name="POLICY_NAME" 
```

67. Google Cloud Armor backend security policy deny logs

```
jsonPayload.enforcedSecurityPolicy.outcome="DENY" AND
jsonPayload.enforcedSecurityPolicy.name="BACKEND_POLICY_NAME" 
```

68. Google Cloud Armor backend security policy allow logs

```
jsonPayload.enforcedSecurityPolicy.outcome="ALLOW" AND
jsonPayload.enforcedSecurityPolicy.name="BACKEND_POLICY_NAME" 
```

69. Google Cloud Armor edge security policy deny logs

```
jsonPayload.enforcedEdgeSecurityPolicy.outcome="DENY" AND
jsonPayload.enforcedEdgeSecurityPolicy.name="EDGE_POLICY_NAME" 
```

70. Google Cloud Armor edge security policy allow logs

```
jsonPayload.enforcedEdgeSecurityPolicy.outcome="ALLOW" AND
jsonPayload.enforcedEdgeSecurityPolicy.name="EDGE_POLICY_NAME" 
```

#### Cloud Tasks queries

71. Cloud Tasks queue logs

```
resource.type="cloud_tasks_queue" AND
resource.labels.queue_id="QUEUE_ID"
```

#### Compute Engine queries

72. Compute Engine Admin Activity logs

```
resource.type="gce_instance" AND
log_id("cloudaudit.googleapis.com/activity")
```

73. Compute Engine firewall rule deletion

```
resource.type="gce_firewall_rule" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName:"firewalls.delete" 
```

74. Compute Engine VM syslogs

```
resource.type="gce_instance" AND
log_id("syslog") 
```

75. Compute Engine VM authlogs

```
resource.type="gce_instance" AND
log_id("authlog") 
```

76. Compute Engine Host Error

```
resource.type="gce_instance"
protoPayload.serviceName="compute.googleapis.com"
(protoPayload.methodName:"compute.instances.hostError"
OR
operation.producer:"compute.instances.hostError")
log_id("cloudaudit.googleapis.com/system_event")
resource.labels.instance_id="INSTANCE_ID"
 severity=INFO
    
```

77. Compute Engine Host Memory Alert

```
resource.type="gce_instance" AND
protoPayload.serviceName="compute.googleapis.com" AND
(jsonPayload.methodName:"compute.instances.host_event_notify"
OR
operation.producer:"compute.instances.host_event_notify") AND
log_id("cloudaudit.googleapis.com/host_event_notify") AND
resource.labels.instance_id="INSTANCE_ID" AND
severity=CRITICAL
    
```

78. Compute Engine Host Migrated

```
resource.type="gce_instance"
protoPayload.serviceName="compute.googleapis.com"
(protoPayload.methodName:
"compute.instances.migrateOnHostMaintenance"
OR
operation.producer:
"compute.instances.migrateOnHostMaintenance")
log_id("cloudaudit.googleapis.com/system_event")
resource.labels.instance_id="INSTANCE_ID"
severity=INFO 
```

79. Compute Engine VM Terminated/Preempted

```
resource.type="gce_instance"
protoPayload.methodName=~"compute\.instances\.(guestTerminate|preempted)"
log_id("cloudaudit.googleapis.com/system_event")
resource.labels.instance_id="INSTANCE_ID" 
```

80. Compute Engine VM terminated due to Scratch Disk Creation Failure

```
resource.type="gce_instance"
protoPayload.serviceName="compute.googleapis.com"
(protoPayload.methodName="compute.instances.scratchDiskCreationFailed"
OR
operation.producer:
"compute.instances.scratchDiskCreationFailed")
log_id("cloudaudit.googleapis.com/system_event")
resource.labels.instance_id="INSTANCE_ID"
severity=INFO 
```

81. Compute Engine VM Instance Created

```
resource.type="gce_instance"
protoPayload.methodName:"compute.instances.insert"
log_id("cloudaudit.googleapis.com/activity")
protoPayload.request.name="INSTANCE_NAME" 
```

82. Compute Engine VM Instance Deleted with Name

```
resource.type="gce_instance"
protoPayload.methodName:"compute.instances.delete"
log_id("cloudaudit.googleapis.com/activity")
protoPayload.resourceName:"INSTANCE_NAME" 
```

83. Compute Engine VM Instance Deleted with ID

```
resource.type="gce_instance"
protoPayload.methodName:"compute.instances.delete"
log_id("cloudaudit.googleapis.com/activity")
resource.labels.instance_id="INSTANCE_ID" 
```

84. Compute Engine VM Instance Restarted

```
resource.type="gce_instance"
protoPayload.methodName=~"compute\.instances\.(
stop|reset|automaticRestart|guestTerminate|
instanceManagerHaltForRestart)"
(log_id("cloudaudit.googleapis.com/activity")
OR log_id("cloudaudit.googleapis.com/system_event"))
resource.labels.instance_id="INSTANCE_ID" 
```

85. Compute Engine Shielded VM Boot Integrity Failure

```
resource.type="gce_instance"
log_id("compute.googleapis.com/shielded_vm_integrity")
jsonPayload.earlyBootReportEvent.policyEvaluationPassed="false"
resource.labels.instance_id="INSTANCE_ID" 
```

86. Compute Engine VM instance stopped by Guest OS

```
resource.type="gce_instance"
protoPayload.serviceName="compute.googleapis.com"
(protoPayload.methodName:"compute.instances.guestTerminate" OR
operation.producer:"compute.instances.guestTerminate")
log_id("cloudaudit.googleapis.com/system_event")
resource.labels.instance_id="INSTANCE_ID"
severity=INFO 
```

87. Compute Engine Shielded VM boot file was blocked

```
resource.type="gce_instance"
log_id("serialconsole.googleapis.com/serial_port_1_output")
textPayload:"Security Violation"
resource.labels.instance_id="INSTANCE_ID" 
```

88. Persistent Disk Created

```
resource.type="gce_disk" AND
protoPayload.methodName:"compute.disks.insert" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.resourceName: "PERSISTENT_DISK_NAME"
```

89. Nodes added in Sole Tenant Node

```
resource.type="gce_node_group"
log_id("cloudaudit.googleapis.com/activity")
protoPayload.methodName=~("compute.nodeGroups.addNodes"
OR "compute.nodeGroups.insert")
resource.labels.node_group_id="NODE_GROUP_ID"
severity=INFO
```

90. Autoscale events in Sole Tenant Node

```
resource.type="gce_node_group"
log_id("cloudaudit.googleapis.com/system_event")
protoPayload.methodName=~("compute.nodeGroups.deleteNodes"
OR "compute.nodeGroups.addNodes")
resource.labels.node_group_id="NODE_GROUP_ID"
```

91. Manual Snapshot Taken

```
resource.type="gce_snapshot"
log_id("cloudaudit.googleapis.com/activity")
protoPayload.methodName:"compute.snapshots.insert"
protoPayload.resourceName:"SNAPSHOT_NAME"
```

92. Scheduled Snapshot Taken

```
resource.type="gce_disk"
log_id("cloudaudit.googleapis.com/system_event")
protoPayload.methodName="ScheduledSnapshots"
protoPayload.response.operationType="createSnapshot"
protoPayload.response.targetLink="PERSISTENT_DISK_NAME"
```

93. Snapshot Schedule Created

```
resource.type="gce_resource_policy"
log_id("cloudaudit.googleapis.com/activity")
protoPayload.methodName:"compute.resourcePolicies.insert"
protoPayload.request.name="SCHEDULE_NAME"
```

94. Snapshot Schedule Attached

```
resource.type="gce_disk"
log_id("cloudaudit.googleapis.com/activity")
protoPayload.methodName:"compute.disks.addResourcePolicies"
protoPayload.request.resourcePolicys:"SCHEDULE_NAME"
protoPayload.resourceName:"PERSISTENT_DISK_NAME"
```

95. Quota Exceeded

```
resource.type="gce_instance_group"
resource.labels.instance_group_name="INSTANCE_GROUP_NAME"
jsonPayload.healthCheckProbeResult.healthState="UNHEALTHY"
```

96. Query instance group members within a time frame in UTC time format

```
resource.type="gce_instance_group_manager"
resource.labels.instance_group_manager_name="INSTANCE_GROUP_NAME"
jsonPayload.@type=
"type.googleapis.com/compute.InstanceGroupManagerEvent"
jsonPayload.instanceHealthStateChange.detailedHealthState="HEALTHY"
timestamp >= START_TIME timestamp  END_TIME 
```

97. Instances added to Instance Group

```
resource.type="gce_instance_group"
protoPayload.methodName:"compute.instanceGroups.addInstances"
log_id("cloudaudit.googleapis.com/activity")
resource.labels.instance_group_name="INSTANCE_GROUP_NAME"
```

98. Instances removed from Instance Group

```
resource.type="gce_instance_group"
protoPayload.methodName:"compute.instanceGroups.removeInstances"
log_id("cloudaudit.googleapis.com/activity")
resource.labels.instance_group_name="INSTANCE_GROUP_NAME"
```

99. Instance template set or updated

```
resource.type="gce_instance_group_manager"
log_id("cloudaudit.googleapis.com/activity")
protoPayload.methodName=
"v1.compute.instanceGroupManagers.setInstanceTemplate"
resource.labels.instance_group_manager_name="INSTANCE_GROUP_MANAGER"
```

100. Firewall rule deleted

```
resource.type="gce_firewall_rule"
log_id("cloudaudit.googleapis.com/activity")
protoPayload.methodName:"firewalls.delete"
```

101. Firewall logs

```
resource.type="gce_subnetwork"
log_id("compute.googleapis.com/firewall")
jsonPayload.instance.vm_name="INSTANCE_NAME"
```

#### Dataflow queries

102. Errors and warnings in Dataflow workers

```
resource.type="dataflow_step" AND
log_id("dataflow.googleapis.com/worker") AND
severity>=WARNING 
```

103. Dataflow job activity logs

```
resource.type="dataflow_step" AND
log_id("cloudaudit.googleapis.com/activity") 
```

104. Dataflow job message and launcher logs

```
resource.type="dataflow_step" AND
(log_id("dataflow.googleapis.com/job-message")
OR log_id("dataflow.googleapis.com/launcher")) AND
resource.labels.job_id="JOB_ID" 
```

105. Dataflow worker logs for a specific job

```
resource.type="dataflow_step" AND
log_id("dataflow.googleapis.com/worker") AND
resource.labels.job_id="JOB_ID" 
```

#### Google Cloud Observability queries

106. Log sink activities

```
resource.type="logging_sink" AND
log_id("cloudaudit.googleapis.com/activity")
```

107. Log-based metric create or update activities

```
resource.type="metric" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName:(UpdateLogMetric OR CreateLogMetric)
```

108. Uptime URL checks for a host

```
resource.type="uptime_url" AND
resource.labels.host="URL"
```

#### Identity and Access Management queries

109. Service account creation logs

```
resource.type="service_account" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName="google.iam.admin.v1.CreateServiceAccount" 
```

110. Service account creation key logs

```
resource.type="service_account" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName="google.iam.admin.v1.CreateServiceAccountKey" 
```

111. Set access control policy logs

```
resource.type="project" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName="SetIamPolicy" 
```

112. External principal granted access to organization

```
resource.type="project" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.@type="type.googleapis.com/google.cloud.audit.AuditLog" AND
protoPayload.request.@type:"IamPolicy" AND
protoPayload.serviceData.policyDelta.bindingDeltas.member:* AND NOT
protoPayload.serviceData.policyDelta.bindingDeltas.member:"@DOMAIN_NAME.com" 
```

113. Resource creation, modification, or deletion

```
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName:("create" OR "delete" OR "update")
```

114. Role granted to principal

```
log_id("cloudaudit.googleapis.com/activity") AND
resource.type="project" AND
protoPayload.serviceName="cloudresourcemanager.googleapis.com" AND
protoPayload.methodName="SetIamPolicy" AND
protoPayload.serviceData.policyDelta.bindingDeltas.action="Add" AND
protoPayload.serviceData.policyDelta.bindingDeltas.member:"EMAIL_ID" 
```

115. Role removed from principal

```
log_id("cloudaudit.googleapis.com/activity") AND
resource.type="project" AND
protoPayload.serviceName="cloudresourcemanager.googleapis.com" AND
protoPayload.methodName="SetIamPolicy" AND
protoPayload.serviceData.policyDelta.bindingDeltas.action="Remove" AND
protoPayload.serviceData.policyDelta.bindingDeltas.member:"EMAIL_ID" 
```

116. Permission updated in a custom role

```
log_id("cloudaudit.googleapis.com/activity") AND
resource.type="iam_role" AND
protoPayload.serviceName="iam.googleapis.com" AND
protoPayload.methodName:"UpdateRole" AND
resource.labels.role_name:"ROLE_ID" 
```

117. Project created, deleted, or undeleted

```
log_id("cloudaudit.googleapis.com/activity") AND
resource.type=("folder" OR "project") AND
protoPayload.serviceName="cloudresourcemanager.googleapis.com" AND
protoPayload.methodName=~"(Create|Delete|Undelete)Project" AND
resource.labels.project_id="PROJECT_ID" 
```

118. Organization policy constraint enforced

```
log_id("cloudaudit.googleapis.com/activity") AND
resource.type="audited_resource" AND
protoPayload.serviceName="orgpolicy.googleapis.com" AND
protoPayload.request.policy.name:"CONSTRAINT_NAME" AND
protoPayload.request.policy.spec.rules.enforce="true" 
```

119. Organization policy dry-run violations

```
(protoPayload.policyViolationInfo.orgPolicyViolationInfo:* OR
protoPayload.metadata.@type=
"type.googleapis.com/google.cloud.audit.OrgPolicyDryRunAuditMetadata") 
```

#### Kubernetes-related queries / Cluster-level queries

120. Google Kubernetes Engine cluster operations

```
resource.type="gke_cluster" AND
log_id("cloudaudit.googleapis.com/activity")
```

121. Google Kubernetes Engine cluster creation

```
resource.type="gke_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName="google.container.v1.ClusterManager.CreateCluster"
      
```

122. Kubernetes cluster deployment

```
resource.type="k8s_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName:"deployments"
      
```

123. Kubernetes cluster authentication failure

```
resource.type="k8s_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.authenticationInfo.principalEmail="system:anonymous"
      
```

124. Kubernetes cluster operations and events in us-central1-b

```
resource.type="k8s_cluster" AND
resource.labels.location="us-central1-b"
      
```

125. Kubernetes pod requests from users

```
resource.type="k8s_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName:"io.k8s.core.v1.pods" AND
protoPayload.authenticationInfo.principalEmail="USER_EMAIL"
      
```

126. Kubernetes events

```
resource.type="k8s_cluster" AND
log_id("events")
      
```

127. Kubernetes Endpoints update

```
resource.type="k8s_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.request.kind="Endpoints"
      
```

128. Kubernetes control plane logs

```
resource.type="k8s_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.serviceName="k8s.io"
      
```

129. Kubernetes Engine control plane logs

```
resource.type="k8s_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.serviceName="container.googleapis.com"
      
```

130. Pod deletion

```
resource.type="k8s_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName=~"io\.k8s\.core\.v1\.pods\.(create|delete)"
      
```

131. Kubernetes pod audit logs from control plane

```
resource.type="k8s_cluster" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.resourceName="core/v1/namespaces/POD_NAMESPACE/pods/POD_NAME
      
```

132. Kubernetes pod evictions

```
resource.type="k8s_cluster" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName="io.k8s.core.v1.pods.eviction.create"
      
```

133. Kubernetes node audit logs from the control plane

```
resource.type="k8s_cluster" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName:"io.k8s.core.v1.nodes"
      
```

134. Kubernetes cluster control plane for Addon Manager Activity

```
resource.type="k8s_cluster" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.authenticationInfo.principalEmail="system:addon-manager"
      
```

135. Kubernetes control plane errors (excluding Conflict, which is normal)

```
resource.type="k8s_cluster" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.status.message!="Conflict" AND
protoPayload.status.code!=0
      
```

136. Ingress Controller events

```
resource.type="k8s_cluster" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("events") AND
jsonPayload.source.component="loadbalancer-controller"
      
```

137. Service Controller events (kube-controller-manager)

```
resource.type="k8s_cluster" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("events") AND
jsonPayload.source.component="service-controller"
      
```

138. Cluster Autoscaler events

```
resource.type="k8s_cluster" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("events") AND
jsonPayload.source.component="cluster-autoscaler"
      
```

#### Kubernetes-related queries / Pod-level queries

139. Query pod during creation

```
resource.type="k8s_pod" AND
resource.labels.pod_name="POD_NAME" AND
log_id("events")
      
```

140. Query pod terminated due to resource pressure

```
resource.type="k8s_pod" AND
        log_id("events") AND
        jsonPayload.reason="Evicted"
      
```

141. Scheduler events

```
resource.type="k8s_pod" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("events") AND
jsonPayload.source.component="default-scheduler"
      
```

142. Scheduler events (preemptions)

```
resource.type="k8s_pod" AND
resource.labels.location="CLUSTER_LOCATION" AND
resource.labels.cluster_name="CLUSTER_NAME" AND
log_id("events") AND
jsonPayload.source.component="default-scheduler" AND
jsonPayload.reason="Preempted"
      
```

#### Kubernetes-related queries / Node-level queries

143. Node events

```
resource.type="k8s_node" AND
log_id("events")
      
```

144. Looking at Kube-proxy logs

```
resource.type="k8s_node" AND
log_id("kube-proxy")
      
```

145. Looking at dockerd logs

```
resource.type="k8s_node" AND
log_id("container-runtime")
      
```

146. Looking at kubelet errors or failures

```
resource.type="k8s_node" AND
log_id("kubelet") AND
jsonPayload.MESSAGE:("error" OR "fail")
      
```

147. Looking at node logs for GKE system logs

```
resource.type = "k8s_node"
logName:( "logs/container-runtime" OR
"logs/docker" OR
"logs/kube-container-runtime-monitor" OR
"logs/kube-logrotate" OR
"logs/kube-node-configuration" OR
"logs/kube-node-installation" OR
"logs/kubelet" OR
"logs/kubelet-monitor" OR
"logs/node-journal" OR
"logs/node-problem-detector")
      
```

#### Kubernetes-related queries / Namespace queries

148. Container and pod logs for GKE system logs

```
resource.type = ("k8s_container" OR "k8s_pod")
resource.labels.namespace_name = (
"cnrm-system" OR
"config-management-system" OR
"gatekeeper-system" OR
"gke-connect" OR
"gke-system" OR
"istio-system" OR
"knative-serving" OR
"monitoring-system" OR
"kube-system")
      
```

#### Kubernetes-related queries / Container queries

149. Stdout container logs across all pods and containers in a cluster

```
resource.type="k8s_container" AND
log_id("stdout")
      
```

150. Container error logs across all pods and containers in a cluster

```
resource.type="k8s_container" AND
log_id("stderr") AND
severity=ERROR
      
```

151. Container error logs for a pod with a specific name

```
resource.type="k8s_container" AND
resource.labels.pod_name="POD_NAME" AND
severity=ERROR
      
```

152. Container error logs for a specific container in a specific pod

```
resource.type="k8s_container" AND
resource.labels.pod_name="POD_NAME" AND
resource.labels.container_name="server" AND
severity=ERROR
      
```

153. Container error logs for a specific namespace and container

```
resource.type="k8s_container" AND
resource.labels.namespace_name="istio-system" AND
resource.labels.container_name="egressgateway" AND
severity=ERROR
      
```

154. Container logs for a pod with a specific label

```
resource.type="k8s_container" AND
labels."k8s-pod/app"="loadgenerator" AND
severity=ERROR
      
```

155. Container error logs for pods running on a specific node

```
resource.type="k8s_container" AND
labels."compute.googleapis.com/resource_name"="NODE_NAME" AND
severity=ERROR
      
```

156. Container logs for a pod with a label generated using skaffold

```
resource.type="k8s_container" AND
labels."k8s-pod/app"="loadgenerator" AND
labels."k8s-pod/skaffold_dev/run-id"="SKAFFOLD_RUN_ID"
severity=ERROR
      
```

157. Container error logs for a specific pod containing a POST in the textPayload

```
resource.type="k8s_container" AND
resource.labels.pod_name="POD_NAME" AND
textPayload:"POST" AND
severity=ERROR
      
```

158. Container error logs for a specific pod containing a GET in the structured JSON

```
resource.type="k8s_container" AND
resource.labels.pod_name="POD_NAME" AND
jsonPayload."http.req.method"="GET" AND
severity=ERROR
      
```

159. Container errors logs in the kube-system namespace

```
resource.type="k8s_container" AND
resource.labels.namespace_name="kube-system" AND
severity=ERROR
      
```

160. Container error in the container insights log

```
resource.type="k8s_container" AND
log_id("clouderrorreporting.googleapis.com/insights")
      
```

161. Kubernetes container logs

```
resource.type="k8s_container" AND
resource.labels.container_name="CONTAINER_NAME"
      
```

#### Kubernetes-related queries / Control plane queries

162. Kubernetes API server logs

```
resource.type="k8s_control_plane_component"
resource.labels.component_name="apiserver"
resource.labels.location="CLUSTER_LOCATION"
resource.labels.cluster_name="CLUSTER_NAME"
      
```

163. Kubernetes Scheduler logs

```
resource.type="k8s_control_plane_component"
resource.labels.component_name="scheduler"
resource.labels.location="CLUSTER_LOCATION"
resource.labels.cluster_name="CLUSTER_NAME"
      
```

164. Kubernetes Controller Manager logs

```
resource.type="k8s_control_plane_component"
resource.labels.component_name="controller-manager"
resource.labels.location="CLUSTER_LOCATION"
resource.labels.cluster_name="CLUSTER_NAME"
      
```

#### Kubernetes-related queries / TPU workload queries

165. Stdout container logs across all TPU nodes with the same prefix

```
resource.type="k8s_container" AND
labels."compute.googleapis.com/resource_name"=~"TPU_NODE_PREFIX.*" AND
log_id("stdout")
      
```

166. Container error logs across all TPU nodes with the same prefix

```
resource.type="k8s_container" AND
labels."compute.googleapis.com/resource_name"=~"TPU_NODE_PREFIX.*" AND
log_id("stderr") AND
severity=ERROR
      
```

167. Stdout container logs from the same GKE Job

```
resource.type="k8s_container" AND
labels."k8s-pod/batch.kubernetes.io/job-name" = "JOB_NAME" AND
log_id("stdout")
      
```

168. Container error logs from the same GKE Job

```
resource.type="k8s_container" AND
labels."k8s-pod/batch.kubernetes.io/job-name"="JOB_NAME" AND
log_id("stderr") AND
severity=ERROR
      
```

169. Stdout container logs from the same GKE JobSet

```
resource.type="k8s_container" AND
labels."k8s-pod/jobset_sigs_k8s_io/jobset-name"="JOBSET_NAME" AND
log_id("stdout")
      
```

170. Container error logs from the same GKE JobSet

```
resource.type="k8s_container" AND
labels."k8s-pod/jobset_sigs_k8s_io/jobset-name"="JOBSET_NAME" AND
log_id("stderr") AND
severity=ERROR
      
```

#### Managed Service for Apache Airflow queries

171. Managed Service for Apache Airflow environment build logs

```
resource.type="cloud_composer_environment" AND
resource.labels.location="LOCATION" AND
resource.labels.environment_name="ENVIRONMENT_NAME" AND
log_id("build-log") 
```

172. Managed Service for Apache Airflow composer-agent logs

```
resource.type="cloud_composer_environment" AND
resource.labels.location="LOCATION" AND
resource.labels.environment_name="ENVIRONMENT_NAME" AND
log_id("composer-agent") 
```

173. Managed Service for Apache Airflow DAG processor manager logs

```
resource.type="cloud_composer_environment" AND
resource.labels.location="LOCATION" AND
resource.labels.environment_name="ENVIRONMENT_NAME" AND
log_id("dag-processor-manager") 
```

174. Managed Service for Apache Airflow Cloud Storage syncd logs

```
resource.type="cloud_composer_environment" AND
resource.labels.location="LOCATION" AND
resource.labels.environment_name="ENVIRONMENT_NAME" AND
log_id("gcs-syncd") 
```

175. Managed Service for Apache Airflow Airflow monitoring logs

```
resource.type="cloud_composer_environment" AND
resource.labels.location="LOCATION" AND
resource.labels.environment_name="ENVIRONMENT_NAME" AND
log_id("airflow-monitoring") 
```

176. Managed Service for Apache Airflow Airflow scheduler logs

```
resource.type="cloud_composer_environment" AND
resource.labels.location="LOCATION" AND
resource.labels.environment_name="ENVIRONMENT_NAME" AND
log_id("airflow-scheduler") 
```

177. Managed Service for Apache Airflow Airflow webserver logs

```
resource.type="cloud_composer_environment" AND
resource.labels.location="LOCATION" AND
resource.labels.environment_name="ENVIRONMENT_NAME" AND
log_id("airflow-webserver") 
```

178. Managed Service for Apache Airflow Airflow worker logs

```
resource.type="cloud_composer_environment" AND
resource.labels.location="LOCATION" AND
resource.labels.environment_name="ENVIRONMENT_NAME" AND
log_id=~"airflow-(k8s-)?worker" 
```

#### Managed Service for Apache Spark queries

179. Managed Service for Apache Spark Hadoop logs

```
resource.type="cloud_dataproc_cluster" AND
jsonPayload.class:"org.apache.hadoop.mapreduce" 
```

180. Managed Service for Apache Spark cluster creation logs

```
resource.type="cloud_dataproc_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName:"ClusterController.CreateCluster" AND
resource.labels.cluster_name="DP_CLUSTER_NAME" 
```

181. Managed Service for Apache Spark cluster deletion logs

```
resource.type="cloud_dataproc_cluster" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName:"ClusterController.DeleteCluster" AND
resource.labels.cluster_name="DP_CLUSTER_NAME" 
```

#### Networking queries

182. Firewall - all logs

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/firewall")
```

183. Firewall logs for a given country

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/firewall") AND
jsonPayload.remote_location.country=COUNTRY_ISO_ALPHA_3
```

184. Firewall logs from a VM

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/firewall") AND
jsonPayload.instance.vm_name="INSTANCE_NAME"
```

185. Firewall subnet logs

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/firewall") AND
resource.labels.subnetwork_name="SUBNET_NAME"
```

186. Compute Engine subnetwork traffic logs to a subnet

```
resource.type="gce_subnetwork" AND
ip_in_net(jsonPayload.connection.dest_ip, "SUBNET_IP")
```

187. VPC Flow Logs

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/vpc_flows")
```

188. VPC Flow Logs for specific port and protocol

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/vpc_flows") AND
jsonPayload.connection.src_port="PORT_ID" AND
jsonPayload.connection.protocol="PROTOCOL"
```

189. VPC Flow Logs for specific subnet

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/vpc_flows") AND
resource.labels.subnetwork_name="SUBNET_NAME"
```

190. VPC Flow Logs for specific subnet prefix

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/vpc_flows") AND
ip_in_net(jsonPayload.connection.dest_ip, "SUBNET_IP")
```

191. VPC Flow Logs for a specific VM

```
resource.type="gce_subnetwork" AND
log_id("compute.googleapis.com/vpc_flows") AND
jsonPayload.src_instance.vm_name="VM_NAME"
```

192. VPC Flow Logs for all egress traffic from a VPC network

```
log_id("compute.googleapis.com/vpc_flows") AND
jsonPayload.reporter="SRC" AND
jsonPayload.src_vpc.vpc_name="VPC_NAME" AND
(jsonPayload.dest_vpc.vpc_name!="VPC_NAME" OR NOT
jsonPayload.dest_vpc:*)
```

193. VPC Flow Logs for only egress traffic from a subnet

```
log_id("compute.googleapis.com/vpc_flows") AND
jsonPayload.reporter="SRC" AND
jsonPayload.src_vpc.subnetwork_name="SUBNET_NAME" AND
(jsonPayload.dest_vpc.subnetwork_name!="SUBNET_NAME" OR NOT
jsonPayload.dest_vpc.subnetwork_name:*)
```

194. Cloud VPN gateway logs

```
resource.type="vpn_gateway" AND
resource.labels.gateway_id="GATEWAY_ID"
```

195. Cloud VPN IKE (Phase 1) authentication events

```
resource.type="vpn_gateway" AND
("generating IKE_AUTH request" OR "parsed IKE_AUTH response")
```

196. Cloud VPN Phase 2 (Child SA) events

```
resource.type="vpn_gateway" AND
"CHILD_SA"
```

197. HTTP Load Balancer 5xx errors

```
resource.type="http_load_balancer" AND
httpRequest.status>=500
```

198. HTTP Load Balancer requests to PHPMyAdmin

```
resource.type="http_load_balancer" AND
httpRequest.request_url:"phpmyadmin"
```

199. Internal HTTP(S) Load Balancer logs

```
resource.type="internal_http_lb_rule"
```

200. Load balancing health check failure logs

```
log_id("compute.googleapis.com/healthchecks") AND
jsonPayload.healthCheckProbeResult.previousDetailedHealthState="HEALTHY" AND
jsonPayload.healthCheckProbeResult.detailedHealthState="TIMEOUT"
```

#### Security Command Center queries

201. Security Command Center vulnerability scanner requests

```
httpRequest.userAgent="TsunamiSecurityScanner"
```

202. Security Command Center scanner requests blocked by access controls (HTTP 403)

```
httpRequest.userAgent="TsunamiSecurityScanner" AND
httpRequest.status=403
```

203. Exclude Security Command Center vulnerability scanner requests

```
NOT httpRequest.userAgent="TsunamiSecurityScanner"
```

204. Security Command Center Admin Activity audit logs

```
protoPayload.serviceName="securitycenter.googleapis.com" AND
log_id("cloudaudit.googleapis.com/activity")
```

205. All Security Command Center audit logs

```
protoPayload.serviceName="securitycenter.googleapis.com"
```

#### Security queries

206. Audit logs—all

```
logName:"cloudaudit.googleapis.com"
```

207. Audit logs- Access Transparency (AXT)

```
log_id("cloudaudit.googleapis.com/access_transparency")
```

208. Audit logs- Admin Activity

```
log_id("cloudaudit.googleapis.com/activity")
```

209. Audit logs- Data Access

```
log_id("cloudaudit.googleapis.com/data_access")
```

210. Audit logs- System Event

```
log_id("cloudaudit.googleapis.com/system_event")
```

211. Cloud Key Management Service key version destruction

```
resource.type="cloudkms_cryptokeyversion" AND
log_id("cloudaudit.googleapis.com/activity") AND
protoPayload.methodName="DestroyCryptoKeyVersion" AND
resource.labels.crypto_key_id="KMS_KEY_NAME" 
```

212. Secret Manager secret lifecycle events

```
(resource.type="audited_resource" AND
log_id("cloudaudit.googleapis.com/activity") AND protoPayload.methodName=
~"google.cloud.secretmanager.v1.SecretManagerService.(Create|Delete)Secret") OR
(resource.type="secretmanager.googleapis.com/Secret" AND
log_id("secretmanager.googleapis.com/secret_event") AND
jsonPayload.@type=
"type.googleapis.com/google.cloud.secretmanager.logging.v1.SecretEvent") 
```

213. VPC Service Controls policy violations for a service

```
log_id("cloudaudit.googleapis.com/policy") AND
resource.type="audited_resource" AND
protoPayload.metadata.@type=
"type.googleapis.com/google.cloud.audit.VpcServiceControlAuditMetadata" AND
protoPayload.serviceName="SERVICE_NAME" AND
severity=ERROR 
```

214. VPC Service Controls policy violations from a caller IP address

```
log_id("cloudaudit.googleapis.com/policy") AND
resource.type="audited_resource" AND
protoPayload.metadata.@type=
"type.googleapis.com/google.cloud.audit.VpcServiceControlAuditMetadata" AND
protoPayload.requestMetadata.callerIp="CALLER_IP" AND
severity=ERROR 
```

215. VPC Service Controls policy violation details by unique ID

```
log_id("cloudaudit.googleapis.com/policy") AND
resource.type="audited_resource" AND
protoPayload.metadata.@type=
"type.googleapis.com/google.cloud.audit.VpcServiceControlAuditMetadata" AND
protoPayload.metadata.vpcServiceControlsUniqueId="UNIQUE_ID" AND
severity=ERROR 
```

216. Audit log configuration removal

```
log_id("cloudaudit.googleapis.com/activity") AND
resource.type=("organization" OR "project" OR "folder") AND
protoPayload.serviceData.policyDelta.auditConfigDeltas.action="REMOVE" 
```

217. Audit log configuration addition

```
log_id("cloudaudit.googleapis.com/activity") AND
resource.type=("organization" OR "project" OR "folder") AND
protoPayload.serviceData.policyDelta.auditConfigDeltas.action="ADD" 
```

218. Log bucket view access queries

```
resource.type="logging_log" AND
protoPayload.authorizationInfo.permission="logging.views.access" AND
protoPayload.methodName="google.logging.v2.LoggingServiceV2.AggregateLogs" AND
protoPayload.authorizationInfo.resource=
"projects/PROJECT_ID/locations/global/buckets/BUCKET_NAME/views/_AllLogs" 
```

#### Spanner queries

219. Cloud Spanner logs for a specific spanner instance

```
resource.type="spanner_instance" AND
resource.labels.instance_id="SPANNER_INSTANCE"
```

#### Third-party application queries

220. Apache logs

```
resource.type="gce_instance" AND
(logName:"/apache-access" OR logName:"/apache-error")
```

221. Cassandra logs

```
resource.type="gce_instance" AND
log_id("cassandra")
```

222. Chef logs

```
resource.type="gce_instance" AND
logName:"projects/PROJECT_ID/logs/chef-"
```

223. Gitlab logs

```
resource.type="gce_instance"
logName:"projects/PROJECT_ID/logs/gitlab-" 
```

224. Jenkins logs

```
resource.type="gce_instance" AND
log_id("jenkins")
```

225. Jetty logs

```
resource.type="gce_instance" AND
logName:"projects/PROJECT_ID/logs/jetty-"
```

226. Joomla logs

```
resource.type="gce_instance" AND
log_id("joomla")
```

227. Linux syslogs

```
resource.type="gce_instance" AND
log_id("syslog")
```

228. Magneto logs

```
resource.type="gce_instance" AND
logName:"projects/PROJECT_ID/logs/magneto-"
```

229. Mediawiki logs

```
resource.type="gce_instance" AND
log_id("mediawiki")
```

230. memcached logs

```
resource.type="gce_instance" AND
log_id("memcached")
```

231. MongoDB logs

```
resource.type="gce_instance" AND
log_id("mongodb")
```

232. MySQL logs

```
resource.type="gce_instance" AND
log_id("mysql")
```

233. Nginx logs

```
resource.type="gce_instance" AND
logName:"projects/PROJECT_ID/logs/nginx-"
```

234. PostgreSQL logs

```
resource.type="gce_instance" AND
log_id("postgresql")
```

235. Puppet logs

```
resource.type="gce_instance" AND
logName:"projects/PROJECT_ID/logs/puppet-"
```

236. RabbitMQ logs

```
resource.type="gce_instance" AND
logName:"projects/PROJECT_ID/logs/rabbitmq-"
```

237. Redmine logs

```
resource.type="gce_instance" AND
log_id("redmine")
```

238. Salt logs

```
resource.type="gce_instance" AND
logName:"projects/PROJECT_ID/logs/salt-"
```

239. Slow MySQL queries

```
resource.type="gce_instance" AND
log_id("mysql-slow")
```

240. Solr logs

```
resource.type="gce_instance" AND
log_id("solr")
```

241. SugarCRM logs

```
resource.type="gce_instance" AND
log_id("sugarcrm")
```

242. Tomcat logs

```
resource.type="gce_instance" AND
log_id("tomcat")
```

243. Zookeeper logs

```
resource.type="gce_instance" AND
log_id("zookeeper")
```


## 8. What the Logs Explorer adds on top of the API

All [EXPLORER] unless noted.

1. **Layout.** Five parts: primary toolbar, **Query** pane, **Fields** pane, **Timeline**, **Query results** pane.
2. **Primary toolbar.** **Query library**, **Share link**, **Preferences**, **Time-range selector**, **Stream logs**, **Learn**.
3. **Fields pane.** "The entries in this pane show exact counts of matching log entries unless the query volume is too large to complete within the latency target without sampling. When sampling is required, the entries show estimated counts and an indicator appears next to the **Fields** title." Sections: **Pinned**, **System metadata** (always Resource type and Severity; sometimes **Workload / Service**, **Application**, **Project ID**), **Frequent fields** ("the most frequent `json_payload` fields in the current query results"). Clicking a value adds it to the query (`severity=ERROR`); **Clear** removes it. **Pin to Fields pane** from an expanded entry's value menu. Cannot be pinned: time fields (`receiveTimestamp`, `protoPayload.startTime`), high-cardinality fields (`insertId`, `protoPayload.latency`), paths with array indexes (`protoPayload.authorizationInfo[0].resource`).
   - Where the counts come from: the page does not say, and **no public method returns them**. [DISC] lists every v2 method (entries: only `list`, `tail`, `write`, `copy`); there is no count, aggregate, histogram or field-statistics method. The documented route to exact counts is SQL in Observability Analytics.
4. **Timeline (histogram).** "shows exact counts of log entries received in a time interval unless the query volume is too large to complete within the latency target without sampling … Estimates from samples are accurate for log data that has consistent patterns; however, sampling can miss rare events and overestimate counts when log data is bursty." Each bar has three colours: blue = Default, Debug, Info, Notice; yellow = Warning; red = Error, Critical, Alert, Emergency. Hover a bar → summary with counts, **Scroll to time**, **Zoom to time**. Controls: time handles (then **Run query**), **Forward**, **Backward**, **Zoom in**, **Zoom out**, **Collapse timeline**. "Timeline modifications are restricted to the past 30 days, ending at the current time. Time controls are disabled if your query expression already contains `timestamp` filters."
   - **There is no public API for histogram counts** (same evidence as item 3). A client must count entries it has fetched, sample, or use Observability Analytics SQL on an upgraded bucket.
5. **Scroll to time** moves the results without re-running the query; **Zoom to time** re-runs it for the bar's range (disabled when the query has `timestamp`).
6. **Summary fields.** Chips at the start of each entry line. Default ones depend on the results; custom ones are any `LogEntry` field (**Preferences → Manage summary fields**), with auto-correction of quoting (`jsonPayload.id-field` → `jsonPayload."id-field"`), optional truncation to N characters from the start or the end, hover shows the full value. **Show summary chips** toggle; **Hide summary field** per chip. Saved with a saved query (`summaryFields`, `summaryFieldStart`, `summaryFieldEnd` in [DISC]).
7. **Value menu on an expanded entry.** **Show matching entries**, **Hide matching entries**, **Pin to Fields pane**. "Add field to summary line" is NOT named on the pages read: UNCONFIRMED as a menu label (the console has had it; the docs describe only the Manage summary fields dialog).
8. **Pin a log entry.** Hover → **Pin**. It stays centred, darker background, pin icon, and a pin on the timeline. If a new query excludes it, the user is asked to unpin. Pin menu: **Same resource.type**, **Same resource.labels**, **Same trace**, **Show all**. Timeline pin menu: **Scroll to log entry**, **Zoom to log entry**, **Unpin**.
9. **Trace.** Trace icon when `trace` is set; latency chip too when a latency field exists. Menu: **View trace details** ("only available when `traceSampled` is true"), **Show all logs for this trace** (adds `trace` = the entry's trace), **Show only traced requests** (adds `traceSampled` = `True`).
10. **Correlate by** ([BUILD], [CORR]). Filter menu that nests child entries under the parent request entry. Needs: same `trace` value, each entry a different `logName`, parent timestamp not later than children.
11. **Gemini.** Button on an expanded entry is **Investigate log** (Gemini Cloud Assist, Preview): sends the entry text, returns a summary; for severity ≥ ERROR possible causes and fixes. "Explain this log entry" as a label: UNCONFIRMED (older name; the page for it returned 404).
12. **Streaming.** **Stream logs** shows entries "as Logging stores them in log buckets", filtered by the query. Stops with **Stop stream** or by scrolling; then **Restart streaming** ([STREAM]). How the console implements it (tail or polling) is not stated: UNCONFIRMED.
13. **Download.** **Actions → Download**: CSV or JSON; "You can download up to 10,000 log entries, provided the time to query the log entries and perform the download can complete within the timeout". Field **Maximum log entries**. Targets: computer, Google Drive, new tab. Needs `logging.logEntries.download` or `logging.logEntries.list`.
14. **Actions menu also has** **Highlight in results**, **Create metric**, **Create sink**, **Create log alert**, **Manage alerts**. Toolbar also **Hide similar entries** (named only in troubleshooting).
15. **Share link.** A shortened URL of the query; "has the corresponding absolute time range". Per entry: **Copy** → JSON or a link; opening the link pins that entry.
16. **Query library.** Tabs: recent ("the last 10,000 unique queries over a 30-day period"), **Saved** (private or shared with the project; name ≤ 64 characters; description; summary fields), **Suggested** (may be empty, may return nothing), and Google's library by product. Each row: **Run**, **Stream**, **More options**. API: `savedQueries.{create,list,get,patch,delete}`, `recentQueries.list` under `projects/[P]/locations/[L]` ([DISC]); `visibility` `PRIVATE` or `SHARED`. Sharing needs `roles/logging.admin`.
17. **Observability Analytics (SQL).** **Analyze results** opens it with the query translated to SQL. Only shown when the queried view's bucket is upgraded. Needs ([ANALYTICS]): bucket created at project level, unlocked (unless `_Required`), no pending updates; backfill of older entries "might take several days"; no cross-project or cross-region queries; a linked BigQuery dataset is optional. Not available through the v2 REST methods in [DISC] as a query-execution call: UNCONFIRMED which public API runs the SQL.
18. **Time-range selector** ([BUILD]). "select from preset time options, specify a custom start and end time, or center the time range around a specific timestamp" (the "Jump to time" menu is named in [LQL]). The only preset named is **Last 1 week**. The full preset list and the default (commonly 1 hour) are UNCONFIRMED. A `timestamp` expression in the query disables the selector.
19. **Jump to now.** "To perform a forced refresh of your query results to include the current time, click **Jump to now**."
20. **"Extend time"**: not on any page read. UNCONFIRMED (the console shows such a button when a search finds nothing in the range; no primary source found).
21. **Time zone.** "You can also set your time zone preferences by using the time-range selector." ([BUILD]) **Preferences → Format** sets the Time column: "Date, time, and timezone", "Date and time (default)", "Time only".
22. **Other preferences.** Show or hide Timeline and Fields panes, sort order of entries, **Wrap lines** ("up to 10 lines for each log entry"; default one truncated line, blanks kept).
23. **Keyboard shortcuts.** None documented on the pages read, except "click **Run query** or press the **Enter** key" in the search box ([BUILD]). UNCONFIRMED: the editor's run shortcut.
24. **"Search all fields" box** ([BUILD]). Text becomes query language and is added to the query:
    - bare words → `SEARCH("hello world")`: tokens, any order, case-insensitive, no partial words;
    - backticks → ``SEARCH("`hello world`")``: exact phrase on token boundaries;
    - double quotes → substring global restriction, case-insensitive, slower;
    - case-sensitive only by regular expression;
    - `AND`, `OR`, `NOT` in capitals work; parentheses do **not** group there ("Parentheses are parsed like any other character"); `request AND localhost OR client` becomes ``SEARCH("`request`")`` AND (``SEARCH("`localhost`")`` OR `SEARCH("client")`).
25. **Filter menus** ([BUILD]). **Resource** (one type, zero or more labels, joined with AND), **Log name** (several, OR), **Severity** (several, OR), **Correlate by**. "The options in the **Resource** and **Log name** menus are derived from the log entries that are stored". API for log names: `logs.list` and `…views.logs.list` ([DISC]). **Show query** toggles the editor.
26. **Compute Engine names.** For `gce_instance`, `gce_network` the console shows the resource name with the ID as subtext; the entry itself only has the ID.
27. **Monitoring links.** Resource chip menu: **View monitoring details**, **View in Monitoring**, **View in GKE** / **View in Compute Engine**.

## 9. Traces

1. Link field: `trace` ([TRACE]). "Preferred format: `TRACE_ID`. Legacy format: `projects/PROJECT_ID/traces/TRACE_ID`". Both occur in real data, so match both.
2. `spanId`: 16-character hex ("an ID of `74`" → `000000000000004a`). `traceSampled`: whether the trace was stored. "it's possible that a log entry is created when the trace itself isn't captured", so a trace link can lead nowhere; the console only offers **View trace details** when `traceSampled` is true ([EXPLORER]).
3. Sources of the value: OpenTelemetry context, W3C `traceparent`, or `X-Cloud-Trace-Context` header ([TRACE]). App Engine standard, Cloud Run functions and Cloud Run write it themselves ([CORR]).
4. All entries of one trace: a filter on `trace`, as Google's sample does ([QLIB] App Engine): `resource.type="gae_app" AND trace="projects/PROJECT_ID/traces/TRACE_ID"`. Without the resource type: `trace="projects/PROJECT_ID/traces/TRACE_ID"`. `trace` is an indexed field ([LQL]).
5. Because of the two formats, a safe "this trace" filter is `trace=("projects/PROJECT_ID/traces/TRACE_ID" OR "TRACE_ID")` (my construction from 6.3; Google shows only the long form). `trace:"TRACE_ID"` also works but a substring match does not use the index ([LQL]).
6. Entries of one trace can sit in other projects; widen `resourceNames` when the trace's project differs from the log's (inference; no page states it).
7. Parent and child display: see item 10 in section 8.

## 10. Ten things a client must get right to never show a false "nothing here"

1. **Empty page with a token is not the end.** "the search found no log entries so far but it did not have time to search all the possible log entries" ([LIST]). Keep calling with `nextPageToken`; show "still searching, reached <time>", not "no entries". End only when a response has no `nextPageToken`.
2. **A short page is not the end either.** "When a query nears its deadline, Logging prematurely terminates and returns the log entries scanned thus far" ([APITIPS]). Never use `entries.len() < pageSize` as the end test.
3. **Quota errors are not empty results.** 60 `entries.list` per minute per project and per user ([QUOTAS]); an empty-page loop burns it fast. On quota errors back off and continue with the same token ("still valid after a delay"); say "waiting for Google's limit", keep what is shown.
4. **Deadline errors are not empty results.** "deadline expired before operation could complete" ([EXPLORER]) means the scope or range was too large: offer a narrower range, do not show an empty list.
5. **Permissions differ per view.** `roles/logging.viewer` does not see Data Access audit logs (`_Default` view only); view access can be granted for single views ([EXPLORER], [VIEWS]). A filter for `data_access` logs returning nothing may mean "not allowed to see". Say which resources were searched and which were refused.
6. **Wrong scope looks like no data.** Entries routed to a central bucket in another project are not found under the source project unless the right view is searched ([EXPLORER] "Refine scope"); and "Referencing a parent resource that is not listed in `resourceNames` will cause the filter to return no results" ([LIST]). Always show the scope beside an empty result.
7. **Silent filter failures.** Comparisons on missing fields "fail silently"; failed value conversions fail the comparison; `log_id()` with `%2F` matches nothing; `logName` needs the encoded form and the exact name (`…/logs/activity` is wrong); struct and label keys are case-sensitive; regex is case-sensitive; `SEARCH` does not match partial words ([LQL]). When a query returns nothing, hint at these.
8. **Time range and retention.** Default order `timestamp asc` "may take a long time to fetch matching logs that are only recently ingested": use `timestamp desc` for "latest" views ([LIST]). Nothing older than retention exists (30 days by default, 400 for `_Required`) ([QUOTAS]). Entries with future timestamps are hidden in the console "until the current time has 'caught up'", and ingestion can lag "during periods of heavy load" ([EXPLORER]): an empty "last minute" is often just delay. Say the range that was searched.
9. **Fan-out and region failures.** More than 200 candidate buckets → `Error: Invalid query`; a region outage breaks container-level queries, fixed by naming views ([LIST], [EXPLORER]). Show these as errors with the fix, never as empty.
10. **Live tail gaps.** `suppressionInfo` (`RATE_LIMIT` over 6,000 per minute per session, `NOT_CONSUMED` for a slow client) means entries were dropped; an 11th session is refused; buckets with field-level access controls cannot be tailed; entries can arrive out of order across responses ([TAIL], [STREAM], [QUOTAS]). Show "N or more entries skipped" in the stream, show a refused session as a problem, and never present a quiet tail as proof that nothing happened.

Also worth handling: duplicates are removed only within "a single query result" (same project, `timestamp`, `insertId`), so merge pages and tail by that key ([PROTO-ENTRY]); split entries (`split.uid`, `index`, `totalSplits`) are one logical entry in several parts; exclusion filters on the sink can mean the entries were never stored ([EXPLORER] "Can't see log entries").

## UNCONFIRMED list (collected)

1. Server-side default time window for `entries.list` when the filter has no `timestamp`.
2. Result of `entries.list` when permission is missing on only some `resourceNames`.
3. Whether `entries:tail` works as a plain HTTP/JSON stream; maximum session lifetime.
4. Single-quoted strings; numeric severity values in filters; exact backslash unescaping in strings and regex.
5. Preset list and default of the time-range selector; "Extend time"; keyboard shortcuts; "Add field to summary line" and "Explain this log entry" as current labels.
6. How the console computes Fields and Timeline counts, and how it streams.
7. Which public API executes Observability Analytics SQL.

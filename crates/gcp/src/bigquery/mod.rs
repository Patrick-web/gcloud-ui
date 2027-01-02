//! BigQuery over REST. Only SELECT queries are ever started: [`BigQueryApi::run`] asks with a dry
//! run what a statement is and refuses the rest itself. Every job carries an id of ours, so that
//! sending it again after a lost answer finds it instead of billing it twice.

use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::bigquery::*;
use cloud_core::console::encode;
use cloud_core::{CloudError, ErrorKind};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod read;

const HOST: &str = "bigquery.googleapis.com";
/// Rows asked for at a time.
const ROWS: &str = "500";
const JOBS: &str = "50";

/// The id of a job, chosen before it is sent. A new one is a new query; the same one again is the
/// same query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobId(String);

impl JobId {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let (nanos, process) = (since.as_nanos(), std::process::id());
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        Self(format!("ui_{nanos:x}_{process:x}_{count:x}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TablePage {
    pub tables: Vec<TableRef>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowPage {
    pub rows: Vec<Vec<Value>>,
    pub next: Option<String>,
    /// Rows there are in all, not only here.
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Results {
    /// False while the query still runs: ask again.
    pub complete: bool,
    pub fields: Vec<Field>,
    pub page: RowPage,
    pub bytes_processed: Option<u64>,
    pub cache_hit: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JobFilter {
    /// Everybody's jobs, where that is allowed.
    pub everyone: bool,
    pub state: Option<JobState>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct JobPage {
    /// The query jobs of this page, newest first.
    pub jobs: Vec<Job>,
    pub next: Option<String>,
    /// Whether these are everybody's or only one's own.
    pub everyone: bool,
}

#[async_trait]
pub trait BigQueryApi: Send + Sync {
    async fn datasets(&self, project: &str) -> Result<Vec<Dataset>, CloudError>;
    async fn tables(&self, project: &str, dataset: &str, page: Option<&str>) -> Result<TablePage, CloudError>;
    async fn table(&self, name: &TableRef) -> Result<Table, CloudError>;
    /// Rows of a table as they are stored. No query runs and nothing is billed.
    async fn preview(&self, table: &Table, page: Option<&str>) -> Result<RowPage, CloudError>;
    /// What a query would read. Runs nothing.
    async fn dry_run(&self, project: &str, query: &Query) -> Result<Estimate, CloudError>;
    /// Starts a SELECT, or finds the job that this id already started.
    async fn run(&self, project: &str, query: &Query, id: &JobId) -> Result<Job, CloudError>;
    async fn job(&self, job: &JobRef) -> Result<Job, CloudError>;
    /// A page of what a job found. Reading does not run the query again.
    async fn results(&self, job: &JobRef, page: Option<&str>) -> Result<Results, CloudError>;
    async fn jobs(&self, project: &str, filter: JobFilter, page: Option<&str>) -> Result<JobPage, CloudError>;
    /// Asks for a running job to stop, and answers with the job as it then is.
    async fn cancel(&self, job: &JobRef) -> Result<Job, CloudError>;
}

#[derive(Clone)]
pub struct RestBigQuery(Arc<Transport>);

impl RestBigQuery {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }
}

/// A name as one part of a path. Names come from the server, and `.` and `..` would change the path
/// even when encoded.
fn segment(name: &str) -> Result<String, CloudError> {
    match name {
        "" | "." | ".." => Err(CloudError::unexpected(format!(
            "\"{name}\" is not a name that can be asked for."
        ))),
        _ => Ok(encode(name)),
    }
}

/// The path of `rest` inside a project.
fn path(project: &str, rest: &[&str]) -> Result<String, CloudError> {
    let mut out = format!("/bigquery/v2/projects/{}", segment(project)?);
    for (place, part) in rest.iter().enumerate() {
        out.push('/');
        // Every second part is a name; the others are words of the API.
        match place % 2 {
            0 => out.push_str(part),
            _ => out.push_str(&segment(part)?),
        }
    }
    Ok(out)
}

/// The body of `jobs.insert`. The limit is always there: Google refuses a query above it, free.
fn job_body(query: &Query, reference: Value, limit: u64, dry_run: bool) -> Value {
    let mut sql = json!({
        "query": query.sql,
        "useLegacySql": false,
        "maximumBytesBilled": limit.to_string(),
    });
    if !query.params.is_empty() {
        let param = |p: &Param| {
            let mut value = json!({});
            if let Some(v) = &p.value {
                value["value"] = json!(v);
            }
            json!({"name": p.name, "parameterType": {"type": p.kind}, "parameterValue": value})
        };
        sql["parameterMode"] = json!("NAMED");
        sql["queryParameters"] = query.params.iter().map(param).collect();
    }
    json!({"jobReference": reference, "configuration": {"dryRun": dry_run, "query": sql}})
}

impl RestBigQuery {
    fn get(&self, project: &str, path: String) -> Request {
        Request::get(HOST, path).project(project)
    }

    async fn ask(&self, request: &Request) -> Result<Value, CloudError> {
        self.0.json(request).await
    }

    /// A request about one job, which outside US and EU is found only with its location.
    fn about(&self, job: &JobRef, request: Request) -> Request {
        match &job.location {
            Some(location) => request.query("location", location),
            None => request,
        }
        .project(&job.project)
    }

    /// Sends a query that the dry run has shown to be a SELECT. Nothing else may call this.
    async fn start(&self, project: &str, query: &Query, id: &JobId) -> Result<Job, CloudError> {
        let mut reference = json!({"projectId": project, "jobId": id.as_str()});
        if let Some(location) = &query.location {
            reference["location"] = json!(location);
        }
        // Google takes no limit for a limit of zero, so the least that can be asked for is one byte.
        let body = job_body(query, reference, query.maximum_bytes.max(1), false);
        let request = Request::post(HOST, path(project, &["jobs"])?, body)
            .project(project)
            .repeatable();
        match self.ask(&request).await {
            Ok(job) => Ok(read::job(&job)),
            Err(error) if matches!(error.kind, ErrorKind::Exists | ErrorKind::Conflict) => {
                let name = JobRef {
                    project: project.to_string(),
                    id: id.as_str().to_string(),
                    location: query.location.clone(),
                };
                let earlier = self.job(&name).await?;
                match earlier.sql == query.sql {
                    true => Ok(earlier),
                    false => Err(error),
                }
            }
            Err(error) => Err(error),
        }
    }

    async fn job_page(&self, project: &str, filter: JobFilter, page: Option<&str>) -> Result<JobPage, CloudError> {
        let mut request = self
            .get(project, path(project, &["jobs"])?)
            .query("maxResults", JOBS)
            .query("projection", "full")
            .query("allUsers", filter.everyone.to_string());
        if let Some(state) = filter.state {
            let word = match state {
                JobState::Pending => "pending",
                JobState::Running => "running",
                JobState::Done => "done",
            };
            request = request.query("stateFilter", word);
        }
        if let Some(page) = page {
            request = request.query("pageToken", page);
        }
        let body = self.ask(&request).await?;
        let queries = read::items(&body, "jobs").filter(|j| j["configuration"]["query"].is_object());
        Ok(JobPage {
            jobs: queries.map(read::job).collect(),
            next: read::text(&body["nextPageToken"]),
            everyone: filter.everyone,
        })
    }
}

#[async_trait]
impl BigQueryApi for RestBigQuery {
    async fn datasets(&self, project: &str) -> Result<Vec<Dataset>, CloudError> {
        let request = self
            .get(project, path(project, &["datasets"])?)
            .query("maxResults", "1000");
        let all: Vec<Value> = self.0.list(request, "datasets").await?;
        Ok(all.iter().map(|d| read::dataset(project, d)).collect())
    }

    async fn tables(&self, project: &str, dataset: &str, page: Option<&str>) -> Result<TablePage, CloudError> {
        let mut request = self
            .get(project, path(project, &["datasets", dataset, "tables"])?)
            .query("maxResults", "1000");
        if let Some(page) = page {
            request = request.query("pageToken", page);
        }
        let body = self.ask(&request).await?;
        Ok(TablePage {
            tables: read::items(&body, "tables").map(read::table_ref).collect(),
            next: read::text(&body["nextPageToken"]),
        })
    }

    async fn table(&self, name: &TableRef) -> Result<Table, CloudError> {
        let parts = ["datasets", &name.dataset, "tables", &name.id];
        let request = self.get(&name.project, path(&name.project, &parts)?);
        Ok(read::table(name, &self.ask(&request).await?))
    }

    async fn preview(&self, table: &Table, page: Option<&str>) -> Result<RowPage, CloudError> {
        let name = &table.name;
        if !name.kind.has_preview() {
            let kind = name.kind.word().to_lowercase();
            return Err(CloudError::invalid(format!(
                "A {kind} stores no rows of its own. Query it to see them."
            )));
        }
        let parts = ["datasets", &name.dataset, "tables", &name.id];
        let data = format!("{}/data", path(&name.project, &parts)?);
        let mut request = self
            .get(&name.project, data)
            .query("maxResults", ROWS)
            .query("formatOptions.useInt64Timestamp", "true");
        if let Some(page) = page {
            request = request.query("pageToken", page);
        }
        Ok(read::row_page(&table.fields, &self.ask(&request).await?))
    }

    async fn dry_run(&self, project: &str, query: &Query) -> Result<Estimate, CloudError> {
        let mut reference = json!({"projectId": project});
        if let Some(location) = &query.location {
            reference["location"] = json!(location);
        }
        // The limit is the largest there is: a dry run bills nothing, and should say what a query
        // above the user's limit would read.
        let body = job_body(query, reference, i64::MAX as u64, true);
        let request = Request::post(HOST, path(project, &["jobs"])?, body)
            .project(project)
            .repeatable();
        let answer = self.ask(&request).await?;
        if let Some(message) = read::text(&answer["status"]["errorResult"]["message"]) {
            return Err(CloudError::invalid(message));
        }
        Ok(read::estimate(&answer))
    }

    async fn run(&self, project: &str, query: &Query, id: &JobId) -> Result<Job, CloudError> {
        let estimate = self.dry_run(project, query).await?;
        if let Some(why) = not_a_select(&estimate.statement) {
            return Err(CloudError::invalid(why));
        }
        let mut query = query.clone();
        query.location = query.location.or(estimate.location);
        self.start(project, &query, id).await
    }

    async fn job(&self, job: &JobRef) -> Result<Job, CloudError> {
        let at = path(&job.project, &["jobs", &job.id])?;
        let request = self.about(job, Request::get(HOST, at));
        Ok(read::job(&self.ask(&request).await?))
    }

    async fn results(&self, job: &JobRef, page: Option<&str>) -> Result<Results, CloudError> {
        let at = path(&job.project, &["queries", &job.id])?;
        let mut request = self
            .about(job, Request::get(HOST, at))
            .query("maxResults", ROWS)
            // Google holds the answer this long while the query runs.
            .query("timeoutMs", "10000")
            .query("formatOptions.useInt64Timestamp", "true")
            .timeout(Duration::from_secs(60));
        if let Some(page) = page {
            request = request.query("pageToken", page);
        }
        Ok(read::results(&self.ask(&request).await?))
    }

    async fn jobs(&self, project: &str, filter: JobFilter, page: Option<&str>) -> Result<JobPage, CloudError> {
        match self.job_page(project, filter, page).await {
            Err(error) if filter.everyone && matches!(error.kind, ErrorKind::PermissionDenied { .. }) => {
                let own = JobFilter {
                    everyone: false,
                    ..filter
                };
                self.job_page(project, own, page).await
            }
            answer => answer,
        }
    }

    async fn cancel(&self, job: &JobRef) -> Result<Job, CloudError> {
        let at = format!("{}/cancel", path(&job.project, &["jobs", &job.id])?);
        let request = self.about(job, Request::post(HOST, at, json!({}))).repeatable();
        Ok(read::job(&self.ask(&request).await?["job"]))
    }
}

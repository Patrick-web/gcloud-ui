//! Jobs: what a dry run says of a query, and what becomes of one that is started.

use super::{data, rows_page, size};
use crate::http::{Call, not_found, ok, page_of_at_most};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use std::sync::Mutex;
use time::OffsetDateTime;

/// Who the jobs of this login are listed under.
const ME: &str = "dev@northwind.example";

#[derive(Default)]
pub(crate) struct Warehouse(Mutex<Jobs>);

#[derive(Default)]
struct Jobs {
    all: Vec<Job>,
    held: bool,
    sent: Vec<Value>,
    seeded: Vec<String>,
}

#[derive(Clone)]
struct Job {
    project: String,
    id: String,
    location: String,
    sql: String,
    user: &'static str,
    kind: &'static str,
    plan: Plan,
    /// `RUNNING` or `DONE`.
    done: bool,
    error: Option<(&'static str, String)>,
    cache_hit: bool,
    /// Milliseconds since 1970.
    created: i64,
    ended: i64,
}

/// What reading a query tells about it.
#[derive(Clone)]
struct Plan {
    statement: &'static str,
    /// Dataset and name of the first table.
    table: Option<(String, String)>,
    bytes: u64,
    clustered: bool,
    location: &'static str,
}

fn refusal(code: u16, reason: &str, message: &str) -> Response {
    let body = json!({"error": {"code": code, "message": message, "errors": [{"reason": reason, "message": message}]}});
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
    (status, axum::Json(body)).into_response()
}

/// The names after `FROM` and `JOIN`, as dataset and table.
fn named(sql: &str) -> Vec<(String, String)> {
    let words: Vec<&str> = sql.split_whitespace().collect();
    let after = words.windows(2).filter(|w| {
        let word = w[0].to_ascii_uppercase();
        word == "FROM" || word == "JOIN"
    });
    let path = |w: &[&str]| {
        let path = w[1].trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
        let mut parts = path.rsplit('.').map(|p| p.trim_matches('`').to_string());
        let table = parts.next()?;
        Some((parts.next()?, table))
    };
    after.filter_map(path).collect()
}

fn read(project: &str, sql: &str) -> Result<Plan, Response> {
    let code: Vec<&str> = sql.lines().filter(|l| !l.trim_start().starts_with("--")).collect();
    let code = code.join("\n");
    let first = code.split_whitespace().next().unwrap_or_default().to_ascii_uppercase();
    let several = code.split(';').filter(|s| !s.trim().is_empty()).count() > 1;
    let statement = match first.as_str() {
        _ if several => "SCRIPT",
        "SELECT" | "WITH" => "SELECT",
        "INSERT" => "INSERT",
        "UPDATE" => "UPDATE",
        "DELETE" => "DELETE",
        "MERGE" => "MERGE",
        "CREATE" => "CREATE_TABLE",
        "DROP" => "DROP_TABLE",
        "EXPORT" => "EXPORT_DATA",
        _ => {
            let message = format!("Syntax error: Unexpected identifier \"{first}\" at [1:1]");
            return Err(refusal(400, "invalidQuery", &message));
        }
    };
    let mut plan = Plan {
        statement,
        table: None,
        bytes: 0,
        clustered: false,
        location: "US",
    };
    for (dataset, table) in named(&code) {
        let (Some(found), Some(location)) = (data::find(&dataset, &table), data::location(&dataset)) else {
            let message = format!("Not found: Table {project}:{dataset}.{table} was not found at [1:1]");
            return Err(refusal(404, "notFound", &message));
        };
        plan.bytes += found.bytes;
        plan.clustered |= found.clustered;
        plan.location = location;
        plan.table.get_or_insert((dataset, table));
    }
    Ok(plan)
}

fn answered(table: &Option<(String, String)>) -> Option<data::Table> {
    let (dataset, table) = table.as_ref()?;
    data::find(dataset, table)
}

fn schema(plan: &Plan) -> Value {
    match answered(&plan.table) {
        Some(table) => data::schema(&table),
        None => json!({"fields": [{"name": "f0_", "type": "INTEGER", "mode": "NULLABLE"}]}),
    }
}

impl Job {
    fn reference(&self) -> Value {
        json!({"projectId": self.project, "jobId": self.id, "location": self.location})
    }

    fn body(&self) -> Value {
        let state = if self.done { "DONE" } else { "RUNNING" };
        let billed = if self.cache_hit || self.error.is_some() {
            0
        } else {
            self.plan.bytes
        };
        let mut status = json!({"state": state});
        if let Some((reason, message)) = &self.error {
            status["errorResult"] = json!({"reason": reason, "message": message});
        }
        let mut statistics = json!({
            "creationTime": self.created.to_string(),
            "startTime": self.created.to_string(),
            "query": {"statementType": self.plan.statement},
        });
        if self.done {
            statistics["endTime"] = json!(self.ended.to_string());
            statistics["totalBytesProcessed"] = json!(billed.to_string());
            statistics["query"]["totalBytesBilled"] = json!(billed.to_string());
            statistics["query"]["cacheHit"] = json!(self.cache_hit);
        }
        let mut configuration = json!({"jobType": self.kind});
        if self.kind == "QUERY" {
            configuration["query"] = json!({"query": self.sql, "useLegacySql": false});
        }
        json!({
            "jobReference": self.reference(),
            "status": status,
            "statistics": statistics,
            "configuration": configuration,
            "user_email": self.user,
        })
    }

    /// Jobs outside the `US` and `EU` multi-regions are only found with their location.
    fn found_with(&self, call: &Call) -> bool {
        matches!(self.location.as_str(), "US" | "EU") || call.param("location") == self.location
    }
}

fn now() -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

/// What ran before the app was opened.
fn history(project: &str) -> Vec<Job> {
    let users = [ME, "ana@northwind.example", "lee@northwind.example"];
    let newest = now() - 60_000;
    (0..70u32)
        .map(|n| {
            let sql = format!("SELECT country, COUNT(*) FROM sales.orders WHERE week = {n} GROUP BY country");
            let mut plan = read(project, &sql).unwrap_or_else(|_| unreachable!("a known query"));
            plan.statement = "SELECT";
            let created = newest - i64::from(n) * 3_600_000;
            let mut job = Job {
                project: project.to_string(),
                id: format!("earlier_{n:03}"),
                location: "EU".into(),
                sql,
                user: users[n as usize % 3],
                kind: "QUERY",
                plan,
                done: true,
                error: None,
                cache_hit: n % 7 == 6,
                created,
                ended: created + 1_800 + i64::from(n) * 10,
            };
            match n {
                1 => job.done = false,
                2 => job.error = Some(("invalidQuery", "Unrecognized name: emial at [1:8]".into())),
                3 => {
                    job.error = Some((
                        "stopped",
                        "Job execution was cancelled: User requested cancellation".into(),
                    ))
                }
                4 => job.kind = "LOAD",
                _ => {}
            }
            job
        })
        .collect()
}

impl Warehouse {
    pub(crate) fn hold(&self) {
        self.0.lock().unwrap().held = true;
    }

    pub(crate) fn finish(&self) {
        let mut jobs = self.0.lock().unwrap();
        jobs.held = false;
        for job in jobs.all.iter_mut().filter(|j| !j.done) {
            job.done = true;
            job.ended = now();
        }
    }

    pub(crate) fn sent(&self) -> Vec<Value> {
        self.0.lock().unwrap().sent.clone()
    }

    pub(super) fn insert(&self, project: &str, body: &Value) -> Response {
        let mut jobs = self.0.lock().unwrap();
        jobs.sent.push(body.clone());
        let query = &body["configuration"]["query"];
        let sql = query["query"].as_str().unwrap_or_default();
        let plan = match read(project, sql) {
            Ok(plan) => plan,
            Err(refused) => return refused,
        };
        let asked = body["jobReference"]["location"].as_str();
        if asked.is_some_and(|l| plan.table.is_some() && l != plan.location) {
            let message = format!(
                "Not found: Dataset was not found in location {}",
                asked.unwrap_or_default()
            );
            return refusal(404, "notFound", &message);
        }
        if body["configuration"]["dryRun"] == true {
            let accuracy = if plan.clustered { "UPPER_BOUND" } else { "PRECISE" };
            return ok(json!({
                "jobReference": {"projectId": project, "location": plan.location},
                "status": {"state": "DONE"},
                "statistics": {
                    "totalBytesProcessed": plan.bytes.to_string(),
                    "query": {
                        "statementType": plan.statement,
                        "totalBytesProcessedAccuracy": accuracy,
                        "schema": schema(&plan),
                    },
                },
            }));
        }
        let id = body["jobReference"]["jobId"].as_str().unwrap_or_default().to_string();
        if jobs.all.iter().any(|j| j.project == project && j.id == id) {
            let message = format!("Already Exists: Job {project}:{}.{id}", plan.location);
            return refusal(409, "duplicate", &message);
        }
        let limit: Option<u64> = query["maximumBytesBilled"].as_str().and_then(|l| l.parse().ok());
        let error = limit.filter(|l| plan.bytes > *l).map(|l| {
            let message = format!(
                "Query exceeded limit for bytes billed: {l}. {} or higher required.",
                plan.bytes
            );
            ("bytesBilledLimitExceeded", message)
        });
        let cache_hit = error.is_none() && jobs.all.iter().any(|j| j.project == project && j.sql == sql && j.done);
        let job = Job {
            project: project.to_string(),
            id,
            location: plan.location.to_string(),
            sql: sql.to_string(),
            user: ME,
            kind: "QUERY",
            done: error.is_some() || !jobs.held,
            error,
            cache_hit,
            created: now(),
            ended: now(),
            plan,
        };
        let body = job.body();
        jobs.all.push(job);
        ok(body)
    }

    /// Runs `then` on the job, which is looked for among the earlier ones too.
    fn with(&self, project: &str, id: &str, call: &Call, then: impl FnOnce(&mut Job) -> Response) -> Response {
        let mut jobs = self.0.lock().unwrap();
        jobs.seed(project);
        match jobs.all.iter_mut().find(|j| j.project == project && j.id == id) {
            Some(job) if job.found_with(call) => then(job),
            _ => not_found(&format!("Not found: Job {project}:{id}")),
        }
    }

    pub(super) fn get(&self, project: &str, id: &str, call: &Call) -> Response {
        self.with(project, id, call, |job| ok(job.body()))
    }

    pub(super) fn results(&self, project: &str, id: &str, call: &Call) -> Response {
        self.with(project, id, call, |job| {
            if let Some((reason, message)) = &job.error {
                return refusal(400, reason, message);
            }
            if !job.done {
                return ok(json!({"jobComplete": false, "jobReference": job.reference()}));
            }
            let table = answered(&job.plan.table);
            let mut body = match &table {
                // A query answers with no more than a few thousand of the rows.
                Some(table) => rows_page(call, table, table.rows.clamp(1, 2_500)),
                None => json!({"totalRows": "1", "rows": [{"f": [{"v": "1"}]}]}),
            };
            body["jobComplete"] = json!(true);
            body["jobReference"] = job.reference();
            body["schema"] = schema(&job.plan);
            body["totalBytesProcessed"] = json!(if job.cache_hit { 0 } else { job.plan.bytes }.to_string());
            body["cacheHit"] = json!(job.cache_hit);
            ok(body)
        })
    }

    pub(super) fn cancel(&self, project: &str, id: &str, call: &Call) -> Response {
        self.with(project, id, call, |job| {
            if !job.done {
                job.done = true;
                job.ended = now();
                job.error = Some((
                    "stopped",
                    "Job execution was cancelled: User requested cancellation".into(),
                ));
            }
            ok(json!({"job": job.body()}))
        })
    }

    pub(super) fn list(&self, project: &str, call: &Call, has_history: bool) -> Response {
        let mut jobs = self.0.lock().unwrap();
        if has_history {
            jobs.seed(project);
        }
        let everyone = call.param("allUsers") == "true";
        let state = call.param("stateFilter").to_ascii_uppercase();
        let mut found: Vec<&Job> = jobs
            .all
            .iter()
            .filter(|j| j.project == project && (everyone || j.user == ME))
            .filter(|j| state.is_empty() || (state == "DONE") == j.done)
            .filter(|_| state != "PENDING")
            .collect();
        found.sort_by_key(|j| std::cmp::Reverse(j.created));
        let entry = |job: &&Job| {
            let mut body = job.body();
            body["state"] = body["status"]["state"].clone();
            body["errorResult"] = body["status"]["errorResult"].clone();
            body
        };
        page_of_at_most(call, "jobs", found.iter().map(entry).collect(), size(call, 1000))
    }
}

impl Jobs {
    fn seed(&mut self, project: &str) {
        if !self.seeded.iter().any(|p| p == project) {
            self.seeded.push(project.to_string());
            self.all.extend(history(project));
        }
    }
}

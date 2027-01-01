//! Cloud Tasks over REST. What waits in a queue is told only by the beta of the API, so queues are
//! read from there, and from the stable one when the beta does not answer.

use crate::locations::{everywhere, last};
use crate::registry::Missed;
use crate::scheduler::{RawStatus, send};
use crate::transport::{Request, Transport};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cloud_core::CloudError;
use cloud_core::scheduling::{Body, Numbers, Queue, State, Task, Verb};
use serde::Deserialize;
use std::sync::{Arc, Mutex};

const HOST: &str = "cloudtasks.googleapis.com";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Queues {
    pub list: Vec<Queue>,
    pub missed: Vec<Missed>,
    /// Why what waits in the queues could not be read.
    pub numbers_missing: Option<CloudError>,
}

#[async_trait]
pub trait TasksApi: Send + Sync {
    /// The queues of every location, by name.
    async fn queues(&self, project: &str) -> Result<Queues, CloudError>;
    /// The tasks of a queue, next first. Their bodies are not asked for.
    async fn tasks(&self, project: &str, queue: &str) -> Result<Vec<Task>, CloudError>;
    async fn body(&self, project: &str, task: &str) -> Result<Body, CloudError>;
    /// Pauses or resumes a queue, or runs a task. Sent once: a lost answer is not tried again.
    async fn act(&self, project: &str, name: &str, verb: Verb) -> Result<(), CloudError>;
}

pub struct RestTasks(Arc<Transport>);

impl RestTasks {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawQueue {
    name: String,
    state: String,
    rate_limits: RawRate,
    retry_config: RawRetry,
    stats: Option<RawStats>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawRate {
    max_dispatches_per_second: f64,
    max_concurrent_dispatches: u64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawRetry {
    max_attempts: i64,
    min_backoff: String,
    max_backoff: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawStats {
    tasks_count: Option<String>,
    oldest_estimated_arrival_time: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawTask {
    name: String,
    schedule_time: String,
    dispatch_count: u64,
    last_attempt: Option<RawAttempt>,
    http_request: Option<RawSend>,
    app_engine_http_request: Option<RawSend>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawAttempt {
    response_status: Option<RawStatus>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawSend {
    url: String,
    relative_uri: String,
    http_method: String,
    body: String,
}

/// Durations come as seconds, such as "3600s".
fn seconds(duration: &str) -> f64 {
    duration
        .strip_suffix('s')
        .and_then(|s| s.parse().ok())
        .unwrap_or_default()
}

fn queue(location: String, raw: RawQueue) -> Queue {
    Queue {
        id: last(&raw.name).to_string(),
        resource: raw.name,
        location,
        state: match raw.state.as_str() {
            "PAUSED" => State::Paused,
            "DISABLED" => State::Disabled,
            _ => State::Running,
        },
        per_second: raw.rate_limits.max_dispatches_per_second,
        at_once: raw.rate_limits.max_concurrent_dispatches,
        attempts: raw.retry_config.max_attempts,
        min_backoff: seconds(&raw.retry_config.min_backoff),
        max_backoff: seconds(&raw.retry_config.max_backoff),
        numbers: raw.stats.map(|s| Numbers {
            // A count of 0 is left out of the answer.
            waiting: s.tasks_count.and_then(|n| n.parse().ok()).unwrap_or(0),
            oldest: s.oldest_estimated_arrival_time,
        }),
    }
}

#[async_trait]
impl TasksApi for RestTasks {
    async fn queues(&self, project: &str) -> Result<Queues, CloudError> {
        let ask = |version: &str, at: &str| {
            Request::get(HOST, format!("/{version}/{at}/queues"))
                .project(project)
                .query("pageSize", "1000")
        };
        let refused = Mutex::new(None);
        let (found, missed) = everywhere(&self.0, HOST, "v2", project, |at| {
            let (ask, refused, transport) = (&ask, &refused, &self.0);
            async move {
                let beta = ask("v2beta3", &at).query("readMask", "name,state,rateLimits,retryConfig,stats");
                match transport.list::<RawQueue>(beta, "queues").await {
                    Ok(list) => Ok(list),
                    Err(error) => {
                        let list = transport.list::<RawQueue>(ask("v2", &at), "queues").await?;
                        *refused.lock().unwrap() = Some(error);
                        Ok(list)
                    }
                }
            }
        })
        .await?;
        let mut list: Vec<_> = found.into_iter().map(|(at, raw)| queue(at, raw)).collect();
        list.sort_by(|a, b| (&a.id, &a.location).cmp(&(&b.id, &b.location)));
        let numbers_missing = refused.into_inner().unwrap();
        Ok(Queues {
            list,
            missed,
            numbers_missing,
        })
    }

    async fn tasks(&self, project: &str, queue: &str) -> Result<Vec<Task>, CloudError> {
        let request = Request::get(HOST, format!("/v2/{queue}/tasks"))
            .project(project)
            .query("pageSize", "1000");
        let list = self.0.list::<RawTask>(request, "tasks").await?;
        let task = |raw: RawTask| {
            let sends = match (raw.app_engine_http_request, raw.http_request) {
                (Some(r), _) => format!("App Engine {} {}", r.http_method, r.relative_uri),
                (_, Some(r)) => format!("{} {}", r.http_method, r.url),
                _ => String::new(),
            };
            Task {
                id: last(&raw.name).to_string(),
                resource: raw.name,
                next: raw.schedule_time,
                tries: raw.dispatch_count,
                outcome: raw.last_attempt.and_then(|a| a.response_status).map(|s| s.outcome()),
                sends,
            }
        };
        let mut tasks: Vec<_> = list.into_iter().map(task).collect();
        tasks.sort_by(|a, b| (&a.next, &a.id).cmp(&(&b.next, &b.id)));
        Ok(tasks)
    }

    async fn act(&self, project: &str, name: &str, verb: Verb) -> Result<(), CloudError> {
        send(&self.0, HOST, format!("/v2/{name}:{}", verb.word()), project).await
    }

    async fn body(&self, project: &str, task: &str) -> Result<Body, CloudError> {
        let request = Request::get(HOST, format!("/v2/{task}"))
            .project(project)
            .query("responseView", "FULL");
        let raw: RawTask = self.0.json(&request).await?;
        let sent = raw.app_engine_http_request.or(raw.http_request).unwrap_or_default();
        if sent.body.is_empty() {
            return Ok(Body::Empty);
        }
        let bytes = STANDARD
            .decode(sent.body)
            .map_err(|e| CloudError::unexpected(format!("The body could not be read: {e}")))?;
        Ok(match String::from_utf8(bytes) {
            Ok(text) => Body::Text(text),
            Err(e) => Body::Binary(e.as_bytes().len()),
        })
    }
}

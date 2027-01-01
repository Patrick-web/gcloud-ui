//! Cloud Scheduler over REST.

use crate::locations::{everywhere, last};
use crate::registry::Missed;
use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::CloudError;
use cloud_core::scheduling::{Job, Outcome, State, Verb};
use serde::Deserialize;
use std::sync::Arc;

const HOST: &str = "cloudscheduler.googleapis.com";

/// A change with nothing to say in its body. The answer is read to its end, so that one that is
/// cut off counts as lost and not as done.
pub(crate) async fn send(transport: &Transport, host: &str, path: String, project: &str) -> Result<(), CloudError> {
    let request = Request::post(host, path, serde_json::json!({})).project(project);
    transport.json::<serde_json::Value>(&request).await.map(drop)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Jobs {
    pub list: Vec<Job>,
    pub missed: Vec<Missed>,
}

#[async_trait]
pub trait SchedulerApi: Send + Sync {
    /// The jobs of every location, by name.
    async fn jobs(&self, project: &str) -> Result<Jobs, CloudError>;
    /// Runs, pauses or resumes a job. Sent once: a lost answer is not tried again.
    async fn act(&self, project: &str, job: &str, verb: Verb) -> Result<(), CloudError>;
}

pub struct RestScheduler(Arc<Transport>);

impl RestScheduler {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawJob {
    name: String,
    description: String,
    schedule: String,
    time_zone: String,
    state: String,
    schedule_time: String,
    last_attempt_time: String,
    status: Option<RawStatus>,
    http_target: Option<RawTarget>,
    app_engine_http_target: Option<RawTarget>,
    pubsub_target: Option<RawTarget>,
}

/// A status of Google's. Success is the code 0, which is left out.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawStatus {
    code: i64,
    message: String,
}

impl RawStatus {
    pub(crate) fn outcome(&self) -> Outcome {
        Outcome::of(self.code, &self.message)
    }
}

/// Where something is sent. Headers and bodies are not read at all.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawTarget {
    uri: String,
    relative_uri: String,
    http_method: String,
    topic_name: String,
}

fn job(location: String, raw: RawJob) -> Job {
    let sends = match (raw.pubsub_target, raw.app_engine_http_target, raw.http_target) {
        (Some(t), ..) => format!("Pub/Sub topic {}", last(&t.topic_name)),
        (_, Some(t), _) => format!("App Engine {} {}", t.http_method, t.relative_uri),
        (_, _, Some(t)) => format!("{} {}", t.http_method, t.uri),
        _ => String::new(),
    };
    let ran = !raw.last_attempt_time.is_empty();
    Job {
        id: last(&raw.name).to_string(),
        resource: raw.name,
        location,
        description: raw.description,
        cron: raw.schedule,
        zone: raw.time_zone,
        state: match raw.state.as_str() {
            "PAUSED" => State::Paused,
            "DISABLED" => State::Disabled,
            "UPDATE_FAILED" => State::Broken,
            _ => State::Running,
        },
        next: raw.schedule_time,
        last: raw.last_attempt_time,
        outcome: ran.then(|| raw.status.unwrap_or_default().outcome()),
        sends,
    }
}

#[async_trait]
impl SchedulerApi for RestScheduler {
    async fn jobs(&self, project: &str) -> Result<Jobs, CloudError> {
        let (found, missed) = everywhere(&self.0, HOST, "v1", project, |at| {
            let request = Request::get(HOST, format!("/v1/{at}/jobs"))
                .project(project)
                .query("pageSize", "500");
            self.0.list::<RawJob>(request, "jobs")
        })
        .await?;
        let mut list: Vec<_> = found.into_iter().map(|(at, raw)| job(at, raw)).collect();
        list.sort_by(|a, b| (&a.id, &a.location).cmp(&(&b.id, &b.location)));
        Ok(Jobs { list, missed })
    }

    async fn act(&self, project: &str, job: &str, verb: Verb) -> Result<(), CloudError> {
        send(&self.0, HOST, format!("/v1/{job}:{}", verb.word()), project).await
    }
}

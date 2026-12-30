//! Cloud Scheduler over REST.

use crate::registry::Missed;
use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::CloudError;
use cloud_core::console::encode;
use cloud_core::scheduling::{Job, Outcome, State, Verb};
use futures::stream::{self, StreamExt};
use serde::Deserialize;
use serde::de::DeserializeOwned;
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    location_id: String,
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

pub(crate) fn last(resource: &str) -> &str {
    resource.rsplit('/').next().unwrap_or(resource)
}

/// Asks every location of a service for `key`, and names the ones that did not answer.
pub(crate) async fn everywhere<T, F, Fut>(
    transport: &Transport,
    host: &str,
    version: &str,
    project: &str,
    read: F,
) -> Result<(Vec<(String, T)>, Vec<Missed>), CloudError>
where
    T: DeserializeOwned,
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Vec<T>, CloudError>>,
{
    let path = format!("/{version}/projects/{}/locations", encode(project));
    let request = Request::get(host, path).project(project);
    let locations = transport.list::<Location>(request, "locations").await?;
    let found: Vec<_> = stream::iter(locations)
        .map(|at| {
            let path = format!("projects/{}/locations/{}", encode(project), encode(&at.location_id));
            let answer = read(path);
            async move { (at.location_id, answer.await) }
        })
        .buffer_unordered(8)
        .collect()
        .await;
    let asked = found.len();
    let (mut all, mut missed) = (vec![], vec![]);
    for (location, list) in found {
        match list {
            Ok(list) => all.extend(list.into_iter().map(|item| (location.clone(), item))),
            Err(error) => missed.push(Missed { location, error }),
        }
    }
    missed.sort_by(|a, b| a.location.cmp(&b.location));
    // When nothing could be read, that is a failure and not a list with a gap.
    match missed.first() {
        Some(first) if missed.len() == asked => Err(first.error.clone()),
        _ => Ok((all, missed)),
    }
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

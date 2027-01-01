//! Cloud Run over REST, and the numbers that Monitoring keeps of it. It only reads.

use crate::locations::{everywhere, last};
use crate::registry::Missed;
use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::CloudError;
use cloud_core::console::encode;
use cloud_core::iam::Policy;
use cloud_core::run::{Execution, Health, Job, Revision, RunState, Service, Setting, Target, Task, Value, order_tasks};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const HOST: &str = "run.googleapis.com";
const MONITORING: &str = "monitoring.googleapis.com";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Services {
    pub list: Vec<Service>,
    pub missed: Vec<Missed>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunJobs {
    pub list: Vec<Job>,
    pub missed: Vec<Missed>,
}

impl Services {
    /// With what was read before of the locations that could not be read this time.
    pub fn keeping(mut self, old: &Services) -> Self {
        let lost = old.list.iter().filter(|s| unread(&self.missed, &s.location));
        let lost: Vec<_> = lost.cloned().collect();
        self.list.extend(lost);
        self.list
            .sort_by(|a, b| (&a.id, &a.location).cmp(&(&b.id, &b.location)));
        self
    }
}

impl RunJobs {
    /// As `Services::keeping`.
    pub fn keeping(mut self, old: &RunJobs) -> Self {
        let lost = old.list.iter().filter(|j| unread(&self.missed, &j.location));
        let lost: Vec<_> = lost.cloned().collect();
        self.list.extend(lost);
        self.list
            .sort_by(|a, b| (&a.id, &a.location).cmp(&(&b.id, &b.location)));
        self
    }
}

fn unread(missed: &[Missed], location: &str) -> bool {
    missed.iter().any(|m| m.location == location)
}

/// A number of a service that Monitoring keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Requests,
    Errors,
    /// The time that 95 of 100 requests were answered within.
    Latency,
    Instances,
}

impl Measure {
    fn filter(self) -> &'static str {
        match self {
            Self::Requests => "metric.type=\"run.googleapis.com/request_count\"",
            Self::Errors => {
                "metric.type=\"run.googleapis.com/request_count\" AND metric.labels.response_code_class=\"5xx\""
            }
            Self::Latency => "metric.type=\"run.googleapis.com/request_latencies\"",
            Self::Instances => "metric.type=\"run.googleapis.com/container/instance_count\"",
        }
    }

    /// How the points of one stretch of time are made one, and the streams of all revisions.
    fn reduce(self) -> (&'static str, &'static str) {
        match self {
            Self::Requests | Self::Errors => ("ALIGN_RATE", "REDUCE_SUM"),
            Self::Latency => ("ALIGN_DELTA", "REDUCE_PERCENTILE_95"),
            Self::Instances => ("ALIGN_MAX", "REDUCE_SUM"),
        }
    }
}

#[async_trait]
pub trait RunApi: Send + Sync {
    /// The services of every location, by name.
    async fn services(&self, project: &str) -> Result<Services, CloudError>;
    /// The revisions of a service, the newest first.
    async fn revisions(&self, project: &str, service: &str) -> Result<Vec<Revision>, CloudError>;
    async fn jobs(&self, project: &str) -> Result<RunJobs, CloudError>;
    /// The runs of a job, the newest first.
    async fn executions(&self, project: &str, job: &str) -> Result<Vec<Execution>, CloudError>;
    /// The tasks of a run, the failed ones first.
    async fn tasks(&self, project: &str, execution: &str) -> Result<Vec<Task>, CloudError>;
    /// Who can call a service.
    async fn policy(&self, project: &str, service: &str) -> Result<Policy, CloudError>;
}

#[async_trait]
pub trait MetricsApi: Send + Sync {
    /// The points of the last so many minutes, the oldest first, as seconds since 1970 and value.
    async fn series(
        &self,
        project: &str,
        location: &str,
        service: &str,
        measure: Measure,
        minutes: u32,
    ) -> Result<Vec<(i64, f64)>, CloudError>;
}

pub struct RestRun(Arc<Transport>);

impl RestRun {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }

    async fn all<T: serde::de::DeserializeOwned>(
        &self,
        project: &str,
        path: String,
        key: &str,
    ) -> Result<Vec<T>, CloudError> {
        let request = Request::get(HOST, path).project(project).query("pageSize", "100");
        self.0.list::<T>(request, key).await
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Condition {
    r#type: String,
    state: String,
    message: String,
    reason: String,
}

impl Condition {
    fn health(&self) -> Health {
        match self.state.as_str() {
            "CONDITION_SUCCEEDED" => Health::Ready,
            "CONDITION_FAILED" => Health::Failed,
            "CONDITION_PENDING" | "CONDITION_RECONCILING" => Health::Deploying,
            _ => Health::Unknown,
        }
    }

    /// Why it is not ready, in Google's words where there are any.
    fn why(&self) -> String {
        match (self.health(), self.message.is_empty()) {
            (Health::Ready, _) => String::new(),
            (_, false) => self.message.clone(),
            (_, true) => self.reason.clone(),
        }
    }
}

fn ready(conditions: &[Condition]) -> Option<&Condition> {
    let found = conditions.iter().find(|c| c.r#type == "Ready");
    found.or_else(|| conditions.iter().find(|c| c.r#type == "Completed"))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SecretKey {
    secret: String,
    version: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Source {
    secret_key_ref: Option<SecretKey>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Env {
    name: String,
    value: String,
    value_source: Option<Source>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Resources {
    limits: BTreeMap<String, String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Port {
    container_port: u32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Container {
    name: String,
    image: String,
    command: Vec<String>,
    args: Vec<String>,
    env: Vec<Env>,
    resources: Resources,
    ports: Vec<Port>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Scaling {
    min_instance_count: u32,
    max_instance_count: u32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Vpc {
    connector: String,
    egress: String,
}

/// The part of a service, a revision or a job's task that says how it is set up.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Template {
    containers: Vec<Container>,
    scaling: Scaling,
    max_instance_request_concurrency: u32,
    timeout: String,
    service_account: String,
    vpc_access: Option<Vpc>,
    max_retries: Option<u32>,
}

/// "300s" as "300 s".
fn seconds(duration: &str) -> String {
    match duration.strip_suffix('s') {
        Some(n) => format!("{n} s"),
        None => duration.to_string(),
    }
}

/// Only what a person can set: what Google fills in by itself would hide a real change.
fn settings(t: &Template) -> Vec<Setting> {
    let mut all = vec![];
    for (i, c) in t.containers.iter().enumerate() {
        let group = if i == 0 { "Container" } else { "Sidecar" };
        let mut add = |what: &str, value: String| {
            let setting = Setting::new(group, what, value);
            all.push(match i {
                0 => setting,
                _ => setting.on(&c.name),
            });
        };
        add("Image", c.image.clone());
        if !c.command.is_empty() {
            add("Command", c.command.join(" "));
        }
        if !c.args.is_empty() {
            add("Arguments", c.args.join(" "));
        }
        for (key, value) in &c.resources.limits {
            let word = match key.as_str() {
                "cpu" => "CPU",
                "memory" => "Memory",
                other => other,
            };
            add(word, value.clone());
        }
        if let Some(port) = c.ports.first() {
            add("Port", port.container_port.to_string());
        }
    }
    for (i, c) in t.containers.iter().enumerate() {
        for e in &c.env {
            let value = match e.value_source.as_ref().and_then(|s| s.secret_key_ref.as_ref()) {
                Some(key) => Value::Secret {
                    name: last(&key.secret).to_string(),
                    version: key.version.clone(),
                },
                None => Value::Plain(e.value.clone()),
            };
            let setting = Setting::holding("Variable", e.name.clone(), value);
            all.push(match i {
                0 => setting,
                _ => setting.on(&c.name),
            });
        }
    }
    let scaling = &t.scaling;
    if scaling.min_instance_count > 0 {
        let least = scaling.min_instance_count.to_string();
        all.push(Setting::new("Scaling", "Fewest instances", least));
    }
    if scaling.max_instance_count > 0 {
        let most = scaling.max_instance_count.to_string();
        all.push(Setting::new("Scaling", "Most instances", most));
    }
    if t.max_instance_request_concurrency > 0 {
        let at_once = t.max_instance_request_concurrency.to_string();
        all.push(Setting::new("Scaling", "Requests at once", at_once));
    }
    if !t.timeout.is_empty() {
        all.push(Setting::new("Running", "Time limit", seconds(&t.timeout)));
    }
    if let Some(retries) = t.max_retries {
        all.push(Setting::new("Running", "Retries", retries.to_string()));
    }
    if !t.service_account.is_empty() {
        all.push(Setting::new("Running", "Service account", t.service_account.clone()));
    }
    if let Some(vpc) = &t.vpc_access {
        if !vpc.connector.is_empty() {
            all.push(Setting::new("Network", "VPC connector", last(&vpc.connector)));
        }
        if !vpc.egress.is_empty() {
            all.push(Setting::new("Network", "Traffic out", vpc.egress.clone()));
        }
    }
    all
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Traffic {
    r#type: String,
    revision: String,
    percent: u32,
    tag: String,
    uri: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawService {
    name: String,
    description: String,
    uri: String,
    ingress: String,
    invoker_iam_disabled: bool,
    last_modifier: String,
    update_time: String,
    reconciling: bool,
    terminal_condition: Condition,
    latest_ready_revision: String,
    latest_created_revision: String,
    traffic_statuses: Vec<Traffic>,
    template: Template,
}

fn ingress_words(ingress: &str) -> String {
    match ingress {
        "INGRESS_TRAFFIC_ALL" => "From anywhere",
        "INGRESS_TRAFFIC_INTERNAL_ONLY" => "Only from inside the project's network",
        "INGRESS_TRAFFIC_INTERNAL_LOAD_BALANCER" => "From inside, and through a load balancer",
        other => other,
    }
    .to_string()
}

fn service(location: String, raw: RawService) -> Service {
    let latest_ready = last(&raw.latest_ready_revision).to_string();
    let traffic = raw.traffic_statuses.into_iter().map(|t| {
        let latest = t.r#type.ends_with("LATEST");
        Target {
            revision: match t.revision.is_empty() {
                true => latest_ready.clone(),
                false => last(&t.revision).to_string(),
            },
            latest,
            percent: t.percent,
            tag: t.tag,
            uri: t.uri,
        }
    });
    let traffic = traffic.collect();
    let health = match raw.terminal_condition.health() {
        _ if raw.reconciling => Health::Deploying,
        health => health,
    };
    Service {
        id: last(&raw.name).to_string(),
        location,
        description: raw.description,
        uri: raw.uri,
        ingress: ingress_words(&raw.ingress),
        sign_in_off: raw.invoker_iam_disabled,
        modifier: raw.last_modifier,
        updated: raw.update_time,
        health,
        reason: raw.terminal_condition.why(),
        latest_created: last(&raw.latest_created_revision).to_string(),
        latest_ready,
        traffic,
        settings: settings(&raw.template),
        name: raw.name,
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawRevision {
    name: String,
    create_time: String,
    conditions: Vec<Condition>,
    #[serde(flatten)]
    template: Template,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Latest {
    name: String,
    create_time: String,
    completion_time: String,
    completion_status: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct JobTemplate {
    #[serde(rename = "taskCount")]
    task_count: u32,
    parallelism: u32,
    template: Template,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawJob {
    name: String,
    last_modifier: String,
    update_time: String,
    reconciling: bool,
    terminal_condition: Condition,
    execution_count: u64,
    latest_created_execution: Option<Latest>,
    template: JobTemplate,
}

fn job(location: String, raw: RawJob) -> Job {
    let mut all = vec![];
    if raw.template.task_count > 0 {
        let tasks = raw.template.task_count.to_string();
        all.push(Setting::new("Running", "Tasks", tasks));
    }
    if raw.template.parallelism > 0 {
        let at_once = raw.template.parallelism.to_string();
        all.push(Setting::new("Running", "Tasks at once", at_once));
    }
    let mut settings = settings(&raw.template.template);
    // A job answers no requests, so it has no port and nothing that scales with them.
    settings.retain(|s| s.group != "Scaling" && !s.name.starts_with("Port"));
    settings.append(&mut all);
    let health = match raw.terminal_condition.health() {
        _ if raw.reconciling => Health::Deploying,
        health => health,
    };
    let last_run = raw.latest_created_execution.map(|e| {
        let state = match e.completion_status.as_str() {
            "EXECUTION_SUCCEEDED" => RunState::Succeeded,
            "EXECUTION_FAILED" => RunState::Failed,
            "EXECUTION_CANCELLED" => RunState::Cancelled,
            "EXECUTION_PENDING" => RunState::Pending,
            _ if e.completion_time.is_empty() => RunState::Running,
            _ => RunState::Succeeded,
        };
        (last(&e.name).to_string(), state, e.create_time)
    });
    Job {
        id: last(&raw.name).to_string(),
        location,
        modifier: raw.last_modifier,
        updated: raw.update_time,
        health,
        reason: raw.terminal_condition.why(),
        runs: raw.execution_count,
        last: last_run,
        settings,
        name: raw.name,
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawExecution {
    name: String,
    create_time: String,
    start_time: String,
    completion_time: String,
    conditions: Vec<Condition>,
    task_count: u64,
    running_count: u64,
    succeeded_count: u64,
    failed_count: u64,
    cancelled_count: u64,
    retried_count: u64,
}

fn execution(raw: RawExecution) -> Execution {
    let done = ready(&raw.conditions);
    let state = match done.map(Condition::health) {
        _ if raw.cancelled_count > 0 && !raw.completion_time.is_empty() => RunState::Cancelled,
        Some(Health::Ready) => RunState::Succeeded,
        Some(Health::Failed) => RunState::Failed,
        _ if raw.start_time.is_empty() => RunState::Pending,
        _ => RunState::Running,
    };
    Execution {
        id: last(&raw.name).to_string(),
        name: raw.name,
        created: raw.create_time,
        started: raw.start_time,
        completed: raw.completion_time,
        state,
        reason: done
            .filter(|_| state == RunState::Failed)
            .map(Condition::why)
            .unwrap_or_default(),
        tasks: raw.task_count,
        running: raw.running_count,
        succeeded: raw.succeeded_count,
        failed: raw.failed_count,
        cancelled: raw.cancelled_count,
        retried: raw.retried_count,
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Status {
    message: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Attempt {
    status: Status,
    exit_code: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawTask {
    name: String,
    index: u64,
    start_time: String,
    completion_time: String,
    retried: u64,
    conditions: Vec<Condition>,
    last_attempt_result: Option<Attempt>,
}

fn task(raw: RawTask) -> Task {
    let done = ready(&raw.conditions);
    let state = match done.map(Condition::health) {
        Some(Health::Ready) => RunState::Succeeded,
        Some(Health::Failed) => RunState::Failed,
        _ if raw.start_time.is_empty() => RunState::Pending,
        _ => RunState::Running,
    };
    let attempt = raw.last_attempt_result;
    let exit = attempt.as_ref().and_then(|a| a.exit_code);
    let said = attempt.map(|a| a.status.message).filter(|m| !m.is_empty());
    let why = done.filter(|_| state == RunState::Failed).map(Condition::why);
    Task {
        index: raw.index,
        name: last(&raw.name).to_string(),
        started: raw.start_time,
        completed: raw.completion_time,
        state,
        exit,
        reason: said.or(why).unwrap_or_default(),
        retried: raw.retried,
    }
}

#[async_trait]
impl RunApi for RestRun {
    async fn services(&self, project: &str) -> Result<Services, CloudError> {
        // The list of locations is only in the first version of the interface.
        let (found, missed) = everywhere(&self.0, HOST, "v1", project, |at| {
            self.all::<RawService>(project, format!("/v2/{at}/services"), "services")
        })
        .await?;
        let mut list: Vec<_> = found.into_iter().map(|(at, raw)| service(at, raw)).collect();
        list.sort_by(|a, b| (&a.id, &a.location).cmp(&(&b.id, &b.location)));
        Ok(Services { list, missed })
    }

    async fn revisions(&self, project: &str, service: &str) -> Result<Vec<Revision>, CloudError> {
        let path = format!("/v2/{service}/revisions");
        let found = self.all::<RawRevision>(project, path, "revisions").await?;
        let mut all: Vec<_> = found
            .into_iter()
            .map(|raw| {
                let condition = ready(&raw.conditions);
                Revision {
                    id: last(&raw.name).to_string(),
                    health: condition.map(Condition::health).unwrap_or_default(),
                    reason: condition.map(Condition::why).unwrap_or_default(),
                    settings: settings(&raw.template),
                    created: raw.create_time,
                }
            })
            .collect();
        all.sort_by(|a, b| (&b.created, &b.id).cmp(&(&a.created, &a.id)));
        Ok(all)
    }

    async fn jobs(&self, project: &str) -> Result<RunJobs, CloudError> {
        let (found, missed) = everywhere(&self.0, HOST, "v1", project, |at| {
            self.all::<RawJob>(project, format!("/v2/{at}/jobs"), "jobs")
        })
        .await?;
        let mut list: Vec<_> = found.into_iter().map(|(at, raw)| job(at, raw)).collect();
        list.sort_by(|a, b| (&a.id, &a.location).cmp(&(&b.id, &b.location)));
        Ok(RunJobs { list, missed })
    }

    async fn executions(&self, project: &str, job: &str) -> Result<Vec<Execution>, CloudError> {
        let path = format!("/v2/{job}/executions");
        let found = self.all::<RawExecution>(project, path, "executions").await?;
        let mut all: Vec<_> = found.into_iter().map(execution).collect();
        all.sort_by(|a, b| (&b.created, &b.id).cmp(&(&a.created, &a.id)));
        Ok(all)
    }

    async fn tasks(&self, project: &str, execution: &str) -> Result<Vec<Task>, CloudError> {
        let path = format!("/v2/{execution}/tasks");
        let found = self.all::<RawTask>(project, path, "tasks").await?;
        let mut all: Vec<_> = found.into_iter().map(task).collect();
        order_tasks(&mut all);
        Ok(all)
    }

    async fn policy(&self, project: &str, service: &str) -> Result<Policy, CloudError> {
        let request = Request::get(HOST, format!("/v2/{service}:getIamPolicy"))
            .query("options.requestedPolicyVersion", "3")
            .project(project);
        self.0.json(&request).await
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Interval {
    end_time: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Number {
    double_value: Option<f64>,
    /// Whole numbers come as text.
    int64_value: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Point {
    interval: Interval,
    value: Number,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Resource {
    labels: BTreeMap<String, String>,
}

/// One line of numbers that Monitoring answers with.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct Series {
    resource: Resource,
    points: Vec<Point>,
}

impl Series {
    pub(crate) fn label(&self, name: &str) -> Option<&str> {
        self.resource.labels.get(name).map(String::as_str)
    }

    /// The points as seconds since 1970 and value, in the order they came.
    pub(crate) fn points(self) -> Vec<(i64, f64)> {
        let point = |p: Point| {
            let at = OffsetDateTime::parse(&p.interval.end_time, &Rfc3339).ok()?;
            let whole = p.value.int64_value.and_then(|n| n.parse::<f64>().ok());
            Some((at.unix_timestamp(), p.value.double_value.or(whole)?))
        };
        self.points.into_iter().filter_map(point).collect()
    }
}

/// The numbers of the last so many minutes, about sixty points to a line. `how` is the way the
/// points of one stretch are made one and the way lines are added up, `by` what a line stays apart by.
pub(crate) async fn time_series(
    transport: &Transport,
    project: &str,
    filter: String,
    how: (&str, &str),
    by: Option<&str>,
    minutes: u32,
) -> Result<Vec<Series>, CloudError> {
    let now = OffsetDateTime::now_utc();
    let at = |t: OffsetDateTime| t.format(&Rfc3339).unwrap_or_default();
    // Never finer than Monitoring keeps them.
    let period = minutes.max(60);
    let path = format!("/v3/projects/{}/timeSeries", encode(project));
    let mut request = Request::get(MONITORING, path)
        .project(project)
        .query("filter", filter)
        .query("interval.startTime", at(now - time::Duration::minutes(minutes.into())))
        .query("interval.endTime", at(now))
        .query("aggregation.alignmentPeriod", format!("{period}s"))
        .query("aggregation.perSeriesAligner", how.0)
        .query("aggregation.crossSeriesReducer", how.1);
    if let Some(by) = by {
        request = request.query("aggregation.groupByFields", by);
    }
    transport.list::<Series>(request, "timeSeries").await
}

#[async_trait]
impl MetricsApi for RestRun {
    async fn series(
        &self,
        project: &str,
        location: &str,
        service: &str,
        measure: Measure,
        minutes: u32,
    ) -> Result<Vec<(i64, f64)>, CloudError> {
        let (align, reduce) = measure.reduce();
        let filter = format!(
            "{} AND resource.labels.service_name=\"{service}\" AND resource.labels.location=\"{location}\"",
            measure.filter()
        );
        let found = time_series(&self.0, project, filter, (align, reduce), None, minutes).await?;
        let mut points: Vec<(i64, f64)> = found.into_iter().flat_map(Series::points).collect();
        points.sort_by_key(|p| p.0);
        Ok(points)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_of_a_second_container_stays_covered() {
        let template: Template = serde_json::from_value(serde_json::json!({"containers": [
            {"name": "web"},
            {"name": "proxy", "env": [{"name": "DB_PASSWORD", "value": "x"}]},
        ]}))
        .unwrap();
        let found = settings(&template);
        let password = found.iter().find(|s| s.name == "DB_PASSWORD of proxy");
        assert!(password.expect("named after its container").covered());
    }
}

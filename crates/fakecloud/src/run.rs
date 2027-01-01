//! Cloud Run: 120 services in four regions, one whose deploy failed, one with split traffic, one
//! open to everyone, one with 300 revisions, jobs that passed, failed and run, and the numbers
//! that Monitoring keeps of them. Everything is invented.

use crate::http::{Call, not_found, ok};
use crate::iam::seed::{ago, started};
use crate::scheduling::short;
use crate::{PROD, STAGING};
use axum::response::Response;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const REGIONS: [&str; 4] = ["europe-west1", "europe-north1", "us-central1", "asia-northeast1"];
/// Asked for like the others, and answers with an error in the staging project.
const BROKEN: &str = "australia-southeast1";

const NAMES: [&str; 10] = [
    "accounts", "basket", "billing", "catalog", "delivery", "identity", "mailer", "pricing", "reports", "stock",
];
const KINDS: [&str; 3] = ["api", "worker", "web"];

struct Run {
    id: String,
    region: &'static str,
    revisions: u32,
}

fn run(id: &str, region: &'static str, revisions: u32) -> Run {
    Run {
        id: id.into(),
        region,
        revisions,
    }
}

fn services(project: &str) -> Vec<Run> {
    let mut all = match project {
        PROD => vec![
            run("storefront-web", "europe-west1", 12),
            run("checkout-api", "europe-west1", 9),
            run("orders-api", "us-central1", 7),
            run("search-api", "asia-northeast1", 4),
            run("ledger-sync", "us-central1", 300),
            run("status-page", "europe-north1", 3),
        ],
        STAGING => vec![
            run("storefront-web", "europe-west1", 5),
            run("checkout-api", "europe-west1", 3),
        ],
        _ => vec![],
    };
    if project == PROD {
        let more = NAMES
            .iter()
            .flat_map(|n| KINDS.iter().map(move |k| format!("{n}-{k}")))
            .flat_map(|id| REGIONS.map(|region| (id.clone(), region)));
        // 120 in all.
        for (i, (id, region)) in more.take(114).enumerate() {
            all.push(run(&id, region, 2 + i as u32 % 5));
        }
    }
    all
}

fn service_name(project: &str, s: &Run) -> String {
    format!("projects/{project}/locations/{}/services/{}", s.region, s.id)
}

fn revision_id(service: &str, number: u32) -> String {
    let suffix = ["kqz", "mfw", "htx", "pdn", "vcb"][number as usize % 5];
    format!("{service}-{number:05}-{suffix}")
}

fn account(project: &str, name: &str) -> String {
    format!("{name}@{project}.iam.gserviceaccount.com")
}

/// The setup of one revision. Each one differs from the one before by its image, and now and then
/// by a setting that came or went.
fn template(project: &str, id: &str, number: u32) -> Value {
    let image = format!(
        "europe-west1-docker.pkg.dev/{project}/services/{id}:v{}.{}",
        number / 10 + 1,
        number % 10
    );
    let plain = |name: &str, value: &str| json!({"name": name, "value": value});
    let secret = |name: &str, secret: &str, version: &str| json!({"name": name, "valueSource": {"secretKeyRef": {"secret": secret, "version": version}}});
    let mut env = vec![
        plain("LOG_LEVEL", if number.is_multiple_of(4) { "debug" } else { "info" }),
        plain("REGION_GROUP", "eu"),
        plain("PAYMENTS_API_TOKEN", "not-a-real-token-4481"),
        secret(
            "DATABASE_PASSWORD",
            "orders-database-password",
            if number > 6 { "4" } else { "3" },
        ),
    ];
    if number >= 8 {
        env.push(plain("NEW_BASKET", "on"));
    }
    if number < 8 {
        env.push(plain("LEGACY_MODE", "true"));
    }
    let mut containers = vec![json!({
        "name": id,
        "image": image,
        "env": env,
        "resources": {"limits": {"cpu": "1", "memory": if number >= 7 { "1Gi" } else { "512Mi" }}},
        "ports": [{"containerPort": 8080}],
    })];
    // One service has a helper that runs beside it.
    if id == "checkout-api" {
        containers.push(json!({
            "name": "metrics-agent",
            "image": format!("europe-west1-docker.pkg.dev/{project}/services/metrics-agent:v2"),
            "env": [plain("EXPORT_TOKEN", "not-a-real-agent-token-4481")],
        }));
    }
    json!({
        "containers": containers,
        "scaling": {"minInstanceCount": 1, "maxInstanceCount": if number >= 9 { 40 } else { 20 }},
        "maxInstanceRequestConcurrency": 80,
        "timeout": "300s",
        "serviceAccount": account(project, "runtime"),
    })
}

fn condition(state: &str, message: &str) -> Value {
    json!({"type": "Ready", "state": state, "message": message})
}

const NO_START: &str = "Revision 'orders-api-00007-htx' is not ready and cannot serve traffic. The user-provided container failed to start and listen on the port defined by the PORT=8080 environment variable within the allocated timeout. The logs of this revision have more about why: look for a panic or a missing variable near the start.";

fn target(project: &str, s: &Run, number: u32, percent: u32, tag: &str) -> Value {
    let mut t = json!({
        "type": "TRAFFIC_TARGET_ALLOCATION_TYPE_REVISION",
        "revision": revision_id(&s.id, number),
        "percent": percent,
    });
    if !tag.is_empty() {
        t["tag"] = json!(tag);
        t["uri"] = json!(format!(
            "https://{tag}---{}-{}.a.run.app",
            s.id,
            crate::projects::number(project)
        ));
    }
    t
}

fn service(project: &str, at: usize, s: &Run) -> Value {
    let n = s.revisions;
    let (state, message, ready) = match s.id.as_str() {
        "orders-api" => ("CONDITION_FAILED", NO_START, n - 1),
        "search-api" => ("CONDITION_RECONCILING", "Deploying revision.", n - 1),
        _ => ("CONDITION_SUCCEEDED", "", n),
    };
    let traffic = match s.id.as_str() {
        "checkout-api" => vec![
            target(project, s, n, 70, ""),
            target(project, s, n - 1, 20, "previous"),
            target(project, s, n - 2, 10, "canary"),
        ],
        "orders-api" | "search-api" => vec![target(project, s, ready, 100, "")],
        _ => vec![json!({"type": "TRAFFIC_TARGET_ALLOCATION_TYPE_LATEST", "percent": 100})],
    };
    let full = |number| format!("{}/revisions/{}", service_name(project, s), revision_id(&s.id, number));
    let days = match s.id.as_str() {
        "orders-api" => 0.02,
        "search-api" => 0.001,
        _ => 0.2 + at as f64 * 0.37,
    };
    json!({
        "name": service_name(project, s),
        "description": if s.id == "storefront-web" { "The public shop" } else { "" },
        "uri": format!("https://{}-{}.{}.run.app", s.id, crate::projects::number(project), s.region),
        // One service lets anybody in without a role for everybody.
        "invokerIamDisabled": s.id == "ledger-sync",
        "ingress": if at % 5 == 3 { "INGRESS_TRAFFIC_INTERNAL_ONLY" } else { "INGRESS_TRAFFIC_ALL" },
        "lastModifier": if at.is_multiple_of(3) { account(project, "deployer") } else { "priya@northwind.example".into() },
        "updateTime": ago(days),
        "reconciling": state == "CONDITION_RECONCILING",
        "terminalCondition": condition(state, message),
        "latestReadyRevision": full(ready),
        "latestCreatedRevision": full(n),
        "trafficStatuses": traffic,
        "template": template(project, &s.id, n),
    })
}

fn revision(project: &str, s: &Run, number: u32) -> Value {
    let newest = number == s.revisions;
    let (state, message) = match s.id.as_str() {
        "orders-api" if newest => ("CONDITION_FAILED", NO_START),
        "search-api" if newest => ("CONDITION_RECONCILING", "Deploying revision."),
        _ => ("CONDITION_SUCCEEDED", ""),
    };
    let mut body = template(project, &s.id, number);
    body["name"] = json!(format!(
        "{}/revisions/{}",
        service_name(project, s),
        revision_id(&s.id, number)
    ));
    body["createTime"] = json!(ago(0.02 + f64::from(s.revisions - number) * 0.9));
    body["conditions"] = json!([condition(state, message)]);
    body
}

struct Work {
    id: &'static str,
    region: &'static str,
    /// The runs, the newest first: how many days ago, tasks, failed and still running.
    runs: &'static [(f64, u64, u64, u64)],
}

fn jobs(project: &str) -> &'static [Work] {
    const PROD_JOBS: &[Work] = &[
        Work {
            id: "invoice-run",
            region: "europe-west1",
            runs: &[(0.1, 10, 3, 0), (1.1, 10, 0, 0), (2.1, 10, 0, 0)],
        },
        Work {
            id: "nightly-export",
            region: "europe-west1",
            runs: &[(0.3, 1, 0, 0), (1.3, 1, 0, 0), (2.3, 1, 1, 0), (3.3, 1, 0, 0)],
        },
        Work {
            id: "reindex-catalog",
            region: "us-central1",
            runs: &[(0.004, 24, 0, 9), (7.0, 24, 0, 0)],
        },
        Work {
            id: "resize-images",
            region: "asia-northeast1",
            runs: &[(0.5, 200, 2, 0)],
        },
        Work {
            id: "cleanup-temp",
            region: "europe-north1",
            runs: &[],
        },
    ];
    const STAGING_JOBS: &[Work] = &[Work {
        id: "nightly-export",
        region: "europe-west1",
        runs: &[(0.3, 1, 0, 0)],
    }];
    match project {
        PROD => PROD_JOBS,
        STAGING => STAGING_JOBS,
        _ => &[],
    }
}

fn job_name(project: &str, w: &Work) -> String {
    format!("projects/{project}/locations/{}/jobs/{}", w.region, w.id)
}

fn run_id(w: &Work, index: usize) -> String {
    let number = w.runs.len() - index;
    format!("{}-{}", w.id, ["x7k2p", "m4nqd", "t9wfa", "b3hzc"][number % 4])
}

/// What one task of a run of a job wrote.
pub(crate) struct Wrote {
    pub days: f64,
    pub job: &'static str,
    pub region: &'static str,
    pub run: String,
    pub task: usize,
    pub failed: bool,
}

/// The tasks worth a line: the first of every run, and every one that failed.
pub(crate) fn wrote(project: &str) -> Vec<Wrote> {
    let tasks = jobs(project).iter().flat_map(|w| {
        w.runs.iter().enumerate().flat_map(move |(at, run)| {
            let (days, tasks, failed, running) = *run;
            // The tasks that fail are the last ones.
            let failing = (tasks - running - failed) as usize..(tasks - running) as usize;
            let told = (0..tasks as usize).filter(move |i| *i == 0 || failing.contains(i));
            let failing = (tasks - running - failed) as usize..(tasks - running) as usize;
            told.map(move |task| Wrote {
                days,
                job: w.id,
                region: w.region,
                run: run_id(w, at),
                task,
                failed: failing.contains(&task),
            })
        })
    });
    tasks.collect()
}

/// How long after its start a run ended, as a part of a day.
const TOOK: f64 = 0.0025;

fn execution(project: &str, w: &Work, index: usize) -> Value {
    let (days, tasks, failed, running) = w.runs[index];
    let (state, message) = match (failed, running) {
        (_, r) if r > 0 => ("CONDITION_RECONCILING", String::new()),
        (0, _) => ("CONDITION_SUCCEEDED", String::new()),
        (f, _) => (
            "CONDITION_FAILED",
            format!("{f} of {tasks} tasks failed. Each was tried again 3 times."),
        ),
    };
    let mut body = json!({
        "name": format!("{}/executions/{}", job_name(project, w), run_id(w, index)),
        "createTime": ago(days),
        "startTime": ago(days),
        "taskCount": tasks,
        "runningCount": running,
        "succeededCount": tasks - failed - running,
        "failedCount": failed,
        "retriedCount": failed * 3,
        "conditions": [{"type": "Completed", "state": state, "message": message}],
    });
    if running == 0 {
        body["completionTime"] = json!(ago(days - TOOK));
    }
    body
}

fn task(project: &str, w: &Work, run: usize, index: u64) -> Value {
    let (days, tasks, failed, running) = w.runs[run];
    // The failed tasks are among the last, so a list that is not sorted shows them late.
    let fails = index >= tasks - failed;
    let runs = !fails && index >= tasks - failed - running;
    let state = match (fails, runs) {
        (true, _) => "CONDITION_FAILED",
        (_, true) => "CONDITION_RECONCILING",
        _ => "CONDITION_SUCCEEDED",
    };
    let mut body = json!({
        "name": format!("{}/executions/{}/tasks/{}-task{index}", job_name(project, w), run_id(w, run), run_id(w, run)),
        "index": index,
        "startTime": ago(days),
        "retried": if fails { 3 } else { 0 },
        "conditions": [{"type": "Completed", "state": state}],
    });
    if !runs {
        body["completionTime"] = json!(ago(days - TOOK * (0.4 + (index % 5) as f64 * 0.12)));
    }
    if fails {
        let said = "The container exited with an error: could not reach the accounting system (connection timed out).";
        body["lastAttemptResult"] = json!({"status": {"code": 2, "message": said}, "exitCode": 1});
    }
    body
}

fn job(project: &str, w: &Work) -> Value {
    let latest = (!w.runs.is_empty()).then(|| {
        let (days, _, failed, running) = w.runs[0];
        let status = match (failed, running) {
            (_, r) if r > 0 => "EXECUTION_RUNNING",
            (0, _) => "EXECUTION_SUCCEEDED",
            _ => "EXECUTION_FAILED",
        };
        json!({"name": run_id(w, 0), "createTime": ago(days), "completionStatus": status})
    });
    let tasks = w.runs.first().map_or(1, |r| r.1);
    let mut template = template(project, w.id, 9);
    template["maxRetries"] = json!(3);
    template["timeout"] = json!("3600s");
    json!({
        "name": job_name(project, w),
        "lastModifier": "sam@northwind.example",
        "updateTime": ago(12.0),
        "terminalCondition": condition("CONDITION_SUCCEEDED", ""),
        "executionCount": w.runs.len(),
        "latestCreatedExecution": latest,
        "template": {"taskCount": tasks, "parallelism": tasks.min(5), "template": template},
    })
}

fn policy(project: &str, service: &str) -> Value {
    let invokers = match service {
        "storefront-web" | "status-page" => vec!["allUsers".to_string()],
        _ => vec![
            format!("serviceAccount:{}", account(project, "gateway")),
            "group:support@northwind.example".to_string(),
        ],
    };
    let mut bindings = vec![json!({"role": "roles/run.invoker", "members": invokers})];
    if service == "checkout-api" {
        bindings.push(json!({"role": "roles/run.developer", "members": ["user:priya@northwind.example"]}));
    }
    json!({"version": 3, "bindings": bindings})
}

fn gone() -> Response {
    not_found("Requested entity was not found.")
}

pub(crate) fn handle(call: &Call) -> Response {
    let project = call.project();
    let parts: Vec<&str> = call.parts.iter().skip(4).map(String::as_str).collect();
    if parts.first() == Some(&BROKEN) && project == STAGING {
        return crate::http::error(500, "INTERNAL", "Internal error encountered.");
    }
    match parts.as_slice() {
        [] => {
            let all: Vec<_> = REGIONS
                .iter()
                .chain([&BROKEN])
                .map(|l| json!({"locationId": l}))
                .collect();
            short(call, "locations", all, 3)
        }
        [region, "services"] => {
            let here = services(project);
            let here = here.iter().enumerate().filter(|(_, s)| s.region == *region);
            // Short pages, so that reading only the first one is seen.
            short(
                call,
                "services",
                here.map(|(at, s)| service(project, at, s)).collect(),
                20,
            )
        }
        [region, "services", last] if call.verb() == "getIamPolicy" => {
            let id = last.split(':').next().unwrap_or_default();
            match services(project).iter().any(|s| s.region == *region && s.id == id) {
                true => ok(policy(project, id)),
                false => gone(),
            }
        }
        [region, "services", id, "revisions"] => {
            let all = services(project);
            let Some(s) = all.iter().find(|s| s.region == *region && s.id == *id) else {
                return gone();
            };
            let revisions = (1..=s.revisions).rev().map(|n| revision(project, s, n));
            short(call, "revisions", revisions.collect(), 50)
        }
        [region, "jobs"] => {
            let here = jobs(project).iter().filter(|w| w.region == *region);
            short(call, "jobs", here.map(|w| job(project, w)).collect(), 2)
        }
        [region, "jobs", id, rest @ ..] => {
            let found = jobs(project).iter().find(|w| w.region == *region && w.id == *id);
            let Some(w) = found else {
                return gone();
            };
            match rest {
                ["executions"] => {
                    let runs = (0..w.runs.len()).map(|i| execution(project, w, i));
                    short(call, "executions", runs.collect(), 2)
                }
                ["executions", run, "tasks"] => {
                    let Some(at) = (0..w.runs.len()).find(|i| run_id(w, *i) == *run) else {
                        return gone();
                    };
                    let tasks = (0..w.runs[at].1).map(|i| task(project, w, at, i));
                    short(call, "tasks", tasks.collect(), 50)
                }
                _ => gone(),
            }
        }
        _ => not_found("The requested URL was not found on this server."),
    }
}

/// What the filter asks about one label, as in `resource.labels.service_name="orders-api"`.
fn asked<'a>(filter: &'a str, label: &str) -> &'a str {
    let after = filter.split_once(&format!("{label}=\"")).map(|(_, rest)| rest);
    after.and_then(|rest| rest.split('"').next()).unwrap_or_default()
}

/// The numbers of a service, in one stream.
pub(crate) fn monitoring(call: &Call) -> Response {
    let filter = call.param("filter");
    let service = asked(filter, "resource.labels.service_name");
    let at = |key| OffsetDateTime::parse(call.param(key), &Rfc3339).unwrap_or(started());
    let (from, to) = (at("interval.startTime"), at("interval.endTime"));
    let period: i64 = call
        .param("aggregation.alignmentPeriod")
        .trim_end_matches('s')
        .parse()
        .unwrap_or(60);
    let known = services(call.project()).iter().any(|s| s.id == service);
    // A service that is still deploying has answered nothing yet.
    if !known || service == "search-api" {
        return ok(json!({}));
    }
    let failing = service == "orders-api";
    let metric = asked(filter, "metric.type");
    let errors = filter.contains("response_code_class");
    let count = ((to - from).whole_seconds() / period.max(1)).clamp(0, 500);
    // The newest first, as Monitoring answers.
    let points: Vec<_> = (0..count)
        .map(|i| {
            let wave = (i as f64 / 7.0).sin() + (i as f64 / 3.0).cos() / 3.0;
            let value = match metric {
                "run.googleapis.com/request_latencies" => json!({"doubleValue": 180.0 + wave * 60.0}),
                "run.googleapis.com/container/instance_count" => {
                    json!({"int64Value": ((3.0 + wave * 2.0).round().max(1.0) as i64).to_string()})
                }
                _ if errors && failing && i < count / 3 => json!({"doubleValue": 6.0 + wave}),
                _ if errors => json!({"doubleValue": (wave * 0.08).max(0.0)}),
                _ => json!({"doubleValue": 42.0 + wave * 12.0}),
            };
            let end = to - time::Duration::seconds(i * period);
            json!({"interval": {"endTime": end.format(&Rfc3339).unwrap_or_default()}, "value": value})
        })
        .collect();
    ok(json!({"timeSeries": [{"points": points}]}))
}

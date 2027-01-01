//! Cloud Scheduler and Cloud Tasks: jobs that failed, paused and never ran; a long queue, a short
//! one, an empty paused one; tasks with a body.

use crate::http::{Call, not_found, ok, page};
use crate::iam::seed::ago;
use crate::{PROD, STAGING};
use axum::http::Method;
use axum::response::Response;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// What was done since the start, by the full name of the job, queue or task.
#[derive(Default)]
pub(crate) struct Changes {
    ran: Mutex<HashSet<String>>,
    paused: Mutex<HashMap<String, bool>>,
    sent: Mutex<HashSet<String>>,
}

impl Changes {
    /// A task that was sent and succeeded is gone.
    pub fn send_task(&self, name: &str) {
        self.sent.lock().unwrap().insert(name.into());
    }

    fn is_sent(&self, name: &str) -> bool {
        self.sent.lock().unwrap().contains(name)
    }
}

/// The jobs as they are now.
fn jobs_now(changes: &Changes, project: &str) -> Vec<Job> {
    let mut all = jobs(project);
    for j in &mut all {
        let name = job_name(project, j);
        if let Some(paused) = changes.paused.lock().unwrap().get(&name) {
            j.paused = *paused;
        }
        if changes.ran.lock().unwrap().contains(&name) {
            j.last = Some((0.0, 0));
        }
    }
    all
}

fn queues_now(changes: &Changes, project: &str) -> Vec<Queue> {
    let mut all = queues(project);
    for q in &mut all {
        let name = queue_name(project, q);
        if let Some(paused) = changes.paused.lock().unwrap().get(&name) {
            q.paused = *paused;
        }
        let prefix = format!("{name}/tasks/");
        let gone = changes
            .sent
            .lock()
            .unwrap()
            .iter()
            .filter(|t| t.starts_with(&prefix))
            .count();
        q.waiting = q.waiting.saturating_sub(gone);
    }
    all
}

fn tasks_now(changes: &Changes, project: &str, q: &Queue) -> Vec<(Value, String)> {
    // The queue as it was at the start: its count says which tasks there were.
    let start = queues(project)
        .into_iter()
        .find(|s| s.id == q.id && s.location == q.location);
    let mut all = start.map_or_else(Vec::new, |s| tasks(project, &s));
    all.retain(|(t, _)| !changes.is_sent(t["name"].as_str().unwrap_or_default()));
    all
}

fn job_name(project: &str, j: &Job) -> String {
    format!("projects/{project}/locations/{}/jobs/{}", j.location, j.id)
}

/// The locations of both services. The last one holds nothing.
const LOCATIONS: [&str; 3] = ["europe-west1", "us-central1", "asia-east1"];
const NORTH: &str = "internal.northwind.example";
const MINUTE: f64 = 1.0 / 1440.0;

struct Job {
    id: &'static str,
    location: &'static str,
    about: &'static str,
    cron: &'static str,
    zone: &'static str,
    paused: bool,
    /// Minutes until the next run.
    next: f64,
    /// Minutes since the last run, and the status code it ended with.
    last: Option<(f64, i64)>,
    target: Value,
}

fn post(service: &str, path: &str) -> Value {
    json!({"httpTarget": {"uri": format!("https://{service}.{NORTH}/{path}"), "httpMethod": "POST",
        "headers": {"Authorization": "Bearer not-to-be-read"}}})
}

/// Minutes until a job that runs once a day is due again, so its times agree with its schedule.
/// The second number is the minutes since it was due last.
fn daily(hour: i8, zone: &str) -> (f64, f64) {
    let until = jiff::Timestamp::now()
        .in_tz(zone)
        .ok()
        .map(|now| {
            let now = i32::from(now.hour()) * 60 + i32::from(now.minute());
            (i32::from(hour) * 60 - now).rem_euclid(1440)
        })
        .unwrap_or_default();
    (f64::from(until), f64::from(1440 - until))
}

fn jobs(project: &str) -> Vec<Job> {
    let job = |id, location, about, cron, zone, next, last, target| Job {
        id,
        location,
        about,
        cron,
        zone,
        paused: false,
        next,
        last,
        target,
    };
    let europe = "europe-west1";
    let topic = json!({"pubsubTarget": {"topicName": format!("projects/{project}/topics/basket-expiry")}});
    let mut all = vec![
        job(
            "nightly-invoice-run",
            europe,
            "Builds the invoices of the day",
            "0 2 * * *",
            "Europe/Berlin",
            daily(2, "Europe/Berlin").0,
            Some((daily(2, "Europe/Berlin").1, 4)),
            post("invoice-render", "run"),
        ),
        job(
            "sync-exchange-rates",
            europe,
            "Reads the rates of the central bank",
            "*/15 * * * *",
            "Etc/UTC",
            6.0,
            Some((9.0, 0)),
            post("orders-worker", "rates"),
        ),
        job(
            "expire-baskets",
            europe,
            "Empties baskets older than 2 days",
            "0 * * * *",
            "Etc/UTC",
            21.0,
            Some((39.0, 0)),
            topic,
        ),
        job(
            "weekly-report",
            europe,
            "Mails the sales report",
            "30 6 * * 1",
            "Europe/Berlin",
            0.0,
            Some((21_600.0, 0)),
            post("notify", "report"),
        ),
    ];
    all[3].paused = true;
    match project {
        PROD => {
            all.push(job(
                "rebuild-search-index",
                "us-central1",
                "",
                "0,30 9-17 * * 1-5",
                "America/Chicago",
                daily(9, "America/Chicago").0,
                None,
                json!({"appEngineHttpTarget": {"relativeUri": "/tasks/reindex", "httpMethod": "GET"}}),
            ));
            all
        }
        STAGING => all.into_iter().take(2).collect(),
        _ => vec![],
    }
}

struct Queue {
    id: &'static str,
    location: &'static str,
    paused: bool,
    waiting: usize,
    per_second: f64,
    at_once: u64,
    attempts: i64,
    backoff: (u64, u64),
}

fn queues(project: &str) -> Vec<Queue> {
    let queue = |id, location, paused, waiting, per_second, at_once, attempts, backoff| Queue {
        id,
        location,
        paused,
        waiting,
        per_second,
        at_once,
        attempts,
        backoff,
    };
    let europe = "europe-west1";
    let all = vec![
        queue("emails", europe, false, 1284, 50.0, 100, 5, (10, 3600)),
        queue("payment-capture", europe, false, 3, 10.0, 5, 20, (1, 600)),
        queue("reindex", europe, true, 0, 500.0, 1000, 3, (1, 1)),
        queue("webhooks", "us-central1", false, 0, 5.0, 2, -1, (1, 3600)),
    ];
    match project {
        PROD => all,
        STAGING => all.into_iter().take(1).collect(),
        _ => vec![],
    }
}

fn queue_name(project: &str, q: &Queue) -> String {
    format!("projects/{project}/locations/{}/queues/{}", q.location, q.id)
}

/// The tasks of a queue, with the body of each. They are not listed in the order they are sent in.
fn tasks(project: &str, q: &Queue) -> Vec<(Value, String)> {
    let base = queue_name(project, q);
    let task = |id: String, minutes: f64, tries: u64, code: Option<(i64, &str)>, url: String, body: String| {
        let mut value = json!({"name": format!("{base}/tasks/{id}"), "createTime": ago(1.0),
            "scheduleTime": ago(-minutes * MINUTE), "dispatchCount": tries,
            "httpRequest": {"url": url, "httpMethod": "POST"}});
        if let Some((code, message)) = code {
            value["lastAttempt"] = json!({"scheduleTime": ago(MINUTE), "responseTime": ago(MINUTE),
                "responseStatus": {"code": code, "message": message}});
        }
        (value, body)
    };
    if q.id == "payment-capture" {
        let url = format!("https://checkout-api.{NORTH}/capture");
        let body = |order: &str, amount: u64| {
            format!("{{\n  \"order\": \"{order}\",\n  \"amount\": {amount},\n  \"currency\": \"EUR\"\n}}")
        };
        let one = |order: &str, amount, minutes, tries, code| {
            task(
                format!("capture-{order}"),
                minutes,
                tries,
                code,
                url.clone(),
                body(order, amount),
            )
        };
        return vec![
            one("ord_77190", 12_500, 3.0, 0, None),
            one("ord_77120", 4200, 0.0, 4, Some((14, "HTTP 503 Service unavailable"))),
            {
                // One that carries a token, as real tasks do now and then.
                let mut signed = one("ord_77188", 990, 2.0, 1, Some((8, "HTTP 429 Too many requests")));
                signed.1 = "{\"order\": \"ord_77188\", \"auth\": \"Bearer ya29.made-up-token-000000000000\"}".into();
                signed
            },
        ];
    }
    (0..q.waiting)
        .map(|i| {
            // Every number once, far from their order.
            let at = (i * 607) % q.waiting;
            let url = format!("https://notify.{NORTH}/send");
            let body = format!("{{\"mail\": {at}}}");
            task(format!("mail-{at:05}"), at as f64 / 60.0 - 14.0, 0, None, url, body)
        })
        .collect()
}

fn job(project: &str, j: &Job) -> Value {
    let mut value = json!({"name": job_name(project, j),
        "description": j.about, "schedule": j.cron, "timeZone": j.zone,
        "state": if j.paused { "PAUSED" } else { "ENABLED" }});
    if !j.paused {
        value["scheduleTime"] = json!(ago(-j.next * MINUTE));
    }
    if let Some((minutes, code)) = j.last {
        value["lastAttemptTime"] = json!(ago(minutes * MINUTE));
        value["status"] = if code == 0 { json!({}) } else { json!({"code": code}) };
    }
    for (key, target) in j.target.as_object().into_iter().flatten() {
        value[key] = target.clone();
    }
    value
}

fn queue(project: &str, q: &Queue, full: bool) -> Value {
    let mut value = json!({"name": queue_name(project, q),
        "state": if q.paused { "PAUSED" } else { "RUNNING" },
        "rateLimits": {"maxDispatchesPerSecond": q.per_second, "maxConcurrentDispatches": q.at_once},
        "retryConfig": {"maxAttempts": q.attempts, "minBackoff": format!("{}s", q.backoff.0),
            "maxBackoff": format!("{}s", q.backoff.1)}});
    if full {
        value["stats"] = json!({"tasksCount": q.waiting.to_string()});
        if q.waiting > 0 {
            value["stats"]["oldestEstimatedArrivalTime"] = json!(ago(if q.waiting > 3 { 14.0 } else { 2.0 } * MINUTE));
        }
    }
    value
}

fn locations(call: &Call) -> Response {
    let all = LOCATIONS.map(|l| json!({"locationId": l}));
    page(call, "locations", all.to_vec(), 2)
}

fn gone() -> Response {
    not_found("Requested entity was not found.")
}

pub(crate) fn scheduler(changes: &Changes, call: &Call) -> Response {
    let project = call.project();
    let parts: Vec<&str> = call.parts.iter().skip(4).map(String::as_str).collect();
    match parts.as_slice() {
        [location, "jobs", last] if call.method == Method::POST => {
            let Some((id, verb)) = last.split_once(':') else {
                return gone();
            };
            let found = jobs_now(changes, project)
                .into_iter()
                .find(|j| j.location == *location && j.id == id);
            let Some(mut found) = found else {
                return gone();
            };
            let name = job_name(project, &found);
            match verb {
                "run" => {
                    changes.ran.lock().unwrap().insert(name);
                    found.last = Some((0.0, 0));
                }
                "pause" | "resume" => {
                    found.paused = verb == "pause";
                    changes.paused.lock().unwrap().insert(name, found.paused);
                }
                _ => return gone(),
            }
            ok(job(project, &found))
        }
        [] => locations(call),
        [location, "jobs"] => {
            let here = jobs_now(changes, project)
                .into_iter()
                .filter(|j| j.location == *location);
            // Short pages, so that reading only the first one is seen.
            short(call, "jobs", here.map(|j| job(project, &j)).collect(), 2)
        }
        _ => not_found("The requested URL was not found on this server."),
    }
}

pub(crate) fn cloud_tasks(changes: &Changes, call: &Call) -> Response {
    let project = call.project();
    let parts: Vec<&str> = call.parts.iter().skip(4).map(String::as_str).collect();
    let all = queues_now(changes, project);
    let find = |location: &str, id: &str| all.iter().find(|q| q.location == location && q.id == id);
    // Only the beta answers with what waits, and only when it is asked for.
    let full = call.parts.first().is_some_and(|v| v == "v2beta3") && call.param("readMask").contains("stats");
    match parts.as_slice() {
        [location, "queues", last] if call.method == Method::POST => {
            let found = last
                .split_once(':')
                .and_then(|(id, verb)| Some((find(location, id)?, verb)));
            match found {
                Some((q, verb @ ("pause" | "resume"))) => {
                    let name = queue_name(project, q);
                    changes.paused.lock().unwrap().insert(name, verb == "pause");
                    let now = queues_now(changes, project);
                    let now = now.iter().find(|n| n.id == q.id && n.location == q.location);
                    now.map_or_else(gone, |n| ok(queue(project, n, false)))
                }
                _ => gone(),
            }
        }
        [location, "queues", id, "tasks", last] if call.method == Method::POST => {
            let task = last.strip_suffix(":run").unwrap_or_default();
            let found = find(location, id).and_then(|q| {
                let name = format!("{}/tasks/{task}", queue_name(project, q));
                let all = tasks_now(changes, project, q);
                all.into_iter().find(|t| t.0["name"] == name.as_str())
            });
            match found {
                Some((value, _)) => {
                    changes.send_task(value["name"].as_str().unwrap_or_default());
                    ok(value)
                }
                None => gone(),
            }
        }
        [] => locations(call),
        [location, "queues"] => {
            let here = all.iter().filter(|q| q.location == *location);
            short(call, "queues", here.map(|q| queue(project, q, full)).collect(), 2)
        }
        [location, _, id, "tasks"] => match find(location, id) {
            Some(q) => page(
                call,
                "tasks",
                tasks_now(changes, project, q).into_iter().map(|t| t.0).collect(),
                1000,
            ),
            None => gone(),
        },
        [location, _, id, "tasks", task] => {
            let named = |v: &Value| {
                v["name"]
                    .as_str()
                    .is_some_and(|n| n.ends_with(&format!("/tasks/{task}")))
            };
            match find(location, id).and_then(|q| tasks_now(changes, project, q).into_iter().find(|t| named(&t.0))) {
                Some((mut value, body)) => {
                    if call.param("responseView") == "FULL" {
                        value["httpRequest"]["body"] = json!(STANDARD.encode(body));
                    }
                    ok(value)
                }
                None => gone(),
            }
        }
        _ => not_found("The requested URL was not found on this server."),
    }
}

/// A page of at most this many, however many were asked for, as Google may answer.
pub(crate) fn short(call: &Call, key: &str, items: Vec<Value>, size: usize) -> Response {
    let start: usize = call.param("pageToken").trim_start_matches("page-").parse().unwrap_or(0);
    let next = start + size;
    let total = items.len();
    let mut body = json!({});
    body[key] = items.into_iter().skip(start).take(size).collect::<Vec<_>>().into();
    if next < total {
        body["nextPageToken"] = json!(format!("page-{next}"));
    }
    ok(body)
}

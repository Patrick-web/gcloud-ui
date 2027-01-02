//! The logs of a project: what its services wrote, and the log of changes among them. Read with
//! Google's whole query language, so that a mistake never looks like "nothing was found".

use crate::State;
use crate::faults::FaultKind;
use crate::http::{Call, error, ok};
use crate::iam::seed;
use crate::run;
use crate::{EMPTY, FLOOD, PROD};
use axum::body::Body;
use axum::response::Response;
use bytes::Bytes;
use cloud_core::format::parse_time;
use cloud_core::logging::query::{self, Entry, Left, Op, Tree, Want};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use time::{Duration, OffsetDateTime};
use tokio::sync::broadcast;

/// The service whose payments failed for six minutes, a quarter of an hour ago.
pub const CHECKOUT: &str = "checkout-api";
pub const FRONT: &str = "shop-front";
/// So many lines of `CHECKOUT` are errors, all in the last hour.
pub const ERRORS: usize = 36;
/// What each of them says first.
pub const DEADLINE: &str = "DeadlineExceeded: the payment provider did not answer in 10 s";

/// So many orders stand in each line of the nightly export, which makes it very large.
pub const LARGE: u64 = 600;

const TRACE: &str = "  at PaymentClient.charge (payment.ts:88)\n  at Checkout.place (checkout.ts:142)\n  at async handler (server.ts:57)";
const PATHS: [&str; 5] = ["/cart", "/products/41", "/checkout", "/products/7", "/health"];

fn stamp(t: OffsetDateTime) -> String {
    let (d, ms) = (t.date(), t.millisecond());
    let month = u8::from(d.month());
    format!(
        "{}-{month:02}-{:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        d.year(),
        d.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

/// A number that looks like chance and is the same every time.
fn mixed(n: u64) -> u64 {
    let x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23) ^ 0x5DEE_CE66;
    x.wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 16
}

struct Tick<'a> {
    project: &'a str,
    n: u64,
    at: OffsetDateTime,
    /// The payment provider does not answer.
    down: bool,
}

impl Tick<'_> {
    fn line(&self, kind: &str, after_ms: i64, severity: &str, (resource, labels): (&str, Value)) -> Value {
        let at = stamp(self.at + Duration::milliseconds(after_ms));
        let mut labels = labels;
        labels["project_id"] = json!(self.project);
        // A program often writes the id of its request alone, without the project before it.
        let id = format!("{:032x}", mixed(self.n) as u128 * 0x1_0000_0001);
        let trace = match kind != "r" && self.n % 2 == 1 {
            true => id,
            false => format!("projects/{}/traces/{id}", self.project),
        };
        json!({
            "insertId": format!("{:x}{kind}", mixed(self.n) & 0xff_ffff),
            "timestamp": at,
            "receiveTimestamp": stamp(self.at + Duration::milliseconds(after_ms + 310)),
            "severity": severity,
            "logName": format!("projects/{}/logs/{}", self.project, if kind == "r" { "requests" } else { "stdout" }),
            "resource": {"type": resource, "labels": labels},
            "trace": trace,
        })
    }

    fn lines(&self) -> Vec<Value> {
        let path = PATHS[(self.n % 5) as usize];
        let pays = path == "/checkout";
        let failed = self.down && pays;
        let mut asked = self.line(
            "r",
            0,
            if failed { "WARNING" } else { "INFO" },
            (
                "http_load_balancer",
                json!({"url_map_name": FRONT, "forwarding_rule_name": "shop-https"}),
            ),
        );
        asked["httpRequest"] = json!({
            "requestMethod": if pays { "POST" } else { "GET" },
            "requestUrl": format!("https://shop.northwind.example{path}"),
            "status": if failed { 502 } else { 200 },
            "latency": if failed { "10.004s".to_string() } else { format!("0.{:03}s", 20 + mixed(self.n) % 180) },
            "userAgent": "Mozilla/5.0 (Macintosh)",
            "remoteIp": format!("198.51.100.{}", mixed(self.n) % 200 + 1),
        });
        let mut all = vec![asked];
        let service = || {
            (
                "cloud_run_revision",
                json!({"service_name": CHECKOUT, "revision_name": "checkout-api-00042-xuq", "location": "europe-west1"}),
            )
        };
        let order = format!("4f2a-{}", 1000 + mixed(self.n) % 9000);
        if failed {
            let mut line = self.line("e", 10_004, "ERROR", service());
            line["textPayload"] = json!(format!("{DEADLINE}\n{TRACE}"));
            all.push(line);
        } else if pays {
            let items = mixed(self.n) % 4 + 1;
            let mut line = self.line("o", 120, "INFO", service());
            line["jsonPayload"] = json!({
                "message": format!("Order {order} placed for {items} items"),
                "order_id": order,
                "items": items,
                "user_id": format!("u-{}", mixed(self.n + 1) % 50_000),
            });
            all.push(line);
        } else if self.down && path == "/cart" {
            let mut line = self.line("w", 40, "WARNING", service());
            line["textPayload"] = json!(concat!(
                "Retrying the payment provider, attempt 2 of 3: ",
                r#"{"provider":"northpay","status":504,"reply":"{\"retry\":true,\"wait_seconds\":2}"}"#
            ));
            all.push(line);
        }
        if self.n % 8 == 3 {
            let pod = json!({"container_name": "report-builder", "cluster_name": "batch-cluster", "namespace_name": "reports",
                "pod_name": "report-builder-a4c6b-5e575", "location": "europe-west1-b"});
            let mut line = self.line("d", 700, "DEBUG", ("k8s_container", pod));
            line["textPayload"] = json!("Waiting for the next schedule");
            all.push(line);
        }
        if self.n % 450 == 7 {
            let job = json!({"job_name": "nightly-export", "location": "europe-west1"});
            let mut line = self.line("j", 900, "NOTICE", ("cloud_run_job", job));
            // A very large entry: the first orders of the file are written into it.
            let orders: Vec<Value> = (0..LARGE)
                .map(|i| json!({"order_id": format!("4f2a-{}", 1000 + i), "items": i % 4 + 1, "total": format!("{}.90", 12 + i % 80)}))
                .collect();
            line["jsonPayload"] = json!({"message": "Exported 18,204 orders to gs://northwind-exports/orders.csv",
                "rows": 18_204, "orders": orders});
            // A job is not a request, so its line has no id of one.
            line.as_object_mut().map(|l| l.remove("trace"));
            all.push(line);
        }
        all
    }
}

/// What the services of a project wrote in the last seven days. In production a request every two
/// seconds in the last hour; elsewhere one every five minutes.
fn lines(project: &str, now: OffsetDateTime) -> Vec<Value> {
    if project == EMPTY {
        return vec![];
    }
    let busy: u64 = if project == PROD { 1800 } else { 0 };
    let recent = (0..busy).map(|n| (n, Duration::seconds(1 + n as i64 * 2)));
    let older = (0..2004).map(|n| {
        (
            busy + n,
            Duration::seconds(150 + n as i64 * 300) + Duration::hours(i64::from(busy > 0)),
        )
    });
    let ticks = recent.chain(older).map(|(n, age)| Tick {
        project,
        n,
        at: now - age,
        down: project == PROD && (Duration::minutes(12)..Duration::minutes(18)).contains(&age),
    });
    let mut all: Vec<Value> = ticks.flat_map(|t| t.lines()).collect();
    all.extend(
        run::wrote(project)
            .iter()
            .enumerate()
            // The runs count from one start for the whole process, and their lines go with them.
            .map(|(n, w)| task_line(project, seed::started(), n, w)),
    );
    all
}

/// The line a task of a job wrote, named as Cloud Run names it: by its run and its number.
fn task_line(project: &str, now: OffsetDateTime, n: usize, w: &run::Wrote) -> Value {
    let started = now - Duration::seconds((w.days * 86_400.0) as i64);
    let at = started + Duration::seconds(20 + w.task as i64);
    let (severity, text) = match w.failed {
        true => (
            "ERROR",
            format!("Task {} failed: the order service did not answer", w.task),
        ),
        false => ("INFO", format!("Task {} started", w.task)),
    };
    json!({
        "insertId": format!("{n:x}t"),
        "timestamp": stamp(at),
        "receiveTimestamp": stamp(at + Duration::milliseconds(310)),
        "severity": severity,
        "logName": format!("projects/{project}/logs/run.googleapis.com%2Fstderr"),
        "resource": {"type": "cloud_run_job",
            "labels": {"job_name": w.job, "location": w.region, "project_id": project}},
        "labels": {"run.googleapis.com/execution_name": w.run,
            "run.googleapis.com/task_index": w.task.to_string()},
        "textPayload": text,
    })
}

/// So many lines the busy project wrote in the last hour.
pub const FLOODED: usize = 100_000;

/// The lines of the busy project, the newest first. Made once: they are many.
fn flood(written: &Written) -> &[Value] {
    written.flood.get_or_init(|| {
        let now = written.started;
        let labels = json!({"service_name": "import-worker", "location": "europe-west1", "project_id": FLOOD});
        let line = |n: usize| {
            // One line every 30 thousandths of a second: fifty minutes in all.
            let at = now - Duration::milliseconds(1000 + n as i64 * 30);
            json!({
                "insertId": format!("{n:x}f"),
                "timestamp": stamp(at),
                "receiveTimestamp": stamp(at + Duration::milliseconds(310)),
                "severity": if n % 50 == 7 { "WARNING" } else { "INFO" },
                "logName": format!("projects/{FLOOD}/logs/stdout"),
                "resource": {"type": "cloud_run_revision", "labels": labels},
                "textPayload": format!("Imported batch {} of the catalogue", FLOODED - n),
            })
        };
        (0..FLOODED).map(line).collect()
    })
}

/// A page of the busy project, without making its lines again for every page.
fn flood_page(written: &Written, wanted: &query::Query, start: usize, size: usize) -> Value {
    let mut found = flood(written)
        .iter()
        .filter(|e| wanted.matches(&Entry::new(e)))
        .skip(start);
    let chunk: Vec<&Value> = found.by_ref().take(size).collect();
    let mut answer = json!({});
    if !chunk.is_empty() {
        answer["entries"] = json!(chunk);
    }
    if found.next().is_some() {
        answer["nextPageToken"] = json!(format!("entry-{}", start + chunk.len()));
    }
    answer
}

/// From when on the filter asks, when it says so.
fn from(tree: &Tree) -> Option<&str> {
    match tree {
        Tree::And(parts) => parts.iter().find_map(from),
        Tree::Group(inner) => from(inner),
        Tree::Compare {
            left: Left::Field(field),
            op: Op::AtLeast | Op::Above,
            value: Want::One { value, .. },
        } if field == "timestamp" => Some(value),
        _ => None,
    }
}

/// What was written after the start, and the streams that listen for it.
pub struct Written {
    /// When this stand-in started: the ages of the made-up lines count from then. Each has its own,
    /// so that a long run of tests doesn't push lines out of "the last hour".
    started: OffsetDateTime,
    flood: std::sync::OnceLock<Vec<Value>>,
    lines: Mutex<Vec<(String, Value)>>,
    /// The project, and a message of the stream.
    said: broadcast::Sender<(String, Value)>,
    count: AtomicU64,
    /// The filter of every request for lines, as it arrived.
    pub(crate) asked: Mutex<Vec<String>>,
}

impl Default for Written {
    fn default() -> Self {
        Self {
            started: OffsetDateTime::now_utc(),
            flood: Default::default(),
            lines: Mutex::default(),
            said: broadcast::channel(1024).0,
            count: AtomicU64::new(0),
            asked: Mutex::default(),
        }
    }
}

impl Written {
    pub fn write(&self, project: &str, severity: &str, service: &str, message: &str) {
        let now = OffsetDateTime::now_utc();
        let n = self.count.fetch_add(1, Ordering::Relaxed);
        let labels = json!({"service_name": service, "location": "europe-west1", "project_id": project});
        let line = json!({
            "insertId": format!("{:x}w", mixed(n) & 0xff_ffff),
            "timestamp": stamp(now),
            "receiveTimestamp": stamp(now + Duration::milliseconds(310)),
            "severity": severity,
            "logName": format!("projects/{project}/logs/stdout"),
            "resource": {"type": "cloud_run_revision", "labels": labels},
            "textPayload": message,
        });
        self.lines.lock().unwrap().push((project.to_string(), line.clone()));
        // Nobody listening is no failure.
        let _ = self.said.send((project.to_string(), json!({"entries": [line]})));
    }

    pub fn leave_out(&self, project: &str, lines: u64) {
        let _ = self.said.send((project.to_string(), left_out(lines)));
    }

    fn of(&self, project: &str) -> Vec<Value> {
        let lines = self.lines.lock().unwrap();
        let own = lines.iter().filter(|(p, _)| p == project);
        own.map(|(_, line)| line.clone()).collect()
    }
}

/// Google writes the number as text.
fn left_out(lines: u64) -> Value {
    json!({"suppressionInfo": [{"reason": "RATE_LIMIT", "suppressedCount": lines.to_string()}]})
}

pub(crate) fn handle(state: &State, call: &Call) -> Response {
    match call.parts.last().map(String::as_str) {
        Some("entries:tail") => tail(state, call),
        _ => list(state, call),
    }
}

/// `entries:tail`: what is written from now on, as a list that does not end.
fn tail(state: &State, call: &Call) -> Response {
    let body = call.json();
    let filter = body["filter"].as_str().unwrap_or_default();
    let wanted = match query::parse(filter).and_then(|tree| query::compile(&tree)) {
        Ok(wanted) => wanted,
        Err(e) => return error(400, "INVALID_ARGUMENT", &format!("Unparseable filter: {}", e.message)),
    };
    let names = body["resourceNames"].as_array().into_iter().flatten();
    let projects: Vec<String> = names
        .filter_map(|n| Some(n.as_str()?.strip_prefix("projects/")?.to_string()))
        .collect();
    let mut first = vec![];
    for fault in &call.faults {
        if let FaultKind::LeftOut(lines) = fault {
            first.push(left_out(*lines));
        }
    }
    let cut = call.faults.contains(&FaultKind::Cut);
    let part = |message: &Value| Ok::<_, std::io::Error>(Bytes::from(format!("{message}\n,\n")));
    let opening = std::iter::once(Ok(Bytes::from_static(b"[")));
    let opening = futures::stream::iter(opening.chain(first.iter().map(part)).collect::<Vec<_>>());
    let (projects, wanted) = (std::sync::Arc::new(projects), std::sync::Arc::new(wanted));
    let heard = state.written.said.subscribe();
    let later = futures::stream::unfold((heard, first.len()), move |(mut heard, sent)| {
        let (projects, wanted) = (projects.clone(), wanted.clone());
        async move {
            loop {
                if cut && sent > 0 {
                    return None;
                }
                let (project, mut message) = match heard.recv().await {
                    Ok(said) => said,
                    Err(broadcast::error::RecvError::Lagged(lost)) => (String::new(), left_out(lost)),
                    Err(broadcast::error::RecvError::Closed) => return None,
                };
                if !project.is_empty() && !projects.contains(&project) {
                    continue;
                }
                if let Some(entries) = message["entries"].as_array_mut() {
                    entries.retain(|e| wanted.matches(&Entry::new(e)));
                    if entries.is_empty() {
                        continue;
                    }
                }
                return Some((part(&message), (heard, sent + 1)));
            }
        }
    });
    use futures::StreamExt;
    Response::builder()
        .header("content-type", "application/json")
        .body(Body::from_stream(opening.chain(later)))
        .unwrap()
}

/// `entries:list`, newest first, in pages.
fn list(state: &State, call: &Call) -> Response {
    let body = call.json();
    let names: Vec<&str> = body["resourceNames"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if names.is_empty() {
        return error(400, "INVALID_ARGUMENT", "resource_names must not be empty");
    }
    let filter = body["filter"].as_str().unwrap_or_default();
    state.written.asked.lock().unwrap().push(filter.to_string());
    let tree = match query::parse(filter) {
        Ok(tree) => tree,
        Err(e) => return error(400, "INVALID_ARGUMENT", &format!("Unparseable filter: {}", e.message)),
    };
    let wanted = match query::compile(&tree) {
        Ok(wanted) => wanted,
        Err(e) => return error(400, "INVALID_ARGUMENT", &format!("Unparseable filter: {}", e.message)),
    };
    let token = body["pageToken"].as_str().unwrap_or_default();
    let start: usize = token.trim_start_matches("entry-").parse().unwrap_or(0);
    // A long search first answers with nothing and "go on", as Google does.
    let long = token.is_empty() && from(&tree).is_some_and(|from| from < seed::ago(20.).as_str());
    if long || call.faults.contains(&FaultKind::NotYet) {
        return ok(json!({"nextPageToken": format!("entry-{start}")}));
    }
    let size = body["pageSize"].as_u64().unwrap_or(50).clamp(1, 1000) as usize;
    if names == [format!("projects/{FLOOD}")] && body["orderBy"].as_str() == Some("timestamp desc") {
        return ok(flood_page(&state.written, &wanted, start, size));
    }
    let own = |name: &&str| {
        let project = name.strip_prefix("projects/");
        let old = project.map(|p| lines(p, state.written.started)).unwrap_or_default();
        old.into_iter()
            .chain(project.map(|p| state.written.of(p)).unwrap_or_default())
    };
    let mut entries: Vec<Value> = names
        .iter()
        .flat_map(|n| seed::log(n).into_iter().chain(own(n)))
        .collect();
    entries.retain(|e| wanted.matches(&Entry::new(e)));
    entries.sort_by_key(|e| parse_time(e["timestamp"].as_str().unwrap_or_default()));
    // Google starts with the oldest unless it is asked otherwise.
    if body["orderBy"].as_str() == Some("timestamp desc") {
        entries.reverse();
    }
    let total = entries.len();
    let chunk: Vec<_> = entries.into_iter().skip(start).take(size).collect();
    let next = start + chunk.len();
    let mut answer = json!({});
    if !chunk.is_empty() {
        answer["entries"] = json!(chunk);
    }
    if next < total {
        answer["nextPageToken"] = json!(format!("entry-{next}"));
    }
    ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_stand_in_has_new_lines_however_long_the_process_has_run() {
        let first = seed::started();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let written = Written::default();
        assert!(written.started - first >= Duration::seconds(1));
        for newest in [&lines(PROD, written.started)[0], &flood(&written)[0]] {
            let at = parse_time(newest["timestamp"].as_str().unwrap()).unwrap();
            let age = OffsetDateTime::now_utc() - at;
            assert!(age >= Duration::ZERO && age < Duration::milliseconds(1400), "{newest}");
        }
    }
}

//! The logs of a project: what its services wrote, and the log of changes among them. Read with
//! Google's whole query language, so that a mistake never looks like "nothing was found".

use crate::faults::FaultKind;
use crate::http::{Call, error, ok};
use crate::iam::seed;
use crate::{EMPTY, PROD};
use axum::response::Response;
use cloud_core::format::parse_time;
use cloud_core::logging::query::{self, Entry, Left, Op, Tree, Want};
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};

/// The service whose payments failed for six minutes, a quarter of an hour ago.
pub const CHECKOUT: &str = "checkout-api";
pub const FRONT: &str = "shop-front";
/// So many lines of `CHECKOUT` are errors, all in the last hour.
pub const ERRORS: usize = 36;
/// What each of them says first.
pub const DEADLINE: &str = "DeadlineExceeded: the payment provider did not answer in 10 s";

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
        json!({
            "insertId": format!("{:x}{kind}", mixed(self.n) & 0xff_ffff),
            "timestamp": at,
            "receiveTimestamp": stamp(self.at + Duration::milliseconds(after_ms + 310)),
            "severity": severity,
            "logName": format!("projects/{}/logs/{}", self.project, if kind == "r" { "requests" } else { "stdout" }),
            "resource": {"type": resource, "labels": labels},
            "trace": format!("projects/{}/traces/{:032x}", self.project, mixed(self.n) as u128 * 0x1_0000_0001),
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
            line["textPayload"] = json!("Retrying the payment provider, attempt 2 of 3");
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
            line["jsonPayload"] =
                json!({"message": "Exported 18,204 orders to gs://northwind-exports/orders.csv", "rows": 18_204});
            all.push(line);
        }
        all
    }
}

/// What the services of a project wrote in the last seven days. In production a request every two
/// seconds in the last hour; elsewhere one every five minutes.
pub fn lines(project: &str) -> Vec<Value> {
    if project == EMPTY {
        return vec![];
    }
    let now = seed::started();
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
    ticks.flat_map(|t| t.lines()).collect()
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

/// `entries:list`, newest first, in pages.
pub(crate) fn list(call: &Call) -> Response {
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
    let tree = match query::parse(body["filter"].as_str().unwrap_or_default()) {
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
    let own = |name: &&str| name.strip_prefix("projects/").map(lines).unwrap_or_default();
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
    let size = body["pageSize"].as_u64().unwrap_or(50).clamp(1, 1000) as usize;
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

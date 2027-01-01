//! Pub/Sub: topics and subscriptions of a shop, with messages that wait, are handed out, handed
//! back and moved to dead letters as the real service does. Everything is invented.

use crate::http::{Call, decode, error, not_found, ok, page, page_of_at_most};
use crate::iam::seed::{ago, started};
use crate::{PROD, STAGING};
use axum::http::Method;
use axum::response::Response;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const DELETED: &str = "_deleted-topic_";
const DAY: u64 = 86_400;
/// A page holds no more than this, however many are asked for.
const PAGE: usize = 50;

/// What waits in each project, made when it is first asked for.
#[derive(Default)]
pub(crate) struct Broker(Mutex<HashMap<String, Project>>);

#[derive(Default)]
struct Project {
    topics: Vec<Topic>,
    subs: Vec<Sub>,
    /// The number of the last message.
    last: u64,
}

struct Topic {
    id: String,
    retention: Option<u64>,
    schema: Option<&'static str>,
}

#[derive(Default)]
struct Sub {
    id: String,
    /// Empty when the topic was deleted.
    topic: String,
    /// The fields of the resource that set it apart from a plain pull subscription.
    extra: Value,
    ack_deadline: u64,
    /// Topic and number of deliveries after which a message moves there.
    dead: Option<(String, u32)>,
    exactly_once: bool,
    /// The most that one pull brings.
    at_most: usize,
    /// Messages that wait beyond the ones kept here.
    more: u64,
    /// The age of the oldest, in seconds.
    oldest: u64,
    /// Whether Monitoring has numbers of it.
    measured: bool,
    queue: Vec<Held>,
}

#[derive(Clone, Default)]
struct Held {
    id: String,
    data: Vec<u8>,
    attributes: BTreeMap<String, String>,
    ordering_key: String,
    published: String,
    deliveries: u32,
    hidden_until: Option<Instant>,
}

impl Held {
    fn hidden(&self) -> bool {
        self.hidden_until.is_some_and(|until| until > Instant::now())
    }

    fn ack_id(&self) -> String {
        format!("ack-{}-{}", self.id, self.deliveries)
    }
}

fn now() -> String {
    OffsetDateTime::now_utc().format(&Rfc3339).unwrap_or_default()
}

impl Project {
    fn add(&mut self, sub: &str, data: Vec<u8>, attributes: &[(&str, &str)], key: &str, minutes: f64) {
        self.last += 1;
        let held = Held {
            id: format!("{}", 11_840_000_000_000 + self.last),
            data,
            attributes: attributes.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            ordering_key: key.into(),
            published: ago(minutes / 1440.0),
            ..Held::default()
        };
        if let Some(s) = self.subs.iter_mut().find(|s| s.id == sub) {
            s.queue.push(held);
        }
    }

    /// Gives a message to every subscription of a topic.
    fn deliver(&mut self, topic: &str, mut message: Held) -> String {
        self.last += 1;
        message.id = format!("{}", 11_840_000_000_000 + self.last);
        message.published = now();
        message.deliveries = 0;
        message.hidden_until = None;
        for s in self.subs.iter_mut().filter(|s| s.topic == topic) {
            s.queue.push(message.clone());
        }
        message.id
    }

    /// Moves what was delivered too often and is not held any more to its dead-letter topic.
    fn settle(&mut self, project: &str) {
        let mut moving = vec![];
        for s in &mut self.subs {
            let Some((to, limit)) = s.dead.clone() else { continue };
            let (gone, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut s.queue)
                .into_iter()
                .partition(|m| m.deliveries >= limit && !m.hidden());
            s.queue = stay;
            for mut m in gone {
                let published = m.published.clone();
                for (name, value) in [
                    ("DeliveryCount", m.deliveries.to_string()),
                    ("Subscription", s.id.clone()),
                    ("SubscriptionProject", project.to_string()),
                    ("TopicPublishTime", published),
                ] {
                    m.attributes.insert(format!("CloudPubSubDeadLetterSource{name}"), value);
                }
                moving.push((to.clone(), m));
            }
        }
        for (to, m) in moving {
            self.deliver(&to, m);
        }
    }
}

fn order(n: u32) -> Vec<u8> {
    let total = 1_200 + (n * 739) % 9_000;
    json!({"order": format!("NW-{}", 48_200 + n), "total_cents": total, "currency": "EUR",
        "lines": [{"sku": "mug-blue", "count": 1 + n % 3}], "note": "Grüße – 配送は朝に 🚚"})
    .to_string()
    .into_bytes()
}

fn topics(project: &str) -> Vec<Topic> {
    let topic = |id: &str| Topic {
        id: id.into(),
        retention: None,
        schema: None,
    };
    if project == STAGING {
        return ["orders", "signups"].map(topic).into();
    }
    let mut all: Vec<Topic> = [
        "orders",
        "orders-dead-letters",
        "signups",
        "payments",
        "shipments",
        "audit-events",
        "click-stream",
        "cart-abandoned",
        "thumbnails",
        "reports",
        "basket-expiry",
    ]
    .map(topic)
    .into();
    all[0].retention = Some(DAY);
    all[0].schema = Some("order-v3");
    let areas = [
        "billing",
        "search",
        "catalogue",
        "warehouse",
        "support",
        "mobile",
        "pricing",
    ];
    for n in 0..49 {
        all.push(topic(&format!(
            "{}-events-for-region-{:02}",
            areas[n % areas.len()],
            n + 1
        )));
    }
    all
}

fn subs(project: &str) -> Vec<Sub> {
    let sub = |id: &str, topic: &str, waiting: u64, oldest: u64| Sub {
        id: id.into(),
        topic: topic.into(),
        extra: json!({}),
        ack_deadline: 30,
        at_most: 1000,
        more: waiting,
        oldest,
        measured: true,
        ..Sub::default()
    };
    if project == STAGING {
        return vec![
            sub("billing-orders", "orders", 0, 0),
            sub("mail-signups", "signups", 4, 90),
        ];
    }
    let mut all = vec![
        sub("billing-orders", "orders", 0, 420),
        sub("warehouse-orders", "orders", 0, 35),
        sub("orders-failed", "orders-dead-letters", 0, 2 * DAY),
        sub("click-archive", "click-stream", 1_999_975, 5 * 3_600),
        sub("mail-signups", "signups", 37, 4 * DAY),
        sub("crm-signups", "signups", 3, 20),
        sub("audit-to-bigquery", "audit-events", 12, 8),
        sub("audit-to-bucket", "audit-events", 0, 0),
        sub("shipment-tracker", "shipments", 0, 75),
        sub("payments-ledger", "payments", 0, 12),
        sub("thumbnail-worker", "thumbnails", 0, 300),
        sub("report-builder", "reports", 0, 900),
        sub("idle-reader", "basket-expiry", 0, 0),
        sub("old-reports", "", 5, 12 * DAY),
        sub("new-reader", "basket-expiry", 0, 0),
    ];
    for s in &mut all {
        match s.id.as_str() {
            "billing-orders" => {
                s.dead = Some(("orders-dead-letters".into(), 5));
                s.extra = json!({"retryPolicy": {"minimumBackoff": "10s", "maximumBackoff": "600s"},
                    "labels": {"team": "billing"}});
            }
            "click-archive" => s.at_most = 4,
            "crm-signups" => {
                s.extra =
                    json!({"pushConfig": {"pushEndpoint": "https://crm.internal.northwind.example/hooks/signup"}});
            }
            "audit-to-bigquery" => {
                s.extra = json!({"bigqueryConfig": {"table": "northwind-prod-4481.audit.events"}});
            }
            "audit-to-bucket" => {
                s.extra = json!({"cloudStorageConfig": {"bucket": "northwind-audit-archive"}});
            }
            "shipment-tracker" => s.extra = json!({"enableMessageOrdering": true}),
            "payments-ledger" => s.exactly_once = true,
            "idle-reader" => s.extra = json!({"filter": "attributes.kind = \"expired\"", "expirationPolicy": {}}),
            "new-reader" => s.measured = false,
            _ => {}
        }
    }
    let named = all.len();
    let fillers: Vec<_> = topics(project).into_iter().skip(11).collect();
    for n in 0..(140 - named) {
        let topic = &fillers[n % fillers.len()].id;
        let job = ["indexer", "mailer", "exporter"][n / fillers.len()];
        let waiting = (n as u64 * 37) % 900;
        let oldest = if waiting == 0 { 0 } else { 30 + waiting * 7 };
        all.push(sub(&format!("{topic}-{job}"), topic, waiting, oldest));
    }
    all
}

fn seed(project: &str) -> Project {
    if project != PROD && project != STAGING {
        return Project::default();
    }
    let mut p = Project {
        topics: topics(project),
        subs: subs(project),
        last: 0,
    };
    if project == STAGING {
        return p;
    }
    for n in 0..3 {
        let id = [("kind", "paid"), ("source", "web-shop")];
        p.add("billing-orders", order(n), &id, "", 7.0 - f64::from(n));
        p.add("warehouse-orders", order(n), &id, "", 3.0 - f64::from(n));
    }
    for n in 0..6 {
        let tries = [
            ("kind", "paid"),
            ("CloudPubSubDeadLetterSourceDeliveryCount", "5"),
            ("CloudPubSubDeadLetterSourceSubscription", "billing-orders"),
            ("CloudPubSubDeadLetterSourceSubscriptionProject", PROD),
        ];
        p.add("orders-failed", order(100 + n), &tries, "", 2_880.0 - f64::from(n));
    }
    for n in 0..25 {
        let click = format!("{{\"page\":\"/products/{n}\",\"visitor\":\"v-{}\"}}", 7_000 + n);
        p.add("click-archive", click.into_bytes(), &[], "", 300.0);
    }
    p.add(
        "mail-signups",
        b"welcome: ada@northwind.example".to_vec(),
        &[],
        "",
        5_760.0,
    );
    p.add("crm-signups", b"{}".to_vec(), &[], "", 1.0);
    for n in 0..4 {
        let parcel = format!("{{\"parcel\":{},\"state\":\"packed\"}}", 900 + n);
        p.add("shipment-tracker", parcel.into_bytes(), &[], "parcel-900", 2.0);
        p.add("payments-ledger", order(200 + n), &[("kind", "captured")], "", 1.0);
    }
    let picture: Vec<u8> = (0..4_096u32).map(|i| (i * 31 % 251) as u8).collect();
    p.add("thumbnail-worker", picture, &[("content-type", "image/png")], "", 5.0);
    let rows: Vec<_> = (0..12_000)
        .map(|i| json!({"row": i, "shop": "Zürich Hauptbahnhof", "total_cents": i * 113}))
        .collect();
    let report = json!({"report": "daily", "rows": rows}).to_string();
    p.add("report-builder", report.into_bytes(), &[], "", 15.0);
    p
}

fn duration(seconds: u64) -> String {
    format!("{seconds}s")
}

fn subscription(project: &str, s: &Sub) -> Value {
    let topic = if s.topic.is_empty() {
        DELETED.to_string()
    } else {
        format!("projects/{project}/topics/{}", s.topic)
    };
    let mut v = json!({
        "name": format!("projects/{project}/subscriptions/{}", s.id),
        "topic": topic,
        "pushConfig": {},
        "ackDeadlineSeconds": s.ack_deadline,
        "messageRetentionDuration": duration(7 * DAY),
        "expirationPolicy": {"ttl": duration(31 * DAY)},
        "state": "ACTIVE",
    });
    if let Some((to, limit)) = &s.dead {
        v["deadLetterPolicy"] = json!({"deadLetterTopic": format!("projects/{project}/topics/{to}"),
            "maxDeliveryAttempts": limit});
    }
    if s.exactly_once {
        v["enableExactlyOnceDelivery"] = json!(true);
    }
    for (key, value) in s.extra.as_object().into_iter().flatten() {
        v[key] = value.clone();
    }
    v
}

fn topic(project: &str, t: &Topic) -> Value {
    let mut v = json!({"name": format!("projects/{project}/topics/{}", t.id)});
    if let Some(seconds) = t.retention {
        v["messageRetentionDuration"] = json!(duration(seconds));
    }
    if let Some(schema) = t.schema {
        v["schemaSettings"] = json!({"schema": format!("projects/{project}/schemas/{schema}")});
    }
    v
}

impl Broker {
    pub(crate) fn hold_messages(&self, project: &str, id: &str, count: usize) {
        let mut all = self.0.lock().unwrap();
        let held = all.entry(project.to_string()).or_insert_with(|| seed(project));
        for n in 0..count {
            held.add(id, format!("message {n}").into_bytes(), &[], "", 1.0);
        }
    }

    pub(crate) fn add_pull_subscription(&self, project: &str, topic: &str, id: &str) {
        let mut all = self.0.lock().unwrap();
        let held = all.entry(project.to_string()).or_insert_with(|| seed(project));
        if !held.topics.iter().any(|t| t.id == topic) {
            held.topics.push(Topic {
                id: topic.into(),
                retention: None,
                schema: None,
            });
        }
        held.subs.push(Sub {
            id: id.into(),
            topic: topic.into(),
            extra: json!({}),
            ack_deadline: 30,
            at_most: 1000,
            ..Sub::default()
        });
    }
}

/// The permission that a request needs.
pub(crate) fn permission(call: &Call) -> &'static str {
    let topics = call.parts.get(3).is_some_and(|p| p == "topics");
    match call.verb() {
        "pull" | "modifyAckDeadline" | "acknowledge" => "pubsub.subscriptions.consume",
        "publish" => "pubsub.topics.publish",
        "getIamPolicy" if topics => "pubsub.topics.getIamPolicy",
        "getIamPolicy" => "pubsub.subscriptions.getIamPolicy",
        _ if topics => "pubsub.topics.list",
        _ => "pubsub.subscriptions.list",
    }
}

fn policy(project: &str) -> Value {
    json!({"version": 1, "etag": "ACAB", "bindings": [
        {"role": "roles/pubsub.publisher",
         "members": [format!("serviceAccount:checkout@{project}.iam.gserviceaccount.com")]},
        {"role": "roles/pubsub.subscriber",
         "members": [format!("serviceAccount:billing@{project}.iam.gserviceaccount.com"),
             "group:on-call@northwind.example"]},
    ]})
}

pub(crate) fn handle(broker: &Broker, call: &Call) -> Response {
    let project = call.project().to_string();
    let mut all = broker.0.lock().unwrap();
    let held = all.entry(project.clone()).or_insert_with(|| seed(&project));
    held.settle(&project);
    // v1/projects/{project}/{kind}[/{name}[:verb][/subscriptions]]
    let kind = call.parts.get(3).map(String::as_str).unwrap_or_default();
    // As Google does: what a path says is decoded, and a plus in it stays a plus.
    let named = call.parts.get(4).map(|n| {
        let n = n.split(':').next().unwrap_or_default();
        decode(&n.replace('+', "%2B"))
    });
    let name = named.as_deref();
    match (&call.method, kind, name, call.verb()) {
        (&Method::GET, "topics", None, _) => {
            let items = held.topics.iter().map(|t| topic(&project, t)).collect();
            page_of_at_most(call, "topics", items, PAGE)
        }
        (&Method::GET, "subscriptions", None, _) => {
            let items = held.subs.iter().map(|s| subscription(&project, s)).collect();
            page_of_at_most(call, "subscriptions", items, PAGE)
        }
        (&Method::GET, "topics" | "subscriptions", Some(id), "getIamPolicy") => {
            let there = match kind {
                "topics" => held.topics.iter().any(|t| t.id == id),
                _ => held.subs.iter().any(|s| s.id == id),
            };
            match there {
                true => ok(policy(&project)),
                false => not_found("Resource not found."),
            }
        }
        (&Method::GET, "topics", Some(topic), _) if call.parts.get(5).is_some() => {
            let of = held.subs.iter().filter(|s| s.topic == topic);
            let items = of
                .map(|s| json!(format!("projects/{project}/subscriptions/{}", s.id)))
                .collect();
            page(call, "subscriptions", items, PAGE)
        }
        (&Method::POST, "topics", Some(topic), "publish") => publish(held, topic, &call.json()),
        (&Method::POST, "subscriptions", Some(id), verb) => {
            let Some(s) = held.subs.iter_mut().find(|s| s.id == id) else {
                return not_found("Resource not found.");
            };
            let answer = match verb {
                "pull" => pull(s, &call.json()),
                "modifyAckDeadline" => hide(s, &call.json()),
                "acknowledge" => acknowledge(s, &call.json()),
                _ => not_found("Unknown method"),
            };
            held.settle(&project);
            answer
        }
        _ => not_found("Resource not found."),
    }
}

fn publish(project: &mut Project, topic: &str, body: &Value) -> Response {
    if !project.topics.iter().any(|t| t.id == topic) {
        return not_found("Resource not found (resource=topic).");
    }
    let mut ids = vec![];
    for sent in body["messages"].as_array().into_iter().flatten() {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let attributes: BTreeMap<String, String> = sent["attributes"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.clone(), text(v)))
            .collect();
        let data = STANDARD.decode(text(&sent["data"])).unwrap_or_default();
        if (data.is_empty() && attributes.is_empty()) || attributes.keys().any(|k| k.starts_with("goog")) {
            return error(400, "INVALID_ARGUMENT", "The message is not valid.");
        }
        let message = Held {
            data,
            attributes,
            ordering_key: text(&sent["orderingKey"]),
            ..Held::default()
        };
        ids.push(project.deliver(topic, message));
    }
    ok(json!({"messageIds": ids}))
}

fn pull(s: &mut Sub, body: &Value) -> Response {
    if !["pushConfig", "bigqueryConfig", "cloudStorageConfig"]
        .iter()
        .all(|k| s.extra[*k].is_null())
    {
        return error(
            400,
            "FAILED_PRECONDITION",
            "This method is not supported for this subscription type.",
        );
    }
    let most = (body["maxMessages"].as_u64().unwrap_or(1) as usize).min(s.at_most);
    let until = Instant::now() + Duration::from_secs(s.ack_deadline);
    let counted = s.dead.is_some();
    let received: Vec<_> = s
        .queue
        .iter_mut()
        .filter(|m| !m.hidden())
        .take(most)
        .map(|m| {
            m.deliveries += 1;
            m.hidden_until = Some(until);
            let mut message = json!({"data": STANDARD.encode(&m.data), "messageId": m.id,
                "publishTime": m.published, "attributes": m.attributes});
            if !m.ordering_key.is_empty() {
                message["orderingKey"] = json!(m.ordering_key);
            }
            let mut out = json!({"ackId": m.ack_id(), "message": message});
            if counted {
                out["deliveryAttempt"] = json!(m.deliveries);
            }
            out
        })
        .collect();
    if received.is_empty() {
        return ok(json!({}));
    }
    ok(json!({"receivedMessages": received}))
}

fn asked(body: &Value) -> Vec<&str> {
    let ids = body["ackIds"].as_array().into_iter().flatten();
    ids.filter_map(Value::as_str).collect()
}

fn hide(s: &mut Sub, body: &Value) -> Response {
    let ids = asked(body);
    let seconds = body["ackDeadlineSeconds"].as_u64().unwrap_or_default();
    let mut found = 0;
    for m in s.queue.iter_mut().filter(|m| ids.contains(&m.ack_id().as_str())) {
        found += 1;
        m.hidden_until = (seconds > 0).then(|| Instant::now() + Duration::from_secs(seconds));
    }
    // Only exactly-once delivery says that an id is no longer good.
    if s.exactly_once && found < ids.len() {
        return error(400, "INVALID_ARGUMENT", "Some acknowledgement ids have expired.");
    }
    ok(json!({}))
}

fn acknowledge(s: &mut Sub, body: &Value) -> Response {
    let ids = asked(body);
    s.queue.retain(|m| !ids.contains(&m.ack_id().as_str()));
    ok(json!({}))
}

/// What Monitoring keeps: how many wait and how old the oldest is.
pub(crate) fn monitoring(broker: &Broker, call: &Call) -> Response {
    let project = call.project().to_string();
    let mut all = broker.0.lock().unwrap();
    let held = all.entry(project.clone()).or_insert_with(|| seed(&project));
    held.settle(&project);
    let filter = call.param("filter");
    let age = filter.contains("oldest_unacked");
    let one = filter
        .split_once("subscription_id=\"")
        .and_then(|(_, rest)| rest.split('"').next());
    let at = |key| OffsetDateTime::parse(call.param(key), &Rfc3339).unwrap_or(started());
    let (from, to) = (at("interval.startTime"), at("interval.endTime"));
    let value = |s: &Sub| {
        let waiting = s.more + s.queue.len() as u64;
        match age {
            true if waiting == 0 => 0,
            true => s.oldest,
            false => waiting,
        }
    };
    let point = |end: OffsetDateTime, value: u64| {
        json!({"interval": {"endTime": end.format(&Rfc3339).unwrap_or_default()},
            "value": {"int64Value": value.to_string()}})
    };
    let series: Vec<_> = held
        .subs
        .iter()
        .filter(|s| s.measured && one.is_none_or(|id| s.id == id))
        .map(|s| {
            // Monitoring is a minute or two behind. The newest point comes first.
            let points: Vec<_> = match one {
                None => vec![point(to - time::Duration::seconds(90), value(s))],
                Some(_) => (0..(to - from).whole_minutes().clamp(0, 500))
                    .map(|i| {
                        let wave = 1.0 - i as f64 / 200.0;
                        let shown = (value(s) as f64 * wave.max(0.1)) as u64;
                        point(to - time::Duration::minutes(i + 1), shown)
                    })
                    .collect(),
            };
            json!({"resource": {"type": "pubsub_subscription", "labels": {"subscription_id": s.id}},
                "points": points})
        })
        .collect();
    page(call, "timeSeries", series, 1000)
}

//! Secret Manager: invented secrets with versions in every state, and values that say that they
//! are none. Changes are kept until the stand-in stops.

use crate::faults::FaultKind;
use crate::http::{Call, error, not_found, ok};
use crate::iam::seed::ago;
use crate::{FLOOD, PROD, STAGING};
use axum::http::Method;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cloud_core::secrets::{LARGEST, Value as Secret};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

/// Fewer than the service allows, so that a long list comes in pages.
const PAGE: usize = 250;

#[derive(Default)]
pub(crate) struct Vault(Mutex<HashMap<String, Vec<Kept>>>);

struct Kept {
    name: String,
    /// Everything about the secret except its name and aliases.
    facts: Value,
    aliases: BTreeMap<String, u64>,
    /// Days that a destroyed version waits.
    delay: Option<u64>,
    /// The oldest first, so that a number is its place plus one.
    versions: Vec<Held>,
    grants: Vec<Value>,
}

struct Held {
    value: Vec<u8>,
    state: &'static str,
    created: String,
    destroyed: Option<String>,
    destroy_at: Option<String>,
    changes: u64,
    /// Answers with a checksum that does not fit.
    broken: bool,
}

impl Held {
    fn new(value: impl Into<Vec<u8>>, state: &'static str, days: f64) -> Self {
        Self {
            value: value.into(),
            state,
            created: ago(days),
            destroyed: (state == "DESTROYED").then(|| ago(days / 2.0)),
            destroy_at: None,
            changes: 0,
            broken: false,
        }
    }

    fn etag(&self) -> String {
        format!("\"{}\"", 1000 + self.changes)
    }
}

impl Kept {
    fn new(name: &str, days: f64, versions: Vec<Held>) -> Self {
        Self {
            name: name.into(),
            facts: json!({"replication": {"automatic": {}}, "createTime": ago(days), "etag": "\"1\""}),
            aliases: BTreeMap::new(),
            delay: None,
            versions,
            grants: vec![],
        }
    }

    fn with(mut self, key: &str, value: Value) -> Self {
        self.facts[key] = value;
        self
    }

    fn at(self, locations: &[&str]) -> Self {
        let replicas: Vec<_> = locations.iter().map(|l| json!({"location": l})).collect();
        self.with("replication", json!({"userManaged": {"replicas": replicas}}))
    }

    fn labelled(self, pairs: &[(&str, &str)]) -> Self {
        let labels: BTreeMap<_, _> = pairs.iter().copied().collect();
        self.with("labels", json!(labels))
    }

    fn granted(mut self, role: &str, members: &[&str]) -> Self {
        self.grants.push(json!({"role": role, "members": members}));
        self
    }

    fn resource(&self, project: &str) -> Value {
        let mut out = self.facts.clone();
        out["name"] = json!(format!("projects/{project}/secrets/{}", self.name));
        if !self.aliases.is_empty() {
            let aliases: BTreeMap<_, _> = self.aliases.iter().map(|(a, n)| (a, n.to_string())).collect();
            out["versionAliases"] = json!(aliases);
        }
        if let Some(days) = self.delay {
            out["versionDestroyTtl"] = json!(format!("{}s", days * 86_400));
        }
        out
    }

    fn version(&self, project: &str, number: usize) -> Value {
        let held = &self.versions[number - 1];
        let mut out = json!({
            "name": format!("projects/{project}/secrets/{}/versions/{number}", self.name),
            "createTime": held.created,
            "state": held.state,
            "etag": held.etag(),
        });
        if let Some(at) = &held.destroyed {
            out["destroyTime"] = json!(at);
        }
        if let Some(at) = &held.destroy_at {
            out["scheduledDestroyTime"] = json!(at);
        }
        out
    }
}

const EXAMPLE: &str = "example-value-not-a-secret";

fn northwind() -> Vec<Kept> {
    let on = |value: &str, days| Held::new(value, "ENABLED", days);
    let off = |value: &str, days| Held::new(value, "DISABLED", days);
    let mut waiting = off("example-old-signing-key", 90.0);
    waiting.destroy_at = Some(ago(-21.0));
    let reader = "roles/secretmanager.secretAccessor";

    let mut payments = Kept::new(
        "payments-api-key",
        400.0,
        vec![
            Held::new("", "DESTROYED", 400.0),
            off("example-previous-key", 120.0),
            on("example-payments-key-not-a-secret", 8.0),
        ],
    )
    .labelled(&[("team", "payments"), ("env", "prod")])
    .granted(
        reader,
        &["serviceAccount:checkout@northwind-prod-4481.iam.gserviceaccount.com"],
    )
    .granted(reader, &["user:contractor@fabrikam.example"]);
    payments.aliases.insert("stable".into(), 3);

    let mut signing = Kept::new(
        "session-signing-key",
        200.0,
        vec![waiting, on("example-signing-key", 40.0)],
    )
    .with("expireTime", json!(ago(-20.0)));
    signing.delay = Some(30);

    let config = "{\n  \"endpoint\": \"https://api.northwind.example\",\n  \"retries\": 3,\n  \
                  \"token\": \"example-value-not-a-secret\"\n}\n";
    let large: String = "example-certificate-line-not-a-secret\n"
        .chars()
        .cycle()
        .take(LARGEST)
        .collect();

    let mut all = vec![
        payments,
        Kept::new(
            "database-url",
            320.0,
            vec![
                on("postgres://app:example@db.northwind.example/old", 320.0),
                on("postgres://app:example@db.northwind.example/orders", 15.0),
            ],
        )
        .at(&["europe-west1", "europe-west4"])
        .labelled(&[("team", "orders"), ("env", "prod")]),
        Kept::new("service-config", 90.0, vec![on(config, 90.0)]).with(
            "rotation",
            json!({"nextRotationTime": ago(-12.0), "rotationPeriod": "2592000s"}),
        ),
        Kept::new(
            "tls-keystore",
            60.0,
            vec![Held::new([0x30, 0x82, 0x00, 0xff, 0x01], "ENABLED", 60.0)],
        ),
        Kept::new("certificate-bundle", 45.0, vec![on(&large, 45.0)]),
        Kept::new("greeting-unicode", 30.0, vec![on("Grüße, 世界 ✓ (not a secret)", 30.0)]),
        Kept::new("public-feature-flags", 25.0, vec![on(EXAMPLE, 25.0)]).granted(reader, &["allUsers"]),
        Kept::new(
            "webhook-token",
            150.0,
            vec![
                on("example-webhook-token", 150.0),
                off("example-webhook-token-new", 2.0),
            ],
        ),
        Kept::new("not-yet-filled", 1.0, vec![]),
        signing,
    ];
    all.sort_by(|a, b| b.facts["createTime"].as_str().cmp(&a.facts["createTime"].as_str()));
    all
}

fn seeded(project: &str) -> Vec<Kept> {
    match project {
        PROD => northwind(),
        STAGING => {
            let mut broken = Held::new(EXAMPLE, "ENABLED", 3.0);
            broken.broken = true;
            let mut all = vec![Kept::new("wrong-checksum", 0.5, vec![broken])];
            all.extend((1..400).map(|i| {
                let versions = vec![Held::new(EXAMPLE, "ENABLED", i as f64)];
                Kept::new(&format!("worker-token-{i:03}"), i as f64, versions)
            }));
            all
        }
        // Listing works here, reading a value does not.
        FLOOD => vec![Kept::new("ingest-key", 12.0, vec![Held::new(EXAMPLE, "ENABLED", 12.0)])],
        _ => vec![],
    }
}

/// What a refused request would have needed.
pub(crate) fn permission(call: &Call) -> &'static str {
    let listing = call.parts.last().is_some_and(|p| p == "versions");
    let secrets = call.parts.last().is_some_and(|p| p == "secrets");
    match call.verb() {
        "access" => "secretmanager.versions.access",
        "addVersion" => "secretmanager.versions.add",
        "enable" => "secretmanager.versions.enable",
        "disable" => "secretmanager.versions.disable",
        "destroy" => "secretmanager.versions.destroy",
        "getIamPolicy" => "secretmanager.secrets.getIamPolicy",
        _ if listing => "secretmanager.versions.list",
        _ if secrets && call.method == Method::POST => "secretmanager.secrets.create",
        _ if secrets => "secretmanager.secrets.list",
        _ => "secretmanager.secrets.get",
    }
}

pub(crate) fn handle(vault: &Vault, call: &Call) -> Response {
    let project = call.project();
    let mut all = vault.0.lock().unwrap();
    let kept = all.entry(project.to_string()).or_insert_with(|| seeded(project));
    let parts: Vec<&str> = call.parts.iter().map(String::as_str).collect();
    match parts.as_slice() {
        ["v1", "projects", _, "secrets"] if call.method == Method::POST => create(kept, project, call),
        ["v1", "projects", _, "secrets"] => {
            let items = kept.iter().map(|k| k.resource(project)).collect();
            paged(call, "secrets", items)
        }
        ["v1", "projects", _, "secrets", last, rest @ ..] => {
            let name = last.split(':').next().unwrap_or_default();
            let Some(secret) = kept.iter_mut().find(|k| k.name == name) else {
                return not_found(&format!("Secret [projects/{project}/secrets/{name}] not found."));
            };
            match rest {
                [] => match call.verb() {
                    "addVersion" => add(secret, project, call),
                    "getIamPolicy" => ok(json!({"bindings": secret.grants, "etag": "ACAB", "version": 1})),
                    _ => ok(secret.resource(project)),
                },
                ["versions"] => {
                    let numbers = (1..=secret.versions.len()).rev();
                    let items = numbers.map(|n| secret.version(project, n)).collect();
                    paged(call, "versions", items)
                }
                ["versions", last] => on_version(secret, project, last, call),
                _ => not_found("Unknown method"),
            }
        }
        _ => not_found("Unknown method"),
    }
}

fn paged(call: &Call, key: &str, items: Vec<Value>) -> Response {
    let size = call.param("pageSize").parse().unwrap_or(25).min(PAGE);
    let start: usize = call.param("pageToken").trim_start_matches("page-").parse().unwrap_or(0);
    let total = items.len();
    let chunk: Vec<_> = items.into_iter().skip(start).take(size).collect();
    let next = start + chunk.len();
    let mut body = json!({"totalSize": total});
    body[key] = Value::Array(chunk);
    if next < total {
        body["nextPageToken"] = json!(format!("page-{next}"));
    }
    ok(body)
}

fn create(kept: &mut Vec<Kept>, project: &str, call: &Call) -> Response {
    let name = call.param("secretId");
    if cloud_core::secrets::name_refused(name).is_some() {
        return error(400, "INVALID_ARGUMENT", "The secret ID is not valid.");
    }
    if kept.iter().any(|k| k.name == name) {
        return error(409, "ALREADY_EXISTS", &format!("Secret [{name}] already exists."));
    }
    let mut secret = Kept::new(name, 0.0, vec![]);
    secret.facts["replication"] = call.json()["replication"].clone();
    let answer = secret.resource(project);
    kept.insert(0, secret);
    ok(answer)
}

fn add(secret: &mut Kept, project: &str, call: &Call) -> Response {
    let body = call.json();
    let data = body["payload"]["data"].as_str().unwrap_or_default();
    let Ok(value) = STANDARD.decode(data) else {
        return error(400, "INVALID_ARGUMENT", "The payload is not base64.");
    };
    let sum = Secret::new(value.clone()).checksum();
    if value.is_empty() || value.len() > LARGEST {
        return error(
            400,
            "INVALID_ARGUMENT",
            "The payload must be between 1 byte and 64 KiB.",
        );
    }
    if body["payload"]["dataCrc32c"].as_str().is_some_and(|c| c != sum) {
        return error(400, "INVALID_ARGUMENT", "The checksum does not match the payload.");
    }
    secret.versions.push(Held::new(value, "ENABLED", 0.0));
    ok(secret.version(project, secret.versions.len()))
}

fn on_version(secret: &mut Kept, project: &str, last: &str, call: &Call) -> Response {
    let (number, verb) = last.split_once(':').unwrap_or((last, ""));
    let number: usize = match number {
        "latest" => secret.versions.len(),
        number => number.parse().unwrap_or(0),
    };
    if number == 0 || number > secret.versions.len() {
        return not_found("Secret Version not found.");
    }
    if verb.is_empty() {
        return ok(secret.version(project, number));
    }
    if verb == "access" {
        if project == FLOOD {
            return crate::http::forbidden(call, "secretmanager.versions.access");
        }
        let held = &secret.versions[number - 1];
        if held.state != "ENABLED" {
            let said = format!("Secret Version is in {} state.", held.state);
            return error(400, "FAILED_PRECONDITION", &said);
        }
        let mut sum = Secret::new(held.value.clone()).checksum();
        if held.broken {
            sum.push('1');
        }
        let name = secret.version(project, number)["name"].clone();
        let payload = json!({"data": STANDARD.encode(&held.value), "dataCrc32c": sum});
        let answer = json!({"name": name, "payload": payload});
        if call.faults.contains(&FaultKind::Cut) {
            let mut whole = answer.to_string();
            whole.truncate(whole.len() - 2);
            return whole.into_response();
        }
        return ok(answer);
    }
    let delay = secret.delay;
    let held = &mut secret.versions[number - 1];
    let given = call.json()["etag"].as_str().unwrap_or_default().to_string();
    if !given.is_empty() && given != held.etag() {
        return error(400, "FAILED_PRECONDITION", "The etag does not match the current one.");
    }
    if held.state == "DESTROYED" {
        return error(400, "FAILED_PRECONDITION", "Secret Version is in DESTROYED state.");
    }
    held.changes += 1;
    held.destroy_at = None;
    match (verb, delay) {
        ("enable", _) => held.state = "ENABLED",
        ("disable", _) => held.state = "DISABLED",
        ("destroy", Some(days)) => {
            held.state = "DISABLED";
            held.destroy_at = Some(ago(-(days as f64)));
        }
        ("destroy", None) => {
            held.state = "DESTROYED";
            held.destroyed = Some(ago(0.0));
            held.value.clear();
        }
        _ => return not_found("Unknown method"),
    }
    ok(secret.version(project, number))
}

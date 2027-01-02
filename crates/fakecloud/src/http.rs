use crate::faults::FaultKind;
use crate::{
    DISABLED, EMPTY, LOCKED, SLOW, State, bigquery, iam, logging, projects, pubsub, registry, run, scheduling, secrets,
    spanner, storage,
};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use bytes::Bytes;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// A request, taken apart for the services.
pub(crate) struct Call {
    pub method: Method,
    pub host: String,
    /// Path parts after the host, still percent-encoded.
    pub parts: Vec<String>,
    pub query: HashMap<String, String>,
    pub headers: HeaderMap,
    pub body: Bytes,
    /// Faults that the service itself has to act out.
    pub faults: Vec<FaultKind>,
}

impl Call {
    /// What an address ends with after a colon, as in `jobs/nightly:run`.
    pub fn verb(&self) -> &str {
        let last = self.parts.last().map(String::as_str).unwrap_or_default();
        last.split_once(':').map_or("", |(_, verb)| verb)
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    pub fn param(&self, key: &str) -> &str {
        self.query.get(key).map(String::as_str).unwrap_or_default()
    }

    /// The project in `/v1/projects/{project}/...`.
    pub fn project(&self) -> &str {
        match self.parts.iter().position(|p| p == "projects") {
            // Without the verb in `projects/{project}:getIamPolicy`.
            Some(i) => self
                .parts
                .get(i + 1)
                .and_then(|p| p.split(':').next())
                .unwrap_or_default(),
            None => self.param("project"),
        }
    }
}

/// Written down when the client leaves before the answer is ready.
struct Abandoned {
    state: Arc<State>,
    line: Option<String>,
}

impl Drop for Abandoned {
    fn drop(&mut self) {
        if let Some(line) = self.line.take() {
            self.state.abandoned.lock().unwrap().push(line);
        }
    }
}

pub(crate) fn router(state: Arc<State>) -> Router {
    Router::new().fallback(move |request: Request| handle(state.clone(), request))
}

async fn handle(state: Arc<State>, request: Request) -> Response {
    let (head, body) = request.into_parts();
    // Before anything is read or done: see `FakeCloud::start_private`.
    if let Some(secret) = &state.secret {
        let given = head.headers.get("authorization").and_then(|v| v.to_str().ok());
        if given != Some(format!("Bearer {secret}").as_str()) {
            return error(
                401,
                "UNAUTHENTICATED",
                "Request had invalid authentication credentials.",
            );
        }
    }
    let line = format!("{} {}", head.method, head.uri.to_string().trim_start_matches('/'));
    let body = to_bytes(body, usize::MAX).await.unwrap_or_default();
    if head.uri.path() == "/__faults" {
        return control(&state, &head.method, &body);
    }
    let asked = format!("{line}{}", inside(&line, &body));
    state.log.lock().unwrap().push(asked.clone());
    let mut left = Abandoned {
        state: state.clone(),
        line: Some(line.clone()),
    };

    let mut parts = head.uri.path().trim_start_matches('/').split('/').map(str::to_string);
    let mut call = Call {
        method: head.method.clone(),
        host: parts.next().unwrap_or_default(),
        parts: parts.collect(),
        query: parse_query(head.uri.query().unwrap_or_default()),
        headers: head.headers.clone(),
        body,
        faults: vec![],
    };
    let response = respond(&state, &mut call, &asked).await;
    left.line = None;
    response
}

/// What can't be seen in the address, nor in an answer: whether conditions were asked for, and which
/// log is read, from which page on, and for which roles by their names.
fn inside(line: &str, body: &[u8]) -> String {
    let body = || serde_json::from_slice::<Value>(body).unwrap_or_default();
    if line.ends_with(":getIamPolicy") {
        let version = body()["options"]["requestedPolicyVersion"].as_u64();
        return version.map_or(String::new(), |v| format!(" in version {v}"));
    }
    if line.ends_with("entries:list") {
        let body = body();
        let log = body["resourceNames"][0].as_str().unwrap_or_default();
        let page = body["pageToken"]
            .as_str()
            .map_or(String::new(), |t| format!(" page {t}"));
        let filter = body["filter"].as_str().unwrap_or_default();
        let named = filter
            .lines()
            .filter(|l| l.starts_with("(("))
            .flat_map(|l| l.split(" OR \"").skip(1));
        let named: String = named
            .map(|n| format!(" named {}", n.trim_end_matches([')', '"'])))
            .collect();
        let order = match body["orderBy"].as_str() {
            Some("timestamp asc") => " oldest first",
            _ => "",
        };
        return format!(" of {log}{page}{named}{order}");
    }
    if line.ends_with("entries:tail") {
        let body = body();
        let log = body["resourceNames"][0].as_str().unwrap_or_default();
        return format!(" of {log} for {}", body["filter"].as_str().unwrap_or_default());
    }
    String::new()
}

async fn respond(state: &Arc<State>, call: &mut Call, line: &str) -> Response {
    let mut drop_after = false;
    for fault in state.faults.take(line) {
        match fault {
            FaultKind::Slow(ms) => tokio::time::sleep(Duration::from_millis(ms)).await,
            FaultKind::Forbidden => {
                let permission = match call.host.split('.').next() {
                    _ if iam::permission(call).is_some() => iam::permission(call).unwrap_or_default(),
                    Some("storage") => match call.method.as_str() {
                        "PATCH" => "storage.objects.update",
                        "DELETE" => "storage.objects.delete",
                        _ => "storage.objects.list",
                    },
                    Some("artifactregistry") => "artifactregistry.repositories.list",
                    Some("run") if call.verb() == "getIamPolicy" => "run.services.getIamPolicy",
                    Some("run") => run_list(call),
                    Some("monitoring") => "monitoring.timeSeries.list",
                    Some("secretmanager") => secrets::permission(call),
                    Some("pubsub") => pubsub::permission(call),
                    Some("bigquery") => bigquery::permission(call),
                    Some("cloudscheduler") => match call.verb() {
                        "run" => "cloudscheduler.jobs.run",
                        "pause" => "cloudscheduler.jobs.pause",
                        "resume" => "cloudscheduler.jobs.enable",
                        _ => "cloudscheduler.jobs.list",
                    },
                    Some("cloudtasks") if call.param("responseView") == "FULL" => "cloudtasks.tasks.fullView",
                    Some("cloudtasks") => match call.verb() {
                        "run" => "cloudtasks.tasks.run",
                        "pause" => "cloudtasks.queues.pause",
                        "resume" => "cloudtasks.queues.resume",
                        _ => "cloudtasks.queues.list",
                    },
                    _ => "spanner.databases.select",
                };
                return forbidden(call, permission);
            }
            FaultKind::SwitchedOff => return api_disabled(call),
            FaultKind::Quota => {
                let mut r = error(429, "RESOURCE_EXHAUSTED", "Quota exceeded for quota metric 'Requests'.");
                r.headers_mut().insert("retry-after", "0".parse().unwrap());
                return r;
            }
            FaultKind::Expired => {
                return error(
                    401,
                    "UNAUTHENTICATED",
                    "Request had invalid authentication credentials.",
                );
            }
            FaultKind::Unavailable => return error(503, "UNAVAILABLE", "The service is currently unavailable."),
            FaultKind::BadGateway => {
                return (StatusCode::BAD_GATEWAY, "<html><h1>502 Bad Gateway</h1></html>").into_response();
            }
            FaultKind::Empty => return ok(json!({})),
            FaultKind::DropAfter => drop_after = true,
            FaultKind::Aborted => {
                return error(
                    409,
                    "ABORTED",
                    "Transaction was aborted. It was wounded by another transaction.",
                );
            }
            FaultKind::SessionsLost => state.spanner.lose_sessions(),
            kind @ (FaultKind::Cut | FaultKind::Drip(_) | FaultKind::NotYet | FaultKind::LeftOut(_)) => {
                call.faults.push(kind)
            }
        }
    }
    if !call
        .headers
        .get("authorization")
        .is_some_and(|a| a.to_str().unwrap_or("").starts_with("Bearer "))
    {
        return error(
            401,
            "UNAUTHENTICATED",
            "Request is missing required authentication credential.",
        );
    }
    let response = service(state, call).await;
    if drop_after {
        // An error while sending the body closes the connection.
        let broken = futures::stream::once(async { Err::<Bytes, _>(std::io::Error::other("dropped")) });
        return Response::builder()
            .header("content-length", "1000")
            .body(Body::from_stream(broken))
            .unwrap();
    }
    response
}

/// The permission Cloud Run names when a list is refused, by what is listed.
fn run_list(call: &Call) -> &'static str {
    match call.parts.last().map(String::as_str) {
        Some("revisions") => "run.revisions.list",
        Some("jobs") => "run.jobs.list",
        Some("executions") => "run.executions.list",
        Some("tasks") => "run.tasks.list",
        _ => "run.services.list",
    }
}

async fn service(state: &Arc<State>, call: &Call) -> Response {
    match call.project() {
        LOCKED => {
            return forbidden(
                call,
                match call.host.as_str() {
                    "storage.googleapis.com" => "storage.buckets.list",
                    "artifactregistry.googleapis.com" => "artifactregistry.repositories.list",
                    "cloudscheduler.googleapis.com" => "cloudscheduler.jobs.list",
                    "run.googleapis.com" => run_list(call),
                    "monitoring.googleapis.com" => "monitoring.timeSeries.list",
                    "secretmanager.googleapis.com" => secrets::permission(call),
                    "pubsub.googleapis.com" => pubsub::permission(call),
                    "bigquery.googleapis.com" => bigquery::permission(call),
                    "cloudtasks.googleapis.com" => "cloudtasks.queues.list",
                    _ if iam::permission(call).is_some() => iam::permission(call).unwrap_or_default(),
                    _ => "spanner.instances.list",
                },
            );
        }
        DISABLED => return api_disabled(call),
        SLOW => tokio::time::sleep(Duration::from_secs(4)).await,
        EMPTY if call.method == Method::GET => return ok(json!({})),
        _ => {}
    }
    match call.host.as_str() {
        "cloudresourcemanager.googleapis.com" => projects::handle(call),
        "spanner.googleapis.com" => spanner::handle(state, call).await,
        "storage.googleapis.com" => storage::handle(state, call).await,
        "iam.googleapis.com" => iam::handle(call),
        "iamcredentials.googleapis.com" => storage::sign(call),
        "policyanalyzer.googleapis.com" => iam::last_use(call),
        "logging.googleapis.com" => logging::handle(state, call),
        "artifactregistry.googleapis.com" => registry::handle(call),
        "run.googleapis.com" => run::handle(call),
        "monitoring.googleapis.com" if call.param("filter").contains("pubsub.googleapis.com/") => {
            pubsub::monitoring(&state.pubsub, call)
        }
        "monitoring.googleapis.com" => run::monitoring(call),
        "pubsub.googleapis.com" => pubsub::handle(&state.pubsub, call),
        "bigquery.googleapis.com" => bigquery::handle(&state.bigquery, call),
        "cloudscheduler.googleapis.com" => scheduling::scheduler(&state.scheduling, call),
        "cloudtasks.googleapis.com" => scheduling::cloud_tasks(&state.scheduling, call),
        "secretmanager.googleapis.com" => secrets::handle(&state.secrets, call),
        _ => not_found("Unknown service"),
    }
}

fn control(state: &State, method: &Method, body: &[u8]) -> Response {
    if method == Method::DELETE {
        state.faults.clear();
        return ok(json!({}));
    }
    match serde_json::from_slice(body) {
        Ok(fault) => {
            state.faults.add(fault);
            ok(json!({}))
        }
        Err(e) => error(400, "INVALID_ARGUMENT", &e.to_string()),
    }
}

fn parse_query(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(k, v)| (decode(k), decode(v)))
        .collect()
}

/// Undoes percent-encoding.
pub(crate) fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn ok(body: Value) -> Response {
    axum::Json(body).into_response()
}

pub(crate) fn error(code: u16, status: &str, message: &str) -> Response {
    let body = json!({"error": {"code": code, "message": message, "status": status}});
    (StatusCode::from_u16(code).unwrap(), axum::Json(body)).into_response()
}

pub(crate) fn not_found(message: &str) -> Response {
    error(404, "NOT_FOUND", message)
}

pub(crate) fn forbidden(call: &Call, permission: &str) -> Response {
    let resource = match call.parts.iter().position(|p| p == "folders" || p == "organizations") {
        Some(i) => call.parts[i..]
            .join("/")
            .split(':')
            .next()
            .unwrap_or_default()
            .to_string(),
        None => format!("projects/{}", call.project()),
    };
    let body = json!({"error": {
        "code": 403, "status": "PERMISSION_DENIED",
        "message": format!("Caller is missing IAM permission {permission} on resource {resource}."),
        "details": [{
            "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "IAM_PERMISSION_DENIED",
            "domain": call.host, "metadata": {"permission": permission, "resource": resource}
        }]
    }});
    (StatusCode::FORBIDDEN, axum::Json(body)).into_response()
}

fn api_disabled(call: &Call) -> Response {
    let (host, project) = (&call.host, call.project());
    let url = format!("https://console.developers.google.com/apis/api/{host}/overview?project={project}");
    let body = json!({"error": {
        "code": 403, "status": "PERMISSION_DENIED",
        "message": format!("{host} has not been used in project {project} before or it is disabled. Enable it by visiting {url} then retry."),
        "details": [
            {"@type": "type.googleapis.com/google.rpc.Help", "links": [{"description": "Google developers console API activation", "url": url}]},
            {"@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "SERVICE_DISABLED", "domain": "googleapis.com",
             "metadata": {"service": host, "consumer": format!("projects/{project}")}}
        ]
    }});
    (StatusCode::FORBIDDEN, axum::Json(body)).into_response()
}

/// One page of a list, honouring `pageSize` and `pageToken`.
pub(crate) fn page(call: &Call, key: &str, items: Vec<Value>, default_size: usize) -> Response {
    let size: usize = call
        .param("pageSize")
        .parse()
        .or_else(|_| call.param("maxResults").parse())
        .unwrap_or(default_size)
        .clamp(1, 1000);
    chunked(call, key, items, size)
}

/// Pages for a service that may answer with fewer than were asked for.
pub(crate) fn page_of_at_most(call: &Call, key: &str, items: Vec<Value>, most: usize) -> Response {
    chunked(call, key, items, most)
}

fn chunked(call: &Call, key: &str, items: Vec<Value>, size: usize) -> Response {
    let start: usize = call.param("pageToken").trim_start_matches("page-").parse().unwrap_or(0);
    let total = items.len();
    let chunk: Vec<_> = items.into_iter().skip(start).take(size).collect();
    let next = start + chunk.len();
    let mut body = json!({});
    if !chunk.is_empty() {
        body[key] = Value::Array(chunk);
    }
    if next < total {
        body["nextPageToken"] = json!(format!("page-{next}"));
    }
    ok(body)
}

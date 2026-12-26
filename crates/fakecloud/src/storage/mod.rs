//! The Cloud Storage JSON API, with uploads in parts, copies in steps, versions and soft delete.

mod glob;
pub mod samples;
mod seed;
mod store;

use crate::State;
use crate::faults::FaultKind;
use crate::http::{Call, decode, forbidden, ok, page};
use axum::body::Body;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse as _, Response};
use base64::Engine as _;
use bytes::Bytes;
use futures::StreamExt as _;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::ops::Bound;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use store::{Blob, Bucket, Session, Store, Version, days_ago};

/// What the seed made, filled at the first use: 100,000 files take a moment.
#[derive(Default)]
pub(crate) struct Shelf(OnceLock<Mutex<Store>>);

impl Shelf {
    fn open(&self) -> std::sync::MutexGuard<'_, Store> {
        let store = self.0.get_or_init(|| {
            let mut store = Store::default();
            seed::fill(&mut store);
            Mutex::new(store)
        });
        store.lock().unwrap()
    }

    pub(crate) fn names(&self, bucket: &str, prefix: &str) -> Vec<String> {
        let store = self.open();
        let files = store.buckets[bucket].files.iter();
        let live = files.filter(|(n, v)| n.starts_with(prefix) && v.iter().any(Version::is_live));
        live.map(|(n, _)| n.clone()).collect()
    }

    pub(crate) fn content(&self, bucket: &str, name: &str) -> Option<Vec<u8>> {
        Some(self.open().buckets.get(bucket)?.live(name)?.blob.bytes.to_vec())
    }

    pub(crate) fn about(&self, bucket: &str, name: &str) -> Option<Value> {
        Some(self.open().buckets.get(bucket)?.live(name)?.show(bucket))
    }

    pub(crate) fn bucket(&self, bucket: &str) -> Value {
        self.open().buckets[bucket].about.clone()
    }

    pub(crate) fn put(&self, bucket: &str, name: &str, kind: &str, bytes: Vec<u8>) {
        let v = Version::new(name, kind, Arc::new(Blob::new(bytes)), 0.);
        self.open()
            .buckets
            .get_mut(bucket)
            .expect("a known bucket")
            .write(name, v);
    }

    pub(crate) fn change_bucket(&self, bucket: &str, changes: &Value) {
        let mut store = self.open();
        let b = store.buckets.get_mut(bucket).expect("a known bucket");
        merge(&mut b.about, changes);
        b.about["metageneration"] = next(&b.about["metageneration"]);
    }

    pub(crate) fn sessions(&self) -> usize {
        self.open().sessions.len()
    }
}

/// As Cloud Storage writes errors, which is not how the other services do it.
fn error(code: u16, reason: &str, message: &str) -> Response {
    let body = json!({"error": {"code": code, "message": message, "errors": [{"message": message, "domain": "global", "reason": reason}]}});
    (StatusCode::from_u16(code).unwrap(), axum::Json(body)).into_response()
}

fn no_file(bucket: &str, name: &str) -> Response {
    error(404, "notFound", &format!("No such object: {bucket}/{name}"))
}

fn precondition() -> Response {
    error(
        412,
        "conditionNotMet",
        "At least one of the pre-conditions you specified did not hold.",
    )
}

fn denied(permission: &str) -> Response {
    error(
        403,
        "forbidden",
        &format!(
            "ada@example.com does not have {permission} access to the Google Cloud Storage bucket. Permission '{permission}' denied on resource (or it may not exist)."
        ),
    )
}

pub(crate) async fn handle(state: &Arc<State>, call: &Call) -> Response {
    let parts: Vec<String> = call.parts.iter().map(|p| decode(p)).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let shelf = &state.storage;
    if parts.first() == Some(&"upload") {
        return upload(shelf, call, parts.get(4).copied().unwrap_or_default());
    }
    let ["storage", "v1", "b", rest @ ..] = &parts[..] else {
        return error(404, "notFound", "Unknown storage method");
    };
    let [bucket, rest @ ..] = rest else {
        let store = shelf.open();
        let mine = store.buckets.values().filter(|b| b.project == call.param("project"));
        // Small pages, so reading only the first one is noticed.
        return page(&small(call), "items", mine.map(|b| b.about.clone()).collect(), 20);
    };
    let read = {
        let mut store = shelf.open();
        let Some(b) = store.buckets.get_mut(*bucket) else {
            return error(404, "notFound", "The specified bucket does not exist.");
        };
        if *bucket == seed::LOGS && b.files.is_empty() && !rest.is_empty() {
            seed::logs(b);
        }
        if b.about["billing"]["requesterPays"] == true && call.param("userProject").is_empty() && !rest.is_empty() {
            return error(
                400,
                "required",
                "Bucket is a requester pays bucket but no user project provided.",
            );
        }
        if *bucket == "northwind-hr-restricted" {
            return denied(match rest {
                [] => "storage.buckets.get",
                ["iam"] => "storage.buckets.getIamPolicy",
                ["o"] => "storage.objects.list",
                _ => "storage.objects.get",
            });
        }
        if *bucket == "northwind-partner-exchange" && *rest == ["iam"] {
            return denied("storage.buckets.getIamPolicy");
        }
        match answer(&mut store, call, bucket, rest) {
            Answer::Now(r) => return r,
            Answer::Bytes(v) => v,
        }
    };
    content(call, &read)
}

fn small(call: &Call) -> Call {
    let mut query = call.query.clone();
    query.insert("maxResults".into(), "20".into());
    Call {
        method: call.method.clone(),
        host: call.host.clone(),
        parts: call.parts.clone(),
        query,
        headers: call.headers.clone(),
        body: call.body.clone(),
        faults: vec![],
    }
}

enum Answer {
    Now(Response),
    Bytes(Version),
}

fn answer(store: &mut Store, call: &Call, bucket: &str, rest: &[&str]) -> Answer {
    Answer::Now(match rest {
        [] if call.method == Method::PATCH => patch_bucket(store, call, bucket),
        [] => ok(store.buckets[bucket].about.clone()),
        ["iam"] => ok(store.buckets[bucket].policy.clone()),
        ["o"] => list(&store.buckets[bucket], call, bucket),
        ["o", name, "restore"] => restore(store, call, bucket, name),
        ["o", name, "rewriteTo", "b", to, "o", new] => rewrite(store, call, (bucket, name), (to, new)),
        ["o", name] if call.method == Method::DELETE => delete(store, call, bucket, name),
        ["o", name] if call.method == Method::PATCH => patch(store, call, bucket, name),
        ["o", name] => match find(&store.buckets[bucket], name, call.param("generation")) {
            None => no_file(bucket, name),
            Some(v) if call.param("alt") == "media" => return Answer::Bytes(v.clone()),
            Some(v) => {
                let mut about = v.show(bucket);
                if call.param("projection") == "full" {
                    about["acl"] = v.about.get("acl").cloned().unwrap_or_else(|| json!([]));
                }
                ok(about)
            }
        },
        _ => error(404, "notFound", "Unknown storage method"),
    })
}

fn find<'a>(b: &'a Bucket, name: &str, generation: &str) -> Option<&'a Version> {
    match generation {
        "" => b.live(name),
        g => b.files.get(name)?.iter().find(|v| v.generation() == g && !v.is_soft()),
    }
}

/// The body of a file: a range, in pieces, cut off, or slowly.
fn content(call: &Call, v: &Version) -> Response {
    let size = v.blob.bytes.len();
    let range = call.headers.get("range").and_then(|r| r.to_str().ok());
    let range = range.and_then(|r| r.strip_prefix("bytes=")?.split_once('-'));
    let (from, end) = match range {
        Some((a, b)) => {
            let from: usize = a.parse().unwrap_or(0);
            if from >= size {
                return error(416, "requestedRangeNotSatisfiable", "Request range not satisfiable");
            }
            (from, b.parse::<usize>().map_or(size, |e| (e + 1).min(size)))
        }
        None => (0, size),
    };
    let bytes = v.blob.bytes.slice(from..end);
    let cut = call.faults.contains(&FaultKind::Cut);
    let wait = call.faults.iter().find_map(|f| match f {
        FaultKind::Drip(ms) => Some(*ms),
        _ => None,
    });
    let piece = if wait.is_some() { (size / 40).max(1) } else { 64 * 1024 };
    let mut pieces: Vec<Result<Bytes, std::io::Error>> = (0..bytes.len())
        .step_by(piece)
        .map(|i| Ok(bytes.slice(i..(i + piece).min(bytes.len()))))
        .collect();
    if cut {
        pieces.truncate(pieces.len().div_ceil(2));
        pieces.push(Err(std::io::Error::other("cut off")));
    }
    let stream = futures::stream::iter(pieces).then(move |p| async move {
        if let Some(ms) = wait {
            tokio::time::sleep(Duration::from_millis(ms)).await;
        }
        p
    });
    let mut r = Response::builder().status(if range.is_some() { 206 } else { 200 });
    r = r.header(
        "content-type",
        v.about["contentType"].as_str().unwrap_or("application/octet-stream"),
    );
    if let Some(e) = v.about["contentEncoding"].as_str() {
        r = r.header("content-encoding", e);
    }
    r.header("content-length", end - from)
        .body(Body::from_stream(stream))
        .unwrap()
}

fn list(b: &Bucket, call: &Call, bucket: &str) -> Response {
    let (prefix, glob) = (call.param("prefix"), call.param("matchGlob"));
    let deep = call.param("delimiter").is_empty();
    let most = call.param("maxResults").parse().unwrap_or(1000usize).clamp(1, 1000);
    let versions = call.param("versions") == "true";
    let soft = call.param("softDeleted") == "true";
    let after = base64::engine::general_purpose::STANDARD
        .decode(call.param("pageToken"))
        .unwrap_or_default();
    let after = String::from_utf8(after).unwrap_or_default();
    let start = if after.is_empty() {
        Bound::Included(prefix.to_string())
    } else {
        Bound::Excluded(after.clone())
    };
    let (mut files, mut folders) = (vec![], BTreeSet::new());
    let mut last = String::new();
    let mut more = false;
    for (name, all) in b.files.range((start, Bound::Unbounded)) {
        if !name.starts_with(prefix) {
            break;
        }
        // The last folder of a page stands for everything in it.
        if !last.is_empty() && last.ends_with('/') && folders.contains(&last) && name.starts_with(&last) {
            continue;
        }
        if after.ends_with('/') && !deep && after != *prefix && name.starts_with(&after) {
            continue;
        }
        if !glob.is_empty() && !glob::fits(glob, name) {
            continue;
        }
        let shown: Vec<_> = all
            .iter()
            .filter(|v| {
                if soft {
                    v.is_soft()
                } else {
                    v.is_live() || (versions && !v.is_soft())
                }
            })
            .collect();
        if shown.is_empty() {
            continue;
        }
        if files.len() + folders.len() >= most {
            more = true;
            break;
        }
        match name[prefix.len()..].find('/') {
            Some(i) if !deep => {
                last = name[..prefix.len() + i + 1].to_string();
                folders.insert(last.clone());
            }
            _ => {
                last.clone_from(name);
                files.extend(shown.into_iter().map(|v| v.show(bucket)));
            }
        }
    }
    let mut body = json!({"kind": "storage#objects"});
    if !folders.is_empty() {
        body["prefixes"] = json!(folders);
    }
    if !files.is_empty() {
        body["items"] = json!(files);
    }
    if more {
        body["nextPageToken"] = json!(base64::engine::general_purpose::STANDARD.encode(last));
    }
    ok(body)
}

/// Whether the condition on the live version holds. 0 means that there must be none.
fn condition(b: &Bucket, name: &str, wanted: &str) -> bool {
    match (wanted, b.live(name)) {
        ("", _) => true,
        ("0", found) => found.is_none(),
        (g, found) => found.is_some_and(|v| v.generation() == g),
    }
}

fn delete(store: &mut Store, call: &Call, bucket: &str, name: &str) -> Response {
    let b = store.buckets.get_mut(bucket).unwrap();
    let generation = call.param("generation");
    let Some(v) = find(b, name, generation) else {
        return no_file(bucket, name);
    };
    if v.about["retentionExpirationTime"].is_string() {
        return error(
            403,
            "retentionPolicyNotMet",
            &format!(
                "Object '{bucket}/{name}' is subject to bucket's retention policy or object retention and cannot be deleted or overwritten until {}",
                v.about["retentionExpirationTime"].as_str().unwrap()
            ),
        );
    }
    if !condition(b, name, call.param("ifGenerationMatch")) {
        return precondition();
    }
    match generation {
        "" => b.retire(name),
        g => {
            b.remove_version(name, g);
        }
    }
    StatusCode::NO_CONTENT.into_response()
}

/// Nothing means: take the field away.
fn merge(into: &mut Value, changes: &Value) {
    for (k, v) in changes.as_object().into_iter().flatten() {
        match v {
            Value::Null => {
                into.as_object_mut().map(|o| o.shift_remove(k));
            }
            Value::Object(_) if into[k].is_object() => merge(&mut into[k], v),
            v => into[k] = v.clone(),
        }
    }
}

fn next(metageneration: &Value) -> Value {
    json!((metageneration.as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(1) + 1).to_string())
}

fn patch(store: &mut Store, call: &Call, bucket: &str, name: &str) -> Response {
    let b = store.buckets.get_mut(bucket).unwrap();
    if b.live(name).is_none() {
        return no_file(bucket, name);
    }
    let meta = call.param("ifMetagenerationMatch");
    if !condition(b, name, call.param("ifGenerationMatch"))
        || (!meta.is_empty() && b.live(name).unwrap().about["metageneration"] != meta)
    {
        return precondition();
    }
    let v = b.files.get_mut(name).unwrap().iter_mut().find(|v| v.is_live()).unwrap();
    merge(&mut v.about, &call.json());
    v.about["metageneration"] = next(&v.about["metageneration"]);
    v.about["updated"] = json!(days_ago(0.));
    ok(v.show(bucket))
}

fn patch_bucket(store: &mut Store, call: &Call, bucket: &str) -> Response {
    let b = store.buckets.get_mut(bucket).unwrap();
    let meta = call.param("ifMetagenerationMatch");
    if !meta.is_empty() && b.about["metageneration"] != meta {
        return precondition();
    }
    merge(&mut b.about, &call.json());
    b.about["metageneration"] = next(&b.about["metageneration"]);
    ok(b.about.clone())
}

fn restore(store: &mut Store, call: &Call, bucket: &str, name: &str) -> Response {
    let b = store.buckets.get_mut(bucket).unwrap();
    if !condition(b, name, call.param("ifGenerationMatch")) {
        return precondition();
    }
    let wanted = call.param("generation");
    let all = b.files.entry(name.into()).or_default();
    let Some(i) = all.iter().position(|v| v.is_soft() && v.generation() == wanted) else {
        return no_file(bucket, name);
    };
    let v = all.remove(i);
    ok(b.write(name, v).show(bucket))
}

/// A copy to another bucket goes in steps of this size.
const STEP: u64 = 8 * 1024 * 1024;

fn rewrite(store: &mut Store, call: &Call, from: (&str, &str), to: (&str, &str)) -> Response {
    let source = store
        .buckets
        .get(from.0)
        .and_then(|b| find(b, from.1, call.param("sourceGeneration")))
        .cloned();
    let Some(mut v) = source else {
        return no_file(from.0, from.1);
    };
    let Some(b) = store.buckets.get_mut(to.0) else {
        return error(404, "notFound", "The specified bucket does not exist.");
    };
    if !condition(b, to.1, call.param("ifGenerationMatch")) {
        return precondition();
    }
    let size = v.blob.size;
    let step = call.param("rewriteToken").parse::<u64>().unwrap_or(0) + 1;
    let answer = |written: u64| json!({"kind": "storage#rewriteResponse", "totalBytesRewritten": written.to_string(), "objectSize": size.to_string(), "done": written == size});
    if from.0 != to.0 && step * STEP < size {
        let mut a = answer(step * STEP);
        a["rewriteToken"] = json!(step.to_string());
        return ok(a);
    }
    let body = call.json();
    if body.as_object().is_some_and(|o| !o.is_empty()) {
        // A body stands for all metadata, not for a change to it.
        for k in [
            "contentType",
            "contentEncoding",
            "contentDisposition",
            "contentLanguage",
            "cacheControl",
            "metadata",
            "customTime",
        ] {
            v.about.as_object_mut().unwrap().shift_remove(k);
        }
        merge(&mut v.about, &body);
    }
    let mut a = answer(size);
    a["resource"] = b.write(to.1, v).show(to.0);
    ok(a)
}

fn upload(shelf: &Shelf, call: &Call, bucket: &str) -> Response {
    let mut store = shelf.open();
    let id = call.param("upload_id").to_string();
    if id.is_empty() {
        let body = call.json();
        let name = body["name"]
            .as_str()
            .or(call.query.get("name").map(String::as_str))
            .unwrap_or_default()
            .to_string();
        let wanted = call.param("ifGenerationMatch").to_string();
        let Some(b) = store.buckets.get(bucket) else {
            return error(404, "notFound", "The specified bucket does not exist.");
        };
        if !condition(b, &name, &wanted) {
            return precondition();
        }
        let id = format!("session-{}", store::next_generation());
        store.sessions.insert(
            id.clone(),
            Session {
                bucket: bucket.into(),
                name,
                kind: body["contentType"]
                    .as_str()
                    .unwrap_or("application/octet-stream")
                    .into(),
                wanted,
                have: vec![],
            },
        );
        // Unlike Google's own, this address leads back here, so that no script can follow it off this Mac.
        let here = call
            .headers
            .get("host")
            .and_then(|h| h.to_str().ok())
            .unwrap_or("127.0.0.1");
        let address = format!(
            "http://{here}/storage.googleapis.com/upload/storage/v1/b/{bucket}/o?uploadType=resumable&upload_id={id}"
        );
        return Response::builder()
            .header("location", address)
            .body(Body::empty())
            .unwrap();
    }
    if call.method == Method::DELETE {
        store.sessions.remove(&id);
        return Response::builder().status(499).body(Body::empty()).unwrap();
    }
    let Some(s) = store.sessions.get_mut(&id) else {
        return error(404, "notFound", "No such upload session");
    };
    let range = call
        .headers
        .get("content-range")
        .and_then(|r| r.to_str().ok())
        .unwrap_or_default();
    let (range, total) = range.trim_start_matches("bytes ").split_once('/').unwrap_or(("*", "0"));
    let total: usize = total.parse().unwrap_or(0);
    if let Some((from, _)) = range.split_once('-') {
        let from: usize = from.parse().unwrap_or(0);
        if from != s.have.len() {
            return error(503, "backendError", "The part does not follow the last one.");
        }
        // Only half of it arrived, as after a lost connection.
        let half = call.faults.contains(&FaultKind::Cut);
        let part = if half {
            &call.body[..call.body.len() / 2]
        } else {
            &call.body[..]
        };
        s.have.extend_from_slice(part);
        if half {
            return error(503, "backendError", "Backend Error");
        }
    }
    if s.have.len() < total {
        let mut r = Response::builder().status(308);
        if !s.have.is_empty() {
            r = r.header("range", format!("bytes=0-{}", s.have.len() - 1));
        }
        return r.body(Body::empty()).unwrap();
    }
    let s = store.sessions.remove(&id).unwrap();
    let b = store.buckets.get_mut(&s.bucket).unwrap();
    if !condition(b, &s.name, &s.wanted) {
        return precondition();
    }
    let v = Version::new(&s.name, &s.kind, Arc::new(Blob::new(s.have)), 0.);
    ok(b.write(&s.name, v).show(&s.bucket))
}

/// The service accounts of a project, and their signatures.
pub(crate) fn accounts(call: &Call) -> Response {
    let project = call.project();
    if call.host.starts_with("iamcredentials") {
        let account = call.parts.last().map(|p| decode(p)).unwrap_or_default();
        if account.starts_with("legacy-export") {
            return forbidden(call, "iam.serviceAccounts.signBlob");
        }
        let signature = base64::engine::general_purpose::STANDARD.encode([0xAB; 256]);
        return ok(json!({"keyId": "k1", "signedBlob": signature}));
    }
    let all = ["link-signer", "legacy-export", "web-frontend"]
        .map(|n| json!({"email": format!("{n}@{project}.iam.gserviceaccount.com"), "displayName": n}));
    ok(json!({"accounts": all}))
}

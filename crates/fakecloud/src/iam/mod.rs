//! Who has access, service accounts with their keys, roles, last use, and the log of changes.

pub(crate) mod seed;

use crate::http::{Call, decode, error, forbidden, not_found, ok, page};
use axum::http::Method;
use axum::response::Response;
use serde_json::{Value, json};

pub use seed::{COMPANY, FOLDER, INTRUDER, LEAKED_KEY, MANY, ORGANIZATION, UNREADABLE_FOLDER};

/// The permission that a call needs, for a refusal that names the right one.
pub(crate) fn permission(call: &Call) -> Option<&'static str> {
    let (last, verb) = last(call);
    let level = |name: &str| call.parts.iter().any(|p| p == name);
    Some(match (call.host.as_str(), verb.as_str()) {
        ("cloudresourcemanager.googleapis.com", "getIamPolicy") if level("folders") => {
            "resourcemanager.folders.getIamPolicy"
        }
        ("cloudresourcemanager.googleapis.com", "getIamPolicy") if level("organizations") => {
            "resourcemanager.organizations.getIamPolicy"
        }
        ("cloudresourcemanager.googleapis.com", "getIamPolicy") => "resourcemanager.projects.getIamPolicy",
        ("cloudresourcemanager.googleapis.com", _) if level("folders") => "resourcemanager.folders.get",
        ("cloudresourcemanager.googleapis.com", _) if level("organizations") => "resourcemanager.organizations.get",
        ("cloudresourcemanager.googleapis.com", _) => "resourcemanager.projects.get",
        ("iam.googleapis.com", "getIamPolicy") => "iam.serviceAccounts.getIamPolicy",
        ("iam.googleapis.com", _) if last == "keys" => "iam.serviceAccountKeys.list",
        ("iam.googleapis.com", _) if level("roles") => "iam.roles.get",
        ("iam.googleapis.com", _) => "iam.serviceAccounts.list",
        ("policyanalyzer.googleapis.com", _) if level("serviceAccountKeyLastAuthentication") => {
            "policyanalyzer.serviceAccountKeyLastAuthenticationActivities.query"
        }
        ("policyanalyzer.googleapis.com", _) => "policyanalyzer.serviceAccountLastAuthenticationActivities.query",
        ("logging.googleapis.com", _) => "logging.logEntries.list",
        _ => return None,
    })
}

/// The last part of the path, and the verb behind its colon.
fn last(call: &Call) -> (String, String) {
    let last = call.parts.last().map(|p| decode(p)).unwrap_or_default();
    match last.rsplit_once(':') {
        Some((name, verb)) => (name.to_string(), verb.to_string()),
        None => (last, String::new()),
    }
}

/// Older versions leave the conditions out without a word, as Google does.
fn policy(version: Option<u64>, mut bindings: Vec<Value>) -> Response {
    let conditions = bindings.iter().any(|b| b.get("condition").is_some());
    if conditions && version != Some(3) {
        for b in &mut bindings {
            if let Some(b) = b.as_object_mut()
                && b.remove("condition").is_some()
            {
                b["role"] = json!(format!("{}_withcond_2f1a", b["role"].as_str().unwrap_or_default()));
            }
        }
    }
    match bindings.is_empty() {
        true => ok(json!({"etag": "ACAB"})),
        false => ok(json!({"version": if conditions { 3 } else { 1 }, "etag": "BwYx3kPZ0aM=", "bindings": bindings})),
    }
}

/// Everything of the resource manager except the list of projects.
pub(crate) fn levels(call: &Call) -> Option<Response> {
    let (id, verb) = last(call);
    let kind = call.parts.get(1)?.split(':').next()?.to_string();
    call.parts.get(2)?;
    if verb == "getIamPolicy" {
        if call.method != Method::POST {
            return Some(not_found("The requested URL was not found on this server."));
        }
        let version = call.json()["options"]["requestedPolicyVersion"].as_u64();
        return Some(match (kind.as_str(), id.as_str()) {
            ("projects", id) => policy(version, seed::project_access(id)),
            ("folders", FOLDER) => policy(version, seed::folder_access()),
            ("organizations", ORGANIZATION) => policy(version, seed::organization_access()),
            _ => forbidden(call, permission(call)?),
        });
    }
    Some(match (kind.as_str(), id.as_str(), verb.as_str()) {
        ("projects", id, "getAncestry") => ok(json!({"ancestor": seed::ancestry(id)})),
        ("folders", FOLDER, "") => ok(json!({
            "name": format!("folders/{FOLDER}"), "displayName": "Products",
            "parent": format!("organizations/{ORGANIZATION}"), "state": "ACTIVE",
        })),
        ("organizations", ORGANIZATION, "") => ok(json!({
            "name": format!("organizations/{ORGANIZATION}"), "displayName": COMPANY, "state": "ACTIVE",
        })),
        _ => forbidden(call, permission(call)?),
    })
}

pub(crate) fn handle(call: &Call) -> Response {
    let (id, verb) = last(call);
    let project = call.project();
    if id == "roles" {
        // Like Google, permissions come only when they are asked for.
        let full = call.param("view") == "FULL";
        let owner = call.parts[1..call.parts.len() - 1].join("/");
        let mut all = seed::roles(&owner);
        for role in all.iter_mut().filter(|_| !full) {
            role.as_object_mut().map(|r| r.remove("includedPermissions"));
        }
        return page(call, "roles", all, 300);
    }
    if call.parts.iter().any(|p| p == "roles") {
        let owner = call.parts[1..call.parts.len() - 2].join("/");
        let name = [owner.as_str(), "roles", &id].join("/");
        let name = name.trim_start_matches('/');
        let found = seed::roles(&owner).into_iter().find(|r| r["name"] == name);
        return found.map_or_else(|| not_found(&format!("The role named {name} was not found.")), ok);
    }
    if id == "serviceAccounts" {
        // Pages of 5, so reading only the first page is noticed.
        let size = call.param("pageSize").parse::<usize>().unwrap_or(20).min(5);
        let all = seed::accounts(project);
        let start: usize = call.param("pageToken").trim_start_matches("page-").parse().unwrap_or(0);
        let next = start + size;
        let mut body = json!({"accounts": all.iter().skip(start).take(size).collect::<Vec<_>>()});
        if next < all.len() {
            body["nextPageToken"] = json!(format!("page-{next}"));
        }
        return ok(body);
    }
    let email = match id == "keys" {
        true => call.parts.iter().rev().nth(1).map(|p| decode(p)).unwrap_or_default(),
        false => id.clone(),
    };
    if !seed::accounts(project).iter().any(|a| a["email"] == email.as_str()) {
        return not_found(&format!("Unknown service account: {email}"));
    }
    match (id.as_str(), verb.as_str()) {
        ("keys", _) if call.param("keyTypes") == "USER_MANAGED" => ok(match seed::keys(project, &email) {
            keys if keys.is_empty() => json!({}),
            keys => json!({"keys": keys}),
        }),
        ("keys", _) => {
            let mut keys = seed::keys(project, &email);
            keys.push(seed::googles_key(project, &email));
            ok(json!({"keys": keys}))
        }
        (_, "getIamPolicy") => policy(
            call.param("options.requestedPolicyVersion").parse().ok(),
            seed::account_access(&email),
        ),
        (_, "") => {
            let found = seed::accounts(project)
                .into_iter()
                .find(|a| a["email"] == email.as_str());
            found.map_or_else(|| not_found("Unknown service account"), ok)
        }
        _ => not_found("The requested URL was not found on this server."),
    }
}

/// When accounts and keys were last used.
pub(crate) fn last_use(call: &Call) -> Response {
    let keys = call.parts.iter().any(|p| p == "serviceAccountKeyLastAuthentication");
    page(call, "activities", seed::last_use(call.project(), keys), 100)
}

/// The log of changes. It understands only the filters it knows, and refuses the others.
pub(crate) fn log(call: &Call) -> Response {
    let body = call.json();
    let names: Vec<_> = body["resourceNames"].as_array().into_iter().flatten().collect();
    if names.is_empty() {
        return error(400, "INVALID_ARGUMENT", "resource_names must not be empty");
    }
    let mut entries: Vec<Value> = vec![];
    for name in names.iter().filter_map(|n| n.as_str()) {
        entries.extend(seed::log(name));
    }
    let filter = body["filter"].as_str().unwrap_or_default();
    let mut from = String::new();
    for part in filter.split(['\n', '(', ')']).flat_map(|line| line.split(" AND ")) {
        let part = part.trim();
        let value = part.split('"').nth(1).unwrap_or_default().to_string();
        if part.starts_with("timestamp>=") {
            entries.retain(|e| e["timestamp"].as_str() >= Some(value.as_str()));
            from = value;
        } else if part.starts_with("timestamp<") {
            entries.retain(|e| e["timestamp"].as_str() < Some(value.as_str()));
        } else if part.starts_with("protoPayload.authenticationInfo.principalEmail=") {
            entries.retain(|e| e["protoPayload"]["authenticationInfo"]["principalEmail"] == value.as_str());
        } else if part.starts_with("protoPayload.requestMetadata.callerIp=") {
            entries.retain(|e| e["protoPayload"]["requestMetadata"]["callerIp"] == value.as_str());
        } else if part.starts_with('"') {
            entries.retain(|e| e.to_string().contains(&value));
        } else if !["", "AND", "OR"].contains(&part)
            && !["logName", "protoPayload.methodName", "protoPayload.serviceName"]
                .iter()
                .any(|known| part.contains(known))
        {
            return error(400, "INVALID_ARGUMENT", &format!("Unparseable filter: {part}"));
        }
    }
    entries.sort_by(|a, b| b["timestamp"].as_str().cmp(&a["timestamp"].as_str()));
    let size = body["pageSize"].as_u64().unwrap_or(50).clamp(1, 1000) as usize;
    let token = body["pageToken"].as_str().unwrap_or_default();
    // A long search first answers with nothing and "go on", as Google does.
    if token.is_empty() && !from.is_empty() && from < seed::ago(20.) {
        return ok(json!({"nextPageToken": "entry-0"}));
    }
    let start: usize = token.trim_start_matches("entry-").parse().unwrap_or(0);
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

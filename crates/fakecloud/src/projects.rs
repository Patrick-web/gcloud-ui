use crate::http::{Call, ok, page};
use crate::{DISABLED, EMPTY, LOCKED, PROD, SLOW, STAGING, iam};
use axum::response::Response;
use serde_json::{Value, json};

/// The number that Google gives a project beside its name.
pub(crate) fn number(project: &str) -> usize {
    100000 + all().iter().position(|p| p["projectId"] == project).unwrap_or(0)
}

pub(crate) fn handle(call: &Call) -> Response {
    if let Some(answer) = iam::levels(call) {
        return answer;
    }
    // The account of the stand-in may do all it asks about. The fault `empty` takes that away.
    if call.parts.last().is_some_and(|p| p.ends_with(":testIamPermissions")) {
        let asked: Value = serde_json::from_slice(&call.body).unwrap_or_default();
        return ok(json!({"permissions": asked["permissions"]}));
    }
    // Pages of 20, so reading only the first page is noticed.
    let size = call.param("pageSize").parse::<usize>().unwrap_or(20).min(20);
    let mut call = Call {
        method: call.method.clone(),
        host: call.host.clone(),
        parts: call.parts.clone(),
        query: call.query.clone(),
        headers: call.headers.clone(),
        body: call.body.clone(),
        faults: vec![],
    };
    call.query.insert("pageSize".into(), size.to_string());
    page(&call, "projects", all(), 20)
}

fn all() -> Vec<Value> {
    let mut list: Vec<(String, String)> = [
        (PROD, "Northwind Production"),
        (STAGING, "Northwind Staging"),
        ("northwind-dev-9913", "Northwind Development"),
        (EMPTY, "Empty Sandbox"),
        (LOCKED, "Locked Analytics"),
        (DISABLED, "Fresh Start"),
        (SLOW, "Slow Archive"),
        (
            "harbour-booking-widget-integration-eu-w1",
            "Harbour Booking Widget Integration for Partner Websites (Europe West)",
        ),
    ]
    .map(|(id, name)| (id.to_string(), name.to_string()))
    .into();
    let teams = [
        "atlas", "beacon", "compass", "drift", "ember", "fjord", "grove", "halyard", "inlet", "jetty",
    ];
    for team in teams {
        for (env, label) in [
            ("prod", "Production"),
            ("staging", "Staging"),
            ("dev", "Development"),
            ("ci", "CI"),
        ] {
            let title = team[..1].to_uppercase() + &team[1..];
            list.push((format!("{team}-services-{env}"), format!("{title} Services {label}")));
        }
    }
    let mut out: Vec<_> = list
        .into_iter()
        .enumerate()
        .map(|(i, (id, name))| {
            let mut project = json!({"name": format!("projects/{}", 100000 + i), "projectId": id, "displayName": name, "state": "ACTIVE"});
            // What is directly above it. A project that a person made for themselves has nothing there.
            if let Some(above) = iam::seed::ancestry(&id).get(1) {
                let (kind, id) = (&above["resourceId"]["type"], &above["resourceId"]["id"]);
                let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
                project["parent"] = json!(format!("{}s/{}", text(kind), text(id)));
            }
            project
        })
        .collect();
    out.push(json!({"name": "projects/9", "projectId": "gone-project-1", "displayName": "Being deleted", "state": "DELETE_REQUESTED"}));
    out
}

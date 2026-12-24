use crate::State;
use crate::http::{Call, not_found, page};
use axum::response::Response;
use serde_json::{Value, json};
use std::sync::Arc;

pub(crate) async fn handle(_state: &Arc<State>, call: &Call) -> Response {
    let parts: Vec<&str> = call.parts.iter().map(String::as_str).collect();
    match parts[..] {
        ["v1", "projects", project, "instances"] => page(call, "instances", instances(project), 50),
        _ => not_found("Unknown Spanner method"),
    }
}

fn instances(project: &str) -> Vec<Value> {
    let instance = |id: &str, name: &str, config: &str, units: i64, state: &str| {
        json!({
            "name": format!("projects/{project}/instances/{id}"), "displayName": name,
            "config": format!("projects/{project}/instanceConfigs/{config}"),
            "nodeCount": units / 1000, "processingUnits": units, "state": state
        })
    };
    vec![
        instance("commerce-main", "Commerce main", "nam-eur-asia1", 3000, "READY"),
        instance(
            "analytics-replica",
            "Analytics replica",
            "regional-europe-west1",
            1000,
            "READY",
        ),
        instance(
            "migration-target",
            "Migration target",
            "regional-us-central1",
            100,
            "CREATING",
        ),
    ]
}

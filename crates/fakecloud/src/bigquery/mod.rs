//! BigQuery: the datasets of a shop, dry runs, jobs and their results. It does not run SQL: it reads
//! the first word and the names of the tables, and answers with the rows of the first one.

mod data;
mod jobs;

use crate::http::{Call, decode, error, not_found, ok, page_of_at_most};
use crate::{PROD, STAGING};
use axum::http::Method;
use axum::response::Response;
pub(crate) use jobs::Warehouse;
use serde_json::{Value, json};

pub(crate) fn permission(call: &Call) -> &'static str {
    let has = |part: &str| call.parts.iter().any(|p| p == part);
    match () {
        _ if has("cancel") => "bigquery.jobs.update",
        _ if call.method == Method::POST => "bigquery.jobs.create",
        _ if has("data") || has("queries") => "bigquery.tables.getData",
        _ if has("jobs") => "bigquery.jobs.list",
        _ if call.parts.last().is_some_and(|p| p == "tables") => "bigquery.tables.list",
        _ if has("tables") => "bigquery.tables.get",
        _ => "bigquery.datasets.get",
    }
}

/// `maxResults`, as far as a page of this service goes.
fn size(call: &Call, most: usize) -> usize {
    call.param("maxResults")
        .parse()
        .map_or(most, |n: usize| n.clamp(1, most))
}

/// Rows from `pageToken` on, as `tabledata.list` and the results of a query give them.
fn rows_page(call: &Call, table: &data::Table, total: u64) -> Value {
    let start: u64 = call.param("pageToken").trim_start_matches("page-").parse().unwrap_or(0);
    let end = total.min(start + size(call, 10_000) as u64);
    let micros = call.param("formatOptions.useInt64Timestamp") == "true";
    let rows: Vec<Value> = (start..end).map(|n| data::row(table, n, micros)).collect();
    let mut body = json!({"totalRows": total.to_string()});
    if !rows.is_empty() {
        body["rows"] = json!(rows);
    }
    if end < total {
        body["pageToken"] = json!(format!("page-{end}"));
    }
    body
}

fn described(project: &str, table: &data::Table) -> Value {
    let mut body = json!({
        "tableReference": {"projectId": project, "datasetId": table.dataset, "tableId": table.id},
        "type": table.kind,
        "schema": data::schema(table),
        "location": data::location(table.dataset),
        "creationTime": "1767225600000",
        "lastModifiedTime": "1798700000000",
    });
    if table.kind == "VIEW" {
        body["view"] = json!({"query": data::VIEW_SQL, "useLegacySql": false});
    } else {
        body["numRows"] = json!(table.rows.to_string());
        body["numBytes"] = json!(table.bytes.to_string());
    }
    if table.id == "orders" {
        body["description"] = json!("One row per order");
        body["timePartitioning"] = json!({"type": "DAY", "field": "ordered_at"});
        body["clustering"] = json!({"fields": ["country"]});
        body["expirationTime"] = json!("1893456000000");
    }
    body
}

pub(crate) fn handle(store: &Warehouse, call: &Call) -> Response {
    let project = call.project().to_string();
    let parts: Vec<String> = call.parts.iter().skip(4).map(|p| decode(p)).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    match (call.method.as_str(), parts.as_slice()) {
        ("GET", ["datasets"]) => {
            let all = data::DATASETS.iter().map(|(id, location)| {
                json!({"datasetReference": {"projectId": project, "datasetId": id}, "location": location})
            });
            page_of_at_most(call, "datasets", all.collect(), size(call, 1000))
        }
        ("GET", ["datasets", dataset, "tables"]) => {
            if data::location(dataset).is_none() {
                return not_found(&format!("Not found: Dataset {project}:{dataset}"));
            }
            let all = data::tables(dataset).into_iter().map(|t| {
                let name = json!({"projectId": project, "datasetId": t.dataset, "tableId": t.id});
                json!({"tableReference": name, "type": t.kind})
            });
            page_of_at_most(call, "tables", all.collect(), size(call, 1000))
        }
        ("GET", ["datasets", dataset, "tables", rest @ ..]) => {
            let Some(table) = rest.first().and_then(|id| data::find(dataset, id)) else {
                return not_found(&format!("Not found: Table {project}:{dataset}"));
            };
            match rest {
                [_] => ok(described(&project, &table)),
                [_, "data"] if table.kind == "VIEW" => {
                    error(400, "INVALID_ARGUMENT", "Cannot list a table of type VIEW.")
                }
                [_, "data"] => ok(rows_page(call, &table, table.rows)),
                _ => not_found("Unknown method"),
            }
        }
        ("POST", ["jobs"]) => store.insert(&project, &call.json()),
        ("GET", ["jobs"]) => store.list(&project, call, project == PROD || project == STAGING),
        ("GET", ["jobs", id]) => store.get(&project, id, call),
        ("GET", ["queries", id]) => store.results(&project, id, call),
        ("POST", ["jobs", id, "cancel"]) => store.cancel(&project, id, call),
        _ => not_found("Unknown method"),
    }
}

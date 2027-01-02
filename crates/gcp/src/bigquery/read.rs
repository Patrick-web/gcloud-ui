//! Answers of the API, read into the types of `core`.

use super::{Results, RowPage};
use cloud_core::bigquery::*;
use serde_json::Value;

pub(super) fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

/// Google sends large numbers as text.
fn number<T: std::str::FromStr>(value: &Value) -> Option<T> {
    value.as_str()?.parse().ok()
}

pub(super) fn items<'a>(body: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    body[key].as_array().into_iter().flatten()
}

pub(super) fn dataset(project: &str, body: &Value) -> Dataset {
    Dataset {
        project: project.to_string(),
        id: text(&body["datasetReference"]["datasetId"]).unwrap_or_default(),
        location: text(&body["location"]).unwrap_or_default(),
    }
}

pub(super) fn table_ref(body: &Value) -> TableRef {
    let name = &body["tableReference"];
    TableRef {
        project: text(&name["projectId"]).unwrap_or_default(),
        dataset: text(&name["datasetId"]).unwrap_or_default(),
        id: text(&name["tableId"]).unwrap_or_default(),
        kind: TableKind::from_wire(body["type"].as_str().unwrap_or_default()),
    }
}

fn partitioning(body: &Value) -> Option<String> {
    let time = &body["timePartitioning"];
    if let Some(unit) = time["type"].as_str() {
        let unit = unit.to_lowercase();
        return Some(match time["field"].as_str() {
            Some(field) => format!("By {unit} on {field}"),
            None => format!("By {unit} of arrival"),
        });
    }
    let field = body["rangePartitioning"]["field"].as_str()?;
    Some(format!("By ranges of {field}"))
}

/// The table that was asked for: its name is ours, its kind is the server's.
pub(super) fn table(name: &TableRef, body: &Value) -> Table {
    let clustering = items(&body["clustering"], "fields").filter_map(text);
    Table {
        name: TableRef {
            kind: TableKind::from_wire(body["type"].as_str().unwrap_or_default()),
            ..name.clone()
        },
        description: text(&body["description"]).unwrap_or_default(),
        fields: Field::list(&body["schema"]),
        rows: number(&body["numRows"]),
        bytes: number(&body["numBytes"]),
        partitioning: partitioning(body),
        clustering: clustering.collect(),
        location: text(&body["location"]).unwrap_or_default(),
        created: number(&body["creationTime"]),
        modified: number(&body["lastModifiedTime"]),
        expires: number(&body["expirationTime"]),
        view: text(&body["view"]["query"]).or_else(|| text(&body["materializedView"]["query"])),
    }
}

pub(super) fn row_page(fields: &[Field], body: &Value) -> RowPage {
    RowPage {
        rows: rows(fields, &body["rows"]),
        next: text(&body["pageToken"]),
        total: number(&body["totalRows"]),
    }
}

pub(super) fn estimate(body: &Value) -> Estimate {
    let statistics = &body["statistics"];
    let query = &statistics["query"];
    let accuracy = query["totalBytesProcessedAccuracy"].as_str();
    Estimate {
        bytes: number(&statistics["totalBytesProcessed"]),
        accuracy: Accuracy::from_wire(accuracy.unwrap_or_default()),
        statement: text(&query["statementType"]).unwrap_or_default(),
        fields: Field::list(&query["schema"]),
        location: text(&body["jobReference"]["location"]),
    }
}

pub(super) fn job(body: &Value) -> Job {
    let name = &body["jobReference"];
    let status = &body["status"];
    let error = &status["errorResult"];
    let statistics = &body["statistics"];
    let query = &statistics["query"];
    Job {
        name: JobRef {
            project: text(&name["projectId"]).unwrap_or_default(),
            id: text(&name["jobId"]).unwrap_or_default(),
            location: text(&name["location"]),
        },
        state: match status["state"].as_str() {
            Some("DONE") => JobState::Done,
            Some("RUNNING") => JobState::Running,
            _ => JobState::Pending,
        },
        error: error.is_object().then(|| JobError {
            reason: text(&error["reason"]).unwrap_or_default(),
            message: text(&error["message"]).unwrap_or_default(),
        }),
        sql: text(&body["configuration"]["query"]["query"]).unwrap_or_default(),
        user: text(&body["user_email"]),
        statement: text(&query["statementType"]),
        bytes_billed: number(&query["totalBytesBilled"]),
        bytes_processed: number(&statistics["totalBytesProcessed"]),
        cache_hit: query["cacheHit"] == true,
        created: number(&statistics["creationTime"]),
        started: number(&statistics["startTime"]),
        ended: number(&statistics["endTime"]),
    }
}

pub(super) fn results(body: &Value) -> Results {
    let fields = Field::list(&body["schema"]);
    Results {
        complete: body["jobComplete"] == true,
        page: row_page(&fields, body),
        fields,
        bytes_processed: number(&body["totalBytesProcessed"]),
        cache_hit: body["cacheHit"] == true,
    }
}

//! The lines of the logs of a project.

use crate::spanner::parts::Objects;
use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::logging::entry::Line;
use cloud_core::logging::live::{Heard, LeftOut, Why};
use cloud_core::logging::read::{PAGE, Page, Step};
use cloud_core::{CloudError, ErrorKind};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::mpsc;

const HOST: &str = "logging.googleapis.com";
const READ: &str = "logging.logEntries.list";

#[async_trait]
pub trait LoggingApi: Send + Sync {
    /// One answer, newest lines first. It can be empty and still have a next page.
    async fn lines(&self, project: &str, step: Step) -> Result<Page, CloudError>;

    /// Whether this account sees the Data Access lines. Without the permission Google leaves them
    /// out without a word.
    async fn sees_data_access(&self, project: &str) -> Result<bool, CloudError>;

    /// The lines that are written from now on, as Google sends them, until nobody listens. It ends
    /// with a failure when Google refuses the stream or cuts it.
    async fn tail(&self, project: &str, filter: String, out: mpsc::Sender<Heard>) -> Result<(), CloudError>;
}

/// One message of the stream: lines, and how many were left out and why.
fn heard(mut part: Value) -> Heard {
    let lines = match part["entries"].take() {
        Value::Array(entries) => entries.into_iter().map(Line::read).collect(),
        _ => vec![],
    };
    let left_out = part["suppressionInfo"].as_array().into_iter().flatten().map(|s| {
        let count = &s["suppressedCount"];
        // Google writes large numbers as text.
        let lines = count.as_u64().or_else(|| count.as_str()?.parse().ok());
        LeftOut {
            why: Why::read(s["reason"].as_str().unwrap_or_default()),
            lines: lines.unwrap_or(0),
        }
    });
    Heard {
        lines,
        left_out: left_out.collect(),
    }
}

pub struct RestLogging(Arc<Transport>);

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Entries {
    entries: Vec<Value>,
    next_page_token: Option<String>,
}

impl RestLogging {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }
}

#[async_trait]
impl LoggingApi for RestLogging {
    async fn sees_data_access(&self, project: &str) -> Result<bool, CloudError> {
        let path = format!("/v1/projects/{project}:testIamPermissions");
        let body = json!({"permissions": [cloud_core::logging::read::DATA_ACCESS]});
        let mut request = Request::post("cloudresourcemanager.googleapis.com", path, body);
        request.repeatable = true;
        let answer: Value = self.0.json(&request).await?;
        Ok(answer["permissions"].as_array().is_some_and(|p| !p.is_empty()))
    }

    async fn lines(&self, project: &str, step: Step) -> Result<Page, CloudError> {
        let mut body = json!({
            "resourceNames": [format!("projects/{project}")],
            "filter": step.filter,
            "orderBy": if step.oldest_first { "timestamp asc" } else { "timestamp desc" },
            "pageSize": PAGE,
        });
        if let Some(token) = step.token {
            body["pageToken"] = json!(token);
        }
        let request = Request::post(HOST, "/v2/entries:list", body)
            .project(project)
            .repeatable();
        let found: Result<Entries, _> = self.0.json(&request).await;
        let found = found.map_err(|mut e| {
            // Google often refuses this without a word on what is missing.
            if let ErrorKind::PermissionDenied { permission, .. } = &mut e.kind {
                permission.get_or_insert_with(|| READ.into());
            }
            e
        })?;
        Ok(Page {
            lines: found.entries.into_iter().map(Line::read).collect(),
            next: found.next_page_token,
        })
    }

    async fn tail(&self, project: &str, filter: String, out: mpsc::Sender<Heard>) -> Result<(), CloudError> {
        use futures::StreamExt;
        let body = json!({"resourceNames": [format!("projects/{project}")], "filter": filter});
        let request = Request::post(HOST, "/v2/entries:tail", body)
            .project(project)
            .no_timeout();
        let mut bytes = self.0.stream(&request).await?;
        let mut objects = Objects::default();
        while let Some(chunk) = bytes.next().await {
            for mut part in objects.feed(&chunk?) {
                if part["error"].is_object() {
                    let code = part["error"]["code"].as_u64().unwrap_or(500) as u16;
                    return Err(CloudError::from_response(code, None, &part.to_string()));
                }
                // Some proxies wrap every part.
                if part["result"].is_object() {
                    part = part["result"].take();
                }
                let heard = heard(part);
                let said = !heard.lines.is_empty() || !heard.left_out.is_empty();
                if said && out.send(heard).await.is_err() {
                    return Ok(());
                }
            }
        }
        Err(CloudError::new(ErrorKind::Offline, "The stream of new lines ended."))
    }
}

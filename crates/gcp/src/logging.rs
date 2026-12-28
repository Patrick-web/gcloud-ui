//! The lines of the logs of a project.

use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::logging::entry::Line;
use cloud_core::logging::read::{PAGE, Page, Step};
use cloud_core::{CloudError, ErrorKind};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

const HOST: &str = "logging.googleapis.com";
const READ: &str = "logging.logEntries.list";

#[async_trait]
pub trait LoggingApi: Send + Sync {
    /// One answer, newest lines first. It can be empty and still have a next page.
    async fn lines(&self, project: &str, step: Step) -> Result<Page, CloudError>;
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
    async fn lines(&self, project: &str, step: Step) -> Result<Page, CloudError> {
        let mut body = json!({
            "resourceNames": [format!("projects/{project}")],
            "filter": step.filter,
            "orderBy": "timestamp desc",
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
}

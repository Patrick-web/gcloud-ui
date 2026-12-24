use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::CloudError;
use serde::Deserialize;
use std::sync::Arc;

const HOST: &str = "spanner.googleapis.com";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct Instance {
    /// `projects/{project}/instances/{instance}`
    pub name: String,
    pub display_name: String,
    pub config: String,
    pub state: String,
    pub node_count: i64,
    pub processing_units: i64,
}

#[async_trait]
pub trait SpannerApi: Send + Sync {
    async fn instances(&self, project: &str) -> Result<Vec<Instance>, CloudError>;
}

pub struct RestSpanner {
    transport: Arc<Transport>,
}

impl RestSpanner {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self { transport }
    }
}

#[async_trait]
impl SpannerApi for RestSpanner {
    async fn instances(&self, project: &str) -> Result<Vec<Instance>, CloudError> {
        let request = Request::get(HOST, format!("/v1/projects/{project}/instances"))
            .query("pageSize", "100")
            .project(project);
        self.transport.list(request, "instances").await
    }
}

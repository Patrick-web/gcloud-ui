use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::CloudError;
use cloud_core::projects::Project;
use serde::Deserialize;
use std::sync::Arc;

const HOST: &str = "cloudresourcemanager.googleapis.com";

#[async_trait]
pub trait ProjectsApi: Send + Sync {
    /// Every active project the account can see.
    async fn list(&self) -> Result<Vec<Project>, CloudError>;
}

pub struct RestProjects(Arc<Transport>);

impl RestProjects {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    /// "projects/" and the number.
    #[serde(default)]
    name: String,
    project_id: String,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    parent: String,
}

#[async_trait]
impl ProjectsApi for RestProjects {
    async fn list(&self) -> Result<Vec<Project>, CloudError> {
        let request = Request::get(HOST, "/v3/projects:search").query("pageSize", "500");
        let raw: Vec<Raw> = self.0.list(request, "projects").await?;
        Ok(raw
            .into_iter()
            .filter(|p| p.state.is_empty() || p.state == "ACTIVE")
            .map(|p| Project {
                name: if p.display_name.is_empty() {
                    p.project_id.clone()
                } else {
                    p.display_name
                },
                id: p.project_id,
                number: p.name.trim_start_matches("projects/").to_string(),
                parent: p.parent,
            })
            .collect())
    }
}

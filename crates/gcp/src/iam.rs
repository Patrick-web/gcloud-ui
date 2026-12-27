//! IAM: who has access to a project, given on the project itself or above it.

use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::CloudError;
use cloud_core::console::{encode, encode_keeping};
use cloud_core::iam::access::{Reading, Roles};
use cloud_core::iam::{Level, LevelKind, Policy, Role};
use futures::StreamExt;
use futures::future::join_all;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

const RESOURCES: &str = "cloudresourcemanager.googleapis.com";
const HOST: &str = "iam.googleapis.com";
/// Roles that are read at the same time. More would use up the quota of everybody.
const AT_ONCE: usize = 8;

#[async_trait]
pub trait IamApi: Send + Sync {
    /// The roles given on one level, with their conditions.
    async fn policy(&self, project: &str, level: &Level) -> Result<Policy, CloudError>;

    /// The folders and the organisation above a project, from near to far, with the roles given
    /// there. A level that can't be read is in the list with its error.
    async fn above(&self, project: &str) -> Result<Vec<Reading>, CloudError>;

    /// These roles, with what they allow. One that can't be read is there with its error.
    async fn roles(&self, project: &str, names: &[String]) -> Result<Roles, CloudError>;
}

pub struct RestIam(Arc<Transport>);

#[derive(Deserialize, Default)]
#[serde(default)]
struct Ancestry {
    ancestor: Vec<Ancestor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ancestor {
    resource_id: ResourceId,
}

#[derive(Deserialize)]
struct ResourceId {
    #[serde(rename = "type")]
    kind: String,
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Named {
    display_name: String,
}

impl RestIam {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }

    async fn name(&self, project: &str, level: &Level) -> Option<String> {
        let path = format!("/v3/{}/{}", level.kind.path(), encode(&level.id));
        let request = Request::get(RESOURCES, path).project(project);
        // Without a name the number is shown, so nothing is lost here.
        let named: Named = self.0.json(&request).await.ok()?;
        Some(named.display_name).filter(|n| !n.is_empty())
    }
}

#[async_trait]
impl IamApi for RestIam {
    async fn policy(&self, project: &str, level: &Level) -> Result<Policy, CloudError> {
        let path = format!("/v3/{}/{}:getIamPolicy", level.kind.path(), encode(&level.id));
        // Older versions leave conditions out without a word.
        let body = json!({"options": {"requestedPolicyVersion": 3}});
        self.0
            .json(&Request::post(RESOURCES, path, body).project(project).repeatable())
            .await
    }

    async fn above(&self, project: &str) -> Result<Vec<Reading>, CloudError> {
        let path = format!("/v1/projects/{}:getAncestry", encode(project));
        let request = Request::post(RESOURCES, path, json!({})).project(project).repeatable();
        let found: Ancestry = self.0.json(&request).await?;
        if found.ancestor.is_empty() {
            // The project itself is always in the answer.
            return Err(CloudError::unexpected("Google did not say what is above this project."));
        }
        let mut levels = vec![];
        for a in found.ancestor {
            let kind = match a.resource_id.kind.as_str() {
                "project" => continue,
                "folder" => LevelKind::Folder,
                "organization" => LevelKind::Organization,
                other => {
                    return Err(CloudError::unexpected(format!(
                        "An unknown level above the project: {other}"
                    )));
                }
            };
            levels.push(Level {
                kind,
                id: a.resource_id.id,
                name: None,
            });
        }
        let read = levels.into_iter().map(|mut level| async move {
            let (name, policy) = futures::join!(self.name(project, &level), self.policy(project, &level));
            level.name = name;
            Reading { level, policy }
        });
        Ok(join_all(read).await)
    }

    async fn roles(&self, project: &str, names: &[String]) -> Result<Roles, CloudError> {
        let read = names.iter().cloned().map(|name| async move {
            let path = format!("/v1/{}", encode_keeping(&name, "/"));
            let request = Request::get(HOST, path).project(project);
            let role = self.0.json::<Role>(&request).await;
            (name, role)
        });
        Ok(futures::stream::iter(read).buffer_unordered(AT_ONCE).collect().await)
    }
}

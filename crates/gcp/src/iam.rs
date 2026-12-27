//! IAM: who has access to a project, given on the project itself or above it.

use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::CloudError;
use cloud_core::console::{encode, encode_keeping};
use cloud_core::iam::access::{Reading, Roles};
use cloud_core::iam::service::{Activity, Key, Keys, ServiceAccount, Uses};
use cloud_core::iam::{Level, LevelKind, Policy, Role};
use futures::StreamExt;
use futures::future::join_all;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

const RESOURCES: &str = "cloudresourcemanager.googleapis.com";
const HOST: &str = "iam.googleapis.com";
const LAST_USE: &str = "policyanalyzer.googleapis.com";
/// Roles, or accounts, that are read at the same time. More would use up the quota of everybody.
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

    /// Every service account of the project, also those that are off.
    async fn accounts(&self, project: &str) -> Result<Vec<ServiceAccount>, CloudError>;

    /// The keys that people made for these accounts. An account whose keys can't be read is there
    /// with its error.
    async fn keys(&self, project: &str, emails: &[String]) -> Result<Keys, CloudError>;

    /// When the keys of the project were last used.
    async fn key_uses(&self, project: &str) -> Result<Uses, CloudError>;

    /// When the service accounts of the project were last used, with or without a key.
    async fn account_uses(&self, project: &str) -> Result<Uses, CloudError>;

    /// The roles given on a service account itself, such as who can act as it.
    async fn account_policy(&self, project: &str, email: &str) -> Result<Policy, CloudError>;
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

    async fn uses(&self, project: &str, kind: &str) -> Result<Uses, CloudError> {
        let path = format!(
            "/v1/projects/{}/locations/global/activityTypes/{kind}/activities:query",
            encode(project)
        );
        let request = Request::get(LAST_USE, path).project(project).query("pageSize", "1000");
        let all: Vec<Activity> = self.0.list(request, "activities").await?;
        Ok(Uses::new(all))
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

    async fn accounts(&self, project: &str) -> Result<Vec<ServiceAccount>, CloudError> {
        let path = format!("/v1/projects/{}/serviceAccounts", encode(project));
        let request = Request::get(HOST, path).project(project).query("pageSize", "100");
        self.0.list(request, "accounts").await
    }

    async fn keys(&self, project: &str, emails: &[String]) -> Result<Keys, CloudError> {
        let read = emails.iter().cloned().map(|email| async move {
            // Google's own keys come and go by themselves, and nobody has them.
            let request = Request::get(HOST, format!("{}/keys", account(project, &email)))
                .project(project)
                .query("keyTypes", "USER_MANAGED");
            let keys = self.0.list::<Key>(request, "keys").await;
            (email, keys)
        });
        Ok(futures::stream::iter(read).buffer_unordered(AT_ONCE).collect().await)
    }

    async fn key_uses(&self, project: &str) -> Result<Uses, CloudError> {
        self.uses(project, "serviceAccountKeyLastAuthentication").await
    }

    async fn account_uses(&self, project: &str) -> Result<Uses, CloudError> {
        self.uses(project, "serviceAccountLastAuthentication").await
    }

    async fn account_policy(&self, project: &str, email: &str) -> Result<Policy, CloudError> {
        let path = format!("{}:getIamPolicy", account(project, email));
        // Older versions leave conditions out without a word.
        let request = Request::post(HOST, path, json!({}))
            .query("options.requestedPolicyVersion", "3")
            .project(project)
            .repeatable();
        self.0.json(&request).await
    }
}

fn account(project: &str, email: &str) -> String {
    format!("/v1/projects/{}/serviceAccounts/{}", encode(project), encode(email))
}

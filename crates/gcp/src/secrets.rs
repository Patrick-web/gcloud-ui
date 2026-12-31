//! Secret Manager over REST. A value goes in and comes out only through `value`, `add` and the
//! types of `cloud_core::secrets`, which print as hidden. No error here repeats what was sent
//! or what came back.

use crate::transport::{Request, Transport};
use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use cloud_core::console::encode;
use cloud_core::format::parse_time;
use cloud_core::iam::Policy;
use cloud_core::secrets::{Secret, State, Value, Verb, Version};
use cloud_core::{CloudError, ErrorKind};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

const HOST: &str = "secretmanager.googleapis.com";

#[async_trait]
pub trait SecretsApi: Send + Sync {
    /// Every secret, newest first. Their versions are not read: the quota is small.
    async fn secrets(&self, project: &str) -> Result<Vec<Secret>, CloudError>;
    async fn secret(&self, project: &str, name: &str) -> Result<Secret, CloudError>;
    /// Newest first.
    async fn versions(&self, project: &str, name: &str) -> Result<Vec<Version>, CloudError>;
    /// The value of one version, by its number. Never of `latest`.
    async fn value(&self, project: &str, name: &str, number: u64) -> Result<Value, CloudError>;
    async fn add(&self, project: &str, name: &str, value: &Value) -> Result<Version, CloudError>;
    /// Without locations, Google chooses where it is stored.
    async fn create(&self, project: &str, name: &str, locations: &[String]) -> Result<Secret, CloudError>;
    /// Refused when the version changed since `etag` was read.
    async fn change(
        &self,
        project: &str,
        name: &str,
        number: u64,
        verb: Verb,
        etag: &str,
    ) -> Result<Version, CloudError>;
    /// The grants on the secret itself, not those from above.
    async fn policy(&self, project: &str, name: &str) -> Result<Policy, CloudError>;
}

pub struct RestSecrets(Arc<Transport>);

impl RestSecrets {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }
}

/// An etag that no longer matches comes as a wrong request. It is a change by someone else.
fn outdated(mut e: CloudError) -> CloudError {
    if e.kind == ErrorKind::Invalid && e.detail.contains("etag") {
        e.kind = ErrorKind::Conflict;
    }
    e
}

fn path(project: &str, name: &str) -> String {
    format!("/v1/projects/{}/secrets/{}", encode(project), encode(name))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawSecret {
    name: String,
    replication: RawReplication,
    labels: BTreeMap<String, String>,
    create_time: String,
    expire_time: String,
    rotation: Option<RawRotation>,
    version_aliases: BTreeMap<String, String>,
    version_destroy_ttl: Option<String>,
    topics: Vec<RawTopic>,
    etag: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawReplication {
    user_managed: Option<RawUserManaged>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawUserManaged {
    replicas: Vec<RawReplica>,
}

#[derive(Deserialize)]
struct RawReplica {
    location: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawRotation {
    next_rotation_time: String,
    rotation_period: String,
}

#[derive(Deserialize)]
struct RawTopic {
    name: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawVersion {
    name: String,
    create_time: String,
    destroy_time: String,
    scheduled_destroy_time: String,
    state: String,
    etag: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payload {
    data: String,
    data_crc32c: Option<String>,
}

#[derive(Deserialize)]
struct Accessed {
    payload: Payload,
}

fn last(resource: &str) -> &str {
    resource.rsplit('/').next().unwrap_or(resource)
}

/// Durations come as seconds, such as "2592000s".
fn days(duration: &str) -> Option<u64> {
    let seconds: f64 = duration.strip_suffix('s')?.parse().ok()?;
    Some((seconds / 86_400.0).round() as u64)
}

fn secret(raw: RawSecret) -> Secret {
    let rotation = raw.rotation.unwrap_or_default();
    Secret {
        name: last(&raw.name).to_string(),
        locations: raw
            .replication
            .user_managed
            .unwrap_or_default()
            .replicas
            .into_iter()
            .map(|r| r.location)
            .collect(),
        labels: raw.labels,
        created: parse_time(&raw.create_time),
        expires: parse_time(&raw.expire_time),
        next_rotation: parse_time(&rotation.next_rotation_time),
        rotates_every: days(&rotation.rotation_period),
        aliases: raw
            .version_aliases
            .into_iter()
            .filter_map(|(alias, number)| Some((alias, number.parse().ok()?)))
            .collect(),
        destroy_delay: raw.version_destroy_ttl.as_deref().and_then(days),
        topics: raw.topics.into_iter().map(|t| t.name).collect(),
        etag: raw.etag,
    }
}

fn version(raw: RawVersion) -> Result<Version, CloudError> {
    let number = last(&raw.name)
        .parse()
        .map_err(|_| CloudError::unexpected("A version has no number."))?;
    let state = match raw.state.as_str() {
        "ENABLED" => State::Enabled,
        "DISABLED" => State::Disabled,
        "DESTROYED" => State::Destroyed,
        other => {
            return Err(CloudError::unexpected(format!(
                "A version has the unknown state {other}."
            )));
        }
    };
    Ok(Version {
        number,
        state,
        created: parse_time(&raw.create_time),
        destroyed: parse_time(&raw.destroy_time),
        destroy_at: parse_time(&raw.scheduled_destroy_time),
        etag: raw.etag,
    })
}

#[async_trait]
impl SecretsApi for RestSecrets {
    async fn secrets(&self, project: &str) -> Result<Vec<Secret>, CloudError> {
        let path = format!("/v1/projects/{}/secrets", encode(project));
        let request = Request::get(HOST, path).project(project).query("pageSize", "1000");
        let raw: Vec<RawSecret> = self.0.list(request, "secrets").await?;
        Ok(raw.into_iter().map(secret).collect())
    }

    async fn secret(&self, project: &str, name: &str) -> Result<Secret, CloudError> {
        let request = Request::get(HOST, path(project, name)).project(project);
        Ok(secret(self.0.json(&request).await?))
    }

    async fn versions(&self, project: &str, name: &str) -> Result<Vec<Version>, CloudError> {
        let path = format!("{}/versions", path(project, name));
        let request = Request::get(HOST, path).project(project).query("pageSize", "1000");
        let raw: Vec<RawVersion> = self.0.list(request, "versions").await?;
        raw.into_iter().map(version).collect()
    }

    async fn value(&self, project: &str, name: &str, number: u64) -> Result<Value, CloudError> {
        let path = format!("{}/versions/{number}:access", path(project, name));
        let response = self.0.send(&Request::get(HOST, path).project(project)).await?;
        // Read by hand: what the reader of JSON says about a bad answer can quote it.
        let unreadable = || CloudError::unexpected("The answer with the value could not be read.");
        let body = response.bytes().await.map_err(|_| unreadable())?;
        let accessed: Accessed = serde_json::from_slice(&body).map_err(|_| unreadable())?;
        let value = Value::new(STANDARD.decode(accessed.payload.data).map_err(|_| unreadable())?);
        match accessed.payload.data_crc32c {
            Some(sum) if sum != value.checksum() => Err(CloudError::unexpected(
                "The value did not match its checksum, so it was refused.",
            )),
            _ => Ok(value),
        }
    }

    async fn add(&self, project: &str, name: &str, value: &Value) -> Result<Version, CloudError> {
        let data = STANDARD.encode(value.bytes());
        let body = json!({"payload": {"data": data, "dataCrc32c": value.checksum()}});
        let path = format!("{}:addVersion", path(project, name));
        let added = self.0.json(&Request::post(HOST, path, body).project(project)).await;
        match added {
            Ok(raw) => version(raw),
            // An answer that repeats what was sent is not passed on.
            Err(mut error) => {
                let said = |part: &str| !part.is_empty() && error.detail.contains(part);
                if said(&data) || value.text().is_some_and(said) {
                    error.detail = "Google Cloud refused the value.".to_string();
                }
                Err(error)
            }
        }
    }

    async fn create(&self, project: &str, name: &str, locations: &[String]) -> Result<Secret, CloudError> {
        let replication = if locations.is_empty() {
            json!({"automatic": {}})
        } else {
            let replicas: Vec<_> = locations.iter().map(|l| json!({"location": l})).collect();
            json!({"userManaged": {"replicas": replicas}})
        };
        let path = format!("/v1/projects/{}/secrets", encode(project));
        let request = Request::post(HOST, path, json!({"replication": replication}))
            .query("secretId", name)
            .project(project);
        Ok(secret(self.0.json(&request).await?))
    }

    async fn change(
        &self,
        project: &str,
        name: &str,
        number: u64,
        verb: Verb,
        etag: &str,
    ) -> Result<Version, CloudError> {
        let path = format!("{}/versions/{number}:{}", path(project, name), verb.word());
        let body = json!({"etag": etag});
        let sent = self.0.json(&Request::post(HOST, path, body).project(project)).await;
        version(sent.map_err(outdated)?)
    }

    async fn policy(&self, project: &str, name: &str) -> Result<Policy, CloudError> {
        let path = format!("{}:getIamPolicy", path(project, name));
        let request = Request::get(HOST, path)
            .query("options.requestedPolicyVersion", "3")
            .project(project);
        self.0.json(&request).await
    }
}

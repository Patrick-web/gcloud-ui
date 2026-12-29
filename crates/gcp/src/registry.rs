//! Artifact Registry over REST. It only reads.

use crate::transport::{Request, Transport};
use async_trait::async_trait;
use cloud_core::CloudError;
use cloud_core::console::{decode, encode};
use cloud_core::registry::{Format, Images, Package, Repository, Rule, Version};
use futures::stream::{self, StreamExt};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

const HOST: &str = "artifactregistry.googleapis.com";
/// Pages of images that are added up. A page holds at most a thousand.
const IMAGE_PAGES: usize = 20;

/// A location whose repositories could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missed {
    pub location: String,
    pub error: CloudError,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Repositories {
    pub list: Vec<Repository>,
    pub missed: Vec<Missed>,
}

#[async_trait]
pub trait RegistryApi: Send + Sync {
    /// The repositories of every location, by name.
    async fn repositories(&self, project: &str) -> Result<Repositories, CloudError>;
    async fn packages(&self, repository: &Repository) -> Result<Vec<Package>, CloudError>;
    /// What the images of a Docker repository add up to.
    async fn images(&self, repository: &Repository) -> Result<Images, CloudError>;
    /// Newest first. `package` is its id, as it stands in the resource name.
    async fn versions(&self, repository: &Repository, package: &str) -> Result<Vec<Version>, CloudError>;
}

pub struct RestRegistry(Arc<Transport>);

impl RestRegistry {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }

    fn list_of(&self, project: &str, path: String) -> Request {
        Request::get(HOST, format!("/v1/{path}"))
            .project(project)
            .query("pageSize", "1000")
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    location_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct RawRepository {
    name: String,
    format: String,
    description: String,
    size_bytes: Option<String>,
    update_time: String,
    registry_uri: String,
    cleanup_policies: HashMap<String, RawPolicy>,
    cleanup_policy_dry_run: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawPolicy {
    action: String,
    condition: Option<RawCondition>,
    most_recent_versions: Option<RawRecent>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawCondition {
    tag_state: String,
    tag_prefixes: Vec<String>,
    package_name_prefixes: Vec<String>,
    older_than: Option<String>,
    newer_than: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawRecent {
    package_name_prefixes: Vec<String>,
    keep_count: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawPackage {
    name: String,
    update_time: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawImage {
    name: String,
    image_size_bytes: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawVersion {
    name: String,
    create_time: String,
    related_tags: Vec<RawTag>,
    metadata: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct RawTag {
    name: String,
}

fn last(resource: &str) -> &str {
    resource.rsplit('/').next().unwrap_or(resource)
}

/// Durations come as seconds, such as "2592000s".
fn days(duration: Option<String>) -> Option<u64> {
    let seconds: f64 = duration?.strip_suffix('s')?.parse().ok()?;
    Some((seconds / 86_400.0).round() as u64)
}

fn rule(policy: RawPolicy) -> Rule {
    let keep = policy.action == "KEEP";
    if let Some(recent) = policy.most_recent_versions {
        return Rule {
            keep,
            newest: recent.keep_count,
            package_prefixes: recent.package_name_prefixes,
            ..Rule::default()
        };
    }
    let c = policy.condition.unwrap_or_default();
    Rule {
        keep,
        tagged: match c.tag_state.as_str() {
            "TAGGED" => Some(true),
            "UNTAGGED" => Some(false),
            _ => None,
        },
        tag_prefixes: c.tag_prefixes,
        package_prefixes: c.package_name_prefixes,
        older_than_days: days(c.older_than),
        newer_than_days: days(c.newer_than),
        newest: None,
    }
}

fn repository(project: &str, location: &str, raw: RawRepository) -> Repository {
    let mut policies: Vec<_> = raw.cleanup_policies.into_iter().collect();
    policies.sort_by(|a, b| a.0.cmp(&b.0));
    Repository {
        project: project.to_string(),
        location: location.to_string(),
        id: last(&raw.name).to_string(),
        format: Format::read(&raw.format),
        description: raw.description,
        size: raw.size_bytes.and_then(|s| s.parse().ok()),
        updated: raw.update_time,
        uri: raw.registry_uri,
        cleanup: policies.into_iter().map(|(_, p)| rule(p)).collect(),
        dry_run: raw.cleanup_policy_dry_run,
    }
}

#[async_trait]
impl RegistryApi for RestRegistry {
    async fn repositories(&self, project: &str) -> Result<Repositories, CloudError> {
        let request = self.list_of(project, format!("projects/{}/locations", encode(project)));
        let locations = self.0.list::<Location>(request, "locations").await?;
        let found: Vec<_> = stream::iter(locations)
            .map(|at| async move {
                let path = format!(
                    "projects/{}/locations/{}/repositories",
                    encode(project),
                    encode(&at.location_id)
                );
                let request = self.list_of(project, path);
                let list = self.0.list::<RawRepository>(request, "repositories").await;
                (at.location_id, list)
            })
            .buffer_unordered(8)
            .collect()
            .await;
        let asked = found.len();
        let mut all = Repositories::default();
        for (location, list) in found {
            match list {
                Ok(list) => all
                    .list
                    .extend(list.into_iter().map(|r| repository(project, &location, r))),
                Err(error) => all.missed.push(Missed { location, error }),
            }
        }
        all.list.sort_by(|a, b| (&a.id, &a.location).cmp(&(&b.id, &b.location)));
        all.missed.sort_by(|a, b| a.location.cmp(&b.location));
        // When nothing could be read, that is a failure and not a list with a gap.
        match all.missed.first() {
            Some(first) if all.missed.len() == asked => Err(first.error.clone()),
            _ => Ok(all),
        }
    }

    async fn packages(&self, repository: &Repository) -> Result<Vec<Package>, CloudError> {
        let request = self.list_of(&repository.project, format!("{}/packages", repository.resource()));
        let list = self.0.list::<RawPackage>(request, "packages").await?;
        let package = |p: RawPackage| {
            let id = last(&p.name).to_string();
            Package {
                name: decode(&id),
                id,
                updated: p.update_time,
            }
        };
        Ok(list.into_iter().map(package).collect())
    }

    async fn images(&self, repository: &Repository) -> Result<Images, CloudError> {
        let path = format!("{}/dockerImages", repository.resource());
        let mut images = Images::default();
        let mut token = String::new();
        for _ in 0..IMAGE_PAGES {
            let mut request = self.list_of(&repository.project, path.clone());
            if !token.is_empty() {
                request = request.query("pageToken", token);
            }
            let mut page: serde_json::Value = self.0.json(&request).await?;
            let found: Vec<RawImage> = match page["dockerImages"].take() {
                serde_json::Value::Null => vec![],
                items => serde_json::from_value(items)
                    .map_err(|e| CloudError::unexpected(format!("The answer could not be read: {e}")))?,
            };
            for image in found {
                let package = last(&image.name);
                let package = package.split_once('@').map_or(package, |(name, _)| name);
                let totals = images.packages.entry(decode(package)).or_default();
                totals.versions += 1;
                totals.size += image.image_size_bytes.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            }
            token = page["nextPageToken"].as_str().unwrap_or_default().to_string();
            if token.is_empty() {
                images.complete = true;
                break;
            }
        }
        Ok(images)
    }

    async fn versions(&self, repository: &Repository, package: &str) -> Result<Vec<Version>, CloudError> {
        let path = format!("{}/packages/{package}/versions", repository.resource());
        let request = self.list_of(&repository.project, path).query("view", "FULL");
        let list = self.0.list::<RawVersion>(request, "versions").await?;
        let version = |v: RawVersion| {
            let size = v.metadata.get("imageSizeBytes");
            Version {
                id: decode(last(&v.name)),
                tags: v.related_tags.iter().map(|t| decode(last(&t.name))).collect(),
                size: size.and_then(|s| s.as_str()).and_then(|s| s.parse().ok()),
                created: v.create_time,
            }
        };
        let mut versions: Vec<_> = list.into_iter().map(version).collect();
        versions.sort_by(|a, b| b.created.cmp(&a.created));
        Ok(versions)
    }
}

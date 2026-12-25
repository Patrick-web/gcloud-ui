//! Cloud Storage: buckets, files and what can be said about them without asking Google.

pub mod checksum;
pub mod kind;
pub mod local;
pub mod place;
pub mod sign;
pub mod words;

use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::BTreeMap;

/// Google writes 64-bit numbers as text.
fn number<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s.parse().unwrap_or_default(),
        v => v.as_u64().unwrap_or_default(),
    })
}

/// One version of a file.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Object {
    pub name: String,
    pub bucket: String,
    #[serde(deserialize_with = "number")]
    pub generation: u64,
    #[serde(deserialize_with = "number")]
    pub metageneration: u64,
    #[serde(deserialize_with = "number")]
    pub size: u64,
    pub content_type: String,
    pub content_encoding: String,
    pub content_disposition: String,
    pub content_language: String,
    pub cache_control: String,
    pub storage_class: String,
    pub crc32c: String,
    pub md5_hash: String,
    pub etag: String,
    pub time_created: String,
    pub updated: String,
    /// Set on a version that is no longer the live one.
    pub time_deleted: String,
    pub soft_delete_time: String,
    /// When a soft-deleted file is gone for good.
    pub hard_delete_time: String,
    pub custom_time: String,
    pub retention_expiration_time: String,
    pub temporary_hold: bool,
    pub event_based_hold: bool,
    pub kms_key_name: String,
    pub component_count: u32,
    pub metadata: BTreeMap<String, String>,
}

impl Object {
    pub fn is_live(&self) -> bool {
        self.time_deleted.is_empty() && self.soft_delete_time.is_empty()
    }

    /// Where anybody can open it, when it is public.
    pub fn public_address(&self) -> String {
        let name = crate::console::encode_keeping(&self.name, "/");
        format!("https://storage.googleapis.com/{}/{name}", self.bucket)
    }

    /// The console and some tools make an empty file named like the folder.
    pub fn is_folder_marker(&self) -> bool {
        self.name.ends_with('/')
    }

    pub fn gs(&self) -> String {
        format!("gs://{}/{}", self.bucket, self.name)
    }
}

/// One answer of a listing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    /// Full names, ending in a slash.
    pub folders: Vec<String>,
    pub files: Vec<Object>,
    /// Asks for the next page.
    pub next: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Bucket {
    pub name: String,
    pub location: String,
    pub location_type: String,
    pub storage_class: String,
    pub time_created: String,
    pub updated: String,
    #[serde(deserialize_with = "number")]
    pub metageneration: u64,
    pub labels: BTreeMap<String, String>,
    pub versioning: Switch,
    pub soft_delete_policy: SoftDelete,
    pub lifecycle: Lifecycle,
    pub iam_configuration: Protection,
    pub retention_policy: Option<Retention>,
    pub autoclass: Switch,
    pub hierarchical_namespace: Switch,
    pub billing: Billing,
    pub cors: Vec<Cors>,
    pub encryption: Encryption,
    pub website: Website,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Switch {
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoftDelete {
    #[serde(deserialize_with = "number")]
    pub retention_duration_seconds: u64,
}

/// Rules are kept as they came, so that writing them back loses nothing.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Lifecycle {
    pub rule: Vec<Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Protection {
    pub public_access_prevention: String,
    pub uniform_bucket_level_access: Switch,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Retention {
    #[serde(deserialize_with = "number")]
    pub retention_period: u64,
    pub is_locked: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Billing {
    pub requester_pays: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Cors {
    pub origin: Vec<String>,
    pub method: Vec<String>,
    pub response_header: Vec<String>,
    pub max_age_seconds: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Encryption {
    pub default_kms_key_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Website {
    pub main_page_suffix: String,
    pub not_found_page: String,
}

/// Who has access: roles with their members.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub bindings: Vec<Binding>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Binding {
    pub role: String,
    pub members: Vec<String>,
    pub condition: Option<Condition>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Condition {
    pub title: String,
    pub expression: String,
}

impl Policy {
    /// Anybody on the internet, or anybody with a Google account, has a role.
    pub fn is_public(&self) -> bool {
        self.bindings.iter().flat_map(|b| &b.members).any(|m| everybody(m))
    }
}

pub fn everybody(member: &str) -> bool {
    matches!(member, "allUsers" | "allAuthenticatedUsers")
}

pub const CLASSES: [&str; 4] = ["STANDARD", "NEARLINE", "COLDLINE", "ARCHIVE"];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_come_as_text_and_missing_fields_are_empty() {
        let o: Object =
            serde_json::from_value(json!({"name": "a/b", "size": "5368709120", "generation": "17"})).unwrap();
        assert_eq!((o.size, o.generation), (5_368_709_120, 17));
        assert!(o.is_live() && o.content_type.is_empty());
        let b: Bucket = serde_json::from_value(json!({
            "name": "b", "versioning": {"enabled": true},
            "softDeletePolicy": {"retentionDurationSeconds": "604800"}
        }))
        .unwrap();
        assert!(b.versioning.enabled);
        assert_eq!(b.soft_delete_policy.retention_duration_seconds, 604_800);
    }

    #[test]
    fn public_access_is_noticed() {
        let policy = |member: &str| Policy {
            bindings: vec![Binding {
                role: "roles/storage.objectViewer".into(),
                members: vec!["user:a@example.com".into(), member.into()],
                condition: None,
            }],
        };
        assert!(policy("allUsers").is_public() && policy("allAuthenticatedUsers").is_public());
        assert!(!policy("group:all@example.com").is_public());
    }
}

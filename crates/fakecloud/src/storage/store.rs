use bytes::Bytes;
use cloud_core::storage::checksum::Crc32c;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

pub struct Blob {
    pub bytes: Bytes,
    /// Larger than what is really kept.
    pub size: u64,
    pub sum: String,
}

impl Blob {
    pub fn new(bytes: Vec<u8>) -> Self {
        let mut sum = Crc32c::default();
        sum.add(&bytes);
        Self {
            size: bytes.len() as u64,
            sum: sum.text(),
            bytes: bytes.into(),
        }
    }

    pub fn pretend(size: u64) -> Self {
        Self {
            size,
            ..Self::new(vec![0; 1024])
        }
    }
}

pub fn days_ago(days: f64) -> String {
    let t = OffsetDateTime::now_utc() - Duration::seconds_f64(days * 86_400.);
    t.replace_millisecond(120).unwrap().format(&Rfc3339).unwrap()
}

pub fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    1_766_000_000_000_000 + NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
pub struct Version {
    pub blob: Arc<Blob>,
    /// The fields that are not worked out: type, times, metadata, generation.
    pub about: Value,
}

impl Version {
    pub fn new(name: &str, kind: &str, blob: Arc<Blob>, age: f64) -> Self {
        let at = days_ago(age);
        let about = json!({
            "name": name, "contentType": kind, "generation": next_generation().to_string(), "metageneration": "1",
            "storageClass": "STANDARD", "timeCreated": at, "updated": at,
        });
        Self { blob, about }
    }

    pub fn is_live(&self) -> bool {
        self.about["timeDeleted"].is_null() && self.about["softDeleteTime"].is_null()
    }

    pub fn is_soft(&self) -> bool {
        !self.about["softDeleteTime"].is_null()
    }

    pub fn generation(&self) -> &str {
        self.about["generation"].as_str().unwrap_or_default()
    }

    pub fn show(&self, bucket: &str) -> Value {
        let mut v = self.about.clone();
        v["kind"] = json!("storage#object");
        // Only told when somebody asks for everything.
        v.as_object_mut().unwrap().remove("acl");
        v["bucket"] = json!(bucket);
        v["size"] = json!(self.blob.size.to_string());
        v["crc32c"] = json!(self.blob.sum);
        v["md5Hash"] = json!(format!("{}AAAAAAAAAAAAAA==", self.blob.sum.trim_end_matches('=')));
        v["etag"] = json!(format!("C{}E=", self.generation()));
        v
    }
}

pub struct Bucket {
    pub project: String,
    pub about: Value,
    pub policy: Value,
    /// Versions of each name, oldest first.
    pub files: BTreeMap<String, Vec<Version>>,
}

impl Bucket {
    pub fn live(&self, name: &str) -> Option<&Version> {
        self.files.get(name)?.iter().find(|v| v.is_live())
    }

    fn keeps_versions(&self) -> bool {
        self.about["versioning"]["enabled"] == true
    }

    fn keeps_deleted(&self) -> i64 {
        let kept = self.about["softDeletePolicy"]["retentionDurationSeconds"].as_str();
        kept.and_then(|s| s.parse().ok()).unwrap_or(0)
    }

    /// The live version makes room: kept as an old one, kept for a while, or gone.
    pub fn retire(&mut self, name: &str) {
        let (versions, soft) = (self.keeps_versions(), self.keeps_deleted());
        let Some(all) = self.files.get_mut(name) else { return };
        let Some(i) = all.iter().position(Version::is_live) else {
            return;
        };
        if versions {
            all[i].about["timeDeleted"] = json!(days_ago(0.));
        } else {
            bury(all, i, soft);
        }
        if all.is_empty() {
            self.files.remove(name);
        }
    }

    pub fn remove_version(&mut self, name: &str, generation: &str) -> bool {
        let soft = self.keeps_deleted();
        let Some(all) = self.files.get_mut(name) else {
            return false;
        };
        let Some(i) = all.iter().position(|v| v.generation() == generation && !v.is_soft()) else {
            return false;
        };
        bury(all, i, soft);
        if all.is_empty() {
            self.files.remove(name);
        }
        true
    }

    pub fn write(&mut self, name: &str, mut v: Version) -> Version {
        self.retire(name);
        v.about["name"] = json!(name);
        v.about["generation"] = json!(next_generation().to_string());
        v.about["metageneration"] = json!("1");
        for t in ["timeCreated", "updated"] {
            v.about[t] = json!(days_ago(0.));
        }
        for t in ["timeDeleted", "softDeleteTime", "hardDeleteTime"] {
            v.about.as_object_mut().unwrap().remove(t);
        }
        self.files.entry(name.into()).or_default().push(v.clone());
        v
    }
}

fn bury(all: &mut Vec<Version>, i: usize, seconds: i64) {
    if seconds == 0 {
        all.remove(i);
        return;
    }
    all[i].about["softDeleteTime"] = json!(days_ago(0.));
    all[i].about["hardDeleteTime"] = json!(days_ago(-(seconds as f64) / 86_400.));
}

pub struct Session {
    pub bucket: String,
    pub name: String,
    pub kind: String,
    /// The generation that has to be live when it ends, or 0 for none.
    pub wanted: String,
    pub have: Vec<u8>,
}

#[derive(Default)]
pub struct Store {
    pub buckets: BTreeMap<String, Bucket>,
    pub sessions: HashMap<String, Session>,
}

//! Settings of a bucket, said in words.

use super::{Bucket, Object};
use crate::format::{at_time, bytes, count, plural};
use serde_json::Value;
use std::time::Duration;
use time::{OffsetDateTime, UtcOffset};

/// Regions as they are written everywhere else, such as europe-west1. EU and US stay large.
pub fn location(name: &str) -> String {
    match name.contains('-') {
        true => name.to_lowercase(),
        false => name.to_uppercase(),
    }
}

/// "EU, Standard".
pub fn about(b: &super::Bucket) -> String {
    format!("{}, {}", location(&b.location), class(&b.storage_class))
}

/// STANDARD becomes Standard.
pub fn class(name: &str) -> String {
    crate::format::sentence(&name.to_lowercase().replace('_', " "))
}

/// What a class means for its price.
pub fn class_costs(name: &str) -> &'static str {
    match name {
        "STANDARD" => "For files that are read often. The most expensive to keep, free to read.",
        "NEARLINE" => {
            "For files read about once a month. Reading costs extra, and so does removing one within 30 days."
        }
        "COLDLINE" => "For files read a few times a year. Reading costs more, and so does removing one within 90 days.",
        "ARCHIVE" => {
            "For files read less than once a year. Reading costs the most, and so does removing one within 365 days."
        }
        _ => "",
    }
}

pub fn seconds(n: u64) -> String {
    const DAY: u64 = 86_400;
    match n {
        n if n % DAY == 0 && n > 0 => plural(n / DAY, "day", "days"),
        n if n % 3600 == 0 && n > 0 => plural(n / 3600, "hour", "hours"),
        n if n % 60 == 0 && n > 0 => plural(n / 60, "minute", "minutes"),
        n => plural(n, "second", "seconds"),
    }
}

fn list(v: &Value) -> Vec<String> {
    let all = v.as_array().into_iter().flatten();
    all.filter_map(Value::as_str).map(str::to_string).collect()
}

fn either(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} or {last}", first.join(", ")),
    }
}

fn whole(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

/// A lifecycle rule as a sentence.
pub fn rule(rule: &Value) -> String {
    let (action, c) = (&rule["action"], &rule["condition"]);
    let days = |n: u64| plural(n, "day", "days");
    let old = c["isLive"] == false
        || ["daysSinceNoncurrentTime", "numNewerVersions", "noncurrentTimeBefore"]
            .iter()
            .any(|k| !c[k].is_null());
    let what = match action["type"].as_str().unwrap_or_default() {
        "Delete" if old => "Delete old versions".to_string(),
        "Delete" => "Delete files".to_string(),
        "SetStorageClass" => format!(
            "Move {} to {}",
            if old { "old versions" } else { "files" },
            class(action["storageClass"].as_str().unwrap_or_default())
        ),
        "AbortIncompleteMultipartUpload" => "Give up unfinished uploads".to_string(),
        other => format!("{other} files"),
    };
    let mut when = vec![];
    let mut add = |key: &str, say: &dyn Fn(&Value) -> Option<String>| {
        if let Some(text) = c.get(key).filter(|v| !v.is_null()).and_then(say) {
            when.push(text);
        }
    };
    let text = |v: &Value| v.as_str().map(str::to_string);
    let quoted = |v: &Value| Some(either(&list(v).iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>()));
    add("age", &|v| Some(format!("older than {}", days(whole(v)?))));
    add("createdBefore", &|v| Some(format!("made before {}", text(v)?)));
    add("customTimeBefore", &|v| {
        Some(format!("with a custom time before {}", text(v)?))
    });
    add("daysSinceCustomTime", &|v| {
        Some(format!("{} after their custom time", days(whole(v)?)))
    });
    add("daysSinceNoncurrentTime", &|v| {
        Some(format!("{} after they were replaced", days(whole(v)?)))
    });
    add("noncurrentTimeBefore", &|v| {
        Some(format!("replaced before {}", text(v)?))
    });
    add("numNewerVersions", &|v| {
        Some(format!("with {} newer", plural(whole(v)?, "version", "versions")))
    });
    add("matchesStorageClass", &|v| {
        Some(format!(
            "in {}",
            either(&list(v).iter().map(|c| class(c)).collect::<Vec<_>>())
        ))
    });
    add("matchesPrefix", &|v| {
        Some(format!("whose name starts with {}", quoted(v)?))
    });
    add("matchesSuffix", &|v| Some(format!("whose name ends in {}", quoted(v)?)));
    add("sizeAboveBytes", &|v| Some(format!("larger than {}", bytes(whole(v)?))));
    add("sizeBelowBytes", &|v| {
        Some(format!("smaller than {}", bytes(whole(v)?)))
    });
    let known = [
        "age",
        "createdBefore",
        "customTimeBefore",
        "daysSinceCustomTime",
        "daysSinceNoncurrentTime",
        "noncurrentTimeBefore",
        "numNewerVersions",
        "matchesStorageClass",
        "matchesPrefix",
        "matchesSuffix",
        "sizeAboveBytes",
        "sizeBelowBytes",
        "isLive",
    ];
    // A condition this app does not know must not be hidden: it changes what the rule does.
    for (key, v) in c
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| !known.contains(&k.as_str()))
    {
        when.push(format!("with {key} = {v}"));
    }
    match when.is_empty() {
        true => format!("{what}, always"),
        false => format!("{what} {}", when.join(" and ")),
    }
}

/// Whether deleted files of this bucket can come back.
pub fn after_delete(bucket: &Bucket, files: usize) -> String {
    let (they, the_files) = match files {
        1 => ("It", "the file"),
        _ => ("They", "the files"),
    };
    let soft = bucket.soft_delete_policy.retention_duration_seconds;
    match (bucket.versioning.enabled, soft) {
        (true, _) => format!("This bucket keeps old versions, so {the_files} can be restored."),
        (false, 0) => "This cannot be undone: the bucket keeps no old versions.".into(),
        (false, n) => format!("{they} can be restored for {}.", seconds(n)),
    }
}

/// How files that were just deleted are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Versions,
    Until(OffsetDateTime),
}

impl Kept {
    /// Nothing when they are gone for good, or when nobody knows.
    pub fn of(bucket: Option<&Bucket>, deleted: OffsetDateTime) -> Option<Self> {
        let bucket = bucket?;
        match (
            bucket.versioning.enabled,
            bucket.soft_delete_policy.retention_duration_seconds,
        ) {
            (true, _) => Some(Kept::Versions),
            (false, 0) => None,
            (false, n) => Some(Kept::Until(deleted + Duration::from_secs(n))),
        }
    }

    pub fn is_over(self, now: OffsetDateTime) -> bool {
        matches!(self, Kept::Until(t) if t <= now)
    }

    /// "Can be restored until 2 Jan 2027, 14:05".
    pub fn text(self, files: usize, zone: UtcOffset) -> String {
        match (self, files) {
            (Kept::Versions, 1) => "Kept as an older version".into(),
            (Kept::Versions, _) => "Kept as older versions".into(),
            (Kept::Until(t), _) => format!("Can be restored until {}", at_time(t, zone)),
        }
    }
}

/// What becomes of files that others take the place of. The bucket may be unknown.
pub fn after_replace(bucket: Option<&Bucket>, files: usize) -> String {
    let (are, they) = match files {
        1 => ("The file that is there now", "It"),
        _ => ("The files that are there now", "They"),
    };
    let s = if files == 1 { "s" } else { "" };
    let last = if files == 1 {
        "an older version"
    } else {
        "older versions"
    };
    match bucket.map(|b| (b.versioning.enabled, b.soft_delete_policy.retention_duration_seconds)) {
        Some((true, _)) => format!("{are} stay{s} as {last}."),
        Some((false, 0)) => format!(
            "{are} go{} for good. This cannot be undone: the bucket keeps no old versions.",
            if files == 1 { "es" } else { "" }
        ),
        Some((false, n)) => format!(
            "{are} go{} away. {they} can be restored for {}, from Versions.",
            if files == 1 { "es" } else { "" },
            seconds(n)
        ),
        None => format!("{are} may go for good: the settings of this bucket are not known."),
    }
}

/// Whether a file that is replaced or deleted is gone for good, as far as one can tell.
pub fn is_final(bucket: Option<&Bucket>) -> bool {
    bucket.is_none_or(|b| !b.versioning.enabled && b.soft_delete_policy.retention_duration_seconds == 0)
}

/// Whether a version that is removed on purpose can come back.
pub fn after_version_delete(bucket: &Bucket) -> String {
    match bucket.soft_delete_policy.retention_duration_seconds {
        0 => "This cannot be undone.".into(),
        n => format!("It can be restored for {}.", seconds(n)),
    }
}

/// Why this file cannot be changed or deleted now.
pub fn held(o: &Object) -> Option<String> {
    if o.temporary_hold || o.event_based_hold {
        return Some("A hold protects it from changes".into());
    }
    let until = &o.retention_expiration_time;
    let later = crate::format::parse_time(until).is_some_and(|t| t > time::OffsetDateTime::now_utc());
    later.then(|| {
        format!(
            "Protected by the retention policy until {}",
            &until[..until.len().min(10)]
        )
    })
}

/// "2 folders and 1,204 files".
pub fn things(folders: usize, files: usize) -> String {
    let files_text = plural(files as i128, "file", "files");
    let folders_text = plural(folders as i128, "folder", "folders");
    match (folders, files) {
        (0, _) => files_text,
        (_, 0) => folders_text,
        _ => format!("{folders_text} and {files_text}"),
    }
}

/// "1,204 files, 3.2 GB".
pub fn amount(files: usize, size: u64) -> String {
    format!(
        "{} {}, {}",
        count(files as i128),
        if files == 1 { "file" } else { "files" },
        bytes(size)
    )
}

pub fn role(name: &str) -> String {
    match name {
        "roles/storage.admin" => "Storage admin: everything, also the bucket itself",
        "roles/storage.objectAdmin" => "Object admin: read, write and delete files",
        "roles/storage.objectUser" => "Object user: read, write and delete files",
        "roles/storage.objectCreator" => "Object creator: add files",
        "roles/storage.objectViewer" => "Object viewer: read files",
        "roles/storage.legacyBucketOwner" => "Bucket owner (legacy): list, write and delete files, change the bucket",
        "roles/storage.legacyBucketWriter" => "Bucket writer (legacy): list, write and delete files",
        "roles/storage.legacyBucketReader" => "Bucket reader (legacy): list files",
        "roles/storage.legacyObjectOwner" => "Object owner (legacy): read files and change who can",
        "roles/storage.legacyObjectReader" => "Object reader (legacy): read files",
        other => return other.strip_prefix("roles/").unwrap_or(other).to_string(),
    }
    .to_string()
}

/// Who a member is, in words, and its name.
pub fn member(name: &str) -> (&'static str, String) {
    if let Some(deleted) = name.strip_prefix("deleted:") {
        let (_, name) = member(deleted);
        return ("Deleted account", name.split('?').next().unwrap_or(&name).to_string());
    }
    match name {
        "allUsers" => return ("Public", "Everybody on the internet".into()),
        "allAuthenticatedUsers" => return ("Public", "Everybody with a Google account".into()),
        _ => {}
    }
    let (kind, rest) = name.split_once(':').unwrap_or(("", name));
    let kind = match kind {
        "user" => "Person",
        "group" => "Group",
        "serviceAccount" => "Service account",
        "domain" => "Everybody in the domain",
        "projectOwner" => "Owners of the project",
        "projectEditor" => "Editors of the project",
        "projectViewer" => "Viewers of the project",
        _ => return ("Other", name.to_string()),
    };
    (kind, rest.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rules_read_as_sentences() {
        let say = |action: Value, condition: Value| rule(&json!({"action": action, "condition": condition}));
        let delete = json!({"type": "Delete"});
        assert_eq!(
            say(delete.clone(), json!({"age": 30})),
            "Delete files older than 30 days"
        );
        assert_eq!(
            say(delete.clone(), json!({"numNewerVersions": 3, "isLive": false})),
            "Delete old versions with 3 versions newer"
        );
        assert_eq!(
            say(
                json!({"type": "SetStorageClass", "storageClass": "NEARLINE"}),
                json!({"age": 1, "matchesStorageClass": ["STANDARD"], "matchesPrefix": ["logs/", "tmp/"]})
            ),
            "Move files to Nearline older than 1 day and in Standard and whose name starts with \"logs/\" or \"tmp/\""
        );
        assert_eq!(say(delete.clone(), json!({})), "Delete files, always");
        assert_eq!(
            say(delete, json!({"fromTheFuture": 4})),
            "Delete files with fromTheFuture = 4"
        );
    }

    #[test]
    fn it_says_whether_files_can_come_back() {
        let mut b = Bucket::default();
        assert!(after_delete(&b, 1).starts_with("This cannot be undone"));
        b.soft_delete_policy.retention_duration_seconds = 604_800;
        assert_eq!(after_delete(&b, 2), "They can be restored for 7 days.");
        assert_eq!(after_delete(&b, 1), "It can be restored for 7 days.");
        b.versioning.enabled = true;
        assert!(after_delete(&b, 1).contains("old versions"));
    }

    #[test]
    fn it_says_until_when_deleted_files_are_kept() {
        let now = crate::format::parse_time("2026-12-26T14:05:00Z").unwrap();
        let mut b = Bucket::default();
        assert_eq!(Kept::of(None, now), None);
        assert_eq!(Kept::of(Some(&b), now), None);
        b.soft_delete_policy.retention_duration_seconds = 604_800;
        let kept = Kept::of(Some(&b), now).unwrap();
        assert_eq!(kept.text(2, UtcOffset::UTC), "Can be restored until 2 Jan 2027, 14:05");
        assert!(!kept.is_over(now + Duration::from_secs(604_799)));
        assert!(kept.is_over(now + Duration::from_secs(604_800)));
        b.versioning.enabled = true;
        let kept = Kept::of(Some(&b), now).unwrap();
        assert_eq!(kept.text(1, UtcOffset::UTC), "Kept as an older version");
        assert_eq!(kept.text(2, UtcOffset::UTC), "Kept as older versions");
        assert!(!kept.is_over(now + Duration::from_secs(604_800)));
    }

    #[test]
    fn members_have_a_kind_and_a_name() {
        assert_eq!(member("allUsers").0, "Public");
        assert_eq!(member("user:a@example.com"), ("Person", "a@example.com".to_string()));
        assert_eq!(
            member("deleted:user:a@example.com?uid=1"),
            ("Deleted account", "a@example.com".to_string())
        );
    }

    #[test]
    fn amounts() {
        assert_eq!(things(1, 0), "1 folder");
        assert_eq!(things(2, 1204), "2 folders and 1,204 files");
        assert_eq!(amount(1, 2048), "1 file, 2.0 KB");
        assert_eq!(
            (seconds(604_800), seconds(3600), seconds(90)),
            ("7 days".into(), "1 hour".into(), "90 seconds".into())
        );
    }
}

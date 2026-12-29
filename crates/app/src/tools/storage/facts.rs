//! What is known about a file, in groups.

use super::files::exact;
use crate::ui::fact_list::{FactGroup, FactLine};
use cloud_core::format::{bytes, date_time, plural};
use cloud_core::storage::kind::kind;
use cloud_core::storage::{Object, words};
use time::UtcOffset;

pub fn facts(o: &Object, zone: UtcOffset) -> Vec<FactGroup> {
    let plain = |name: &str, value: &str| FactLine {
        name: name.into(),
        value: value.into(),
        ..FactLine::default()
    };
    let when = |name: &str, t: &str| FactLine {
        name: name.into(),
        value: date_time(t, zone),
        exact: exact(t),
        raw: Some(t.into()),
        ..FactLine::default()
    };
    let known = |all: Vec<FactLine>| all.into_iter().filter(|f| !f.value.is_empty()).collect::<Vec<_>>();
    let mut file = vec![
        plain("Name", &o.name),
        plain("Address", &o.gs()),
        plain("Kind", kind(&o.content_type, &o.name).word()),
        FactLine {
            name: "Size".into(),
            value: bytes(o.size),
            exact: Some(plural(o.size, "byte", "bytes")),
            raw: Some(o.size.to_string()),
            ..FactLine::default()
        },
        FactLine {
            exact: Some(words::class_costs(&o.storage_class).to_string()),
            raw: Some(o.storage_class.clone()),
            ..plain("Class", &words::class(&o.storage_class))
        },
        when("Created", &o.time_created),
        when("Changed", &o.updated),
        when("Replaced", &o.time_deleted),
        when("Deleted", &o.soft_delete_time),
        when("Can be restored until", &o.hard_delete_time),
        when("Own date", &o.custom_time),
    ];
    if let Some(why) = words::held(o) {
        file.push(plain("Protected", &why));
    }
    let web = vec![
        plain("Content type", &o.content_type),
        plain("Caching", &o.cache_control),
        plain("Disposition", &o.content_disposition),
        plain("Encoding", &o.content_encoding),
        plain("Language", &o.content_language),
    ];
    let yours = |k: &str, v: &str| FactLine {
        help: Some("A field of your own on this file."),
        ..plain(k, v)
    };
    let own = o.metadata.iter().map(|(k, v)| yours(k, v)).collect();
    let mut inside = vec![
        plain("Generation", &o.generation.to_string()),
        plain("Metageneration", &o.metageneration.to_string()),
        plain("CRC32C", &o.crc32c),
        plain("MD5", &o.md5_hash),
        plain("ETag", &o.etag),
        plain("Encryption key", &o.kms_key_name),
    ];
    if o.component_count > 0 {
        inside.push(plain("Put together from", &plural(o.component_count, "part", "parts")));
    }
    vec![
        ("File".into(), known(file)),
        ("How browsers get it".into(), known(web)),
        ("Own fields".into(), own),
        ("For scripts".into(), known(inside)),
    ]
    .into_iter()
    .filter(|(_, facts): &FactGroup| !facts.is_empty())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_described_with_units_and_without_empty_lines() {
        let o = Object {
            name: "photos/pier.jpg".into(),
            bucket: "pictures".into(),
            size: 18_359,
            content_type: "image/jpeg".into(),
            storage_class: "NEARLINE".into(),
            time_created: "2026-11-21T20:07:16Z".into(),
            generation: 17,
            metadata: [("photographer".to_string(), "M. Okafor".to_string())].into(),
            ..Object::default()
        };
        let all = facts(&o, UtcOffset::UTC);
        let find = |name: &str| all.iter().flat_map(|g| &g.1).find(|f| f.name == name);
        assert_eq!(find("Address").unwrap().value, "gs://pictures/photos/pier.jpg");
        let size = find("Size").unwrap();
        assert_eq!(
            (size.value.as_str(), size.exact.as_deref()),
            ("17.9 KB", Some("18,359 bytes"))
        );
        assert_eq!(size.raw.as_deref(), Some("18359"));
        assert_eq!(find("Created").unwrap().value, "21 Nov 2026, 20:07");
        assert_eq!(find("photographer").unwrap().value, "M. Okafor");
        assert!(find("Caching").is_none() && find("Deleted").is_none());
        assert_eq!(all.len(), 4);
    }
}

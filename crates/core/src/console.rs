//! Links that open the same resource in the web console.

const BASE: &str = "https://console.cloud.google.com";

/// Percent-encodes everything except unreserved characters.
pub fn encode(text: &str) -> String {
    encode_keeping(text, "")
}

/// Percent-encodes, leaving the characters in `keep` as they are.
pub fn encode_keeping(text: &str, keep: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        let c = b as char;
        if b.is_ascii_alphanumeric() || "-_.~".contains(c) || (b.is_ascii() && keep.contains(c)) {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `%2F` and the like, as Google writes them inside names.
pub fn decode(text: &str) -> String {
    let (bytes, mut out, mut i) = (text.as_bytes(), vec![], 0);
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn project_home(project: &str) -> String {
    format!("{BASE}/home/dashboard?project={}", encode(project))
}

/// A list of Pub/Sub, or one topic or subscription of it. `kind` is "topic" or "subscription".
pub fn pubsub(project: &str, kind: &str, id: Option<&str>) -> String {
    let page = match id {
        Some(id) => format!("detail/{}", encode(id)),
        None => "list".to_string(),
    };
    format!("{BASE}/cloudpubsub/{kind}/{page}?project={}", encode(project))
}

pub fn spanner(project: &str, instance: Option<&str>, database: Option<&str>, table: Option<&str>) -> String {
    let mut path = String::from("/spanner/instances");
    if let Some(i) = instance {
        path += &format!("/{}/details", encode(i));
        if let Some(d) = database {
            path = format!(
                "/spanner/instances/{}/databases/{}/details/tables",
                encode(i),
                encode(d)
            );
            if let Some(t) = table {
                path += &format!("/{}/details", encode(t));
            }
        } else {
            path += "/databases";
        }
    }
    format!("{BASE}{path}?project={}", encode(project))
}

pub fn spanner_backups(project: &str, instance: &str) -> String {
    format!(
        "{BASE}/spanner/instances/{}/details/backups?project={}",
        encode(instance),
        encode(project)
    )
}

pub fn storage_folder(project: &str, bucket: &str, prefix: &str) -> String {
    let path = if prefix.is_empty() {
        encode(bucket)
    } else {
        format!(
            "{}/{}",
            encode(bucket),
            encode_keeping(prefix.trim_end_matches('/'), "/")
        )
    };
    format!("{BASE}/storage/browser/{path}?project={}", encode(project))
}

pub fn storage_object(project: &str, bucket: &str, object: &str) -> String {
    format!(
        "{BASE}/storage/browser/_details/{}/{}?project={}",
        encode(bucket),
        encode_keeping(object, "/"),
        encode(project)
    )
}

/// A table or a dataset in BigQuery, or the project.
pub fn bigquery(project: &str, dataset: Option<&str>, table: Option<&str>) -> String {
    let mut url = format!("{BASE}/bigquery?project={}", encode(project));
    if let Some(dataset) = dataset {
        url += &format!("&p={}&d={}", encode(project), encode(dataset));
        match table {
            Some(table) => url += &format!("&t={}&page=table", encode(table)),
            None => url += "&page=dataset",
        }
    }
    url
}

/// A query job in BigQuery, with its result.
pub fn bigquery_job(project: &str, location: Option<&str>, job: &str) -> String {
    let name = match location {
        Some(location) => format!("bq:{location}:{job}"),
        None => format!("bq::{job}"),
    };
    format!(
        "{BASE}/bigquery?project={}&j={}&page=queryresults",
        encode(project),
        encode(&name)
    )
}

/// Who has access to the project.
pub fn access(project: &str) -> String {
    format!("{BASE}/iam-admin/iam?project={}", encode(project))
}

pub fn service_accounts(project: &str) -> String {
    format!("{BASE}/iam-admin/serviceaccounts?project={}", encode(project))
}

/// The log, searched with this filter.
pub fn log(project: &str, filter: &str) -> String {
    format!("{BASE}/logs/query;query={}?project={}", encode(filter), encode(project))
}

pub fn storage_buckets(project: &str) -> String {
    format!("{BASE}/storage/browser?project={}", encode(project))
}

pub fn registry(project: &str) -> String {
    format!("{BASE}/artifacts?project={}", encode(project))
}

pub fn secrets(project: &str) -> String {
    format!("{BASE}/security/secret-manager?project={}", encode(project))
}

pub fn secret(project: &str, name: &str) -> String {
    let (name, project) = (encode(name), encode(project));
    format!("{BASE}/security/secret-manager/secret/{name}/versions?project={project}")
}

pub fn scheduler(project: &str) -> String {
    format!("{BASE}/cloudscheduler?project={}", encode(project))
}

pub fn task_queues(project: &str) -> String {
    format!("{BASE}/cloudtasks?project={}", encode(project))
}

/// `kind` is the format of the repository, such as "docker".
pub fn registry_repository(project: &str, kind: &str, location: &str, repository: &str) -> String {
    format!(
        "{BASE}/artifacts/{}/{}/{}/{}?project={}",
        encode(kind),
        encode(project),
        encode(location),
        encode(repository),
        encode(project)
    )
}

pub fn run(project: &str) -> String {
    format!("{BASE}/run?project={}", encode(project))
}

pub fn run_service(project: &str, location: &str, service: &str) -> String {
    format!(
        "{BASE}/run/detail/{}/{}?project={}",
        encode(location),
        encode(service),
        encode(project)
    )
}

pub fn run_job(project: &str, location: &str, job: &str) -> String {
    format!(
        "{BASE}/run/jobs/details/{}/{}?project={}",
        encode(location),
        encode(job),
        encode(project)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_point_at_the_same_resource_and_escape_names() {
        assert_eq!(
            project_home("shop-prod-1"),
            "https://console.cloud.google.com/home/dashboard?project=shop-prod-1"
        );
        assert_eq!(
            spanner("p-1", Some("main"), Some("orders db"), Some("Orders")),
            "https://console.cloud.google.com/spanner/instances/main/databases/orders%20db/details/tables/Orders/details?project=p-1"
        );
        assert_eq!(
            spanner("p-1", Some("main"), None, None),
            "https://console.cloud.google.com/spanner/instances/main/details/databases?project=p-1"
        );
        assert_eq!(
            access("p 1"),
            "https://console.cloud.google.com/iam-admin/iam?project=p%201"
        );
        assert_eq!(
            log("p", "a=\"b\""),
            "https://console.cloud.google.com/logs/query;query=a%3D%22b%22?project=p"
        );
        assert_eq!(
            storage_object("p", "b", "año/a?b#c.txt"),
            "https://console.cloud.google.com/storage/browser/_details/b/a%C3%B1o/a%3Fb%23c.txt?project=p"
        );
        assert_eq!(
            storage_folder("p", "b", "logs/2026/"),
            "https://console.cloud.google.com/storage/browser/b/logs/2026?project=p"
        );
    }
}

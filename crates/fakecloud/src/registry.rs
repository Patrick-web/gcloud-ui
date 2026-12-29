//! Artifact Registry: repositories in several locations, images with many versions and untagged
//! ones, packages of other formats, long names, and a repository with more images than are added up.

use crate::http::{Call, decode, not_found, ok, page};
use crate::iam::seed::ago;
use crate::{FLOOD, PROD, STAGING};
use axum::response::Response;
use serde_json::{Value, json};

/// The locations that are listed. The last one holds nothing.
const LOCATIONS: [&str; 3] = ["europe-west1", "us-central1", "asia-east1"];
/// Pages of at most this many images, so that reading only the first page is noticed.
const IMAGE_PAGE: usize = 100;

pub const LONG_IMAGE: &str = "booking-confirmation-email-renderer-with-attachments-and-calendar-invites";

struct Repo {
    id: &'static str,
    location: &'static str,
    format: &'static str,
    description: &'static str,
    bytes: u64,
    updated_days: f64,
    packages: Vec<Pack>,
}

struct Pack {
    name: &'static str,
    versions: usize,
    /// How long ago the newest version was pushed, in days.
    last: f64,
    /// Bytes of one image. 0 for other formats.
    image: u64,
}

fn pack(name: &'static str, versions: usize, last: f64, image: u64) -> Pack {
    Pack {
        name,
        versions,
        last,
        image,
    }
}

fn mb(n: f64) -> u64 {
    (n * 1_048_576.0) as u64
}

fn repos(project: &str) -> Vec<Repo> {
    let repo = |id, location, format, description, bytes, updated_days, packages| Repo {
        id,
        location,
        format,
        description,
        bytes,
        updated_days,
        packages,
    };
    let europe = "europe-west1";
    match project {
        PROD => vec![
            repo(
                "services",
                europe,
                "DOCKER",
                "Images of the backend services",
                mb(49_357.0),
                0.008,
                vec![
                    pack("checkout-api", 214, 0.008, mb(88.04)),
                    pack("orders-worker", 167, 1.0, mb(85.8)),
                    pack("invoice-render", 88, 4.0, mb(138.5)),
                    pack("notify", 41, 41.0, mb(97.4)),
                ],
            ),
            repo(
                "web",
                europe,
                "DOCKER",
                "Front end images",
                mb(6_246.0),
                0.09,
                vec![
                    pack("storefront", 96, 0.09, mb(51.2)),
                    pack("backoffice", 33, 17.0, mb(40.3)),
                    pack(LONG_IMAGE, 3, 2.0, mb(61.0)),
                    pack("team%2Ftools%2Fmigrator", 7, 9.0, mb(22.0)),
                ],
            ),
            repo(
                "libs-npm",
                europe,
                "NPM",
                "Shared packages",
                mb(212.0),
                3.0,
                vec![
                    pack("@northwind%2Fui", 57, 3.0, 0),
                    pack("@northwind%2Fmoney", 12, 88.0, 0),
                ],
            ),
            repo(
                "libs-go",
                europe,
                "GO",
                "Go modules",
                mb(38.0),
                33.0,
                vec![pack("northwind.dev%2Fmoney", 9, 33.0, 0)],
            ),
            repo(
                "tooling",
                "us-central1",
                "PYTHON",
                "",
                mb(12.5),
                120.0,
                vec![pack("northwind-reports", 14, 120.0, 0)],
            ),
        ],
        STAGING => vec![
            repo(
                "services",
                europe,
                "DOCKER",
                "Staging builds",
                mb(2_048.0),
                0.5,
                vec![pack("checkout-api", 12, 0.5, mb(88.0))],
            ),
            // A format that this app has no install command for.
            repo(
                "libs-java",
                europe,
                "MAVEN",
                "Java libraries",
                mb(64.0),
                8.0,
                vec![pack("northwind:ledger", 4, 8.0, 0)],
            ),
        ],
        FLOOD => vec![repo(
            "builds",
            europe,
            "DOCKER",
            "Every build of the load test",
            mb(90_000.0),
            0.01,
            vec![pack("generator", 2_500, 0.01, mb(30.0))],
        )],
        _ => vec![],
    }
}

fn repository(project: &str, r: &Repo) -> Value {
    let mut body = json!({
        "name": format!("projects/{project}/locations/{}/repositories/{}", r.location, r.id),
        "format": r.format,
        "description": r.description,
        "sizeBytes": r.bytes.to_string(),
        "createTime": ago(400.0),
        "updateTime": ago(r.updated_days),
        "mode": "STANDARD_REPOSITORY",
    });
    if r.format == "DOCKER" {
        body["registryUri"] = json!(format!("{}-docker.pkg.dev/{project}/{}", r.location, r.id));
    }
    if r.id == "services" && project == PROD {
        body["cleanupPolicies"] = json!({
            "a-keep-newest": {"id": "a-keep-newest", "action": "KEEP", "mostRecentVersions": {"keepCount": 20}},
            "b-delete-untagged": {"id": "b-delete-untagged", "action": "DELETE",
                "condition": {"tagState": "UNTAGGED", "olderThan": "2592000s"}},
        });
    }
    body
}

/// 64 letters and digits that stay the same for one version of one package.
fn digest(package: &str, index: usize) -> String {
    let mut seed = package.bytes().fold(index as u64 + 17, |a, b| {
        a.wrapping_mul(1_099_511_628_211).wrapping_add(b as u64)
    });
    let mut hex = String::new();
    while hex.len() < 64 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        hex += &format!("{seed:016x}");
    }
    hex.truncate(64);
    hex
}

struct Made {
    id: String,
    tags: Vec<String>,
    days: f64,
    size: u64,
}

/// The newest first.
fn versions(format: &str, p: &Pack) -> Vec<Made> {
    let shown: [(&[&str], &str, f64, f64); 5] = [
        (&["latest", "v2.41.0"], "9f2c41aa7b0e", 88.4, 0.008),
        (&["v2.40.3"], "1b7de0c49a2f", 88.1, 1.0),
        (&["v2.40.2"], "c04a9e17f3b8", 87.9, 3.0),
        (&[], "77e1b3a9c5f2", 87.9, 3.1),
        (&["hotfix-timeout"], "4ad86f20b9c1", 86.2, 17.0),
    ];
    (0..p.versions)
        .map(|i| {
            let number = p.versions - i;
            let days = p.last + i as f64 * 0.7;
            if format != "DOCKER" {
                return Made {
                    // Go writes its versions with a "v".
                    id: format!(
                        "{}{}.{}.0",
                        if format == "GO" { "v" } else { "" },
                        1 + number / 20,
                        number % 20
                    ),
                    tags: if i == 0 && format == "NPM" {
                        vec!["latest".into()]
                    } else {
                        vec![]
                    },
                    days,
                    size: 0,
                };
            }
            let hex = digest(p.name, i);
            match shown.get(i) {
                Some((tags, start, size, days)) if p.name == "checkout-api" && p.versions > 100 => Made {
                    id: format!("sha256:{start}{}", &hex[start.len()..]),
                    tags: tags.iter().map(|t| t.to_string()).collect(),
                    days: *days,
                    size: mb(*size),
                },
                _ => {
                    let mut tags = match i % 4 {
                        3 => vec![],
                        _ => vec![format!("v1.{}.{}", number / 10, number % 10)],
                    };
                    if i == 0 {
                        tags.insert(0, "latest".into());
                    }
                    // One version with more tags than a column holds.
                    if p.name == LONG_IMAGE && i == 0 {
                        tags.extend(["release-candidate-december", "signed", "customer-preview"].map(String::from));
                    }
                    Made {
                        id: format!("sha256:{hex}"),
                        tags,
                        days: p.last.max(if i > 4 { 18.0 } else { 0.0 }) + i as f64 * 0.7,
                        size: p.image,
                    }
                }
            }
        })
        .collect()
}

/// Short pages, so that reading only the first one is seen.
const SMALL_PAGE: usize = 2;

pub(crate) fn handle(call: &Call) -> Response {
    let project = call.project();
    let parts: Vec<&str> = call.parts.iter().skip(4).map(String::as_str).collect();
    let all = repos(project);
    let find = |location: &str, id: &str| all.iter().find(|r| r.location == location && r.id == id);
    let gone = || not_found("Requested entity was not found.");
    match parts.as_slice() {
        [] => {
            let locations = LOCATIONS.map(|l| json!({"locationId": l}));
            short_page(call, "locations", locations.to_vec(), SMALL_PAGE)
        }
        [location, "repositories"] => {
            let here = all.iter().filter(|r| r.location == *location);
            short_page(
                call,
                "repositories",
                here.map(|r| repository(project, r)).collect(),
                SMALL_PAGE,
            )
        }
        [location, _, id, "packages"] => {
            let Some(r) = find(location, id) else {
                return gone();
            };
            let base = format!("projects/{project}/locations/{location}/repositories/{id}/packages");
            let packages = r.packages.iter().map(
                |p| json!({"name": format!("{base}/{}", p.name), "createTime": ago(300.0), "updateTime": ago(p.last)}),
            );
            short_page(call, "packages", packages.collect(), SMALL_PAGE)
        }
        [location, _, id, "dockerImages"] => {
            let Some(r) = find(location, id) else {
                return gone();
            };
            let base = format!("projects/{project}/locations/{location}/repositories/{id}/dockerImages");
            let images: Vec<Value> = r
                .packages
                .iter()
                .flat_map(|p| {
                    versions(r.format, p).into_iter().map(|v| {
                        json!({"name": format!("{base}/{}@{}", p.name, v.id), "tags": v.tags,
                            "imageSizeBytes": v.size.to_string(), "uploadTime": ago(v.days)})
                    })
                })
                .collect();
            short_page(call, "dockerImages", images, IMAGE_PAGE)
        }
        [location, _, id, "packages", package, "versions"] => {
            let found = find(location, id).and_then(|r| {
                let p = r.packages.iter().find(|p| decode(p.name) == decode(package))?;
                Some((r, p))
            });
            let Some((r, p)) = found else {
                return gone();
            };
            let base = format!("projects/{project}/locations/{location}/repositories/{id}/packages/{package}");
            // Like Google, tags and sizes come only in the full view.
            let full = call.param("view") == "FULL";
            let list = versions(r.format, p).into_iter().map(|v| {
                let mut body = json!({"name": format!("{base}/versions/{}", v.id),
                    "createTime": ago(v.days), "updateTime": ago(v.days)});
                if full {
                    let tags: Vec<Value> = v
                        .tags
                        .iter()
                        .map(|t| json!({"name": format!("{base}/tags/{t}"), "version": body["name"]}))
                        .collect();
                    body["relatedTags"] = json!(tags);
                    if v.size > 0 {
                        body["metadata"] = json!({"imageSizeBytes": v.size.to_string()});
                    }
                }
                body
            });
            page(call, "versions", list.collect(), 100)
        }
        _ => not_found("The requested URL was not found on this server."),
    }
}

/// A page of at most this many, however many were asked for, as Google may answer.
fn short_page(call: &Call, key: &str, items: Vec<Value>, size: usize) -> Response {
    let start: usize = call.param("pageToken").trim_start_matches("page-").parse().unwrap_or(0);
    let next = start + size;
    let total = items.len();
    let mut body = json!({});
    body[key] = items.into_iter().skip(start).take(size).collect::<Vec<_>>().into();
    if next < total {
        body["nextPageToken"] = json!(format!("page-{next}"));
    }
    ok(body)
}

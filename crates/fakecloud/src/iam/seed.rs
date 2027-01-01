//! An invented company, and a break-in three nights ago. `docs/tools/iam.md` tells the story.

use crate::{EMPTY, PROD, STAGING, projects};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime, Time};

pub const COMPANY: &str = "northwind.example";
pub const ORGANIZATION: &str = "480011223344";
pub const FOLDER: &str = "770100200300";
/// Neither its name nor its access can be read.
pub const UNREADABLE_FOLDER: &str = "770100200999";
/// The strange new Owner.
pub const INTRUDER: &str = "quiet.fox.8841@mailbox.example";
/// The key that got out, of `ci-deployer`.
pub const LEAKED_KEY: &str = "7c1f0e52b94d4a6f8e03d1c2a5b69788f0412d3e";
/// Several thousand roles given, and many service accounts.
pub const MANY: &str = "beacon-services-prod";

/// Has roles that were deleted, that are off, and one with thousands of permissions.
pub const DEV: &str = "northwind-dev-9913";

/// Below a folder that can't be read.
const PARTNER: &str = "harbour-booking-widget-integration-eu-w1";
const ADDRESS: &str = "203.0.113.77";

fn stamp(t: OffsetDateTime) -> String {
    t.replace_nanosecond(0).unwrap().format(&Rfc3339).unwrap()
}

/// What happened keeps its time, however often it is asked for.
pub(crate) fn started() -> OffsetDateTime {
    static AT: std::sync::OnceLock<OffsetDateTime> = std::sync::OnceLock::new();
    *AT.get_or_init(OffsetDateTime::now_utc)
}

pub fn ago(days: f64) -> String {
    stamp(started() - Duration::seconds_f64(days * 86_400.))
}

/// This time in the night, so many nights ago.
fn night(nights: i64, hour: u8, minute: u8) -> String {
    let day = started() - Duration::days(nights);
    stamp(day.replace_time(Time::from_hms(hour, minute, 0).unwrap()))
}

fn person(name: &str) -> String {
    format!("user:{name}@{COMPANY}")
}

fn email(name: &str, project: &str) -> String {
    format!("{name}@{project}.iam.gserviceaccount.com")
}

fn account(name: &str, project: &str) -> String {
    format!("serviceAccount:{}", email(name, project))
}

fn give(role: &str, members: &[String]) -> Value {
    json!({"role": role, "members": members})
}

fn until(role: &str, member: &str, title: &str, days: f64) -> Value {
    json!({"role": role, "members": [member], "condition": {
        "title": title, "description": "Agreed with the security team",
        "expression": format!("request.time < timestamp(\"{}\")", ago(-days)),
    }})
}

pub fn ancestry(project: &str) -> Vec<Value> {
    let level = |kind: &str, id: &str| json!({"resourceId": {"type": kind, "id": id}});
    let mut all = vec![level("project", project)];
    match project {
        PROD | STAGING | DEV => all.push(level("folder", FOLDER)),
        PARTNER => all.push(level("folder", UNREADABLE_FOLDER)),
        // Made by a person, outside of the company.
        EMPTY => return all,
        _ => {}
    }
    all.push(level("organization", ORGANIZATION));
    all
}

pub fn organization_access() -> Vec<Value> {
    vec![
        give("roles/resourcemanager.organizationAdmin", &[person("mara.lindqvist")]),
        give("roles/owner", &[format!("group:platform-admins@{COMPANY}")]),
        give("roles/browser", &[format!("domain:{COMPANY}")]),
        give("roles/iam.securityReviewer", &[format!("group:security@{COMPANY}")]),
    ]
}

pub fn folder_access() -> Vec<Value> {
    vec![
        give("roles/viewer", &[format!("group:product-engineers@{COMPANY}")]),
        give("roles/logging.viewer", &[person("tomas.okafor")]),
        give(
            &format!("organizations/{ORGANIZATION}/roles/releaseManager"),
            &[person("ines.varga")],
        ),
    ]
}

pub fn project_access(project: &str) -> Vec<Value> {
    let agent = |of: &str| {
        let number = projects::number(project);
        format!("serviceAccount:service-{number}@{of}.iam.gserviceaccount.com")
    };
    match project {
        PROD => vec![
            give("roles/owner", &[person("mara.lindqvist"), format!("user:{INTRUDER}")]),
            give(
                "roles/editor",
                &[
                    account("ci-deployer", PROD),
                    "serviceAccount:100000-compute@developer.gserviceaccount.com".into(),
                ],
            ),
            give(
                "roles/storage.objectViewer",
                &["allUsers".into(), account("report-builder", PROD)],
            ),
            give(
                "roles/iam.serviceAccountTokenCreator",
                &[account("backup-sync", PROD)],
            ),
            give("roles/iam.serviceAccountUser", &[person("jonas.petit")]),
            give(
                "roles/spanner.databaseUser",
                &[account("web-frontend", PROD), person("priya.nand")],
            ),
            until(
                "roles/spanner.databaseReader",
                "user:dev@harbour-partners.example",
                "Partner access until the audit is done",
                20.,
            ),
            until(
                "roles/viewer",
                &person("lena.roth"),
                "Holiday cover",
                -12.,
            ),
            json!({"role": "roles/storage.objectAdmin", "members": [person("priya.nand")], "condition": {
                "title": "Only the exports bucket",
                "expression": "resource.name.startsWith(\"projects/_/buckets/northwind-exports/\")",
            }}),
            give(
                &format!("projects/{PROD}/roles/deployHelper"),
                &["group:contractors@harbour-partners.example".into()],
            ),
            give(
                "roles/secretmanager.secretAccessor",
                &[
                    account("etl-runner", "atlas-services-prod"),
                    format!("deleted:user:oskar.brandt@{COMPANY}?uid=118822334455667788990"),
                ],
            ),
            give(
                "roles/run.developer",
                &["principalSet://iam.googleapis.com/projects/100000/locations/global/workloadIdentityPools/build-pool/attribute.repository/northwind/shop".into()],
            ),
            give("roles/compute.serviceAgent", &[agent("compute-system")]),
            give("roles/spanner.serviceAgent", &[agent("gcp-sa-spanner")]),
        ],
        STAGING => vec![
            give("roles/owner", &[person("mara.lindqvist")]),
            give("roles/editor", &[person("jonas.petit"), account("ci-deployer", PROD)]),
            // A kind that Google may add one day.
            give("roles/viewer", &["futureKind:robots/7".into()]),
            // From a project that can be opened, but that is not the company's.
            give("roles/browser", &[account("importer", EMPTY)]),
        ],
        // Everything that can be the matter with a role that people made.
        DEV => {
            let role = |name: &str| format!("projects/{DEV}/roles/{name}");
            vec![
                give("roles/owner", &[format!("group:northwind-leads@{COMPANY}")]),
                give("roles/run.developer", &[account("app", project)]),
                give(&role("oldDeploys"), &[person("sven.aldana")]),
                give(&role("nightShift"), &[person("sven.aldana")]),
                give(&role("longGone"), &[person("sven.aldana")]),
                give(&role("emptyBox"), &[person("sven.aldana")]),
                give(&role("wholeWorkshop"), &[person("sven.aldana")]),
            ]
        }
        EMPTY => vec![give("roles/owner", &[person("mara.lindqvist")])],
        MANY => {
            let kinds = ["roles/viewer", "roles/logging.viewer", "roles/spanner.databaseUser", "roles/run.developer"];
            let each = |role: &&str| {
                let people = (0..1250).map(|i| person(&format!("colleague.{i:04}")));
                give(role, &people.collect::<Vec<_>>())
            };
            kinds.iter().map(each).collect()
        }
        _ => {
            let team = project.split('-').next().unwrap_or_default();
            vec![
                give("roles/owner", &[format!("group:{team}-leads@{COMPANY}")]),
                give("roles/run.developer", &[account("app", project)]),
            ]
        }
    }
}

/// Who can act as this service account.
pub fn account_access(email: &str) -> Vec<Value> {
    match email.split('@').next().unwrap_or_default() {
        "ci-deployer" => vec![
            give(
                "roles/iam.serviceAccountUser",
                &[format!("group:release-team@{COMPANY}")],
            ),
            give(
                "roles/iam.workloadIdentityUser",
                &["principalSet://iam.googleapis.com/projects/100000/locations/global/workloadIdentityPools/build-pool/attribute.repository/northwind/shop".into()],
            ),
        ],
        "backup-sync" => vec![give(
            "roles/iam.serviceAccountTokenCreator",
            &[format!("user:{INTRUDER}")],
        )],
        _ => vec![],
    }
}

struct Made {
    name: &'static str,
    shown: &'static str,
    about: &'static str,
    off: bool,
    /// Days since it was last used.
    used: Option<f64>,
}

const MADE: [Made; 7] = [
    Made {
        name: "link-signer",
        shown: "Link signer",
        about: "Signs links to files",
        off: false,
        used: Some(2.),
    },
    Made {
        name: "legacy-export",
        shown: "Legacy export",
        about: "",
        off: false,
        used: None,
    },
    Made {
        name: "web-frontend",
        shown: "Web shop",
        about: "Runs the shop",
        off: false,
        used: Some(0.2),
    },
    Made {
        name: "ci-deployer",
        shown: "CI deployer",
        about: "Builds and deploys from the pipeline",
        off: false,
        used: Some(0.9),
    },
    Made {
        name: "report-builder",
        shown: "Report builder",
        about: "Makes the weekly reports",
        off: false,
        used: Some(3.),
    },
    Made {
        name: "backup-sync",
        shown: "",
        about: "",
        off: false,
        used: Some(1.1),
    },
    Made {
        name: "old-importer",
        shown: "Old importer",
        about: "Replaced by the report builder",
        off: true,
        used: None,
    },
];

pub fn accounts(project: &str) -> Vec<Value> {
    let one = |email: String, shown: &str, about: &str, off: bool, i: usize| {
        let mut a = json!({
            "name": format!("projects/{project}/serviceAccounts/{email}"), "projectId": project,
            "uniqueId": format!("1000000000000000{i:05}"), "email": email, "etag": "MDEwMjE5MjA=",
            "displayName": shown, "description": about, "disabled": off,
        });
        // Google leaves out what is empty.
        a.as_object_mut()
            .unwrap()
            .retain(|_, v| *v != json!("") && *v != json!(false));
        a
    };
    match project {
        PROD => {
            let made = MADE.iter().enumerate();
            let mut all: Vec<_> = made
                .map(|(i, m)| one(email(m.name, PROD), m.shown, m.about, m.off, i))
                .collect();
            let compute = "100000-compute@developer.gserviceaccount.com".to_string();
            all.push(one(compute, "Compute Engine default service account", "", false, 90));
            all
        }
        EMPTY => vec![],
        MANY => (0..120)
            .map(|i| one(email(&format!("worker-{i:03}"), project), "Worker", "", false, i))
            .collect(),
        _ => vec![one(email("app", project), "App", "", false, 0)],
    }
}

struct Key {
    of: &'static str,
    id: &'static str,
    age: f64,
    /// Days until it ends.
    ends: Option<f64>,
    off: Option<&'static str>,
    used: Option<f64>,
}

const KEYS: [Key; 7] = [
    Key {
        of: "ci-deployer",
        id: LEAKED_KEY,
        age: 412.,
        ends: None,
        off: None,
        used: Some(0.9),
    },
    Key {
        of: "ci-deployer",
        id: "b20c94e1d7734f0f9a6c58e2210fd3ab47c6e901",
        age: 30.,
        ends: None,
        off: None,
        used: Some(1.2),
    },
    Key {
        of: "link-signer",
        id: "15ad7e90c3b84216b5f7e0d94c2a86131f70be44",
        age: 203.,
        ends: None,
        off: Some("SERVICE_ACCOUNT_KEY_DISABLE_REASON_USER_INITIATED"),
        used: Some(2.),
    },
    Key {
        of: "legacy-export",
        id: "e8830b6f51c74d2c8d19a7f4460b5c92d3e1f077",
        age: 803.,
        ends: None,
        off: None,
        used: None,
    },
    Key {
        of: "report-builder",
        id: "4f6d21c8a90e4b37951c3eaf07d8b264c5190ad2",
        age: 45.,
        ends: Some(45.),
        off: None,
        used: Some(3.),
    },
    Key {
        of: "backup-sync",
        id: "c97e5a03f12b4d68b0e4719d3c85f6a2e07b14d9",
        age: 3.,
        ends: None,
        off: None,
        used: Some(1.1),
    },
    Key {
        of: "old-importer",
        id: "2b91f4d60a5e4c83a7d218c0f36e97b5480adc16",
        age: 611.,
        ends: None,
        off: Some("SERVICE_ACCOUNT_KEY_DISABLE_REASON_USER_INITIATED"),
        used: None,
    },
];

fn key_name(k: &Key) -> String {
    let email = email(k.of, PROD);
    format!("projects/{PROD}/serviceAccounts/{email}/keys/{}", k.id)
}

fn keys_of<'a>(project: &str, email: &'a str) -> impl Iterator<Item = &'static Key> + use<'a> {
    let name = email.split('@').next().unwrap_or_default();
    let here = project == PROD;
    KEYS.iter().filter(move |k| here && k.of == name)
}

pub fn keys(project: &str, email: &str) -> Vec<Value> {
    let made = keys_of(project, email).map(|k| {
        let mut key = json!({
            "name": key_name(k), "keyAlgorithm": "KEY_ALG_RSA_2048",
            "keyOrigin": "GOOGLE_PROVIDED", "keyType": "USER_MANAGED",
            "validAfterTime": if k.of == "backup-sync" { night(3, 2, 22) } else { ago(k.age) },
            "validBeforeTime": k.ends.map_or("9999-12-31T23:59:59Z".to_string(), |d| ago(-d)),
        });
        if let Some(reason) = k.off {
            key["disabled"] = json!(true);
            key["disableReason"] = json!(reason);
        }
        if k.id == LEAKED_KEY {
            key["extendedStatus"] = json!([{
                "key": "SERVICE_ACCOUNT_KEY_EXTENDED_STATUS_KEY_EXPOSED",
                "value": "The key was found in a public code repository",
            }]);
        }
        key
    });
    made.collect()
}

/// Google makes these for itself, and changes them often.
pub fn googles_key(project: &str, email: &str) -> Value {
    json!({
        "name": format!("projects/{project}/serviceAccounts/{email}/keys/0d3a7755e1"),
        "keyAlgorithm": "KEY_ALG_RSA_2048", "keyOrigin": "GOOGLE_PROVIDED", "keyType": "SYSTEM_MANAGED",
        "validAfterTime": ago(5.), "validBeforeTime": ago(-11.),
    })
}

/// Google says nothing at all about keys that are off, and has no time for what it never saw used.
pub fn last_use(project: &str, keys: bool) -> Vec<Value> {
    if project != PROD {
        return vec![];
    }
    let one = |name: String, kind: &str, used: Option<f64>| {
        let mut activity = json!({});
        if let Some(days) = used {
            activity["lastAuthenticatedTime"] = json!(ago(days));
        }
        json!({
            "fullResourceName": format!("//iam.googleapis.com/{name}"), "activityType": kind,
            "observationPeriod": {"startTime": ago(420.), "endTime": ago(1.)}, "activity": activity,
        })
    };
    match keys {
        true => {
            let on = KEYS.iter().filter(|k| k.off.is_none());
            on.map(|k| one(key_name(k), "serviceAccountKeyLastAuthentication", k.used))
                .collect()
        }
        false => {
            let name = |m: &Made| format!("projects/{PROD}/serviceAccounts/{}", email(m.name, PROD));
            let all = MADE.iter();
            all.map(|m| one(name(m), "serviceAccountLastAuthentication", m.used))
                .collect()
        }
    }
}

/// The roles that Google has, or those of `projects/{id}` or `organizations/{id}`.
pub fn roles(owner: &str) -> Vec<Value> {
    let role = |name: String, title: &str, about: &str, permissions: &[&str]| {
        json!({
            "name": name, "title": title, "description": about, "stage": "GA",
            "includedPermissions": permissions, "etag": "AA==",
        })
    };
    if owner == format!("projects/{PROD}") {
        return vec![role(
            format!("{owner}/roles/deployHelper"),
            "Deploy helper",
            "For contractors who help with releases",
            &["iam.serviceAccounts.actAs", "run.services.get", "run.services.update"],
        )];
    }
    if owner == format!("projects/{DEV}") {
        let named = |id: &str, title: &str, about: &str, permissions: &[&str]| {
            role(format!("{owner}/roles/{id}"), title, about, permissions)
        };
        let mut deleted = named(
            "oldDeploys",
            "Old deploys",
            "Before there was a build",
            &["run.services.update"],
        );
        deleted["deleted"] = json!(true);
        let mut off = named(
            "nightShift",
            "Night shift",
            "Restarts at night",
            &["run.services.update"],
        );
        off["stage"] = json!("DISABLED");
        let (things, verbs) = (100, ["create", "delete", "get", "list", "update"]);
        let all: Vec<String> = ["compute", "run", "spanner", "storage", "bigquery", "logging"]
            .iter()
            .flat_map(|service| (0..things).map(move |i| format!("{service}.kind{i:02}")))
            .flat_map(|thing| verbs.iter().map(move |verb| format!("{thing}.{verb}")))
            .collect();
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        // `longGone` is written in the access list, and is nowhere any more.
        return vec![
            deleted,
            off,
            named("emptyBox", "Empty box", "", &[]),
            named("wholeWorkshop", "Whole workshop", "Everything, for trying out", &all),
        ];
    }
    if owner == format!("organizations/{ORGANIZATION}") {
        return vec![role(
            format!("{owner}/roles/releaseManager"),
            "Release manager",
            "Plans and follows releases",
            &["run.revisions.list", "run.services.get", "run.services.list"],
        )];
    }
    if !owner.is_empty() {
        return vec![];
    }
    const GOOGLES: [(&str, &str, &str, &[&str]); 21] = [
        (
            "owner",
            "Owner",
            "Full access to most Google Cloud resources.",
            &[
                "iam.serviceAccountKeys.create",
                "iam.serviceAccounts.actAs",
                "iam.serviceAccounts.getAccessToken",
                "resourcemanager.projects.delete",
                "resourcemanager.projects.setIamPolicy",
                "secretmanager.secrets.setIamPolicy",
                "secretmanager.versions.access",
                "secretmanager.versions.add",
                "secretmanager.versions.destroy",
                "storage.buckets.create",
                "storage.buckets.delete",
            ],
        ),
        (
            "editor",
            "Editor",
            "View, create, update, and delete most Google Cloud resources.",
            &[
                "compute.instances.create",
                "iam.serviceAccounts.actAs",
                "run.routes.invoke",
                "run.routes.invoke",
                "run.services.update",
                "secretmanager.versions.add",
                "secretmanager.versions.destroy",
                "spanner.databases.write",
                "storage.buckets.create",
                "storage.buckets.delete",
            ],
        ),
        (
            "viewer",
            "Viewer",
            "View most Google Cloud resources.",
            &["compute.instances.list", "run.services.get", "spanner.databases.select"],
        ),
        (
            "browser",
            "Browser",
            "Access to browse Google Cloud resources.",
            &[
                "resourcemanager.folders.get",
                "resourcemanager.projects.get",
                "resourcemanager.projects.list",
            ],
        ),
        (
            "iam.serviceAccountTokenCreator",
            "Service Account Token Creator",
            "Impersonate service accounts (create OAuth2 access tokens, sign blobs or JWTs, etc).",
            &[
                "iam.serviceAccounts.getAccessToken",
                "iam.serviceAccounts.getOpenIdToken",
                "iam.serviceAccounts.signBlob",
                "iam.serviceAccounts.signJwt",
            ],
        ),
        (
            "iam.serviceAccountUser",
            "Service Account User",
            "Run operations as the service account.",
            &[
                "iam.serviceAccounts.actAs",
                "iam.serviceAccounts.get",
                "iam.serviceAccounts.list",
            ],
        ),
        (
            "iam.workloadIdentityUser",
            "Workload Identity User",
            "Impersonate service accounts from federated workloads.",
            &[
                "iam.serviceAccounts.getAccessToken",
                "iam.serviceAccounts.getOpenIdToken",
            ],
        ),
        (
            "iam.securityReviewer",
            "Security Reviewer",
            "Access to review resource configuration.",
            &[
                "iam.roles.list",
                "iam.serviceAccounts.getIamPolicy",
                "resourcemanager.projects.getIamPolicy",
            ],
        ),
        (
            "resourcemanager.organizationAdmin",
            "Organization Administrator",
            "Access to manage IAM policies and view organization policies.",
            &[
                "resourcemanager.organizations.getIamPolicy",
                "resourcemanager.organizations.setIamPolicy",
            ],
        ),
        (
            "logging.viewer",
            "Logs Viewer",
            "Access to view logs.",
            &["logging.logEntries.list", "logging.logs.list"],
        ),
        (
            "storage.objectViewer",
            "Storage Object Viewer",
            "Grants access to view objects and their metadata.",
            &["storage.objects.get", "storage.objects.list"],
        ),
        (
            "storage.objectAdmin",
            "Storage Object Admin",
            "Grants full control of objects.",
            &[
                "storage.objects.create",
                "storage.objects.delete",
                "storage.objects.get",
                "storage.objects.list",
            ],
        ),
        (
            "spanner.databaseUser",
            "Cloud Spanner Database User",
            "Read from and write to a Spanner database.",
            &[
                "spanner.databases.read",
                "spanner.databases.select",
                "spanner.databases.write",
            ],
        ),
        (
            "spanner.databaseReader",
            "Cloud Spanner Database Reader",
            "Read from a Spanner database.",
            &["spanner.databases.read", "spanner.databases.select"],
        ),
        (
            "secretmanager.secretAccessor",
            "Secret Manager Secret Accessor",
            "Allows accessing the payload of secrets.",
            &["secretmanager.versions.access"],
        ),
        (
            "pubsub.publisher",
            "Pub/Sub Publisher",
            "Publish messages to a topic.",
            &["pubsub.topics.publish"],
        ),
        (
            "pubsub.subscriber",
            "Pub/Sub Subscriber",
            "Consume messages from subscriptions, and attach subscriptions to topics.",
            &["pubsub.subscriptions.consume", "pubsub.topics.attachSubscription"],
        ),
        (
            "run.invoker",
            "Cloud Run Invoker",
            "Can call a Cloud Run service.",
            &["run.routes.invoke"],
        ),
        (
            "run.developer",
            "Cloud Run Developer",
            "Read and write access to all Cloud Run resources.",
            &["run.services.get", "run.services.list", "run.services.update"],
        ),
        (
            "compute.serviceAgent",
            "Compute Engine Service Agent",
            "Gives Compute Engine its service account access.",
            &["compute.instances.create", "iam.serviceAccounts.actAs"],
        ),
        (
            "spanner.serviceAgent",
            "Cloud Spanner Service Agent",
            "Gives Cloud Spanner its service account access.",
            &["spanner.databases.read"],
        ),
    ];
    let all = GOOGLES.iter();
    all.map(|(name, title, about, may)| role(format!("roles/{name}"), title, about, may))
        .collect()
}

/// What an entry of the log is about.
struct Did<'a> {
    who: String,
    at: String,
    from: &'a str,
    program: &'a str,
    service: &'a str,
    method: &'a str,
    on: String,
}

impl Did<'_> {
    fn entry(self, log: &str, more: Value) -> Value {
        let kind = match (self.service, self.method) {
            ("iam.googleapis.com", m) if m.ends_with("Role") => "iam_role",
            ("iam.googleapis.com", _) => "service_account",
            _ => "project",
        };
        let mut payload = json!({
            "@type": "type.googleapis.com/google.cloud.audit.AuditLog", "status": {},
            "authenticationInfo": {"principalEmail": self.who},
            "requestMetadata": {"callerIp": self.from, "callerSuppliedUserAgent": self.program},
            "serviceName": self.service, "methodName": self.method, "resourceName": self.on,
        });
        for (k, v) in more.as_object().into_iter().flatten() {
            payload[k.as_str()] = v.clone();
        }
        json!({
            "insertId": format!("n{}", self.at.replace([':', '-'], "")),
            "logName": format!("{log}/logs/cloudaudit.googleapis.com%2Factivity"),
            "resource": {"type": kind, "labels": {}}, "severity": "NOTICE",
            "timestamp": self.at, "receiveTimestamp": self.at, "protoPayload": payload,
        })
    }
}

fn delta(changes: &[(&str, &str, String)]) -> Value {
    let all = changes
        .iter()
        .map(|(action, role, member)| json!({"action": action, "role": role, "member": member}));
    json!({"serviceData": {
        "@type": "type.googleapis.com/google.iam.v1.logging.AuditData",
        "policyDelta": {"bindingDeltas": all.collect::<Vec<_>>()},
    }})
}

/// The entries in the log of a project, a folder or the organisation.
pub fn log(place: &str) -> Vec<Value> {
    const LEVELS: &str = "cloudresourcemanager.googleapis.com";
    const IAM: &str = "iam.googleapis.com";
    const TOOL: &str = "google-cloud-sdk gcloud/551.0.0";
    const BROWSER: &str = "Mozilla/5.0 (Macintosh)";
    const OFFICE: &str = "198.51.100.24";
    let me = |name: &str| format!("{name}@{COMPANY}");
    let ci = email("ci-deployer", PROD);
    let of = |name: &str| format!("projects/{PROD}/serviceAccounts/{}", email(name, PROD));
    let leaked = json!({
        "principalEmail": ci,
        "serviceAccountKeyName": format!("//iam.googleapis.com/{}/keys/{LEAKED_KEY}", of("ci-deployer")),
    });
    let did = |who: String, at: String, from, service, method, on: String| Did {
        who,
        at,
        from,
        program: if from == ADDRESS { TOOL } else { BROWSER },
        service,
        method,
        on,
    };
    let project = format!("projects/{PROD}");
    if place == format!("organizations/{ORGANIZATION}") {
        let refused = did(
            ci.clone(),
            night(3, 2, 17),
            ADDRESS,
            LEVELS,
            "SetIamPolicy",
            place.into(),
        );
        return vec![refused.entry(
            place,
            json!({"authenticationInfo": leaked, "status": {
                "code": 7, "message": "The caller does not have permission",
            }}),
        )];
    }
    if place == format!("folders/{FOLDER}") {
        let given = did(
            me("mara.lindqvist"),
            ago(20.),
            OFFICE,
            LEVELS,
            "SetIamPolicy",
            place.into(),
        );
        let what = delta(&[("ADD", "roles/logging.viewer", person("tomas.okafor"))]);
        return vec![given.entry(place, what)];
    }
    if place != project {
        return vec![];
    }
    let fox = || INTRUDER.to_string();
    let mut owner = delta(&[("ADD", "roles/owner", format!("user:{INTRUDER}"))]);
    owner["authenticationInfo"] = leaked;
    let creates = |name: &str| format!("google.iam.admin.v1.{name}");
    let (new_account, new_key, key_off) = (
        creates("CreateServiceAccount"),
        creates("CreateServiceAccountKey"),
        creates("DisableServiceAccountKey"),
    );
    let (acts_as, new_role) = (creates("SetIAMPolicy"), creates("UpdateRole"));
    let mut all = vec![
        did(ci, night(3, 2, 14), ADDRESS, LEVELS, "SetIamPolicy", project.clone()).entry(place, owner),
        did(fox(), night(3, 2, 21), ADDRESS, IAM, &new_account, of("backup-sync")).entry(place, json!({})),
        did(fox(), night(3, 2, 22), ADDRESS, IAM, &new_key, of("backup-sync")).entry(place, json!({})),
        did(fox(), night(3, 2, 23), ADDRESS, LEVELS, "SetIamPolicy", project.clone()).entry(
            place,
            delta(&[(
                "ADD",
                "roles/iam.serviceAccountTokenCreator",
                account("backup-sync", PROD),
            )]),
        ),
        did(fox(), night(3, 2, 24), ADDRESS, IAM, &acts_as, of("backup-sync")).entry(
            place,
            delta(&[(
                "ADD",
                "roles/iam.serviceAccountTokenCreator",
                format!("user:{INTRUDER}"),
            )]),
        ),
        did(fox(), night(3, 2, 31), ADDRESS, LEVELS, "SetIamPolicy", project.clone()).entry(
            place,
            delta(&[("ADD", "roles/storage.objectViewer", "allUsers".into())]),
        ),
        did(me("mara.lindqvist"), ago(1.3), OFFICE, IAM, &key_off, of("link-signer")).entry(place, json!({})),
        // Nothing in it says what changed.
        did(
            me("jonas.petit"),
            ago(5.),
            OFFICE,
            LEVELS,
            "SetIamPolicy",
            project.clone(),
        )
        .entry(place, json!({})),
        did(
            me("mara.lindqvist"),
            ago(9.),
            OFFICE,
            LEVELS,
            "SetIamPolicy",
            project.clone(),
        )
        .entry(
            place,
            delta(&[
                (
                    "ADD",
                    "roles/spanner.databaseReader",
                    "user:dev@harbour-partners.example".into(),
                ),
                ("REMOVE", "roles/viewer", person("oskar.brandt")),
            ]),
        ),
        did(
            me("mara.lindqvist"),
            ago(12.),
            OFFICE,
            IAM,
            &new_role,
            format!("{project}/roles/deployHelper"),
        )
        .entry(place, json!({})),
        did(me("jonas.petit"), ago(29.9), OFFICE, IAM, &new_key, of("ci-deployer")).entry(place, json!({})),
        did(me("priya.nand"), ago(45.), OFFICE, IAM, &new_key, of("report-builder")).entry(place, json!({})),
    ];
    // Ordinary work, back to where the log ends. Written the way Google's own examples write it.
    // Never a whole number of days: the app searches in steps such as 300 days, and an entry on the
    // border of a step would be on either side of it by chance.
    all.extend((0..40).map(|i| {
        let (action, days) = (if i % 2 == 0 { "Add" } else { "Remove" }, 60.5 + 8. * f64::from(i));
        let who = person(["tomas.okafor", "ines.varga", "lena.roth"][i as usize / 2 % 3]);
        let change = delta(&[(action, "roles/run.developer", who)]);
        let by = me("mara.lindqvist");
        did(by, ago(days), OFFICE, LEVELS, "SetIamPolicy", project.clone()).entry(place, change)
    }));
    all
}

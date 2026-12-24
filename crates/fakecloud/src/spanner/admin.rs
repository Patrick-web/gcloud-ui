//! Instances, databases, schema changes, backups and long-running operations.

use super::store::Refusal;
use super::{Store, refuse, seed};
use crate::http::{Call, not_found, ok, page};
use crate::{PROD, STAGING};
use axum::http::Method;
use axum::response::Response;
use serde_json::{Value, json};
use std::time::Duration;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const META: &str = "type.googleapis.com/google.spanner.admin.database.v1.";

#[derive(Clone)]
struct Operation {
    name: String,
    kind: &'static str,
    metadata: Value,
    started: OffsetDateTime,
    lasts: Duration,
    cancelled: bool,
    error: Option<Value>,
}

impl Operation {
    fn progress(&self) -> i64 {
        let passed = (OffsetDateTime::now_utc() - self.started).as_seconds_f64();
        ((passed / self.lasts.as_secs_f64().max(0.001)) * 100.).clamp(0., 100.) as i64
    }

    fn done(&self) -> bool {
        self.cancelled || self.error.is_some() || self.progress() == 100
    }

    fn json(&self) -> Value {
        let mut m = self.metadata.clone();
        m["@type"] = json!(format!("{META}{}", self.kind));
        let mut progress = json!({"startTime": text(self.started)});
        if self.progress() > 0 {
            progress["progressPercent"] = json!(self.progress());
        }
        if self.done() {
            progress["endTime"] = json!(text(self.started + self.lasts));
        }
        if self.kind == "UpdateDatabaseDdlMetadata" {
            m["progress"] = json!([progress]);
            if self.done() && self.error.is_none() && !self.cancelled {
                m["commitTimestamps"] = json!([text(self.started + self.lasts)]);
            }
        } else {
            m["progress"] = progress;
        }
        let mut out = json!({"name": self.name, "metadata": m});
        if self.done() {
            out["done"] = json!(true);
            match &self.error {
                _ if self.cancelled => out["error"] = json!({"code": 1, "message": "The operation was cancelled."}),
                Some(e) => out["error"] = e.clone(),
                None => out["response"] = json!({}),
            }
        }
        out
    }
}

struct Backup {
    name: String,
    database: String,
    expires: OffsetDateTime,
    created: OffsetDateTime,
    size: u64,
    /// The operation that makes it.
    operation: Option<String>,
}

#[derive(Default)]
pub(crate) struct Admin {
    operations: Vec<Operation>,
    backups: Vec<Backup>,
    /// Instances whose first operations and backups were made up already.
    seeded: Vec<String>,
}

fn text(t: OffsetDateTime) -> String {
    t.replace_nanosecond(0)
        .unwrap_or(t)
        .format(&Rfc3339)
        .unwrap_or_default()
}

impl Admin {
    fn seed(&mut self, instance: &str) {
        if self.seeded.iter().any(|s| s == instance) {
            return;
        }
        self.seeded.push(instance.to_string());
        let Some(db) = databases(instance)
            .first()
            .map(|d| format!("{instance}/databases/{}", d.0))
        else {
            return;
        };
        let now = OffsetDateTime::now_utc();
        let hours = |h: i64| now - time::Duration::hours(h);
        let op = |id: &str, kind, metadata, started, minutes: u64, error| Operation {
            name: format!("{db}/operations/{id}"),
            kind,
            metadata,
            started,
            lasts: Duration::from_secs(minutes * 60),
            cancelled: false,
            error,
        };
        self.operations.push(op(
            "_auto_op_7f3a91",
            "UpdateDatabaseDdlMetadata",
            json!({"database": db, "statements": ["CREATE INDEX EventsByKind ON Events(Kind, OccurredAt DESC)"]}),
            now - time::Duration::minutes(24),
            61,
            None,
        ));
        self.operations.push(op(
            "_auto_op_20c4be",
            "UpdateDatabaseDdlMetadata",
            json!({"database": db, "statements": ["CREATE UNIQUE INDEX CustomersByName ON Customers(Name)"]}),
            hours(30),
            4,
            Some(
                json!({"code": 9, "message": "Found uniqueness violation on index CustomersByName, key: [Ada Silva]."}),
            ),
        ));
        for (id, age, keeps, size) in [
            ("nightly-2026-12-23", 9, 30, 41_884_901_376_u64),
            ("nightly-2026-12-22", 33, 30, 41_301_207_040),
            ("before-pricing-migration", 24 * 40, 366, 28_991_029_248),
            (
                "quarterly-archive-with-a-rather-long-name-for-the-auditors",
                24 * 80,
                366,
                19_327_352_832,
            ),
        ] {
            self.backups.push(Backup {
                name: format!("{instance}/backups/{id}"),
                database: db.clone(),
                created: hours(age),
                expires: hours(age) + time::Duration::days(keeps),
                size,
                operation: None,
            });
        }
        let name = format!("{instance}/backups/nightly-2026-12-23");
        let mut done = op(
            "_auto_op_5b1d00",
            "CreateBackupMetadata",
            json!({"name": name, "database": db}),
            hours(9),
            17,
            None,
        );
        done.name = format!("{name}/operations/_auto_op_5b1d00");
        self.operations.push(done);
    }

    fn busy(&self, operation: &Option<String>) -> bool {
        operation
            .as_ref()
            .is_some_and(|n| self.operations.iter().any(|o| &o.name == n && !o.done()))
    }

    fn start(&mut self, name: String, kind: &'static str, metadata: Value, lasts: Duration) -> Value {
        let op = Operation {
            name,
            kind,
            metadata,
            started: OffsetDateTime::now_utc(),
            lasts,
            cancelled: false,
            error: None,
        };
        let out = op.json();
        self.operations.push(op);
        out
    }
}

/// Id, state and whether it speaks PostgreSQL.
pub(crate) fn databases(instance: &str) -> Vec<(&'static str, &'static str, bool)> {
    let project = instance.split('/').nth(1).unwrap_or_default();
    match instance.rsplit('/').next().unwrap_or_default() {
        "commerce-main" => match project {
            PROD => vec![
                ("orders", "READY", false),
                ("warehouse", "READY_OPTIMIZING", false),
                ("legacy-billing", "READY", true),
                ("scratch", "READY", false),
            ],
            STAGING => vec![("orders", "READY", false), ("scratch", "READY", false)],
            _ => vec![("orders", "READY", false)],
        },
        "analytics-replica" | "team-tools" => vec![("web-events", "READY", false)],
        _ => vec![],
    }
}

fn instances(project: &str) -> Vec<Value> {
    let instance = |id: &str, name: &str, config: &str, units: i64, state: &str| {
        json!({
            "name": format!("projects/{project}/instances/{id}"), "displayName": name,
            "config": format!("projects/{project}/instanceConfigs/{config}"),
            "nodeCount": units / 1000, "processingUnits": units, "state": state
        })
    };
    let mut list = vec![instance(
        "commerce-main",
        "Commerce main",
        "nam-eur-asia1",
        3000,
        "READY",
    )];
    match project {
        PROD => {
            list.push(instance(
                "analytics-replica",
                "Analytics replica",
                "regional-europe-west1",
                1000,
                "READY",
            ));
            list.push(instance(
                "migration-target",
                "Migration target",
                "regional-us-central1",
                100,
                "CREATING",
            ));
        }
        _ => {
            let team = project.split('-').next().unwrap_or_default();
            let title = team.get(..1).unwrap_or_default().to_uppercase() + team.get(1..).unwrap_or_default();
            list.push(instance(
                "team-tools",
                &format!("{title} tools"),
                "regional-europe-north1",
                200,
                "READY",
            ));
        }
    }
    list
}

pub(crate) fn handle(store: &Store, call: &Call, project: &str, rest: &[&str]) -> Response {
    let get = call.method == Method::GET;
    let post = call.method == Method::POST;
    let instance = |i: &str| format!("projects/{project}/instances/{i}");
    let full = |rest: &[&str]| format!("projects/{project}/instances/{}", rest.join("/"));
    let mut admin = store.admin.lock().unwrap();
    if let Some(i) = rest.first() {
        admin.seed(&instance(i));
    }
    match rest {
        [] => page(call, "instances", instances(project), 50),
        [i, "databases"] if get => {
            let mut list: Vec<Value> = databases(&instance(i))
                .iter()
                .map(|d| database(&instance(i), d.0, d.1, d.2))
                .collect();
            for name in store
                .restored
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.starts_with(&instance(i)))
            {
                let id = name.rsplit('/').next().unwrap_or_default();
                list.push(database(&instance(i), id, "READY_OPTIMIZING", false));
            }
            page(call, "databases", list, 50)
        }
        [i, "databases:restore"] if post => {
            let body = call.json();
            let id = body["databaseId"].as_str().unwrap_or_default();
            let name = format!("{}/databases/{id}", instance(i));
            let backup = body["backup"].as_str().unwrap_or_default().to_string();
            let Some(from) = admin.backups.iter().find(|b| b.name == backup) else {
                return not_found(&format!("Backup not found: {backup}"));
            };
            let info = json!({"backup": backup, "createTime": text(from.created), "sourceDatabase": from.database});
            if store.database(&name).is_some() {
                return refuse(&Refusal {
                    code: 409,
                    status: "ALREADY_EXISTS",
                    message: format!("Database already exists: {name}"),
                });
            }
            store.restored.lock().unwrap().push(name.clone());
            ok(admin.start(
                format!("{name}/operations/_restore_{}", id.len()),
                "RestoreDatabaseMetadata",
                json!({"name": name, "sourceType": "BACKUP", "backupInfo": info}),
                Duration::from_secs(4),
            ))
        }
        [i, "databases", id] if get => {
            let found = databases(&instance(i)).into_iter().find(|d| d.0 == *id);
            match found {
                Some(d) => ok(database(&instance(i), d.0, d.1, d.2)),
                None if store.database(&full(rest)).is_some() => ok(database(&instance(i), id, "READY", false)),
                None => not_found(&format!("Database not found: {}", full(rest))),
            }
        }
        [i, "databases", id, "ddl"] => {
            let name = format!("{}/databases/{id}", instance(i));
            let Some(db) = store.database(&name) else {
                return not_found(&format!("Database not found: {name}"));
            };
            let mut db = db.lock().unwrap();
            if get {
                let mut out = json!({"statements": db.model.ddl});
                if let Some(p) = &db.protos {
                    out["protoDescriptors"] = json!(super::store::base64(p));
                }
                return ok(out);
            }
            let statements: Vec<String> = serde_json::from_value(call.json()["statements"].clone()).unwrap_or_default();
            for s in &statements {
                if let Err(message) = db.apply_ddl(s) {
                    db.write_information_schema().ok();
                    let refusal = Refusal {
                        code: 400,
                        status: "FAILED_PRECONDITION",
                        message,
                    };
                    return refuse(&refusal);
                }
            }
            db.write_information_schema().ok();
            let id = admin.operations.len();
            ok(admin.start(
                format!("{name}/operations/_ddl_{id}"),
                "UpdateDatabaseDdlMetadata",
                json!({"database": name, "statements": statements}),
                Duration::from_millis(400),
            ))
        }
        [i, "databaseOperations"] | [i, "backupOperations"] => {
            let backups = rest[1] == "backupOperations";
            let mine = instance(i) + "/";
            let mut list: Vec<&Operation> = admin
                .operations
                .iter()
                .filter(|o| o.name.starts_with(&mine) && o.name.contains("/backups/") == backups)
                .collect();
            list.sort_by_key(|o| std::cmp::Reverse(o.started));
            page(call, "operations", list.iter().map(|o| o.json()).collect(), 50)
        }
        [i, "backups"] if get => {
            let mine = instance(i) + "/";
            let list = admin.backups.iter().filter(|b| b.name.starts_with(&mine));
            let list: Vec<Value> = list.map(|b| backup(b, admin.busy(&b.operation))).collect();
            page(call, "backups", list, 50)
        }
        [i, "backups"] if post => {
            let (id, body) = (call.param("backupId").to_string(), call.json());
            let name = format!("{}/backups/{id}", instance(i));
            if admin.backups.iter().any(|b| b.name == name) {
                return refuse(&Refusal {
                    code: 409,
                    status: "ALREADY_EXISTS",
                    message: format!("Backup already exists: {name}"),
                });
            }
            let now = OffsetDateTime::now_utc();
            let expires =
                OffsetDateTime::parse(body["expireTime"].as_str().unwrap_or_default(), &Rfc3339).unwrap_or(now);
            if expires < now + time::Duration::hours(6) || expires > now + time::Duration::days(366) {
                return refuse(&Refusal::invalid(
                    "The expiration time must be between 6 hours and 366 days from the create time.",
                ));
            }
            let db = body["database"].as_str().unwrap_or_default().to_string();
            let operation = format!("{name}/operations/_backup_{}", id.len());
            admin.backups.push(Backup {
                name: name.clone(),
                database: db.clone(),
                expires,
                created: now,
                size: 0,
                operation: Some(operation.clone()),
            });
            ok(admin.start(
                operation,
                "CreateBackupMetadata",
                json!({"name": name, "database": db}),
                Duration::from_secs(4),
            ))
        }
        [_, "backups", _] if call.method == Method::DELETE => {
            let name = full(rest);
            let before = admin.backups.len();
            admin.backups.retain(|b| b.name != name);
            if admin.backups.len() == before {
                return not_found(&format!("Backup not found: {name}"));
            }
            ok(json!({}))
        }
        [.., "operations", id] => {
            let name = full(rest);
            let name = name.trim_end_matches(":cancel");
            let Some(op) = admin.operations.iter_mut().find(|o| o.name == name) else {
                return not_found(&format!("Operation not found: {id}"));
            };
            if post && id.ends_with(":cancel") {
                op.cancelled = !op.done() || op.cancelled;
                return ok(json!({}));
            }
            ok(op.json())
        }
        _ => not_found("Unknown Spanner method"),
    }
}

fn database(instance: &str, id: &str, state: &str, postgres: bool) -> Value {
    json!({
        "name": format!("{instance}/databases/{id}"), "state": state, "createTime": "2024-03-11T09:12:44.120000Z",
        "versionRetentionPeriod": "3d", "earliestVersionTime": seed::EARLIEST,
        "databaseDialect": if postgres { "POSTGRESQL" } else { "GOOGLE_STANDARD_SQL" },
        "enableDropProtection": id == "orders", "reconciling": false, "defaultLeader": "us-central1"
    })
}

fn backup(b: &Backup, making: bool) -> Value {
    let mut out = json!({
        "name": b.name, "database": b.database, "versionTime": text(b.created), "createTime": text(b.created),
        "expireTime": text(b.expires), "state": if making { "CREATING" } else { "READY" },
        "maxExpireTime": text(b.created + time::Duration::days(366)), "databaseDialect": "GOOGLE_STANDARD_SQL"
    });
    if !making {
        out["sizeBytes"] = json!(if b.size == 0 { 734_003_200 } else { b.size }.to_string());
    }
    out
}

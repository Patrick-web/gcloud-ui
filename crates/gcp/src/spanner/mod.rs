//! Cloud Spanner over REST.

pub(crate) mod parts;

use crate::transport::{Method, Request, Transport};
use async_trait::async_trait;
use base64::Engine as _;
use cloud_core::spanner::schema::{self, Rows as SchemaRows, Schema};
use cloud_core::spanner::value::Type;
use cloud_core::{CloudError, ErrorKind};
use futures::StreamExt as _;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

const HOST: &str = "spanner.googleapis.com";

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Instance {
    /// `projects/{project}/instances/{instance}`
    pub name: String,
    pub display_name: String,
    pub config: String,
    pub state: String,
    pub node_count: i64,
    pub processing_units: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Database {
    /// `{instance}/databases/{database}`
    pub name: String,
    pub state: String,
    pub create_time: String,
    pub version_retention_period: String,
    pub earliest_version_time: String,
    pub database_dialect: String,
    pub default_leader: String,
    pub enable_drop_protection: bool,
}

impl Database {
    pub fn is_postgres(&self) -> bool {
        self.database_dialect == "POSTGRESQL"
    }
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Backup {
    pub name: String,
    pub database: String,
    pub state: String,
    pub create_time: String,
    pub version_time: String,
    pub expire_time: String,
    pub max_expire_time: String,
    pub size_bytes: String,
    pub referencing_databases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ddl {
    pub statements: Vec<String>,
    /// A `FileDescriptorSet`, when the database has protobuf types.
    pub protos: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Schema,
    Backup,
    CopyBackup,
    Restore,
    Optimize,
    Other,
}

/// Long work on the server.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub name: String,
    pub kind: OperationKind,
    /// The database or backup it works on.
    pub target: String,
    /// The database it reads or changes.
    pub database: String,
    pub statements: Vec<String>,
    /// 0 to 100, when the server says so.
    pub progress: Option<i64>,
    pub started: Option<String>,
    pub ended: Option<String>,
    pub done: bool,
    pub cancelled: bool,
    pub error: Option<String>,
}

impl Operation {
    fn read(v: &Value) -> Self {
        let m = &v["metadata"];
        let kind = match m["@type"]
            .as_str()
            .unwrap_or_default()
            .rsplit('.')
            .next()
            .unwrap_or_default()
        {
            "UpdateDatabaseDdlMetadata" => OperationKind::Schema,
            "CreateBackupMetadata" => OperationKind::Backup,
            "CopyBackupMetadata" => OperationKind::CopyBackup,
            "RestoreDatabaseMetadata" => OperationKind::Restore,
            "OptimizeRestoredDatabaseMetadata" => OperationKind::Optimize,
            _ => OperationKind::Other,
        };
        // A schema change has one progress for each statement, and works through them in turn.
        let all: Vec<&Value> = match &m["progress"] {
            Value::Array(list) => list.iter().collect(),
            Value::Null => vec![],
            one => vec![one],
        };
        let count = m["statements"].as_array().map_or(all.len(), Vec::len).max(1) as i64;
        let sum: i64 = all.iter().map(|p| p["progressPercent"].as_i64().unwrap_or(0)).sum();
        let time = |p: Option<&&Value>, key: &str| p.and_then(|p| p[key].as_str()).map(str::to_string);
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        Self {
            name: text(&v["name"]),
            kind,
            target: match text(&m["database"]) {
                t if t.is_empty() || kind == OperationKind::Backup => text(&m["name"]),
                t => t,
            },
            database: match text(&m["database"]) {
                t if t.is_empty() => text(&m["name"]),
                t => t,
            },
            statements: m["statements"].as_array().into_iter().flatten().map(text).collect(),
            progress: (!all.is_empty()).then_some(sum / count),
            started: time(all.first(), "startTime"),
            ended: time(all.last(), "endTime"),
            done: v["done"] == true,
            cancelled: v["error"]["code"] == 1,
            error: v["error"]["message"].as_str().map(str::to_string),
        }
    }

    /// The server refuses to cancel the tidying after a restore.
    pub fn can_cancel(&self) -> bool {
        !self.done && self.kind != OperationKind::Optimize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Run,
    /// Only the plan. Nothing runs.
    Plan,
    /// Runs and measures.
    Profile,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Query {
    pub sql: String,
    pub params: Vec<(String, Type, Value)>,
    pub mode: Mode,
}

impl Query {
    pub fn new(sql: impl Into<String>) -> Self {
        Self {
            sql: sql.into(),
            ..Default::default()
        }
    }

    fn body(&self) -> Value {
        let mut b = json!({"sql": self.sql});
        if !self.params.is_empty() {
            let params: Map<String, Value> = self.params.iter().map(|(n, _, v)| (n.clone(), v.clone())).collect();
            let types: Map<String, Value> = self.params.iter().map(|(n, t, _)| (n.clone(), t.to_wire())).collect();
            b["params"] = params.into();
            b["paramTypes"] = types.into();
        }
        match self.mode {
            Mode::Run => {}
            Mode::Plan => b["queryMode"] = json!("PLAN"),
            Mode::Profile => b["queryMode"] = json!("PROFILE"),
        }
        b
    }
}

/// What arrives while a query runs.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Fields(Vec<(String, Type)>),
    Rows(Vec<Vec<Value>>),
}

/// An answer that is complete.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Answer {
    pub fields: Vec<(String, Type)>,
    pub rows: Vec<Vec<Value>>,
    /// Counts every row, also those that were not kept.
    pub total: usize,
    pub stats: Value,
}

impl Answer {
    /// Rows that a statement changed.
    pub fn changed(&self) -> Option<i64> {
        self.stats["rowCountExact"].as_str()?.parse().ok()
    }
}

/// An open read-write transaction.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Transaction {
    session: String,
    id: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Committed {
    pub at: String,
    pub mutations: Option<i64>,
}

#[async_trait]
pub trait SpannerApi: Send + Sync {
    async fn instances(&self, project: &str) -> Result<Vec<Instance>, CloudError>;
    async fn databases(&self, instance: &str) -> Result<Vec<Database>, CloudError>;
    async fn ddl(&self, database: &str) -> Result<Ddl, CloudError>;
    async fn schema(&self, database: &str) -> Result<Schema, CloudError>;

    /// Reads. Sends the parts while they arrive and returns the statistics at the end. It stops
    /// when nobody listens any more, and closing the call closes the request.
    async fn query(&self, database: &str, query: Query, out: mpsc::Sender<Part>) -> Result<Value, CloudError>;

    async fn begin(&self, database: &str) -> Result<Transaction, CloudError>;
    /// Runs a statement in a transaction. `number` has to grow with every statement. At most
    /// `keep` rows are kept.
    async fn run_in(&self, t: &Transaction, query: Query, number: u64, keep: usize) -> Result<Answer, CloudError>;
    async fn commit(&self, t: &Transaction) -> Result<Committed, CloudError>;
    async fn rollback(&self, t: &Transaction) -> Result<(), CloudError>;
    /// Runs one UPDATE or DELETE in pieces that are saved one by one. Returns the least number of
    /// rows it changed.
    async fn partitioned(&self, database: &str, query: Query) -> Result<i64, CloudError>;

    async fn change_schema(&self, database: &str, statements: Vec<String>) -> Result<Operation, CloudError>;
    async fn operation(&self, name: &str) -> Result<Operation, CloudError>;
    /// Of databases and backups, newest first.
    async fn operations(&self, instance: &str) -> Result<Vec<Operation>, CloudError>;
    async fn cancel_operation(&self, name: &str) -> Result<(), CloudError>;

    async fn backups(&self, instance: &str) -> Result<Vec<Backup>, CloudError>;
    async fn create_backup(&self, database: &str, id: &str, expires: &str) -> Result<Operation, CloudError>;
    async fn delete_backup(&self, name: &str) -> Result<(), CloudError>;
    async fn restore(&self, backup: &str, instance: &str, database: &str) -> Result<Operation, CloudError>;
}

/// Reads a whole answer, but keeps no more than `keep` rows.
pub async fn read_all(api: &dyn SpannerApi, database: &str, query: Query, keep: usize) -> Result<Answer, CloudError> {
    let (out, mut parts) = mpsc::channel(16);
    let mut answer = Answer::default();
    let collect = async {
        while let Some(part) = parts.recv().await {
            match part {
                Part::Fields(f) => answer.fields = f,
                Part::Rows(rows) => {
                    answer.total += rows.len();
                    let room = keep.saturating_sub(answer.rows.len());
                    answer.rows.extend(rows.into_iter().take(room));
                }
            }
        }
    };
    let (stats, ()) = tokio::join!(api.query(database, query, out), collect);
    answer.stats = stats?;
    Ok(answer)
}

pub struct RestSpanner {
    transport: Arc<Transport>,
    /// One session for each database, for reading. Spanner forgets it after an hour without use.
    sessions: Mutex<HashMap<String, String>>,
}

fn project_of(name: &str) -> &str {
    name.split('/').nth(1).unwrap_or_default()
}

fn instance_of(name: &str) -> &str {
    name.match_indices('/').nth(3).map_or(name, |(i, _)| &name[..i])
}

fn get(name: &str, rest: &str) -> Request {
    Request::get(HOST, format!("/v1/{name}{rest}")).project(project_of(name))
}

fn post(name: &str, rest: &str, body: Value) -> Request {
    Request::post(HOST, format!("/v1/{name}{rest}"), body).project(project_of(name))
}

fn is_lost_session(e: &CloudError) -> bool {
    e.kind == ErrorKind::NotFound && e.detail.contains("Session not found")
}

impl RestSpanner {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self {
            transport,
            sessions: Mutex::default(),
        }
    }

    async fn new_session(&self, database: &str) -> Result<String, CloudError> {
        // A second session that nobody uses does no harm.
        let request = post(database, "/sessions", json!({"session": {}})).repeatable();
        let v: Value = self.transport.json(&request).await?;
        let name = v["name"].as_str().unwrap_or_default().to_string();
        if name.is_empty() {
            return Err(CloudError::unexpected("The session has no name."));
        }
        Ok(name)
    }

    async fn reading_session(&self, database: &str) -> Result<String, CloudError> {
        let known = self.sessions.lock().unwrap().get(database).cloned();
        if let Some(s) = known {
            return Ok(s);
        }
        let s = self.new_session(database).await?;
        self.sessions.lock().unwrap().insert(database.to_string(), s.clone());
        Ok(s)
    }

    /// Sends a statement and hands over the parts. `out` returns false to stop.
    async fn stream(
        &self,
        session: &str,
        body: Value,
        mut out: impl FnMut(Part) -> futures::future::BoxFuture<'static, bool> + Send,
    ) -> Result<Value, CloudError> {
        // Repeating is safe: a read changes nothing, and Spanner knows a DML statement by its number.
        let request = post(session, ":executeStreamingSql", body).repeatable().no_timeout();
        let mut bytes = self.transport.stream(&request).await?;
        let mut objects = parts::Objects::default();
        let mut rows = parts::Rows::default();
        let mut stats = json!({});
        let mut named = false;
        while let Some(chunk) = bytes.next().await {
            for mut part in objects.feed(&chunk?) {
                if part["error"].is_object() {
                    let code = part["error"]["code"].as_u64().unwrap_or(500) as u16;
                    return Err(CloudError::from_response(code, None, &part.to_string()));
                }
                // Some proxies wrap every part.
                if part["result"].is_object() {
                    part = part["result"].take();
                }
                let ready = rows.add(&mut part);
                if !named && !part["metadata"].is_null() {
                    named = true;
                    if !out(Part::Fields(rows.fields.clone())).await {
                        return Ok(stats);
                    }
                }
                if !ready.is_empty() && !out(Part::Rows(ready)).await {
                    return Ok(stats);
                }
                if part["stats"].is_object() {
                    stats = part["stats"].take();
                }
            }
        }
        if !objects.is_whole() || !rows.is_whole() || !named {
            return Err(CloudError::new(ErrorKind::Offline, "The answer ended early."));
        }
        Ok(stats)
    }

    async fn collect(&self, session: &str, body: Value, keep: usize) -> Result<Answer, CloudError> {
        let held = Arc::new(Mutex::new(Answer::default()));
        let into = held.clone();
        let stats = self
            .stream(session, body, move |part| {
                let mut a = into.lock().unwrap();
                match part {
                    Part::Fields(f) => a.fields = f,
                    Part::Rows(rows) => {
                        a.total += rows.len();
                        let room = keep.saturating_sub(a.rows.len());
                        a.rows.extend(rows.into_iter().take(room));
                    }
                }
                Box::pin(async { true })
            })
            .await?;
        let mut a = std::mem::take(&mut *held.lock().unwrap());
        a.stats = stats;
        Ok(a)
    }

    async fn read(&self, database: &str, sql: &str) -> Result<Vec<Vec<Value>>, CloudError> {
        let session = self.reading_session(database).await?;
        match self.collect(&session, read_body(&Query::new(sql)), usize::MAX).await {
            Err(e) if is_lost_session(&e) => {
                self.forget(database, &session);
                let session = self.reading_session(database).await?;
                self.collect(&session, read_body(&Query::new(sql)), usize::MAX).await
            }
            other => other,
        }
        .map(|a| a.rows)
        .map_err(|e| e.for_project(project_of(database)))
    }

    fn forget(&self, database: &str, session: &str) {
        let mut all = self.sessions.lock().unwrap();
        if all.get(database).is_some_and(|s| s == session) {
            all.remove(database);
        }
    }

    async fn end_session(&self, session: &str) {
        let request = Request::new(Method::DELETE, HOST, format!("/v1/{session}")).repeatable();
        // Spanner removes it by itself when this fails.
        self.transport.send(&request).await.ok();
    }
}

fn read_body(q: &Query) -> Value {
    let mut b = q.body();
    b["transaction"] = json!({"singleUse": {"readOnly": {"strong": true, "returnReadTimestamp": true}}});
    b
}

#[async_trait]
impl SpannerApi for RestSpanner {
    async fn instances(&self, project: &str) -> Result<Vec<Instance>, CloudError> {
        let request = get(&format!("projects/{project}"), "/instances").query("pageSize", "100");
        self.transport.list(request, "instances").await
    }

    async fn databases(&self, instance: &str) -> Result<Vec<Database>, CloudError> {
        self.transport
            .list(get(instance, "/databases").query("pageSize", "100"), "databases")
            .await
    }

    async fn ddl(&self, database: &str) -> Result<Ddl, CloudError> {
        let v: Value = self.transport.json(&get(database, "/ddl")).await?;
        Ok(Ddl {
            statements: serde_json::from_value(v["statements"].clone()).unwrap_or_default(),
            protos: v["protoDescriptors"]
                .as_str()
                .and_then(|p| base64::engine::general_purpose::STANDARD.decode(p).ok()),
        })
    }

    async fn schema(&self, database: &str) -> Result<Schema, CloudError> {
        // One session for all six, before they start side by side.
        self.reading_session(database).await?;
        let (tables, columns, options, indexes, foreign_keys, checks) = tokio::try_join!(
            self.read(database, schema::TABLES),
            self.read(database, schema::COLUMNS),
            self.read(database, schema::OPTIONS),
            self.read(database, schema::INDEXES),
            self.read(database, schema::FOREIGN_KEYS),
            self.read(database, schema::CHECKS),
        )?;
        Ok(Schema::read(&SchemaRows {
            tables,
            columns,
            options,
            indexes,
            foreign_keys,
            checks,
        }))
    }

    async fn query(&self, database: &str, query: Query, out: mpsc::Sender<Part>) -> Result<Value, CloudError> {
        let body = read_body(&query);
        let mut second = false;
        loop {
            let session = self.reading_session(database).await?;
            let out = out.clone();
            let sent = self
                .stream(&session, body.clone(), move |part| {
                    let out = out.clone();
                    Box::pin(async move { out.send(part).await.is_ok() })
                })
                .await;
            match sent {
                // Refused before anything was sent, so starting again shows no row twice.
                Err(e) if is_lost_session(&e) && !second => {
                    self.forget(database, &session);
                    second = true;
                }
                other => return other,
            }
        }
    }

    async fn begin(&self, database: &str) -> Result<Transaction, CloudError> {
        let session = self.new_session(database).await?;
        let request = post(&session, ":beginTransaction", json!({"options": {"readWrite": {}}})).repeatable();
        let v: Value = self.transport.json(&request).await?;
        Ok(Transaction {
            session,
            id: v["id"].as_str().unwrap_or_default().to_string(),
        })
    }

    async fn run_in(&self, t: &Transaction, query: Query, number: u64, keep: usize) -> Result<Answer, CloudError> {
        let mut body = query.body();
        body["transaction"] = json!({"id": t.id});
        body["seqno"] = json!(number.to_string());
        self.collect(&t.session, body, keep).await.map_err(|e| {
            // The transaction went with its session.
            if is_lost_session(&e) {
                CloudError::new(ErrorKind::Aborted, e.detail)
            } else {
                e
            }
        })
    }

    async fn commit(&self, t: &Transaction) -> Result<Committed, CloudError> {
        let body = json!({"transactionId": t.id, "returnCommitStats": true});
        // Never repeated: after a lost answer nobody knows whether it was saved.
        let v: Value = self
            .transport
            .json(&post(&t.session, ":commit", body))
            .await
            .map_err(|e| {
                if is_lost_session(&e) {
                    CloudError::new(ErrorKind::Aborted, e.detail)
                } else {
                    e
                }
            })?;
        self.end_session(&t.session).await;
        Ok(Committed {
            at: v["commitTimestamp"].as_str().unwrap_or_default().to_string(),
            mutations: v["commitStats"]["mutationCount"].as_str().and_then(|n| n.parse().ok()),
        })
    }

    async fn rollback(&self, t: &Transaction) -> Result<(), CloudError> {
        let request = post(&t.session, ":rollback", json!({"transactionId": t.id})).repeatable();
        let result = self.transport.send(&request).await;
        self.end_session(&t.session).await;
        match result {
            // Already gone means that nothing was saved either.
            Err(e) if !matches!(e.kind, ErrorKind::NotFound | ErrorKind::Aborted) => Err(e),
            _ => Ok(()),
        }
    }

    async fn partitioned(&self, database: &str, query: Query) -> Result<i64, CloudError> {
        let session = self.new_session(database).await?;
        let begin = post(
            &session,
            ":beginTransaction",
            json!({"options": {"partitionedDml": {}}}),
        )
        .repeatable();
        let v: Value = self.transport.json(&begin).await?;
        let mut body = query.body();
        body["transaction"] = json!({"id": v["id"]});
        body["seqno"] = json!("1");
        // Not repeated after an unclear failure: the statement may have run in part.
        let run = post(&session, ":executeSql", body).no_timeout();
        let result: Result<Value, CloudError> = self.transport.json(&run).await;
        self.end_session(&session).await;
        let v = result?;
        v["stats"]["rowCountLowerBound"]
            .as_str()
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| CloudError::unexpected("The answer does not say how many rows were changed."))
    }

    async fn change_schema(&self, database: &str, statements: Vec<String>) -> Result<Operation, CloudError> {
        let request = Request::new(Method::PATCH, HOST, format!("/v1/{database}/ddl"))
            .project(project_of(database))
            .json(json!({"statements": statements}));
        self.transport.json(&request).await.map(|v| Operation::read(&v))
    }

    async fn operation(&self, name: &str) -> Result<Operation, CloudError> {
        self.transport.json(&get(name, "")).await.map(|v| Operation::read(&v))
    }

    async fn operations(&self, instance: &str) -> Result<Vec<Operation>, CloudError> {
        let list = |rest| {
            self.transport
                .list::<Value>(get(instance, rest).query("pageSize", "100"), "operations")
        };
        let (databases, backups) = tokio::try_join!(list("/databaseOperations"), list("/backupOperations"))?;
        let mut all: Vec<Operation> = databases.iter().chain(&backups).map(Operation::read).collect();
        all.sort_by(|a, b| b.started.cmp(&a.started));
        Ok(all)
    }

    async fn cancel_operation(&self, name: &str) -> Result<(), CloudError> {
        self.transport
            .send(&post(name, ":cancel", json!({})).repeatable())
            .await
            .map(|_| ())
    }

    async fn backups(&self, instance: &str) -> Result<Vec<Backup>, CloudError> {
        self.transport
            .list(get(instance, "/backups").query("pageSize", "100"), "backups")
            .await
    }

    async fn create_backup(&self, database: &str, id: &str, expires: &str) -> Result<Operation, CloudError> {
        let body = json!({"database": database, "expireTime": expires});
        let request = post(instance_of(database), "/backups", body).query("backupId", id);
        self.transport.json(&request).await.map(|v| Operation::read(&v))
    }

    async fn delete_backup(&self, name: &str) -> Result<(), CloudError> {
        let request = Request::new(Method::DELETE, HOST, format!("/v1/{name}")).project(project_of(name));
        self.transport.send(&request).await.map(|_| ())
    }

    async fn restore(&self, backup: &str, instance: &str, database: &str) -> Result<Operation, CloudError> {
        let request = post(
            instance,
            "/databases:restore",
            json!({"databaseId": database, "backup": backup}),
        );
        self.transport.json(&request).await.map(|v| Operation::read(&v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operation_on_several_statements_has_one_progress() {
        let op = Operation::read(&json!({"name": "o", "metadata": {
            "@type": "type.googleapis.com/google.spanner.admin.database.v1.UpdateDatabaseDdlMetadata",
            "database": "d", "statements": ["a", "b"],
            "progress": [{"progressPercent": 100, "startTime": "2026-01-01T00:00:00Z"}, {"progressPercent": 20}]
        }}));
        assert_eq!(
            (op.kind, op.progress, op.done),
            (OperationKind::Schema, Some(60), false)
        );
        assert!(op.can_cancel());
        assert_eq!(
            Operation::read(&json!({"name": "o"})).progress,
            None,
            "an unknown progress is not zero"
        );
    }

    #[test]
    fn names_are_taken_apart() {
        let db = "projects/p/instances/i/databases/d";
        assert_eq!((project_of(db), instance_of(db)), ("p", "projects/p/instances/i"));
        assert_eq!(instance_of("projects/p/instances/i"), "projects/p/instances/i");
    }
}

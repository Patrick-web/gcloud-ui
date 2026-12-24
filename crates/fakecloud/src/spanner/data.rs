//! Sessions, transactions and SQL.

use super::store::{Answer, Database, Refusal, open};
use super::{Store, functions, plan, refuse};
use crate::State;
use crate::faults::FaultKind;
use crate::http::{Call, not_found, ok};
use axum::body::Body;
use axum::http::Method;
use axum::response::Response;
use bytes::Bytes;
use cloud_core::spanner::sql::{Kind, classify, params};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Rows per part of a streamed answer.
const PART: usize = 200;

struct Transaction {
    connection: Connection,
    partitioned: bool,
    changes: usize,
}

type Transactions = HashMap<String, Arc<Mutex<Transaction>>>;

#[derive(Default)]
pub(crate) struct Sessions {
    next: AtomicU64,
    /// The transactions of each session, by id.
    open: Mutex<HashMap<String, Transactions>>,
}

impl Sessions {
    pub(crate) fn count(&self) -> usize {
        self.open.lock().unwrap().len()
    }

    pub(crate) fn transactions(&self) -> usize {
        self.open.lock().unwrap().values().map(HashMap::len).sum()
    }

    /// Spanner drops sessions that were idle for an hour.
    pub(crate) fn drop_all(&self) {
        self.open.lock().unwrap().clear();
    }
}

pub(crate) fn create_session(store: &Store, db: &str) -> Response {
    if store.database(db).is_none() {
        return not_found(&format!("Database not found: {db}"));
    }
    let id = format!("s-{}", store.data.next.fetch_add(1, Ordering::SeqCst));
    store.data.open.lock().unwrap().insert(id.clone(), HashMap::new());
    ok(json!({"name": format!("{db}/sessions/{id}"), "createTime": functions::now()}))
}

pub(crate) async fn handle(state: &Arc<State>, call: &Call, db: &str, last: &str) -> Response {
    let store = &state.spanner;
    let (session, method) = last.split_once(':').unwrap_or((last, ""));
    let lost = || not_found(&format!("Session not found: {db}/sessions/{session}"));
    if call.method == Method::DELETE {
        store.data.open.lock().unwrap().remove(session);
        return ok(json!({}));
    }
    if !store.data.open.lock().unwrap().contains_key(session) {
        return lost();
    }
    let Some(database) = store.database(db) else {
        return not_found(&format!("Database not found: {db}"));
    };
    let body = call.json();
    let transaction = |id: &str| {
        store
            .data
            .open
            .lock()
            .unwrap()
            .get(session)
            .and_then(|s| s.get(id).cloned())
    };
    match method {
        "beginTransaction" => {
            let options = &body["options"];
            let connection = match begin(&database) {
                Ok(c) => c,
                Err(e) => return refuse(&e),
            };
            let id = super::store::base64(format!("tx-{}", store.data.next.fetch_add(1, Ordering::SeqCst)).as_bytes());
            let t = Transaction {
                connection,
                partitioned: !options["partitionedDml"].is_null(),
                changes: 0,
            };
            if let Some(s) = store.data.open.lock().unwrap().get_mut(session) {
                s.insert(id.clone(), Arc::new(Mutex::new(t)));
            }
            let mut out = json!({"id": id});
            if options["readOnly"]["returnReadTimestamp"] == true {
                out["readTimestamp"] = json!(functions::now());
            }
            ok(out)
        }
        "commit" | "rollback" => {
            let id = body["transactionId"].as_str().unwrap_or_default();
            let taken = store
                .data
                .open
                .lock()
                .unwrap()
                .get_mut(session)
                .and_then(|s| s.remove(id));
            let Some(t) = taken else {
                return if method == "commit" {
                    refuse(&Refusal::aborted())
                } else {
                    ok(json!({}))
                };
            };
            let t = t.lock().unwrap();
            let sql = if method == "commit" { "COMMIT" } else { "ROLLBACK" };
            if t.connection.execute_batch(sql).is_err() {
                return refuse(&Refusal::aborted());
            }
            if method == "rollback" {
                return ok(json!({}));
            }
            ok(
                json!({"commitTimestamp": functions::now(), "commitStats": {"mutationCount": (t.changes * 3).to_string()}}),
            )
        }
        "executeSql" | "executeStreamingSql" => {
            let selector = &body["transaction"];
            let held = match selector["id"].as_str() {
                Some(id) => match transaction(id) {
                    Some(t) => Some(t),
                    None => return refuse(&Refusal::aborted()),
                },
                None => None,
            };
            let result = tokio::task::spawn_blocking(move || run(&database, held, &body)).await;
            match result.unwrap_or_else(|e| Err(Refusal::invalid(e.to_string()))) {
                Err(r) => refuse(&r),
                Ok(all) if method == "executeSql" => ok(whole(all)),
                Ok(all) => stream(all, call),
            }
        }
        _ => not_found("Unknown Spanner method"),
    }
}

fn begin(db: &Mutex<Database>) -> Result<Connection, Refusal> {
    let c = open(&db.lock().unwrap().path)?;
    c.execute_batch("BEGIN").map_err(|e| Refusal::invalid(e.to_string()))?;
    Ok(c)
}

struct Outcome {
    answer: Answer,
    stats: Option<Value>,
    undeclared: Vec<Value>,
}

fn run(db: &Mutex<Database>, held: Option<Arc<Mutex<Transaction>>>, body: &Value) -> Result<Outcome, Refusal> {
    let sql = body["sql"].as_str().unwrap_or_default();
    let mode = body["queryMode"].as_str().unwrap_or("NORMAL");
    let kind = classify(sql);
    let dml = matches!(kind, Kind::Dml { .. });
    if sql.trim().is_empty() {
        return Err(Refusal::invalid(
            "Invalid value for field \"sql\": the statement is empty.",
        ));
    }
    if matches!(kind, Kind::Ddl { .. }) {
        return Err(Refusal::invalid(
            "DDL statements are not supported here. Use UpdateDatabaseDdl.",
        ));
    }
    let snapshot = db.lock().unwrap().clone();
    if mode == "PLAN" {
        let given = &body["params"];
        let undeclared = params(sql)
            .into_iter()
            .filter(|p| given.get(p).is_none())
            .map(|p| json!({"name": p, "type": {"code": "STRING"}}));
        let answer = Answer {
            fields: vec![],
            rows: vec![],
            changed: None,
        };
        // Preparing finds mistakes without running anything.
        let c = open(&snapshot.path)?;
        let nulls: serde_json::Map<String, Value> = params(sql).into_iter().map(|p| (p, Value::Null)).collect();
        snapshot
            .run(
                &c,
                &format!("SELECT * FROM ({sql}) LIMIT 0"),
                &Value::Object(nulls),
                &json!({}),
            )
            .or_else(|e| {
                if dml {
                    Ok(Answer {
                        fields: vec![],
                        rows: vec![],
                        changed: None,
                    })
                } else {
                    Err(e)
                }
            })?;
        return Ok(Outcome {
            answer,
            stats: Some(plan::of(sql, &snapshot.model, None)),
            undeclared: undeclared.collect(),
        });
    }
    let started = std::time::Instant::now();
    let (answer, partitioned) = match held {
        Some(t) => {
            let mut t = t.lock().unwrap();
            if dml && body["seqno"].as_str().and_then(|s| s.parse::<u64>().ok()).is_none() {
                return Err(Refusal::invalid("DML statements must have a sequence number."));
            }
            let a = snapshot.run(&t.connection, sql, &body["params"], &body["paramTypes"])?;
            t.changes += a.changed.unwrap_or(0);
            if t.partitioned {
                // Partitioned DML needs no commit.
                t.connection
                    .execute_batch("COMMIT; BEGIN")
                    .map_err(|_| Refusal::aborted())?;
            }
            (a, t.partitioned)
        }
        None if dml => {
            return Err(Refusal::invalid(
                "DML statements can only be performed in a read-write or partitioned-dml transaction.",
            ));
        }
        None => (
            snapshot.run(&open(&snapshot.path)?, sql, &body["params"], &body["paramTypes"])?,
            false,
        ),
    };
    let mut stats = json!({});
    if let Some(n) = answer.changed {
        stats[if partitioned {
            "rowCountLowerBound"
        } else {
            "rowCountExact"
        }] = json!(n.to_string());
    }
    if mode == "PROFILE" {
        let profile = plan::of(sql, &snapshot.model, Some((answer.rows.len(), started.elapsed())));
        for (k, v) in profile.as_object().cloned().unwrap_or_default() {
            stats[k] = v;
        }
    }
    let stats = (answer.changed.is_some() || mode == "PROFILE").then_some(stats);
    Ok(Outcome {
        answer,
        stats,
        undeclared: vec![],
    })
}

fn metadata(o: &Outcome) -> Value {
    let fields: Vec<Value> = o
        .answer
        .fields
        .iter()
        .map(|(n, t)| json!({"name": n, "type": t.to_wire()}))
        .collect();
    let mut m = json!({"rowType": {"fields": fields}});
    if !o.undeclared.is_empty() {
        m["undeclaredParameters"] = json!({"fields": o.undeclared});
    }
    m
}

fn whole(o: Outcome) -> Value {
    let mut out = json!({"metadata": metadata(&o)});
    if !o.answer.rows.is_empty() {
        out["rows"] = json!(o.answer.rows);
    }
    if let Some(s) = o.stats {
        out["stats"] = s;
    }
    out
}

/// A JSON array of parts, with a long text split over two of them now and then, as Spanner does.
fn stream(o: Outcome, call: &Call) -> Response {
    let mut parts: Vec<Value> = vec![];
    let mut rest: Option<Value> = None;
    for chunk in o.answer.rows.chunks(PART) {
        let mut values: Vec<Value> = rest.take().into_iter().collect();
        values.extend(chunk.iter().flatten().cloned());
        let mut part = json!({});
        if let Some(Value::String(s)) = values.last().cloned()
            && let Some((i, _)) = s.char_indices().nth(s.chars().count() / 2).filter(|(i, _)| *i > 0)
        {
            *values.last_mut().expect("just seen") = json!(s[..i]);
            rest = Some(json!(s[i..]));
            part["chunkedValue"] = json!(true);
        }
        part["values"] = json!(values);
        part["resumeToken"] = json!(super::store::base64(parts.len().to_string().as_bytes()));
        parts.push(part);
    }
    if let Some(v) = rest {
        parts.push(json!({"values": [v]}));
    }
    if parts.is_empty() {
        parts.push(json!({}));
    }
    parts[0]["metadata"] = metadata(&o);
    if let Some(s) = o.stats {
        parts.last_mut().expect("never empty")["stats"] = s;
    }
    let cut = call.faults.contains(&FaultKind::Cut);
    let pause = call.faults.iter().find_map(|f| match f {
        FaultKind::Drip(ms) => Some(Duration::from_millis(*ms)),
        _ => None,
    });
    let last = parts.len() - 1;
    let pieces = futures::stream::unfold(
        (parts.into_iter().enumerate(), false),
        move |(mut parts, over)| async move {
            if over {
                return None;
            }
            let (i, part) = parts.next()?;
            if i > 0 {
                if cut {
                    // Long enough for the first part to leave.
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    return Some((Err(std::io::Error::other("cut")), (parts, true)));
                }
                if let Some(p) = pause {
                    tokio::time::sleep(p).await;
                }
            }
            let (before, after) = (if i == 0 { "[" } else { ",\r\n" }, if i == last { "]" } else { "" });
            Some((Ok(Bytes::from(format!("{before}{part}{after}"))), (parts, false)))
        },
    );
    Response::builder()
        .header("content-type", "application/json")
        .body(Body::from_stream(pieces))
        .expect("a valid response")
}

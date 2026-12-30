//! The Spanner REST API: instances, databases, sessions, SQL, backups and operations.

mod admin;
mod data;
mod functions;
mod information;
mod model;
mod plan;
mod rewrite;
mod seed;
pub use seed::descriptors;
mod store;

use crate::State;
use crate::http::{Call, decode, not_found};
use axum::http::Method;
use axum::response::Response;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use store::{Database, Refusal};

/// Everything Spanner remembers while the server runs.
pub(crate) struct Store {
    dir: tempfile::TempDir,
    /// Filled databases that are kept, so that a start doesn't write them again.
    seeds: std::path::PathBuf,
    databases: Mutex<HashMap<String, Arc<Mutex<Database>>>>,
    /// Databases that were created here, by restoring.
    restored: Mutex<Vec<String>>,
    data: data::Sessions,
    admin: Mutex<admin::Admin>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            dir: tempfile::Builder::new()
                .prefix("fakecloud-")
                .tempdir()
                .expect("a temporary folder"),
            seeds: std::env::temp_dir().join("gcloud-ui-fakecloud-seeds"),
            databases: Mutex::default(),
            restored: Mutex::default(),
            data: data::Sessions::default(),
            admin: Mutex::default(),
        }
    }
}

impl Store {
    pub(crate) fn with_seeds(seeds: std::path::PathBuf) -> Self {
        Self {
            seeds,
            ..Self::default()
        }
    }

    pub(crate) fn lose_sessions(&self) {
        self.data.drop_all();
    }

    pub(crate) fn open_transactions(&self) -> usize {
        self.data.transactions()
    }

    pub(crate) fn open_sessions(&self) -> usize {
        self.data.count()
    }

    /// The database behind a resource name. Its file is copied from the seed at the first use.
    fn database(&self, name: &str) -> Option<Arc<Mutex<Database>>> {
        let id = name.rsplit('/').next()?;
        let restored = self.restored.lock().unwrap().iter().any(|r| r == name);
        let instance = name.split("/databases/").next()?;
        if !restored && !admin::databases(instance).iter().any(|d| d.0 == id && !d.2) {
            return None;
        }
        let mut all = self.databases.lock().unwrap();
        if let Some(found) = all.get(name) {
            return Some(found.clone());
        }
        let path = self.dir.path().join(format!("{}.db", all.len()));
        let db = seed::copy(if restored { "orders" } else { id }, path, &self.seeds);
        let db = Arc::new(Mutex::new(db));
        all.insert(name.to_string(), db.clone());
        Some(db)
    }
}

pub(crate) async fn handle(state: &Arc<State>, call: &Call) -> Response {
    let parts: Vec<String> = call.parts.iter().map(|p| decode(p)).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let post = call.method == Method::POST;
    let ["v1", "projects", project, "instances", rest @ ..] = &parts[..] else {
        return not_found("Unknown Spanner method");
    };
    let instance = |i: &str| format!("projects/{project}/instances/{i}");
    match rest {
        [i, "databases", d, "sessions"] if post => {
            data::create_session(&state.spanner, &format!("{}/databases/{d}", instance(i)))
        }
        [i, "databases", d, "sessions", s] => {
            let db = format!("{}/databases/{d}", instance(i));
            data::handle(state, call, &db, s).await
        }
        rest => admin::handle(&state.spanner, call, project, rest),
    }
}

pub(crate) fn refuse(r: &Refusal) -> Response {
    crate::http::error(r.code, r.status, &r.message)
}

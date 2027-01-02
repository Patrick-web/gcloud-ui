//! A local server that imitates the Google Cloud APIs the app uses, with data that looks
//! like real work and faults that can be switched on per request.

mod bigquery;
mod faults;
mod http;
pub mod iam;
pub mod logging;
mod projects;
mod pubsub;
pub mod registry;
mod run;
mod scheduling;
mod secrets;
mod spanner;
mod storage;
pub use spanner::descriptors;
pub use storage::samples;

pub use faults::{Fault, FaultKind};

use faults::Faults;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Projects with a special behaviour. The rest hold ordinary data.
pub const PROD: &str = "northwind-prod-4481";
pub const STAGING: &str = "northwind-staging-2207";
pub const EMPTY: &str = "empty-sandbox";
pub const LOCKED: &str = "locked-analytics";
pub const DISABLED: &str = "fresh-start-731";
pub const SLOW: &str = "slow-archive-19";
/// A service here wrote a hundred thousand lines in the last hour.
pub const FLOOD: &str = "northwind-loadtest-7730";

pub(crate) struct State {
    pub faults: Faults,
    pub log: Mutex<Vec<String>>,
    /// Requests that ended because the client went away.
    pub abandoned: Mutex<Vec<String>>,
    pub spanner: spanner::Store,
    pub storage: storage::Shelf,
    pub written: logging::Written,
    pub scheduling: scheduling::Changes,
    pub secrets: secrets::Vault,
    pub pubsub: pubsub::Broker,
    pub bigquery: bigquery::Warehouse,
    /// When set, a request without it gets nothing at all.
    pub secret: Option<String>,
}

/// A running server. It stops when dropped.
pub struct FakeCloud {
    addr: SocketAddr,
    state: Arc<State>,
    _runtime: tokio::runtime::Runtime,
}

impl FakeCloud {
    /// Sends a task as somebody else would: by the time it is asked for, it is gone.
    /// A topic, where it is not there yet, and a pull subscription of it. For names that the
    /// made-up project does not have.
    pub fn add_pull_subscription(&self, project: &str, topic: &str, subscription: &str) {
        self.state.pubsub.add_pull_subscription(project, topic, subscription);
    }

    /// So many more messages wait in a subscription.
    pub fn hold_messages(&self, project: &str, subscription: &str, count: usize) {
        self.state.pubsub.hold_messages(project, subscription, count);
    }

    /// Query jobs started from now on stay running until [`FakeCloud::finish_jobs`].
    pub fn hold_jobs(&self) {
        self.state.bigquery.hold();
    }

    pub fn finish_jobs(&self) {
        self.state.bigquery.finish();
    }

    /// The body of every request to start a job, dry runs included.
    pub fn jobs_sent(&self) -> Vec<serde_json::Value> {
        self.state.bigquery.sent()
    }

    pub fn send_task(&self, name: &str) {
        self.state.scheduling.send_task(name);
    }

    /// Starts on a free port.
    pub fn start() -> Self {
        Self::start_on(0)
    }

    pub fn start_on(port: u16) -> Self {
        Self::launch(port, None, spanner::Store::default())
    }

    /// What the app starts for its sample data. Only who knows the secret, which comes back with it,
    /// is answered, and the files it keeps stay in `seeds`, a folder of this user alone.
    pub fn start_private(seeds: PathBuf) -> (Self, String) {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).expect("random numbers of the system");
        let secret: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let cloud = Self::launch(0, Some(secret.clone()), spanner::Store::with_seeds(seeds));
        (cloud, secret)
    }

    fn launch(port: u16, secret: Option<String>, spanner: spanner::Store) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("fakecloud")
            .enable_all()
            .build()
            .expect("start the fakecloud runtime");
        let state = Arc::new(State {
            faults: Faults::default(),
            log: Mutex::default(),
            abandoned: Mutex::default(),
            spanner,
            secret,
            storage: storage::Shelf::default(),
            written: logging::Written::default(),
            scheduling: scheduling::Changes::default(),
            secrets: secrets::Vault::default(),
            pubsub: pubsub::Broker::default(),
            bigquery: bigquery::Warehouse::default(),
        });
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind(("127.0.0.1", port)))
            .expect("bind fakecloud to a local port");
        let addr = listener.local_addr().expect("local address");
        let app = http::router(state.clone());
        runtime.spawn(async move { axum::serve(listener, app).await });
        Self {
            addr,
            state,
            _runtime: runtime,
        }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Makes matching requests misbehave. See [`Fault`].
    pub fn fault(&self, fault: Fault) {
        self.state.faults.add(fault);
    }

    /// A service of the project writes a line to its log, now.
    pub fn write_log(&self, project: &str, severity: &str, service: &str, message: &str) {
        self.state.written.write(project, severity, service, message);
    }

    /// Every open stream of new lines of the project says that so many were left out.
    pub fn leave_out(&self, project: &str, lines: u64) {
        self.state.written.leave_out(project, lines);
    }

    /// The filter of the newest request for lines of a log.
    pub fn asked_filter(&self) -> Option<String> {
        self.state.written.asked.lock().unwrap().last().cloned()
    }

    /// The filter of every request for lines so far.
    pub fn asked_filters(&self) -> Vec<String> {
        self.state.written.asked.lock().unwrap().clone()
    }

    pub fn clear_faults(&self) {
        self.state.faults.clear();
    }

    /// Every request so far, as `GET spanner.googleapis.com/v1/... `.
    pub fn requests(&self) -> Vec<String> {
        self.state.log.lock().unwrap().clone()
    }

    pub fn count(&self, part: &str) -> usize {
        self.requests().iter().filter(|r| r.contains(part)).count()
    }

    /// Read-write transactions that nobody ended yet.
    pub fn open_transactions(&self) -> usize {
        self.state.spanner.open_transactions()
    }

    pub fn open_sessions(&self) -> usize {
        self.state.spanner.open_sessions()
    }

    pub fn abandoned(&self) -> Vec<String> {
        self.state.abandoned.lock().unwrap().clone()
    }

    /// The live files of a bucket.
    pub fn names(&self, bucket: &str, prefix: &str) -> Vec<String> {
        self.state.storage.names(bucket, prefix)
    }

    pub fn content(&self, bucket: &str, name: &str) -> Option<Vec<u8>> {
        self.state.storage.content(bucket, name)
    }

    /// The fields of a live file.
    pub fn about(&self, bucket: &str, name: &str) -> Option<serde_json::Value> {
        self.state.storage.about(bucket, name)
    }

    pub fn bucket(&self, bucket: &str) -> serde_json::Value {
        self.state.storage.bucket(bucket)
    }

    /// Writes a file behind the back of the app, as a colleague would.
    pub fn put(&self, bucket: &str, name: &str, kind: &str, bytes: impl Into<Vec<u8>>) {
        self.state.storage.put(bucket, name, kind, bytes.into());
    }

    /// Changes a bucket behind the back of the app.
    pub fn change_bucket(&self, bucket: &str, changes: serde_json::Value) {
        self.state.storage.change_bucket(bucket, &changes);
    }

    /// Uploads that nobody finished or gave up.
    pub fn open_uploads(&self) -> usize {
        self.state.storage.sessions()
    }
}

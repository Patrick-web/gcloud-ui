//! Google Cloud over REST. One trait per service, one shared transport.

mod auth;
pub mod bigquery;
pub mod iam;
mod locations;
pub mod logging;
mod projects;
pub mod pubsub;
pub mod registry;
pub mod run;
mod runtime;
pub mod scheduler;
pub mod secrets;
pub mod spanner;
pub mod storage;
pub mod tasks;
mod transport;

pub use auth::{Account, FixedToken, Gcloud, GivenToken, Token, TokenSource, find_gcloud};
pub use bigquery::{BigQueryApi, JobFilter, JobId, JobPage, RestBigQuery, Results, RowPage, TablePage};
pub use iam::{IamApi, RestIam};
pub use logging::{LoggingApi, RestLogging};
pub use projects::{ProjectsApi, RestProjects};
pub use pubsub::{Peek, PubSubApi, Replay, RestPubSub};
pub use registry::{Missed, RegistryApi, Repositories, RestRegistry};
pub use run::{Measure, MetricsApi, RestRun, RunApi, RunJobs, Services};
pub use runtime::{Call, Runtime, pause};
pub use scheduler::{Jobs, RestScheduler, SchedulerApi};
pub use secrets::{RestSecrets, SecretsApi};
pub use spanner::{RestSpanner, SpannerApi};
pub use storage::{RestStorage, StorageApi};
pub use tasks::{Queues, RestTasks, TasksApi};
/// The channel that streamed answers arrive in.
pub use tokio::sync::mpsc;
pub use transport::{Endpoint, EndpointError, Method, Request, Transport};

use std::sync::Arc;

/// Every service, sharing one login and one connection pool.
#[derive(Clone)]
pub struct Cloud {
    pub runtime: Runtime,
    pub auth: Arc<dyn TokenSource>,
    pub projects: Arc<dyn ProjectsApi>,
    pub spanner: Arc<dyn SpannerApi>,
    pub storage: Arc<dyn StorageApi>,
    pub iam: Arc<dyn IamApi>,
    pub logging: Arc<dyn LoggingApi>,
    pub registry: Arc<dyn RegistryApi>,
    pub scheduler: Arc<dyn SchedulerApi>,
    pub tasks: Arc<dyn TasksApi>,
    pub secrets: Arc<dyn SecretsApi>,
    pub run: Arc<dyn RunApi>,
    pub metrics: Arc<dyn MetricsApi>,
    pub pubsub: Arc<dyn PubSubApi>,
    pub bigquery: Arc<dyn BigQueryApi>,
}

impl Cloud {
    pub fn new(endpoint: Endpoint, auth: Arc<dyn TokenSource>) -> Self {
        let runtime = Runtime::new();
        let transport = Arc::new(Transport::new(endpoint, auth.clone()));
        let run = Arc::new(RestRun::new(transport.clone()));
        Self {
            runtime,
            auth,
            run: run.clone(),
            metrics: run,
            projects: Arc::new(RestProjects::new(transport.clone())),
            spanner: Arc::new(RestSpanner::new(transport.clone())),
            storage: Arc::new(RestStorage::new(transport.clone())),
            iam: Arc::new(RestIam::new(transport.clone())),
            pubsub: Arc::new(RestPubSub::new(transport.clone())),
            bigquery: Arc::new(RestBigQuery::new(transport.clone())),
            logging: Arc::new(RestLogging::new(transport.clone())),
            registry: Arc::new(RestRegistry::new(transport.clone())),
            scheduler: Arc::new(RestScheduler::new(transport.clone())),
            secrets: Arc::new(RestSecrets::new(transport.clone())),
            tasks: Arc::new(RestTasks::new(transport)),
        }
    }
}

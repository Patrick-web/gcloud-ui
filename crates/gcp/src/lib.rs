//! Google Cloud over REST. One trait per service, one shared transport.

mod auth;
pub mod iam;
pub mod logging;
mod projects;
pub mod registry;
mod runtime;
pub mod spanner;
pub mod storage;
mod transport;

pub use auth::{Account, FixedToken, Gcloud, Token, TokenSource, find_gcloud};
pub use iam::{IamApi, RestIam};
pub use logging::{LoggingApi, RestLogging};
pub use projects::{ProjectsApi, RestProjects};
pub use registry::{Missed, RegistryApi, Repositories, RestRegistry};
pub use runtime::{Call, Runtime, pause};
pub use spanner::{RestSpanner, SpannerApi};
pub use storage::{RestStorage, StorageApi};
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
}

impl Cloud {
    pub fn new(endpoint: Endpoint, auth: Arc<dyn TokenSource>) -> Self {
        let runtime = Runtime::new();
        let transport = Arc::new(Transport::new(endpoint, auth.clone()));
        Self {
            runtime,
            auth,
            projects: Arc::new(RestProjects::new(transport.clone())),
            spanner: Arc::new(RestSpanner::new(transport.clone())),
            storage: Arc::new(RestStorage::new(transport.clone())),
            iam: Arc::new(RestIam::new(transport.clone())),
            logging: Arc::new(RestLogging::new(transport.clone())),
            registry: Arc::new(RestRegistry::new(transport)),
        }
    }
}

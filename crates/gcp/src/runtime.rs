//! The Tokio runtime that network work runs on. See docs/decisions/0001-async.md.

use cloud_core::CloudError;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

#[derive(Clone)]
pub struct Runtime(Arc<Inner>);

struct Inner(Option<tokio::runtime::Runtime>);

impl Drop for Inner {
    fn drop(&mut self) {
        // Dropping a runtime blocks, which is not allowed inside another runtime.
        if let Some(rt) = self.0.take() {
            rt.shutdown_background();
        }
    }
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

impl Runtime {
    pub fn new() -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("gcloud-ui-net")
            .enable_all()
            .build()
            .expect("start the network runtime");
        Self(Arc::new(Inner(Some(rt))))
    }

    /// Starts the work now. Dropping the returned call stops it and closes its connection.
    pub fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = Result<T, CloudError>> + Send + 'static,
    ) -> Call<T> {
        Call(self.0.0.as_ref().expect("the runtime is running").spawn(work))
    }

    /// Runs the work to its end even when nobody waits for it, for example a rollback.
    pub fn run_detached(&self, work: impl Future<Output = ()> + Send + 'static) {
        self.0.0.as_ref().expect("the runtime is running").spawn(work);
    }

    pub fn block_on<T>(&self, work: impl Future<Output = T>) -> T {
        self.0.0.as_ref().expect("the runtime is running").block_on(work)
    }
}

/// Work in progress. Any executor can await it.
pub struct Call<T>(tokio::task::JoinHandle<Result<T, CloudError>>);

impl<T> Future for Call<T> {
    type Output = Result<T, CloudError>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0).poll(cx).map(|joined| {
            joined.unwrap_or_else(|e| Err(CloudError::unexpected(format!("The request stopped early: {e}"))))
        })
    }
}

impl<T> Drop for Call<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Waits without holding a thread. For work that runs on the runtime and must keep to a limit.
pub async fn pause(time: std::time::Duration) {
    tokio::time::sleep(time).await;
}

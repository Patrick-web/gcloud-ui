# 1. Network work runs on Tokio, the interface awaits it

**Decision.** `gcp` owns one Tokio runtime with two worker threads. `Runtime::run(future)` spawns the future there and returns a handle that any executor can await. GPUI's foreground executor awaits that handle inside `cx.spawn`. Dropping the handle aborts the Tokio task, which closes the connection.

**Why.** `reqwest` needs Tokio's reactor. GPUI has its own executor and does not provide one. A Tokio `JoinHandle` does not care which executor polls it, so this needs no bridge crate and no blocking call. Tying cancellation to drop means a view that replaces its task has cancelled the old request, with nothing to remember.

**Rejected.** A blocking client on GPUI's background threads: a blocked read cannot be cancelled, and slow requests would use up the pool. GPUI's own HTTP client: no streaming upload progress and thin control over retries.

**Cost of changing.** Every service implementation. High.

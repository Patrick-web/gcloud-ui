# 3. Crate names, and how a tool plugs in

**Crate names.** The folder `crates/core` holds the package `cloud-core`, because a package called `core` hides Rust's own `core` inside macros. `crates/gcp` is `cloud-gcp`. `crates/fakecloud` and `crates/app` (binary `gcloud-ui`) keep their names.

**Tests.** `app` and `gcp` use `fakecloud` as a development dependency only. The shipped app does not contain it.

**A tool is one module** under `crates/app/src/tools/` that exposes a `ToolInfo`: id, name, icon and a function that opens it for a project. The shell knows the list and nothing else about a tool. Each project and tool pair gets its own view, created on first use and kept, so state survives switching.

**State machines are plain Rust.** `state.rs` in each tool takes events and returns the requests to make. Each answer carries the ticket of the request it belongs to, and a state ignores answers whose ticket is no longer current. That is how a slow old answer cannot replace a newer one.

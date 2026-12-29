//! One value being loaded into a view: its state, its newest request and its age.

use crate::clock;
use crate::state::AppState;
use cloud_core::{CloudError, Remote, Tickets};
use gpui_kit::{Context, Task};
use std::future::Future;
use time::OffsetDateTime;

pub struct Load<T> {
    pub value: Remote<T>,
    tickets: Tickets,
    task: Option<Task<()>>,
    /// When the value arrived.
    pub at: OffsetDateTime,
}

impl<T> Default for Load<T> {
    fn default() -> Self {
        Self {
            value: Remote::Idle,
            tickets: Tickets::default(),
            task: None,
            at: clock::now(),
        }
    }
}

impl<T> Load<T> {
    /// Something that was read elsewhere, at that time.
    pub fn known(value: T, at: OffsetDateTime) -> Self {
        Self {
            value: Remote::Ready(value),
            at,
            ..Self::default()
        }
    }

    pub fn get(&self) -> Option<&T> {
        self.value.value()
    }

    /// When that was read which is here.
    pub fn read_at(&self) -> Option<OffsetDateTime> {
        self.get().map(|_| self.at)
    }

    /// Stops the request and keeps what was there.
    pub fn cancel(&mut self) {
        self.task = None;
        self.tickets.revoke();
        self.value.cancel();
    }
}

/// Names the place of a value. Written as a function because a closure alone does not say how long
/// its answer lives.
pub fn place<V, T>(find: impl Fn(&mut V) -> &mut Load<T> + 'static) -> impl Fn(&mut V) -> &mut Load<T> + 'static {
    find
}

/// Starts loading into the place that `place` finds in the view. A newer start replaces this one:
/// its request is closed and its answer is dropped.
pub fn start<V: 'static, T: Send + 'static>(
    view: &mut V,
    cx: &mut Context<V>,
    place: impl Fn(&mut V) -> &mut Load<T> + 'static,
    work: impl Future<Output = Result<T, CloudError>> + Send + 'static,
) {
    start_with(view, cx, place, work, |_, v, _| v);
}

/// The same, for an answer whose parts live elsewhere: `keep` puts them there and returns the rest.
pub fn start_with<V: 'static, T: Send + 'static, U: 'static>(
    view: &mut V,
    cx: &mut Context<V>,
    place: impl Fn(&mut V) -> &mut Load<U> + 'static,
    work: impl Future<Output = Result<T, CloudError>> + Send + 'static,
    keep: impl FnOnce(&mut V, T, &mut Context<V>) -> U + 'static,
) {
    run(view, cx, place, work, keep, true);
}

/// Like `start_with`, for a question beside the page: its answer says nothing about the login or the
/// connection, so the notice of the window stays as it is.
pub fn start_quietly<V: 'static, T: Send + 'static, U: 'static>(
    view: &mut V,
    cx: &mut Context<V>,
    place: impl Fn(&mut V) -> &mut Load<U> + 'static,
    work: impl Future<Output = Result<T, CloudError>> + Send + 'static,
    keep: impl FnOnce(&mut V, T, &mut Context<V>) -> U + 'static,
) {
    run(view, cx, place, work, keep, false);
}

fn run<V: 'static, T: Send + 'static, U: 'static>(
    view: &mut V,
    cx: &mut Context<V>,
    place: impl Fn(&mut V) -> &mut Load<U> + 'static,
    work: impl Future<Output = Result<T, CloudError>> + Send + 'static,
    keep: impl FnOnce(&mut V, T, &mut Context<V>) -> U + 'static,
    report: bool,
) {
    let call = AppState::cloud(cx).runtime.run(work);
    let load = place(view);
    load.value.begin();
    let ticket = load.tickets.issue();
    load.task = Some(cx.spawn(async move |this, cx| {
        let result = call.await;
        this.update(cx, |view, cx| {
            if !place(view).tickets.is_current(ticket) {
                return;
            }
            let health = result.as_ref().map(|_| ()).map_err(Clone::clone);
            let result = result.map(|v| keep(view, v, cx));
            let load = place(view);
            if result.is_ok() {
                load.at = clock::now();
            }
            load.value.finish(result);
            if report {
                AppState::report(cx, &health);
            }
            cx.notify();
        })
        .ok();
    }));
    cx.notify();
}

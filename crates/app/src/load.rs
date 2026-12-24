//! One value being loaded into a view: its state, its newest request and its age.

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
            at: OffsetDateTime::now_utc(),
        }
    }
}

impl<T> Load<T> {
    pub fn get(&self) -> Option<&T> {
        self.value.value()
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
    let call = AppState::cloud(cx).runtime.run(work);
    let load = place(view);
    load.value.begin();
    let ticket = load.tickets.issue();
    load.task = Some(cx.spawn(async move |this, cx| {
        let result = call.await;
        this.update(cx, |view, cx| {
            let load = place(view);
            if !load.tickets.is_current(ticket) {
                return;
            }
            if result.is_ok() {
                load.at = OffsetDateTime::now_utc();
            }
            let health = result.as_ref().map(|_| ()).map_err(Clone::clone);
            load.value.finish(result);
            AppState::report(cx, &health);
            cx.notify();
        })
        .ok();
    }));
    cx.notify();
}

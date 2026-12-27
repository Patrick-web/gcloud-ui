//! What time it is. Everything that says how old something is asks here, so that a test can let time pass.

use gpui_kit::{Context, Task};
use std::cell::Cell;
use time::{Duration, OffsetDateTime};

// Every test has its own thread.
thread_local!(static PASSED: Cell<Duration> = const { Cell::new(Duration::ZERO) });

pub fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc() + PASSED.get()
}

/// Lets so much time pass at once on this thread. Only for tests: the app itself never calls it.
pub fn pass(time: Duration) {
    PASSED.set(PASSED.get() + time);
}

/// How often an age on screen is written again.
const COUNT: std::time::Duration = std::time::Duration::from_secs(15);

/// Draws the view again now and then, so that an age counts on while nobody touches the app. Ends
/// when the task is dropped.
pub fn keep_counting<V: 'static>(cx: &mut Context<V>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(COUNT).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                return;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{AppContext as _, TestAppContext};
    use std::rc::Rc;

    struct Aged(#[allow(unused)] Task<()>);

    #[gpui_kit::test]
    fn a_view_is_drawn_again_while_nobody_touches_it(cx: &mut TestAppContext) {
        let drawn = Rc::new(Cell::new(0));
        let view = cx.update(|cx| cx.new(|cx| Aged(keep_counting(cx))));
        let count = drawn.clone();
        cx.update(|cx| cx.observe(&view, move |_, _| count.set(count.get() + 1)).detach());
        for _ in 0..3 {
            cx.executor().advance_clock(COUNT);
            cx.run_until_parked();
        }
        assert_eq!(drawn.get(), 3);
    }
}

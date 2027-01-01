//! What is shown or copied only for a while: secret values.
use std::time::Duration;

use cloud_core::copies::fingerprint;
use gpui_kit::{App, ClipboardItem, Context, Global, Task};

use crate::state::AppState;
use crate::ui::notice;

pub const SHOWN_FOR: Duration = Duration::from_secs(30);
pub const COPIED_FOR: Duration = Duration::from_secs(45);

/// Something shown for a while. It is dropped when the time is over, when it is hidden, and
/// with the view that holds it.
pub struct Shown<T>(Option<(T, Task<()>)>);

impl<T> Default for Shown<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: 'static> Shown<T> {
    pub fn get(&self) -> Option<&T> {
        self.0.as_ref().map(|(value, _)| value)
    }

    pub fn hide(&mut self) {
        self.0 = None;
    }

    /// Shows it from now, for the whole time again. `of` says where the view holds it.
    pub fn show<V: 'static>(&mut self, value: T, of: fn(&mut V) -> &mut Shown<T>, cx: &mut Context<V>) {
        let over = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(SHOWN_FOR).await;
            view.update(cx, |view, cx| {
                of(view).hide();
                cx.notify();
            })
            .ok();
        });
        self.0 = Some((value, over));
        cx.notify();
    }
}

/// The secret that is on the clipboard: its fingerprint, and the wait until it is taken off.
struct Copied(Option<(u64, Task<()>)>);

impl Global for Copied {}

/// Copies a secret value. It is not kept in Copies, and it leaves the clipboard after a while
/// or when the app quits, unless something else was copied since.
pub fn copy_secret(value: String, what: &str, cx: &mut App) {
    let said = format!("Copied {what}. It leaves the clipboard in 45 seconds");
    let mark = fingerprint(&value);
    AppState::edit_copies(cx, |copies| copies.refuse(&value));
    cx.write_to_clipboard(ClipboardItem::new_string(value));
    if !cx.has_global::<Copied>() {
        cx.on_app_quit(|cx| {
            take_off(cx);
            async {}
        })
        .detach();
    }
    let over = cx.spawn(async move |cx| {
        cx.background_executor().timer(COPIED_FOR).await;
        cx.update(take_off);
    });
    cx.set_global(Copied(Some((mark, over))));
    cx.defer(|cx| {
        // The window need not be in front.
        if let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) {
            window.update(cx, |_, window, cx| notice::done(said, window, cx)).ok();
        }
    });
}

fn take_off(cx: &mut App) {
    let Some((mark, _)) = cx.global_mut::<Copied>().0.take() else {
        return;
    };
    let held = cx.read_from_clipboard().and_then(|c| c.text());
    if held.is_some_and(|t| fingerprint(&t) == mark) {
        cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
    }
}

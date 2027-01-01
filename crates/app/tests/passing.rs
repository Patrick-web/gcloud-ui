//! What is shown or copied only for a while: the shared pieces behind secret values.
use std::time::Duration;

use crate::support;
use fakecloud::PROD;
use gcloud_ui::state::AppState;
use gcloud_ui::ui::{self, passing::Shown};
use gpui_kit::{AppContext as _, ClipboardItem, TestAppContext};
use support::Ui;

fn clipboard(ui: &mut Ui) -> String {
    ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

fn pass(ui: &mut Ui, secs: u64) {
    ui.cx.executor().advance_clock(Duration::from_secs(secs));
    ui.cx.run_until_parked();
}

#[gpui_kit::test]
fn a_copied_secret_leaves_the_clipboard_after_45_seconds(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.cx
        .update(|cx| ui::copy_secret("example-value-not-a-secret".into(), "the value", cx));
    assert_eq!(clipboard(&mut ui), "example-value-not-a-secret");
    pass(&mut ui, 44);
    assert_eq!(clipboard(&mut ui), "example-value-not-a-secret");
    pass(&mut ui, 2);
    assert_eq!(clipboard(&mut ui), "");
}

#[gpui_kit::test]
fn what_was_copied_after_a_secret_stays(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.cx
        .update(|cx| ui::copy_secret("example-value-not-a-secret".into(), "the value", cx));
    ui.cx
        .write_to_clipboard(ClipboardItem::new_string("something else".into()));
    pass(&mut ui, 46);
    assert_eq!(clipboard(&mut ui), "something else");
}

#[gpui_kit::test]
fn a_second_copy_of_a_secret_gets_its_own_45_seconds(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.cx
        .update(|cx| ui::copy_secret("example-value-not-a-secret".into(), "the value", cx));
    pass(&mut ui, 30);
    ui.cx
        .update(|cx| ui::copy_secret("example-value-not-a-secret".into(), "the value", cx));
    pass(&mut ui, 30);
    assert_eq!(clipboard(&mut ui), "example-value-not-a-secret");
    pass(&mut ui, 16);
    assert_eq!(clipboard(&mut ui), "");
}

#[gpui_kit::test]
fn a_copied_secret_is_never_in_copies(cx: &mut TestAppContext) {
    let ui = Ui::open(PROD, cx);
    ui.cx.update(|cx| {
        ui::copy("Name", "example-value-not-a-secret", cx);
        ui::copy_secret("example-value-not-a-secret".into(), "the value", cx);
    });
    ui.cx.run_until_parked();
    ui.cx.update(|cx| {
        assert!(
            AppState::copies(cx)
                .all()
                .iter()
                .all(|c| c.text != "example-value-not-a-secret")
        );
        // Also not when something copies the same text again.
        ui::copy("Name", "example-value-not-a-secret", cx);
        assert!(
            AppState::copies(cx)
                .all()
                .iter()
                .all(|c| c.text != "example-value-not-a-secret")
        );
    });
}

#[gpui_kit::test]
fn a_copied_secret_leaves_the_clipboard_when_the_app_quits(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.cx
        .update(|cx| ui::copy_secret("example-value-not-a-secret".into(), "the value", cx));
    ui.cx.quit();
    assert_eq!(clipboard(&mut ui), "");
}

#[derive(Default)]
struct Holder(Shown<String>);

#[gpui_kit::test]
fn what_is_shown_is_dropped_after_30_seconds_and_at_once_when_hidden(cx: &mut TestAppContext) {
    let holder = cx.update(|cx| cx.new(|_| Holder::default()));
    let show = |cx: &mut TestAppContext| {
        cx.update(|cx| holder.update(cx, |h, cx| h.0.show("example".into(), |h| &mut h.0, cx)))
    };
    let shown = |cx: &mut TestAppContext| cx.update(|cx| holder.read(cx).0.get().is_some());
    let pass = |cx: &mut TestAppContext, secs| {
        cx.executor().advance_clock(Duration::from_secs(secs));
        cx.run_until_parked();
    };
    show(cx);
    pass(cx, 29);
    assert!(shown(cx));
    // Shown again: the whole time again.
    show(cx);
    pass(cx, 29);
    assert!(shown(cx));
    pass(cx, 2);
    assert!(!shown(cx));
    show(cx);
    cx.update(|cx| holder.update(cx, |h, _| h.0.hide()));
    assert!(!shown(cx));
}

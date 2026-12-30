//! What the app says about itself: what is new after an update, and how a problem is reported.

use crate::support::{Ui, settings_for};
use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, PROD};
use gcloud_ui::report;
use gpui_kit::{TestAppContext, px, size};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn last(version: &str) -> Settings {
    Settings {
        last_version: version.into(),
        ..settings_for(PROD)
    }
}

fn open<'a>(settings: Settings, cx: &'a mut TestAppContext) -> Ui<'a> {
    Ui::start(settings, None, FakeCloud::start(), cx)
}

fn seen(ui: &mut Ui) -> String {
    ui.settings().last_version
}

#[gpui_kit::test]
fn after_an_update_the_app_says_what_is_new(cx: &mut TestAppContext) {
    let mut ui = open(last("0.0.0"), cx);
    assert!(ui.find("whats-new").is_some());
    assert!(ui.shows(&format!("What's new in {VERSION}")));
    ui.press("escape");
    assert!(ui.find("whats-new").is_none());
    assert_eq!(seen(&mut ui), VERSION);
}

#[gpui_kit::test]
fn the_same_version_is_not_announced_again(cx: &mut TestAppContext) {
    let mut ui = open(last(VERSION), cx);
    assert!(ui.find("whats-new").is_none());
}

#[gpui_kit::test]
fn a_first_start_has_nothing_new_to_tell(cx: &mut TestAppContext) {
    let mut ui = open(last(""), cx);
    assert!(ui.find("whats-new").is_none());
    assert_eq!(seen(&mut ui), VERSION);
}

#[gpui_kit::test]
fn what_is_new_can_be_read_again_from_the_settings(cx: &mut TestAppContext) {
    let mut ui = open(last(VERSION), cx);
    ui.press("cmd-,");
    ui.press("end");
    ui.click("show-whats-new");
    assert!(ui.find("whats-new").is_some());
}

#[gpui_kit::test]
fn a_problem_is_reported_on_github_without_saying_whose_cloud_it_is(cx: &mut TestAppContext) {
    let mut ui = open(last(VERSION), cx);
    ui.press("cmd-,");
    ui.press("end");
    ui.click("report-problem");
    assert_eq!(ui.cx.opened_url(), None, "first it says what would be shared");
    assert!(ui.shows("Anyone can read it"));
    assert!(ui.shows(&format!("GCloud UI {VERSION}")));
    ui.click("confirm-ok");
    let url = ui.cx.opened_url().expect("a page was opened");
    assert!(
        url.starts_with("https://github.com/Patrick-web/gcloud-ui/issues/new?body="),
        "{url}"
    );
    assert!(url.contains(VERSION), "{url}");
    assert!(!url.contains(PROD) && !url.contains("example.com"), "{url}");
    ui.until_gone("Anyone can read it");
}

#[gpui_kit::test]
fn a_report_that_is_not_wanted_opens_nothing(cx: &mut TestAppContext) {
    let mut ui = open(last(VERSION), cx);
    ui.press("cmd-,");
    ui.press("end");
    ui.click("report-problem");
    ui.click_label("Cancel");
    ui.until_gone("Anyone can read it");
    assert_eq!(ui.cx.opened_url(), None);
}

/// A low window: what has the keyboard is scrolled to, down and up again.
#[gpui_kit::test]
fn the_settings_follow_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = open(last(VERSION), cx);
    ui.cx.simulate_window_resize(ui.window, size(px(1000.), px(700.)));
    ui.press("cmd-,");
    let shown = |ui: &mut Ui, id: &str| {
        let at = ui.find(id).unwrap().bounds();
        assert!(at.top() >= px(0.) && at.bottom() <= px(700.), "{id} is at {at:?}");
    };
    ui.tab_to("tab", "Licences");
    shown(&mut ui, "licences");
    ui.tab_to("shift-tab", "Smaller");
    shown(&mut ui, "smaller");
}

/// Somebody may press Enter only to get rid of it.
#[gpui_kit::test]
fn enter_on_a_new_report_opens_nothing(cx: &mut TestAppContext) {
    let mut ui = open(last(VERSION), cx);
    ui.press("cmd-,");
    ui.press("end");
    ui.click("report-problem");
    ui.until_text("Anyone can read it");
    ui.press("enter");
    assert_eq!(ui.cx.opened_url(), None);
}

#[gpui_kit::test]
fn after_a_crash_the_app_says_so_once_and_offers_the_report(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    gcloud_ui::store::save(dir.path(), &last(VERSION)).unwrap();
    report::record(dir.path(), "/Users/somebody/code/app/src/shell/view.rs", 42);
    let path = dir.path().to_path_buf();
    let mut ui = Ui::start_in(dir, None, FakeCloud::start(), cx);
    assert!(ui.shows("Something went wrong last time"));
    ui.click_label("Report a problem");
    assert!(ui.shows("The last crash"));
    ui.settle();
    let all = ui.find("confirm-code").expect("the box").bounds();
    let words = ui.find("confirm-code-text").expect("the report").bounds();
    assert!(
        words.bottom() <= all.bottom(),
        "the last lines are cut off: {words:?} in {all:?}"
    );
    ui.click("confirm-ok");
    let url = ui.cx.opened_url().expect("a page was opened");
    assert!(url.contains("app%2Fsrc%2Fshell%2Fview.rs%3A42"), "{url}");
    assert!(!url.contains("somebody"), "{url}");
    assert!(report::new_crash(&path).is_none(), "it is not said twice");
}

#[gpui_kit::test]
fn the_note_of_a_crash_gets_out_of_the_way_of_the_settings(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    gcloud_ui::store::save(dir.path(), &last(VERSION)).unwrap();
    report::record(dir.path(), "app/src/shell/view.rs", 42);
    let mut ui = Ui::start_in(dir, None, FakeCloud::start(), cx);
    assert!(ui.shows("Something went wrong last time"));
    ui.press("cmd-,");
    ui.until_gone("Something went wrong last time");
}

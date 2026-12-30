//! What the app says about itself: what is new after an update, and how a problem is reported.

use crate::support::{Ui, settings_for};
use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, PROD};
use gcloud_ui::report;
use gpui_kit::TestAppContext;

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
    let url = ui.cx.opened_url().expect("a page was opened");
    assert!(
        url.starts_with("https://github.com/Patrick-web/gcloud-ui/issues/new?body="),
        "{url}"
    );
    assert!(url.contains(VERSION), "{url}");
    assert!(!url.contains(PROD) && !url.contains("example.com"), "{url}");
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
    let url = ui.cx.opened_url().expect("a page was opened");
    assert!(url.contains("app%2Fsrc%2Fshell%2Fview.rs%3A42"), "{url}");
    assert!(!url.contains("somebody"), "{url}");
    assert!(report::new_crash(&path).is_none(), "it is not said twice");
}

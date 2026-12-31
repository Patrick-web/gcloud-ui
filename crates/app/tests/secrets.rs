//! Secret Manager as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{DISABLED, EMPTY, FLOOD, FakeCloud, Fault, FaultKind, LOCKED, PROD, STAGING};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Role, TestAppContext};
use serde_json::json;
use support::{Ui, settings_for};

fn settings(project: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("secrets".into());
    // Never into the real Downloads folder.
    s.download_folder = Some(tempfile::tempdir().unwrap().keep().display().to_string());
    s
}

fn start<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    Ui::start(settings(project), None, fake, cx)
}

fn until_id(ui: &mut Ui, id: &'static str) {
    ui.until(id, |w, _| {
        w.try_find(id).is_some() && w.try_find("refreshing").is_none()
    });
}

/// The secrets of a project, read.
fn open<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = start(project, fake, cx);
    until_id(&mut ui, "secret-count");
    ui
}

fn says(ui: &mut Ui, id: &str) -> String {
    let label = ui.find(id).and_then(|e| e.label().map(str::to_string));
    label.unwrap_or_else(|| panic!("{id} is not on screen"))
}

fn rows(ui: &mut Ui) -> Vec<String> {
    let rows = ui.labels_of(Role::Row);
    rows.into_iter().filter(|r| !r.is_empty()).collect()
}

fn clipboard(ui: &mut Ui) -> String {
    ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

/// Opens a secret from the list, with the keyboard, and waits for its versions.
fn open_secret(ui: &mut Ui, name: &str) {
    ui.click_role(Role::Row, name);
    ui.press("enter");
    until_id(ui, "version-count");
}

#[gpui_kit::test]
fn every_secret_is_listed_with_its_facts(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "secret-count"), "10 secrets");
    for part in [
        "payments-api-key",
        "Automatic",
        "europe-west1, europe-west4",
        "team=payments",
        "Created",
        "Regional secrets are not shown",
    ] {
        assert!(ui.shows(part), "{part}");
    }
    assert!(ui.shows("Read just now"));
}

#[gpui_kit::test]
fn a_secret_that_expires_or_rotates_says_when(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    assert!(ui.shows("Expires in "), "session-signing-key");
    assert!(ui.shows("Rotates in "), "service-config");
}

#[gpui_kit::test]
fn secrets_of_every_page_are_listed(cx: &mut TestAppContext) {
    let mut ui = open(STAGING, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "secret-count"), "400 secrets");
    ui.input("worker-token-399");
    assert_eq!(rows(&mut ui), ["worker-token-399"]);
}

#[gpui_kit::test]
fn the_filter_finds_by_name_and_by_label(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.input("base-u");
    assert_eq!(rows(&mut ui), ["database-url"]);
    assert_eq!(says(&mut ui, "secret-count"), "1 of 10 secrets");
    ui.press("escape");
    ui.input("team=orders");
    assert_eq!(rows(&mut ui), ["database-url"]);
    ui.press("escape");
    ui.input("payments");
    assert_eq!(rows(&mut ui), ["payments-api-key"]);
}

#[gpui_kit::test]
fn a_filter_that_matches_nothing_says_so_and_can_be_cleared(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.input("zzz");
    assert!(ui.shows("No secret matches"));
    ui.click("clear-filter");
    assert_eq!(rows(&mut ui).len(), 10);
}

#[gpui_kit::test]
fn the_list_sorts_copies_a_name_and_goes_into_a_file(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    let before = rows(&mut ui);
    ui.click_role(Role::ColumnHeader, "Secret");
    let mut sorted = before.clone();
    sorted.sort();
    assert_eq!(rows(&mut ui), sorted);
    ui.click_role(Role::Row, "database-url");
    ui.press("cmd-c");
    assert!(clipboard(&mut ui).contains("database-url"), "{}", clipboard(&mut ui));
    ui.press("cmd-e");
    ui.until_text("Exported 10 secrets");
    let folder = ui.settings().download_folder.unwrap();
    let file = std::fs::read_dir(folder).unwrap().next().expect("a file").unwrap();
    let text = std::fs::read_to_string(file.path()).unwrap();
    assert!(
        text.contains("payments-api-key") && !text.contains("example-"),
        "{text}"
    );
}

#[gpui_kit::test]
fn a_failed_load_says_what_went_wrong_and_never_looks_empty(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("secretmanager", FaultKind::Unavailable));
    let mut ui = start(PROD, fake, cx);
    ui.until("the failure", |w, _| w.try_find("secrets-error").is_some());
    assert!(!ui.shows("No secrets"));
}

#[gpui_kit::test]
fn a_refused_list_names_the_permission(cx: &mut TestAppContext) {
    let mut ui = start(LOCKED, FakeCloud::start(), cx);
    ui.until("the refusal", |w, _| w.try_find("secrets-barred").is_some());
    assert!(ui.shows("secretmanager.secrets.list"));
    assert!(!ui.shows("No secrets"));
}

#[gpui_kit::test]
fn an_api_that_is_off_is_said(cx: &mut TestAppContext) {
    let mut ui = start(DISABLED, FakeCloud::start(), cx);
    ui.until("the failure", |w, _| w.try_find("secrets-error").is_some());
    assert!(!ui.shows("No secrets"));
}

#[gpui_kit::test]
fn an_old_list_stays_when_a_refresh_fails(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new("secretmanager", FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the warning", |w, _| w.try_find("secrets-stale").is_some());
    assert_eq!(rows(&mut ui).len(), 10);
}

#[gpui_kit::test]
fn a_project_with_no_secrets_says_so(cx: &mut TestAppContext) {
    let mut ui = start(EMPTY, FakeCloud::start(), cx);
    ui.until_text("No secrets");
}

#[gpui_kit::test]
fn a_secret_opens_its_versions_newest_first_with_its_facts(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_secret(&mut ui, "payments-api-key");
    assert_eq!(rows(&mut ui), ["3", "2", "1"]);
    assert_eq!(says(&mut ui, "version-count"), "3 versions, newest first");
    for part in [
        "Automatic",
        "team=payments",
        "Enabled",
        "Disabled",
        "Destroyed",
        "latest",
        "stable",
        "ago",
    ] {
        assert!(ui.shows(part), "{part}");
    }
    assert!(ui.find("latest-note").is_none());
    assert_eq!(says(&mut ui, "path-secret"), "Secret payments-api-key");
}

#[gpui_kit::test]
fn a_waiting_destroy_says_when(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_secret(&mut ui, "session-signing-key");
    assert!(ui.shows("destroyed in "), "the waiting version");
}

#[gpui_kit::test]
fn a_note_says_when_latest_cannot_be_read(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_secret(&mut ui, "webhook-token");
    assert!(says(&mut ui, "latest-note").contains("is disabled"));
}

#[gpui_kit::test]
fn a_secret_with_no_versions_says_so(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_secret(&mut ui, "not-yet-filled");
    assert!(ui.shows("No versions"));
}

#[gpui_kit::test]
fn a_failed_load_of_versions_never_looks_like_none(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new("/versions", FaultKind::Unavailable));
    ui.click_role(Role::Row, "payments-api-key");
    ui.press("enter");
    ui.until("the failure", |w, _| w.try_find("secrets-error").is_some());
    assert!(!ui.shows("No versions"));
}

#[gpui_kit::test]
fn a_secret_that_is_gone_says_so_and_leads_back(cx: &mut TestAppContext) {
    let mut s = settings(PROD);
    s.set_tool_state(PROD, "secrets", json!({ "place": { "secret": "old-gone-secret" } }));
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("This secret could not be found");
    ui.click("all-secrets");
    until_id(&mut ui, "secret-count");
}

#[gpui_kit::test]
fn a_version_opens_a_panel_and_escape_closes_it_then_goes_up(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_secret(&mut ui, "payments-api-key");
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "secret-version-panel");
    ui.press("escape");
    assert!(ui.find("secret-version-panel").is_none());
    ui.press("escape");
    until_id(&mut ui, "secret-count");
}

#[gpui_kit::test]
fn the_keyboard_opens_the_tool_and_it_comes_back_where_it_was(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-7");
    until_id(&mut ui, "secret-count");
    open_secret(&mut ui, "database-url");
    let kept = ui.settings().tool_state(PROD, "secrets").cloned().unwrap_or_default();
    assert_eq!(kept["place"]["secret"], "database-url");
}

#[gpui_kit::test]
fn the_search_everywhere_finds_a_secret_by_name_and_only_names(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("cmd-k");
    ui.input("tls-keys");
    ui.press("enter");
    until_id(&mut ui, "version-count");
    assert_eq!(says(&mut ui, "path-secret"), "Secret tls-keystore");
    assert!(ui.fake.requests().iter().all(|r| !r.contains(":access")));
}

#[gpui_kit::test]
fn the_list_reads_no_versions_and_no_values(cx: &mut TestAppContext) {
    let ui = open(PROD, FakeCloud::start(), cx);
    let asked = ui.fake.requests();
    assert!(asked.iter().all(|r| !r.contains("/versions")), "{asked:?}");
}

#[gpui_kit::test]
fn a_project_that_refuses_values_still_lists(cx: &mut TestAppContext) {
    let mut ui = open(FLOOD, FakeCloud::start(), cx);
    assert_eq!(rows(&mut ui), ["ingest-key"]);
}

#[gpui_kit::test]
fn the_rail_and_cmd_k_open_the_tool_too(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.click_label("Secret Manager");
    until_id(&mut ui, "secret-count");
    ui.press("cmd-1");
    ui.until("another tool", |w, _| w.try_find("secret-count").is_none());
    ui.press("cmd-k");
    ui.input("Secret Manager");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "secret-count");
}

#[gpui_kit::test]
fn a_restart_returns_to_the_same_secret(cx: &mut TestAppContext) {
    let mut s = settings(PROD);
    s.last_tool = Some("secrets".into());
    s.set_tool_state(PROD, "secrets", json!({ "place": { "secret": "database-url" } }));
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    until_id(&mut ui, "version-count");
    assert_eq!(says(&mut ui, "path-secret"), "Secret database-url");
    assert!(ui.fake.requests().iter().all(|r| !r.contains(":access")));
}

#[gpui_kit::test]
fn a_full_quota_is_said_and_never_looks_empty(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("secretmanager", FaultKind::Quota));
    let mut ui = start(PROD, fake, cx);
    ui.until("the failure", |w, _| w.try_find("secrets-error").is_some());
    assert!(!ui.shows("No secrets"));
}

#[gpui_kit::test]
fn a_login_that_ran_out_is_said_and_never_looks_empty(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("secretmanager", FaultKind::Expired));
    let mut ui = start(PROD, fake, cx);
    ui.settle();
    assert!(!ui.shows("No secrets"));
    assert!(ui.shows("Sign in"), "{:?}", ui.labels());
}

fn widths(ui: &mut Ui) -> Vec<f32> {
    use gpui_kit::test::TestQueryExt as _;
    ui.with(|w, _| {
        let headers = w.find_all_by_role(Role::ColumnHeader);
        headers.iter().map(|h| f32::from(h.bounds().size.width)).collect()
    })
}

#[gpui_kit::test]
fn a_column_of_secrets_is_made_wider_and_stays_so(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    let before = widths(&mut ui);
    ui.with(|w, cx| {
        use gpui_kit::test::TestQueryExt as _;
        // Just inside the column, where the line to its right is taken.
        let edge = w.find_all_by_role(Role::ColumnHeader)[0].bounds();
        let from = gpui_kit::point(edge.right() - gpui_kit::px(1.), edge.center().y);
        w.drag(from, from + gpui_kit::point(gpui_kit::px(60.), gpui_kit::px(0.)), cx);
    });
    ui.settle();
    let after = widths(&mut ui);
    assert!((after[0] - before[0] - 60.).abs() < 8., "{before:?} {after:?}");
    ui.input("database");
    assert_eq!(widths(&mut ui), after, "other rows keep the width");
}

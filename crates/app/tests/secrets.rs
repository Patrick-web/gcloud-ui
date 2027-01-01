//! Secret Manager as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{DISABLED, EMPTY, FLOOD, FakeCloud, Fault, FaultKind, LOCKED, PROD, STAGING};
use gcloud_ui::state::AppState;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Role, TestAppContext, px, size};
use serde_json::json;
use std::time::Duration;
use support::{Ui, settings_for};

fn settings(project: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("secrets".into());
    // What a table shows is tested in the list. The columns have tests of their own.
    s.set_tool_state(project, "secrets", serde_json::json!({ "list": true }));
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

const ORDERS: &str = "postgres://app:example@db.northwind.example/orders";

/// Opens a secret and the panel of one of its versions.
fn open_version(ui: &mut Ui, name: &str, number: &str) {
    open_secret(ui, name);
    ui.click_role(Role::Row, number);
    ui.press("enter");
    until_id(ui, "secret-version-panel");
}

/// The value that is drawn, as a screen reader is told it.
fn revealed(ui: &mut Ui) -> Option<String> {
    ui.find("secret-value").and_then(|e| e.value().map(str::to_string))
}

/// True when a value of a secret is among the copies.
fn kept(ui: &mut Ui) -> bool {
    ui.cx.update(|cx| {
        AppState::copies(cx)
            .all()
            .iter()
            .any(|c| c.text.contains("app:example@"))
    })
}

fn reveal(ui: &mut Ui) {
    ui.press("r");
    until_id(ui, "secret-value");
}

fn pass(ui: &mut Ui, secs: u64) {
    ui.cx.executor().advance_clock(Duration::from_secs(secs));
    ui.settle();
}

fn reads(ui: &mut Ui) -> Vec<String> {
    let all = ui.fake.requests().into_iter();
    all.filter(|r| r.contains(":access")).collect()
}

#[gpui_kit::test]
fn a_value_is_read_only_when_asked_and_by_the_number_of_the_version(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "1");
    assert_eq!(reads(&mut ui), Vec::<String>::new());
    reveal(&mut ui);
    assert!(revealed(&mut ui).unwrap().ends_with("/old"));
    let asked = reads(&mut ui);
    assert!(asked.len() == 1 && asked[0].contains("/versions/1:access"), "{asked:?}");
    assert!(!ui.fake.requests().iter().any(|r| r.contains("latest")));
}

#[gpui_kit::test]
fn a_revealed_value_says_which_version_it_is_and_its_label_never_holds_it(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "2");
    ui.click("reveal-value");
    until_id(&mut ui, "secret-value");
    assert_eq!(says(&mut ui, "secret-value"), "Secret value, shown");
    assert_eq!(revealed(&mut ui).as_deref(), Some(ORDERS));
    assert!(ui.shows("Version 2"));
    assert!(!ui.shows("example:"), "{:#?}", ui.labels());
}

#[gpui_kit::test]
fn a_revealed_value_hides_after_30_seconds_and_at_once_with_hide_or_escape(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "2");
    reveal(&mut ui);
    pass(&mut ui, 29);
    assert!(revealed(&mut ui).is_some());
    pass(&mut ui, 2);
    assert!(revealed(&mut ui).is_none());
    reveal(&mut ui);
    ui.press("r");
    assert!(revealed(&mut ui).is_none(), "r again");
    reveal(&mut ui);
    ui.click("hide-value");
    assert!(revealed(&mut ui).is_none(), "Hide");
    reveal(&mut ui);
    ui.press("escape");
    assert!(revealed(&mut ui).is_none(), "Esc");
    assert!(ui.find("secret-version-panel").is_some(), "Esc first only hides");
}

#[gpui_kit::test]
fn a_value_is_gone_after_leaving_the_version_the_page_the_tool_or_the_project(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "2");

    reveal(&mut ui);
    ui.press("alt-down");
    ui.press("alt-up");
    assert!(revealed(&mut ui).is_none(), "another version");

    reveal(&mut ui);
    ui.press("escape");
    ui.press("escape");
    ui.press("enter");
    assert!(revealed(&mut ui).is_none(), "the panel");

    reveal(&mut ui);
    ui.press("cmd-1");
    ui.press("cmd-7");
    assert!(
        ui.find("secret-version-panel").is_some(),
        "the tool comes back as it was"
    );
    assert!(revealed(&mut ui).is_none(), "another tool");

    // The keyboard is in the search field now, where R is a letter.
    ui.click("reveal-value");
    until_id(&mut ui, "secret-value");
    ui.press("cmd-k");
    ui.input("Components");
    ui.press("enter");
    ui.press("escape");
    until_id(&mut ui, "version-count");
    assert!(revealed(&mut ui).is_none(), "another page");

    ui.click("reveal-value");
    until_id(&mut ui, "secret-value");
    for project in ["northwind-staging-2207", PROD] {
        ui.press("cmd-p");
        ui.input(project);
        ui.press("enter");
        assert_eq!(ui.project().as_deref(), Some(project));
    }
    assert!(revealed(&mut ui).is_none(), "another project");
}

#[gpui_kit::test]
fn closing_the_window_drops_a_value(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "2");
    reveal(&mut ui);
    let window = ui.window;
    gpui_kit::VisualTestContext::from_window(window, ui.cx).simulate_close();
    assert!(revealed(&mut ui).is_none());
}

#[gpui_kit::test]
fn a_value_that_comes_late_is_dropped(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(":access", FaultKind::Slow(400)).times(2));
    let mut ui = open(PROD, fake, cx);
    open_version(&mut ui, "database-url", "2");
    ui.press("r");
    ui.until_asked(":access");
    ui.press("alt-down");
    ui.press("alt-up");
    std::thread::sleep(Duration::from_millis(700));
    ui.settle();
    assert!(revealed(&mut ui).is_none());
    // A copy that is still on its way when the panel is closed never reaches the clipboard.
    ui.click_role(Role::Row, "2");
    ui.press("enter");
    ui.press("cmd-c");
    ui.until("the second read", |_, _| true);
    ui.click("close-panel");
    std::thread::sleep(Duration::from_millis(700));
    ui.settle();
    assert_eq!(clipboard(&mut ui), "");
    assert_eq!(reads(&mut ui).len(), 2);
}

#[gpui_kit::test]
fn a_value_that_is_no_text_is_not_shown_and_can_be_saved_to_a_picked_file(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "tls-keystore", "1");
    ui.press("r");
    until_id(&mut ui, "save-value");
    assert!(ui.find("secret-value").is_none());
    assert!(ui.shows("5 B") || ui.shows("5 bytes"), "{:#?}", ui.labels());
    let folder = tempfile::tempdir().unwrap();
    let target = folder.path().join("keystore.bin");
    ui.click("save-value");
    let picked = target.clone();
    ui.cx.simulate_new_path_selection(move |_| Some(picked));
    ui.until("the file", |_, _| target.exists());
    assert_eq!(std::fs::read(&target).unwrap(), [0x30, 0x82, 0x00, 0xff, 0x01]);
    let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&target).unwrap().permissions());
    assert_eq!(mode & 0o777, 0o600);
}

#[gpui_kit::test]
fn a_value_whose_checksum_does_not_match_is_refused(cx: &mut TestAppContext) {
    let mut ui = open(STAGING, FakeCloud::start(), cx);
    ui.input("wrong-checksum");
    ui.press("enter");
    until_id(&mut ui, "version-count");
    ui.click_role(Role::Row, "1");
    ui.press("enter");
    ui.press("r");
    ui.until_text("did not match its checksum");
    assert!(ui.find("secret-value").is_none());
    ui.press("cmd-c");
    ui.settle();
    assert!(!clipboard(&mut ui).contains("example-"), "{}", clipboard(&mut ui));
}

#[gpui_kit::test]
fn a_copied_value_is_not_kept_in_copies_and_leaves_the_clipboard(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "2");
    // Without showing it first.
    ui.press("cmd-c");
    ui.until("the copy", |_, cx| {
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref() == Some(ORDERS)
    });
    ui.until_text("leaves the clipboard in 45 seconds");
    assert!(revealed(&mut ui).is_none());
    assert!(!kept(&mut ui), "a value is in Copies");
    pass(&mut ui, 46);
    assert_eq!(clipboard(&mut ui), "");
    reveal(&mut ui);
    ui.click("copy-value");
    ui.settle();
    assert_eq!(clipboard(&mut ui), ORDERS);
    assert_eq!(reads(&mut ui).len(), 2, "what is shown is copied as it is");
    assert!(!kept(&mut ui), "a value is in Copies");
}

#[gpui_kit::test]
fn a_value_is_written_nowhere(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "2");
    reveal(&mut ui);
    ui.press("cmd-c");
    pass(&mut ui, 46);
    assert!(revealed(&mut ui).is_none());
    assert!(!ui.shows("example:"), "{:#?}", ui.labels());
    let mut left = vec![ui.dir.path().to_path_buf()];
    while let Some(path) = left.pop() {
        if path.is_dir() {
            left.extend(std::fs::read_dir(path).unwrap().map(|e| e.unwrap().path()));
        } else {
            let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
            assert!(!text.contains("app:example@"), "{}", path.display());
        }
    }
}

#[gpui_kit::test]
fn a_refused_reveal_names_the_permission_and_the_page_keeps_working(cx: &mut TestAppContext) {
    let mut ui = open(FLOOD, FakeCloud::start(), cx);
    open_version(&mut ui, "ingest-key", "1");
    ui.press("r");
    ui.until_text("secretmanager.versions.access");
    assert!(ui.find("secret-value").is_none());
    assert_eq!(says(&mut ui, "version-count"), "1 version");
    ui.press("escape");
    assert!(ui.find("secret-version-panel").is_none());
}

#[gpui_kit::test]
fn a_value_is_revealed_while_read_only_and_production_is_marked(cx: &mut TestAppContext) {
    let mut s = settings(PROD);
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    until_id(&mut ui, "secret-count");
    assert!(!ui.can_edit(PROD));
    open_version(&mut ui, "database-url", "2");
    assert!(ui.find("secret-production").is_some());
    reveal(&mut ui);
    assert_eq!(revealed(&mut ui).as_deref(), Some(ORDERS));
}

#[gpui_kit::test]
fn a_version_that_is_off_offers_no_value(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "payments-api-key", "2");
    assert!(ui.find("reveal-value").is_none() && ui.find("copy-value").is_none());
    assert!(ui.shows("disabled, so its value can't be read"));
    ui.press("r");
    ui.press("cmd-c");
    ui.settle();
    assert_eq!(reads(&mut ui), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_large_value_scrolls_and_a_refresh_keeps_no_value(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "certificate-bundle", "1");
    reveal(&mut ui);
    assert_eq!(revealed(&mut ui).unwrap().len(), 64 * 1024);
    let window = ui.with(|w, _| w.viewport_size());
    let bounds = ui.find("secret-value").unwrap().bounds();
    assert!(bounds.bottom() <= window.height, "{bounds:?} in {window:?}");
    ui.press("cmd-r");
    ui.settle();
    assert!(revealed(&mut ui).is_none());
}

// Changes.

fn editing(ui: &mut Ui, project: &str) {
    let project = project.to_string();
    ui.with(move |_, cx| AppState::set_editing(cx, &project, true));
}

/// A version on screen, in a project that may be changed.
fn changing<'a>(project: &str, secret: &str, number: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings(project);
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    until_id(&mut ui, "secret-count");
    editing(&mut ui, project);
    open_version(&mut ui, secret, number);
    ui
}

fn posts(ui: &Ui, part: &str) -> usize {
    let all = ui.fake.requests();
    let wanted = all.iter().filter(|r| r.starts_with("POST ") && r.contains(part));
    wanted.count()
}

fn question(ui: &mut Ui, button: &str) {
    ui.click(button);
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
}

/// Says yes, with the project typed where that is asked.
fn yes(ui: &mut Ui, typed: Option<&str>) {
    if let Some(name) = typed {
        ui.input(name);
    }
    ui.click("confirm-ok");
}

#[gpui_kit::test]
fn a_read_only_project_is_asked_about_before_a_change(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "1");
    question(&mut ui, "disable-version");
    assert!(ui.shows(&format!("Switch editing on for {PROD}?")));
    assert_eq!(posts(&ui, ":disable"), 0);
}

#[gpui_kit::test]
fn a_change_says_what_will_happen_and_starts_on_cancel(cx: &mut TestAppContext) {
    let mut ui = changing(PROD, "database-url", "1", cx);
    question(&mut ui, "disable-version");
    for part in [
        "Disable version 1 of database-url?",
        "Programs that read this version fail until it is enabled.",
        "This is a production project.",
    ] {
        assert!(ui.shows(part), "{part}");
    }
    assert!(!ui.shows("newest version that is on"));
    assert!(ui.has_keyboard("confirm-cancel"));
    ui.press("enter");
    ui.until_faded();
    assert_eq!(posts(&ui, ":disable"), 0);
}

#[gpui_kit::test]
fn a_version_is_disabled_and_enabled_again(cx: &mut TestAppContext) {
    let mut ui = changing(STAGING, "worker-token-001", "1", cx);
    question(&mut ui, "disable-version");
    yes(&mut ui, None);
    ui.until_text("Disabled version 1 of worker-token-001");
    ui.until("the panel reread", |w, _| w.try_find("enable-version").is_some());
    question(&mut ui, "enable-version");
    assert!(ui.shows("This value can be read again."));
    yes(&mut ui, None);
    ui.until_text("Enabled version 1 of worker-token-001");
    ui.until("the panel reread", |w, _| w.try_find("disable-version").is_some());
    assert_eq!((posts(&ui, ":disable"), posts(&ui, ":enable")), (1, 1));
}

#[gpui_kit::test]
fn disabling_or_destroying_the_newest_version_that_is_on_warns(cx: &mut TestAppContext) {
    let mut ui = changing(PROD, "payments-api-key", "3", cx);
    for button in ["disable-version", "destroy-version"] {
        question(&mut ui, button);
        assert!(ui.shows("This is the newest version that is on."), "{button}");
        ui.press("escape");
        ui.until_faded();
    }
}

#[gpui_kit::test]
fn destroying_in_production_needs_the_name_of_the_secret(cx: &mut TestAppContext) {
    let mut ui = changing(PROD, "database-url", "1", cx);
    question(&mut ui, "destroy-version");
    assert!(ui.shows("Destroy version 1 of database-url?"));
    assert!(ui.shows("The value is removed for good and cannot be brought back."));
    ui.click("confirm-ok");
    ui.settle();
    assert_eq!(posts(&ui, ":destroy"), 0);
    yes(&mut ui, Some(PROD));
    ui.settle();
    assert_eq!(posts(&ui, ":destroy"), 0, "the name of the project is not enough");
    ui.press("cmd-a");
    yes(&mut ui, Some("database-url"));
    ui.until_text("Destroyed version 1 of database-url");
    ui.until("no more changes", |w, _| w.try_find("destroy-version").is_none());
    assert_eq!(posts(&ui, ":destroy"), 1);
}

#[gpui_kit::test]
fn a_delayed_destroy_says_when_and_enabling_cancels_it(cx: &mut TestAppContext) {
    let mut ui = changing(PROD, "session-signing-key", "2", cx);
    question(&mut ui, "destroy-version");
    assert!(ui.shows("This secret waits 30 days first."));
    yes(&mut ui, Some("session-signing-key"));
    ui.until_text("will be destroyed in");
    ui.until("the panel reread", |w, _| w.try_find("enable-version").is_some());
    // Asked for already: it is not offered twice.
    assert!(ui.find("destroy-version").is_none());
    question(&mut ui, "enable-version");
    assert!(ui.shows("The waiting destroy is cancelled."));
    yes(&mut ui, None);
    ui.until("the panel reread", |w, _| w.try_find("destroy-version").is_some());
}

#[gpui_kit::test]
fn a_change_on_old_facts_is_refused_read_again_and_asked_again(cx: &mut TestAppContext) {
    let mut ui = changing(STAGING, "worker-token-001", "1", cx);
    question(&mut ui, "disable-version");
    // Someone else changes it while the question is open.
    let cloud = ui.with(|_, cx| AppState::cloud(cx));
    let secrets = cloud.secrets.clone();
    let _other = cloud.runtime.run(async move {
        secrets
            .change(STAGING, "worker-token-001", 1, cloud_core::secrets::Verb::Disable, "")
            .await
    });
    ui.until_asked(":disable");
    ui.settle();
    let other = cloud.secrets.clone();
    let _back = cloud.runtime.run(async move {
        other
            .change(STAGING, "worker-token-001", 1, cloud_core::secrets::Verb::Enable, "")
            .await
    });
    ui.until_asked(":enable");
    ui.settle();
    yes(&mut ui, None);
    ui.until_text("changed in the meantime");
    // The first question fades while the next one comes.
    ui.until_faded();
    ui.until("asked again", |w, _| w.try_find("confirm-ok").is_some());
    yes(&mut ui, None);
    ui.until_text("Disabled version 1 of worker-token-001");
}

#[gpui_kit::test]
fn a_lost_answer_says_so_and_nothing_is_sent_twice(cx: &mut TestAppContext) {
    let mut ui = changing(STAGING, "worker-token-001", "1", cx);
    ui.fake.fault(Fault::new(":disable", FaultKind::DropAfter));
    question(&mut ui, "disable-version");
    yes(&mut ui, None);
    ui.until_text("may or may not have been disabled");
    // Read again, so the page shows what really happened.
    ui.until("the panel reread", |w, _| w.try_find("enable-version").is_some());
    assert_eq!(posts(&ui, ":disable"), 1);
}

#[gpui_kit::test]
fn a_refused_change_names_the_permission(cx: &mut TestAppContext) {
    let mut ui = changing(STAGING, "worker-token-001", "1", cx);
    ui.fake.fault(Fault::new(":disable", FaultKind::Forbidden));
    question(&mut ui, "disable-version");
    yes(&mut ui, None);
    ui.until_text("secretmanager.versions.disable");
}

#[gpui_kit::test]
fn a_change_on_its_way_cannot_be_sent_again(cx: &mut TestAppContext) {
    let mut ui = changing(STAGING, "worker-token-001", "1", cx);
    ui.fake.fault(Fault::new(":disable", FaultKind::Slow(400)));
    question(&mut ui, "disable-version");
    yes(&mut ui, None);
    ui.until_faded();
    let off = |ui: &mut Ui| ui.find("disable-version").and_then(|b| b.disabled());
    assert_eq!(off(&mut ui), Some(true));
    ui.until_text("Disabled version 1 of worker-token-001");
    assert_eq!(posts(&ui, ":disable"), 1);
}

// Adding a version and creating a secret.

/// The versions of a secret, in a project that may be changed.
fn filling<'a>(project: &str, secret: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings(project);
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    until_id(&mut ui, "secret-count");
    editing(&mut ui, project);
    open_secret(&mut ui, secret);
    ui
}

fn form(ui: &mut Ui, button: &str) {
    ui.click(button);
    ui.until("the form", |w, _| w.try_find("prompt-ok").is_some());
}

/// Sends the form, and waits for the question that follows it.
fn go_on(ui: &mut Ui) {
    ui.click("prompt-ok");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    ui.until_faded();
}

#[gpui_kit::test]
fn a_version_is_added_from_typed_text(cx: &mut TestAppContext) {
    let mut ui = filling(PROD, "database-url", cx);
    form(&mut ui, "add-version");
    ui.input("example-new-value");
    go_on(&mut ui);
    assert!(ui.shows("Add a version to database-url?"));
    assert!(ui.shows("Programs that read “latest” get this value from now on."));
    assert!(ui.shows("This is a production project."));
    assert!(ui.has_keyboard("confirm-cancel"));
    // The question never says the value.
    assert!(!ui.shows("example-new-value"));
    assert_eq!(posts(&ui, ":addVersion"), 0);
    yes(&mut ui, None);
    ui.until_text("Added version 3 to database-url");
    ui.until("the new version", |w, _| {
        w.try_find("version-count")
            .is_some_and(|c| c.label() == Some("3 versions, newest first"))
    });
    assert_eq!(posts(&ui, ":addVersion"), 1);
    assert!(!ui.shows("example-new-value"));
}

#[gpui_kit::test]
fn the_field_of_a_value_is_empty_again_after_use_and_after_closing(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    form(&mut ui, "add-version");
    ui.input("example-left-behind");
    ui.press("escape");
    ui.until_faded();
    form(&mut ui, "add-version");
    ui.click("prompt-ok");
    assert!(ui.shows("The value is empty"));
    ui.input("example-used");
    go_on(&mut ui);
    yes(&mut ui, None);
    ui.until_text("Added version");
    ui.until_faded();
    form(&mut ui, "add-version");
    ui.click("prompt-ok");
    assert!(ui.shows("The value is empty"));
}

#[gpui_kit::test]
fn a_value_that_is_too_large_is_not_sent(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    form(&mut ui, "add-version");
    ui.input(&"x".repeat(64 * 1024 + 1));
    ui.click("prompt-ok");
    assert!(ui.shows("larger than 64 KiB"));
    assert!(ui.find("confirm-ok").is_none());
    assert_eq!(posts(&ui, ":addVersion"), 0);
}

#[gpui_kit::test]
fn a_version_is_added_from_a_file(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("key.bin");
    std::fs::write(&file, [0u8, 1, 2, 255, 254]).unwrap();
    form(&mut ui, "add-version");
    ui.click("value-file");
    ui.cx.simulate_path_prompt_response(|_| Some(vec![file]));
    ui.until_text("key.bin, 5 B");
    go_on(&mut ui);
    yes(&mut ui, None);
    ui.until_text("Added version");
    assert_eq!(posts(&ui, ":addVersion"), 1);
}

#[gpui_kit::test]
fn a_lost_answer_to_an_added_version_is_not_sent_again(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    ui.fake.fault(Fault::new(":addVersion", FaultKind::DropAfter));
    form(&mut ui, "add-version");
    ui.input("example-value");
    go_on(&mut ui);
    yes(&mut ui, None);
    ui.until_text("may or may not have been added");
    assert_eq!(posts(&ui, ":addVersion"), 1);
}

#[gpui_kit::test]
fn a_read_only_project_is_asked_about_before_adding_or_creating(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    question(&mut ui, "create-secret");
    assert!(ui.shows(&format!("Switch editing on for {PROD}?")));
    ui.press("escape");
    ui.until_faded();
    open_secret(&mut ui, "database-url");
    question(&mut ui, "add-version");
    assert!(ui.shows(&format!("Switch editing on for {PROD}?")));
}

#[gpui_kit::test]
fn a_secret_is_created_and_opened(cx: &mut TestAppContext) {
    let mut ui = open(STAGING, FakeCloud::start(), cx);
    editing(&mut ui, STAGING);
    ui.press("cmd-n");
    ui.until("the form", |w, _| w.try_find("prompt-ok").is_some());
    ui.input("reporting key");
    ui.click("prompt-ok");
    assert!(ui.shows("A name has only letters, numbers, - and _"));
    ui.press("cmd-a");
    ui.input("reporting-key");
    go_on(&mut ui);
    assert!(ui.shows("Create reporting-key?"));
    assert!(ui.shows("The name and where it is stored cannot be changed later."));
    assert!(ui.shows("Automatic"));
    assert!(ui.has_keyboard("confirm-cancel"));
    yes(&mut ui, None);
    ui.until_text("Created reporting-key");
    // It holds no value yet, and offers one.
    ui.until("the new secret", |w, _| w.try_find("add-first-version").is_some());
}

#[gpui_kit::test]
fn a_secret_is_created_in_chosen_locations(cx: &mut TestAppContext) {
    let mut ui = open(STAGING, FakeCloud::start(), cx);
    editing(&mut ui, STAGING);
    form(&mut ui, "create-secret");
    ui.input("reporting-key");
    ui.press("tab");
    ui.input("europe-west1, europe-west4");
    go_on(&mut ui);
    assert!(ui.shows("europe-west1, europe-west4"));
    yes(&mut ui, None);
    ui.until_text("Created reporting-key");
    ui.until("the new secret", |w, _| w.try_find("add-first-version").is_some());
    assert!(ui.shows("europe-west1, europe-west4"));
}

#[gpui_kit::test]
fn a_name_that_is_taken_is_said(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    editing(&mut ui, PROD);
    form(&mut ui, "create-secret");
    ui.input("database-url");
    go_on(&mut ui);
    yes(&mut ui, None);
    ui.until_text("There is already a secret called database-url");
}

#[gpui_kit::test]
fn a_secret_with_no_versions_offers_to_add_one(cx: &mut TestAppContext) {
    let mut ui = filling(PROD, "not-yet-filled", cx);
    assert!(ui.shows("No versions"));
    form(&mut ui, "add-first-version");
}

#[gpui_kit::test]
fn a_project_with_no_secrets_offers_to_create_one(cx: &mut TestAppContext) {
    let mut ui = start(EMPTY, FakeCloud::start(), cx);
    ui.until("the empty list", |w, _| w.try_find("create-first-secret").is_some());
    assert!(ui.shows("No secrets"));
    editing(&mut ui, EMPTY);
    form(&mut ui, "create-first-secret");
}

#[gpui_kit::test]
fn a_lost_answer_to_a_new_secret_is_not_sent_again(cx: &mut TestAppContext) {
    let mut ui = open(STAGING, FakeCloud::start(), cx);
    editing(&mut ui, STAGING);
    ui.fake
        .fault(Fault::new("secretId=reporting-key", FaultKind::DropAfter));
    form(&mut ui, "create-secret");
    ui.input("reporting-key");
    go_on(&mut ui);
    yes(&mut ui, None);
    ui.until_text("may or may not have been created");
    assert_eq!(posts(&ui, "secretId="), 1);
}

#[gpui_kit::test]
fn a_file_that_is_too_large_is_not_taken(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("big.bin");
    std::fs::write(&file, vec![1u8; 64 * 1024 + 1]).unwrap();
    form(&mut ui, "add-version");
    ui.click("value-file");
    ui.cx.simulate_path_prompt_response(|_| Some(vec![file]));
    ui.until_text("larger than 64 KiB");
    assert_eq!(posts(&ui, ":addVersion"), 0);
}

#[gpui_kit::test]
fn a_version_on_its_way_cannot_be_added_again(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    ui.fake.fault(Fault::new(":addVersion", FaultKind::Slow(5000)));
    form(&mut ui, "add-version");
    ui.input("example-value");
    go_on(&mut ui);
    yes(&mut ui, None);
    ui.until_text("Adding a version");
    ui.until_faded();
    assert_eq!(ui.find("add-version").and_then(|b| b.disabled()), Some(true));
}

#[gpui_kit::test]
fn a_complaint_goes_away_when_the_field_changes(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    form(&mut ui, "add-version");
    ui.click("prompt-ok");
    assert!(ui.shows("The value is empty"));
    ui.input("example-value");
    assert!(!ui.shows("The value is empty"));
}

#[gpui_kit::test]
fn a_complaint_about_a_name_goes_away_when_it_changes(cx: &mut TestAppContext) {
    let mut ui = open(STAGING, FakeCloud::start(), cx);
    editing(&mut ui, STAGING);
    form(&mut ui, "create-secret");
    ui.click("prompt-ok");
    assert!(ui.shows("Give the secret a name"));
    ui.input("reporting-key");
    assert!(!ui.shows("Give the secret a name"));
}

#[gpui_kit::test]
fn a_value_copied_or_cut_from_its_field_is_not_kept(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    form(&mut ui, "add-version");
    for key in ["cmd-c", "cmd-x"] {
        ui.press("cmd-a");
        ui.input("zq-plain-words");
        ui.press("cmd-a");
        ui.press(key);
        ui.settle();
        assert_eq!(clipboard(&mut ui), "zq-plain-words", "{key}");
        let kept = ui
            .cx
            .update(|cx| AppState::copies(cx).all().iter().any(|c| c.text.contains("zq-plain")));
        assert!(!kept, "{key}: a value is in Copies");
        pass(&mut ui, 46);
        assert_eq!(clipboard(&mut ui), "", "{key}");
    }
}

#[gpui_kit::test]
fn a_value_copied_with_several_cursors_is_not_kept(cx: &mut TestAppContext) {
    let mut ui = filling(STAGING, "worker-token-001", cx);
    form(&mut ui, "add-version");
    for key in ["cmd-c", "cmd-x"] {
        ui.press("cmd-a");
        // An empty first line: the first cursor selects nothing, the one added below does.
        ui.press("backspace");
        ui.press("enter");
        ui.input("zq-plain-words");
        ui.press("cmd-up");
        ui.press("cmd-alt-down");
        ui.press("shift-cmd-right");
        ui.press(key);
        ui.settle();
        assert_eq!(clipboard(&mut ui), "zq-plain-words", "{key}");
        let kept = ui
            .cx
            .update(|cx| AppState::copies(cx).all().iter().any(|c| c.text.contains("zq-plain")));
        assert!(!kept, "{key}: a value is in Copies");
        pass(&mut ui, 46);
        assert_eq!(clipboard(&mut ui), "", "{key}");
    }
}

/// A secret's Access view, read.
fn access<'a>(project: &str, secret: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(project, fake, cx);
    open_secret(&mut ui, secret);
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    ui
}

const CHECKOUT: &str = "checkout@northwind-prod-4481.iam.gserviceaccount.com";

#[gpui_kit::test]
fn the_access_view_lists_who_can_read_add_or_manage(cx: &mut TestAppContext) {
    let mut ui = access(PROD, "payments-api-key", FakeCloud::start(), cx);
    for part in [
        CHECKOUT,
        "contractor@fabrikam.example",
        "mara.lindqvist",
        "etl-runner",
        "Read",
        "Manage",
    ] {
        assert!(ui.shows(part), "{part} is not on screen");
    }
    // Who can only look at names is not in the list.
    assert!(!ui.shows("product-engineers"));
}

#[gpui_kit::test]
fn a_grant_on_the_secret_and_one_from_above_are_told_apart(cx: &mut TestAppContext) {
    let mut ui = access(PROD, "payments-api-key", FakeCloud::start(), cx);
    ui.input("fabrikam");
    assert!(ui.shows("This secret") && !ui.shows("Organisation"));
    ui.press("escape");
    ui.input("etl-runner");
    assert!(ui.shows("This project") && !ui.shows("This secret"));
    ui.press("escape");
    ui.input("platform-admins");
    assert!(ui.shows("Organisation"));
}

#[gpui_kit::test]
fn access_by_everyone_or_by_an_outsider_is_marked(cx: &mut TestAppContext) {
    let mut ui = access(PROD, "public-feature-flags", FakeCloud::start(), cx);
    assert!(ui.shows("Everybody on the internet"));
    assert!(ui.shows("Public"));
    ui.press("escape");
    open_secret(&mut ui, "payments-api-key");
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    ui.input("fabrikam");
    assert!(ui.shows("Outside"));
    ui.press("escape");
    ui.input(CHECKOUT);
    assert!(!ui.shows("Outside") && !ui.shows("Public"));
    // What "outside" goes by is said, with the way to change it.
    assert!(ui.find("own-domains").is_some(), "{:?}", ui.labels());
    assert!(ui.find("set-domains").is_some());
}

#[gpui_kit::test]
fn who_cannot_be_judged_is_not_passed_off_as_an_own_one(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    // Without the list of projects nothing says whose a service account is.
    fake.fault(Fault::new("projects:search", FaultKind::Forbidden));
    let mut ui = access(PROD, "payments-api-key", fake, cx);
    ui.input("checkout");
    assert!(ui.shows("May be outside"), "{:?}", ui.labels());
}

#[gpui_kit::test]
fn a_level_that_cannot_be_read_is_named(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("v3/organizations", FaultKind::Forbidden));
    let mut ui = access(PROD, "payments-api-key", fake, cx);
    assert!(ui.shows("may be incomplete"));
    assert!(ui.shows("Organisation"), "the level is named");
    assert!(ui.shows(CHECKOUT));
}

#[gpui_kit::test]
fn the_access_view_leads_to_the_log_of_who_read_the_secret(cx: &mut TestAppContext) {
    let mut ui = access(PROD, "payments-api-key", FakeCloud::start(), cx);
    ui.click("access-logs");
    ui.until_asked("entries:list");
    ui.settle();
    assert!(ui.shows("AccessSecretVersion"));
    assert!(ui.shows("payments-api-key"));
}

#[gpui_kit::test]
fn the_access_view_sorts_filters_and_copies(cx: &mut TestAppContext) {
    let mut ui = access(PROD, "payments-api-key", FakeCloud::start(), cx);
    let all = rows(&mut ui);
    ui.click_role(Role::ColumnHeader, "Who");
    let mut sorted = all.clone();
    sorted.sort_by_key(|r| r.to_lowercase());
    assert_eq!(rows(&mut ui), sorted);
    ui.press("cmd-f");
    ui.input("fabrikam");
    assert_eq!(rows(&mut ui), ["contractor@fabrikam.example"]);
    assert_eq!(says(&mut ui, "access-count"), format!("1 of {} grants", all.len()));
    ui.press("escape");
    ui.click_role(Role::Row, "contractor@fabrikam.example");
    ui.press("cmd-c");
    assert!(clipboard(&mut ui).contains("contractor@fabrikam.example"));
}

#[gpui_kit::test]
fn access_is_read_when_it_is_opened_and_stays_during_a_refresh(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    let mut ui = open(PROD, fake, cx);
    open_secret(&mut ui, "payments-api-key");
    assert!(!ui.fake.requests().iter().any(|r| r.contains("getIamPolicy")));
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    let asked = |ui: &Ui| ui.fake.requests().iter().filter(|r| r.contains("getIamPolicy")).count();
    let before = asked(&ui);
    ui.fake.fault(Fault::new("getIamPolicy", FaultKind::Slow(5000)));
    ui.press("cmd-r");
    ui.until_asked("getIamPolicy");
    ui.settle();
    assert!(ui.shows(CHECKOUT));
    assert!(asked(&ui) > before, "it was not read again");
}

#[gpui_kit::test]
fn a_shown_value_does_not_follow_to_the_access_view(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_version(&mut ui, "database-url", "2");
    reveal(&mut ui);
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    assert!(revealed(&mut ui).is_none());
    // What copies a value on the other view copies a row here.
    ui.click_role(Role::Row, "mara.lindqvist@northwind.example");
    assert!(!ui.shows("Enter or a double click opens it"), "a grant opens nothing");
    ui.press("cmd-c");
    ui.settle();
    assert!(!clipboard(&mut ui).contains("app:example@"), "{}", clipboard(&mut ui));
    assert!(clipboard(&mut ui).contains('@'), "{}", clipboard(&mut ui));
    ui.click_role(Role::Tab, "Versions");
    until_id(&mut ui, "version-count");
    assert!(revealed(&mut ui).is_none());
}

fn in_columns<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings(PROD);
    s.set_tool_state(PROD, "secrets", serde_json::json!({}));
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    until_id(&mut ui, "secret-count");
    ui
}

/// Picks a secret, then one of its versions, each with one click.
fn pick(ui: &mut Ui, secret: &str, version: &str) {
    ui.click_role(Role::Row, secret);
    until_id(ui, "version-count");
    ui.click_role(Role::Row, version);
    until_id(ui, "secret-version-panel");
}

#[gpui_kit::test]
fn the_versions_stand_in_a_column_beside_the_secrets(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    assert!(ui.find("column-0").is_some(), "columns are the default");
    assert!(ui.labels_of(Role::ColumnHeader).is_empty(), "there is no table");
    ui.click_role(Role::Row, "payments-api-key");
    until_id(&mut ui, "version-count");
    assert!(ui.find("column-1").is_some(), "the versions beside the secrets");
    // Until a version is picked, the rest says what the secret is.
    assert!(ui.shows("team=payments") && ui.shows("No version chosen"));
    ui.click_role(Role::Row, "Version 3, latest");
    until_id(&mut ui, "secret-version-panel");
    assert!(ui.find("column-0").is_some() && ui.find("column-1").is_some());
}

#[gpui_kit::test]
fn a_shown_value_goes_when_another_line_is_picked_in_a_column(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    pick(&mut ui, "database-url", "Version 2, latest");
    reveal(&mut ui);
    ui.click_role(Role::Row, "Version 1");
    ui.settle();
    assert_eq!(revealed(&mut ui), None, "another version");
    ui.click_role(Role::Row, "Version 2, latest");
    ui.settle();
    assert_eq!(revealed(&mut ui), None, "not shown again by itself");
    reveal(&mut ui);
    ui.click_role(Role::Row, "payments-api-key");
    until_id(&mut ui, "version-count");
    assert_eq!(revealed(&mut ui), None, "another secret");
    pick(&mut ui, "database-url", "Version 2, latest");
    assert_eq!(revealed(&mut ui), None, "not shown again by itself");
}

#[gpui_kit::test]
fn the_access_view_keeps_the_secrets_beside_it(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    pick(&mut ui, "database-url", "Version 2, latest");
    reveal(&mut ui);
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    assert_eq!(revealed(&mut ui), None);
    assert!(ui.find("column-0").is_some() && ui.find("column-1").is_none());
    // Straight to another secret from there.
    ui.click_role(Role::Row, "payments-api-key");
    until_id(&mut ui, "version-count");
    assert!(ui.find("column-1").is_some());
    let shown = ui.labels_of(Role::Row);
    assert!(shown.iter().any(|l| l == "Version 3, latest"), "{shown:?}");
}

#[gpui_kit::test]
fn the_list_of_secrets_is_one_click_away_and_stays(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    ui.click_label("List");
    ui.until("the table", |w, _| w.try_find("column-0").is_none());
    assert!(!ui.labels_of(Role::ColumnHeader).is_empty());
    open_secret(&mut ui, "payments-api-key");
    assert!(ui.find("column-0").is_none(), "kept on the next page");
    assert_eq!(rows(&mut ui), ["3", "2", "1"]);
    ui.click_label("Columns");
    ui.until("columns again", |w, _| w.try_find("column-1").is_some());
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    ui.click_label("List");
    ui.until("the table", |w, _| w.try_find("column-0").is_none());
}

#[gpui_kit::test]
fn the_copy_key_on_a_version_in_a_column_copies_its_value(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    pick(&mut ui, "database-url", "Version 2, latest");
    ui.press("cmd-c");
    ui.until("the value on the clipboard", |_, cx| {
        let held = cx.read_from_clipboard().and_then(|c| c.text());
        held.is_some_and(|t| t == "postgres://app:example@db.northwind.example/orders")
    });
}

#[gpui_kit::test]
fn escape_on_a_version_in_a_column_hides_the_value_first(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    pick(&mut ui, "database-url", "Version 2, latest");
    reveal(&mut ui);
    ui.press("escape");
    assert!(ui.find("secret-value").is_none(), "hidden");
    assert!(ui.find("secret-version-panel").is_some(), "and still on the version");
}

#[gpui_kit::test]
fn the_copy_key_after_picking_the_secret_again_reads_no_value(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    pick(&mut ui, "database-url", "Version 2, latest");
    ui.click_role(Role::Row, "database-url");
    ui.press("cmd-c");
    ui.settle();
    assert!(reads(&mut ui).is_empty(), "no version is chosen any more");
}

/// Opens a version the way somebody does who never leaves the keyboard.
fn by_keyboard<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.input("payments");
    ui.press("enter");
    until_id(&mut ui, "version-count");
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "secret-version-panel");
    ui.settle();
    ui
}

#[gpui_kit::test]
fn a_version_opened_by_keyboard_takes_the_reveal_key(cx: &mut TestAppContext) {
    let mut ui = by_keyboard(cx);
    reveal(&mut ui);
    assert!(revealed(&mut ui).is_some());
}

#[gpui_kit::test]
fn a_version_opened_by_keyboard_takes_the_copy_key(cx: &mut TestAppContext) {
    let mut ui = by_keyboard(cx);
    ui.press("cmd-c");
    ui.until_text("Copied version");
    assert!(!clipboard(&mut ui).is_empty());
    assert!(ui.shows("of payments-api-key. It leaves the clipboard in 45 seconds"));
}

#[gpui_kit::test]
fn the_search_everywhere_offers_what_can_be_done_to_the_open_version(cx: &mut TestAppContext) {
    let mut ui = changing(PROD, "database-url", "2", cx);
    for (words, then) in [
        ("Reveal the value", "secret-value"),
        ("Disable version 2", "confirm-ok"),
    ] {
        ui.press("cmd-k");
        ui.input(words);
        ui.settle();
        ui.press("enter");
        ui.until(words, |w, _| w.try_find(then).is_some());
    }
}

#[gpui_kit::test]
fn the_search_everywhere_goes_to_who_has_access_and_back(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    open_secret(&mut ui, "database-url");
    ui.press("cmd-k");
    ui.input("Access to this secret");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "access-count");
    ui.press("cmd-k");
    ui.input("Versions of this secret");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "version-count");
}

#[gpui_kit::test]
fn disabling_a_version_names_the_alias_that_stops_working(cx: &mut TestAppContext) {
    let mut ui = changing(PROD, "payments-api-key", "3", cx);
    question(&mut ui, "disable-version");
    assert!(ui.shows("Programs that read it as “stable” fail too."));
}

#[gpui_kit::test]
fn a_version_in_a_column_says_how_old_it_is(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    ui.click_role(Role::Row, "payments-api-key");
    until_id(&mut ui, "version-count");
    assert!(ui.shows("Enabled, "), "{:?}", ui.labels());
}

fn small(ui: &mut Ui) {
    ui.cx.simulate_window_resize(ui.window, size(px(1000.), px(700.)));
    ui.settle();
}

#[gpui_kit::test]
fn a_small_window_gives_access_the_room_of_the_secrets(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    small(&mut ui);
    ui.click_role(Role::Row, "payments-api-key");
    until_id(&mut ui, "version-count");
    assert!(ui.find("column-1").is_some(), "versions still stand beside the secrets");
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    assert!(ui.find("column-0").is_none());
    assert!(ui.shows("Secret Accessor"));
    assert!(!ui.shows("Secret Manager Secret Accessor"));
}

#[gpui_kit::test]
fn large_text_in_a_small_window_drops_the_secrets_column(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    small(&mut ui);
    ui.click_role(Role::Row, "payments-api-key");
    until_id(&mut ui, "version-count");
    for _ in 0..3 {
        ui.press("cmd-=");
    }
    ui.settle();
    assert!(ui.find("column-1").is_none(), "only the versions are left");
    assert!(ui.shows("Version 3"));
}

#[gpui_kit::test]
fn return_in_the_name_of_a_new_secret_goes_on(cx: &mut TestAppContext) {
    let mut ui = changing_list(cx);
    form(&mut ui, "create-secret");
    ui.input("example-new-secret");
    ui.press("enter");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
}

/// The list, in a project that may be changed.
fn changing_list<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    editing(&mut ui, PROD);
    ui
}

#[gpui_kit::test]
fn an_added_version_is_chosen_and_the_one_still_on_is_named(cx: &mut TestAppContext) {
    let mut ui = filling(PROD, "database-url", cx);
    form(&mut ui, "add-version");
    ui.input("example-new-value");
    go_on(&mut ui);
    yes(&mut ui, None);
    ui.until_text("Added version 3 to database-url. Version 2 is still on.");
    until_id(&mut ui, "secret-version-panel");
    ui.until("the new one is chosen", |w, _| {
        w.try_find("panel-title")
            .is_some_and(|t| t.label() == Some("Version 3"))
    });
}

#[gpui_kit::test]
fn a_version_opened_by_a_click_takes_the_copy_key(cx: &mut TestAppContext) {
    // In a column the same keys copy the line. A click must take the keyboard to the version.
    let mut ui = in_columns(cx);
    pick(&mut ui, "payments-api-key", "Version 3, latest");
    ui.settle();
    ui.press("cmd-c");
    ui.until_text("Copied version 3 of payments-api-key");
}

#[gpui_kit::test]
fn the_reveal_key_works_after_adding_a_version(cx: &mut TestAppContext) {
    let mut ui = filling(PROD, "database-url", cx);
    form(&mut ui, "add-version");
    ui.input("example-new-value");
    go_on(&mut ui);
    yes(&mut ui, None);
    ui.until_text("Added version 3 to database-url");
    until_id(&mut ui, "secret-version-panel");
    ui.settle();
    ui.press("r");
    until_id(&mut ui, "secret-value");
}

#[gpui_kit::test]
fn the_reveal_key_works_after_a_look_at_another_tool(cx: &mut TestAppContext) {
    let mut ui = by_keyboard(cx);
    ui.press("cmd-3");
    ui.settle();
    ui.press("cmd-7");
    until_id(&mut ui, "secret-version-panel");
    ui.settle();
    ui.press("r");
    until_id(&mut ui, "secret-value");
}

#[gpui_kit::test]
fn coming_back_from_access_leaves_the_keyboard_on_the_versions(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    pick(&mut ui, "payments-api-key", "Version 3, latest");
    ui.click_role(Role::Tab, "Access");
    ui.settle();
    ui.click_role(Role::Tab, "Versions");
    ui.settle();
    // A letter typed now would search, and hide the versions.
    ui.press("r");
    ui.settle();
    assert!(ui.shows("3 versions, newest first"));
    // The keyboard is on the versions: the arrows and Return choose one.
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "secret-version-panel");
}

#[gpui_kit::test]
fn command_return_goes_on_from_the_value_of_a_new_version(cx: &mut TestAppContext) {
    let mut ui = filling(PROD, "database-url", cx);
    form(&mut ui, "add-version");
    ui.input("example-new-value");
    ui.press("cmd-enter");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
}

#[gpui_kit::test]
fn the_search_everywhere_names_the_secret_it_acts_on(cx: &mut TestAppContext) {
    let mut ui = changing(PROD, "database-url", "2", cx);
    ui.press("cmd-k");
    ui.input("version 2");
    for words in [
        "Reveal the value of version 2 of database-url",
        "Copy the value of version 2 of database-url",
        "Disable version 2 of database-url",
    ] {
        assert!(ui.shows(words), "{words}");
    }
}

#[gpui_kit::test]
fn a_version_is_not_acted_on_from_another_tool(cx: &mut TestAppContext) {
    let mut ui = by_keyboard(cx);
    ui.press("cmd-3");
    ui.settle();
    ui.press("cmd-k");
    ui.input("value of version");
    ui.settle();
    assert!(!ui.shows("Reveal the value of version"));
}

#[gpui_kit::test]
fn the_word_access_leads_to_who_has_access_to_the_open_secret(cx: &mut TestAppContext) {
    let mut ui = by_keyboard(cx);
    // Another tool is opened once, so that it offers its own pages.
    ui.press("cmd-3");
    ui.settle();
    ui.press("cmd-7");
    ui.settle();
    ui.press("cmd-k");
    ui.input("access");
    ui.press("enter");
    until_id(&mut ui, "access-count");
}

#[gpui_kit::test]
fn an_empty_page_has_one_button_that_adds(cx: &mut TestAppContext) {
    let mut ui = filling(PROD, "not-yet-filled", cx);
    until_id(&mut ui, "add-first-version");
    assert!(ui.find("add-version").is_none());
}

#[gpui_kit::test]
fn an_empty_project_has_one_button_that_creates(cx: &mut TestAppContext) {
    let mut ui = start(EMPTY, FakeCloud::start(), cx);
    ui.until("the empty list", |w, _| w.try_find("create-first-secret").is_some());
    assert!(ui.find("create-secret").is_none());
}

#[gpui_kit::test]
fn an_unread_project_and_what_is_above_it_are_said_in_one_sentence(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new("cloudresourcemanager", FaultKind::Forbidden));
    open_secret(&mut ui, "payments-api-key");
    ui.click_role(Role::Tab, "Access");
    ui.until_text("Not read: this project, and the folders and organisation above it.");
}

#[gpui_kit::test]
fn one_step_larger_text_in_a_small_window_drops_the_whole_secrets_column(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    small(&mut ui);
    ui.click_role(Role::Row, "payments-api-key");
    until_id(&mut ui, "version-count");
    ui.press("cmd-=");
    ui.settle();
    assert!(ui.find("column-1").is_none(), "no column is shown in part");
}

#[gpui_kit::test]
fn the_column_of_secrets_says_only_the_names(cx: &mut TestAppContext) {
    // Before a secret is chosen, the first column is the only one.
    let mut ui = in_columns(cx);
    assert!(ui.find("under").is_none(), "{:?}", ui.labels());
}

// After the third review

#[gpui_kit::test]
fn an_account_of_google_is_listed_without_the_shared_ending(cx: &mut TestAppContext) {
    let mut ui = access(PROD, "payments-api-key", FakeCloud::start(), cx);
    let cells = ui.labels_of(Role::Cell);
    // What stands in the cell, then the whole of it, which is copied and read out.
    for (shown, whole) in [
        ("checkout@northwind-prod-4481", CHECKOUT),
        (
            "100000-compute@developer",
            "100000-compute@developer.gserviceaccount.com",
        ),
    ] {
        let cell = format!("{shown}, {whole}");
        assert!(cells.contains(&cell), "{cell} not in {cells:?}");
    }
    // The whole address still finds the account.
    ui.input(CHECKOUT);
    let found = ui.labels_of(Role::Cell);
    let cell = format!("checkout@northwind-prod-4481, {CHECKOUT}");
    assert!(found.contains(&cell), "{found:?}");
    assert!(!found.iter().any(|c| c.starts_with("100000-compute")), "{found:?}");
}

#[gpui_kit::test]
fn the_organisation_is_not_named_where_there_is_only_one(cx: &mut TestAppContext) {
    let mut ui = access(PROD, "payments-api-key", FakeCloud::start(), cx);
    ui.input("platform-admins");
    assert!(ui.shows("Organisation"));
    assert!(!ui.shows("Organisation northwind"), "{:?}", ui.labels());
}

#[gpui_kit::test]
fn a_message_in_a_small_window_leaves_the_buttons_of_a_long_value_free(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    small(&mut ui);
    pick(&mut ui, "certificate-bundle", "Version 1, latest");
    reveal(&mut ui);
    ui.press("cmd-c");
    ui.until("the message below the buttons", |w, _| {
        let buttons = ["disable-version", "destroy-version"];
        let buttons: Vec<_> = buttons.into_iter().filter_map(|b| w.try_find(b)).collect();
        let note = w.try_find("notice");
        buttons.len() == 2 && note.is_some_and(|n| buttons.iter().all(|b| b.bounds().bottom() <= n.bounds().top()))
    });
}

#[gpui_kit::test]
fn the_page_of_a_secret_says_the_count_below_and_does_not_repeat_its_name(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    ui.click_role(Role::Row, "payments-api-key");
    until_id(&mut ui, "version-count");
    assert!(ui.find("secrets-bar-name").is_none(), "the path already names it");
    let header = ui.find("secrets-bar").unwrap().bounds();
    let count = ui.find("version-count").unwrap().bounds();
    assert!(count.top() > header.bottom(), "the count is below the list");
}

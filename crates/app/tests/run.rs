//! Cloud Run as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, LOCKED, PROD, STAGING};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Role, TestAppContext};
use std::time::Duration;
use support::{Ui, settings_for};

fn settings(project: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("run".into());
    // Never into the real Downloads folder.
    s.download_folder = Some(tempfile::tempdir().unwrap().keep().display().to_string());
    s
}

fn start<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    Ui::start(settings(project), None, fake, cx)
}

/// Waits until this is on screen and nothing is being read again.
fn until_id(ui: &mut Ui, id: &'static str) {
    ui.until(id, |w, _| {
        w.try_find(id).is_some() && w.try_find("refreshing").is_none()
    });
}

/// The services of a project, read.
fn open<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = start(project, fake, cx);
    until_id(&mut ui, "service-count");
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

fn search(ui: &mut Ui, text: &str) {
    ui.press("cmd-f");
    ui.press("cmd-a");
    ui.input(text);
}

#[gpui_kit::test]
fn the_services_of_every_region_are_listed_failed_first(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    assert_eq!(
        says(&mut ui, "service-count"),
        "120 services in 4 regions, failed first"
    );
    assert_eq!(
        rows(&mut ui)[..2],
        ["orders-api", "search-api"],
        "failed, then deploying"
    );
    assert!(ui.shows("ago") || ui.shows("yesterday"), "the last change");
    for part in ["Failed", "us-central1", "Deploying"] {
        assert!(ui.shows(part), "{part}");
    }
}

#[gpui_kit::test]
fn the_search_finds_a_service_and_says_how_many(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    search(&mut ui, "checkout");
    assert_eq!(rows(&mut ui), ["checkout-api"]);
    assert_eq!(says(&mut ui, "service-count"), "1 of 120 services");
    assert!(ui.shows("canary") || ui.shows("70%"), "the split of traffic");
    search(&mut ui, "australia");
    assert!(says(&mut ui, "service-count").ends_with(" of 120 services"));
    assert!(!rows(&mut ui).contains(&"checkout-api".to_string()), "found by region");
    search(&mut ui, "nothing-like-this");
    assert!(ui.shows("No service matches"));
    ui.press("escape");
    assert_eq!(
        says(&mut ui, "service-count"),
        "120 services in 4 regions, failed first"
    );
}

#[gpui_kit::test]
fn the_address_of_the_chosen_service_is_copied(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    search(&mut ui, "checkout");
    ui.click_role(Role::Row, "checkout-api");
    ui.press("cmd-c");
    let copied = clipboard(&mut ui);
    assert!(copied.starts_with("https://checkout-api-"), "{copied}");
    assert!(copied.ends_with(".europe-west1.run.app"), "{copied}");
}

#[gpui_kit::test]
fn a_region_that_can_not_be_read_is_named(cx: &mut TestAppContext) {
    let mut ui = open(STAGING, FakeCloud::start(), cx);
    assert_eq!(rows(&mut ui).len(), 2);
    assert!(ui.shows("australia-southeast1"));
    assert_eq!(
        says(&mut ui, "service-count"),
        "At least 2 services in 1 region, failed first"
    );
}

#[gpui_kit::test]
fn empty_refused_and_failing_are_told_apart(cx: &mut TestAppContext) {
    let mut ui = start(EMPTY, FakeCloud::start(), cx);
    ui.until("empty", |w, _| w.try_find("copy-create").is_some());
    assert!(ui.shows("No services"));
    drop(ui);
}

#[gpui_kit::test]
fn a_project_without_permission_says_which(cx: &mut TestAppContext) {
    let mut ui = start(LOCKED, FakeCloud::start(), cx);
    ui.until("refused", |w, _| w.try_find("run-barred").is_some());
    assert!(ui.shows("run.services.list"));
}

#[gpui_kit::test]
fn a_failure_is_never_an_empty_list_and_can_be_tried_again(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("run.googleapis.com", FaultKind::Unavailable));
    let mut ui = start(PROD, fake, cx);
    ui.until("the failure", |w, _| w.try_find("run-error").is_some());
    assert!(!ui.shows("No services"));
    ui.fake.clear_faults();
    ui.press("cmd-r");
    until_id(&mut ui, "service-count");
}

#[gpui_kit::test]
fn jobs_have_their_own_list_with_the_failed_first(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.click_label("Jobs");
    until_id(&mut ui, "job-count");
    let all = rows(&mut ui);
    assert_eq!(all.len(), 5);
    assert_eq!(all[..2], ["invoice-run", "resize-images"]);
    for part in ["Failed", "Running", "Never ran", "Succeeded"] {
        assert!(ui.shows(part), "{part}");
    }
}

#[gpui_kit::test]
fn the_search_everywhere_finds_services_and_jobs(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("cmd-k");
    ui.input("invoice-run");
    assert!(ui.shows("Job · europe-west1"));
}

/// The page of one service, opened from the list.
fn open_service<'a>(name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    search(&mut ui, name);
    ui.click_role(Role::Row, name);
    ui.press("enter");
    until_id(&mut ui, "run-service");
    ui
}

#[gpui_kit::test]
fn a_service_shows_its_state_address_traffic_and_tags(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    for part in [
        "Ready",
        "europe-west1",
        "Serves 70%",
        "Serves 20%",
        "Tag previous",
        "Tag canary",
        "@northwind",
        "ago by ",
        "---checkout-api",
    ] {
        assert!(ui.shows(part), "{part}");
    }
    ui.press("cmd-c");
    assert!(clipboard(&mut ui).ends_with(".europe-west1.run.app"));
    ui.press("escape");
    until_id(&mut ui, "service-count");
}

#[gpui_kit::test]
fn a_failed_service_says_why(cx: &mut TestAppContext) {
    let mut ui = open_service("orders-api", cx);
    assert!(ui.shows("failed to start and listen on the port"));
    assert!(ui.shows("never became ready"));
}

#[gpui_kit::test]
fn a_deployment_in_progress_says_what_serves_meanwhile(cx: &mut TestAppContext) {
    let mut ui = open_service("search-api", cx);
    assert!(ui.shows("being deployed"));
    assert!(ui.shows("serves meanwhile"));
}

#[gpui_kit::test]
fn revisions_are_listed_newest_first_with_their_traffic(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    ui.click_label("Revisions");
    until_id(&mut ui, "revision-count");
    assert_eq!(says(&mut ui, "revision-count"), "9 revisions, newest first");
    let all = rows(&mut ui);
    assert!(all[0].starts_with("checkout-api-00009"), "{all:?}");
    assert!(ui.shows("checkout-api:v1.9"), "the image");
    for part in ["70%", "previous", "canary", "Ready"] {
        assert!(ui.shows(part), "{part}");
    }
}

#[gpui_kit::test]
fn hundreds_of_revisions_are_all_counted(cx: &mut TestAppContext) {
    let mut ui = open_service("ledger-sync", cx);
    ui.click_label("Revisions");
    until_id(&mut ui, "revision-count");
    assert_eq!(says(&mut ui, "revision-count"), "300 revisions, newest first");
    // Only what is in sight is drawn, so scrolling costs the same however many there are.
    assert!(rows(&mut ui).len() < 80, "{}", rows(&mut ui).len());
}

#[gpui_kit::test]
fn the_logs_of_a_service_open_in_the_logs_tool(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    ui.press("cmd-l");
    ui.until("the logs", |w, _| w.try_find("run-service").is_none());
    assert_eq!(ui.settings().last_tool.as_deref(), Some("logging"));
    assert!(ui.shows("checkout-api"), "the filter names the service");
}

#[gpui_kit::test]
fn cmd_k_opens_the_page_of_a_service(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("cmd-k");
    ui.input("orders-api");
    ui.press("enter");
    until_id(&mut ui, "run-service");
    assert!(ui.shows("never became ready"));
}

const TOKEN: &str = "not-a-real-token-4481";

fn settings_of<'a>(name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open_service(name, cx);
    ui.click_label("Settings");
    ui.until("the settings", |w, _| w.try_find("run-settings").is_some());
    ui
}

fn wait(ui: &mut Ui, secs: u64) {
    ui.cx.executor().advance_clock(Duration::from_secs(secs));
    ui.cx.run_until_parked();
}

#[gpui_kit::test]
fn a_secret_looking_value_is_covered_until_asked_for_and_covers_itself(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    assert!(ui.shows("PAYMENTS_API_TOKEN"));
    assert!(!ui.shows(TOKEN));
    ui.click("reveal-payments_api_token");
    assert!(ui.shows(TOKEN));
    wait(&mut ui, 31);
    assert!(!ui.shows(TOKEN));
    ui.click("reveal-payments_api_token");
    ui.click("reveal-payments_api_token");
    assert!(!ui.shows(TOKEN), "hidden again by hand");
}

/// The top of what has this id, from the top of the window.
fn top(ui: &mut Ui, id: &str) -> f32 {
    let found = ui.find(id).unwrap_or_else(|| panic!("{id} is not on screen"));
    f32::from(found.bounds().top())
}

fn small(ui: &mut Ui) {
    let size = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, size);
    ui.settle();
}

#[gpui_kit::test]
fn the_settings_are_walked_and_copied_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    small(&mut ui);
    let first = "settings-container";
    let start = top(&mut ui, first);
    ui.press("cmd-c");
    let copied = clipboard(&mut ui);
    assert!(!copied.is_empty(), "the first setting is chosen from the start");
    ui.press("down");
    ui.press("cmd-c");
    assert_ne!(clipboard(&mut ui), copied, "an arrow chooses the next one");
    ui.press("end");
    assert!(top(&mut ui, first) < start, "the list follows the keyboard");
    ui.press("home");
    assert_eq!(top(&mut ui, first), start);
    ui.press("pagedown");
    assert!(top(&mut ui, first) < start, "a page key scrolls");
}

#[gpui_kit::test]
fn a_covered_setting_is_shown_and_copied_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    for _ in 0..40 {
        ui.press("cmd-c");
        if clipboard(&mut ui) == TOKEN {
            break;
        }
        ui.press("down");
    }
    assert_eq!(clipboard(&mut ui), TOKEN);
    assert!(!ui.shows(TOKEN), "copying does not show it");
    ui.press("enter");
    assert!(ui.shows(TOKEN));
}

#[gpui_kit::test]
fn the_overview_scrolls_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    graph(&mut ui, "run-graph-requests");
    small(&mut ui);
    let graph = "run-graph-requests";
    let start = top(&mut ui, graph);
    ui.press("down");
    let line = start - top(&mut ui, graph);
    assert!(line > 0., "an arrow scrolls a line");
    ui.press("pagedown");
    assert!(start - top(&mut ui, graph) > line, "and a page key more");
    ui.press("home");
    assert_eq!(top(&mut ui, graph), start);
}

#[gpui_kit::test]
fn a_covered_value_is_copied_only_when_asked_and_leaves_the_clipboard(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    ui.with(|w, cx| w.hover("setting-variable-payments_api_token", cx));
    ui.click("copy-payments_api_token");
    assert_eq!(clipboard(&mut ui), TOKEN);
    assert!(!ui.shows(TOKEN));
    wait(&mut ui, 46);
    assert_eq!(clipboard(&mut ui), "");
}

#[gpui_kit::test]
fn a_pointer_to_a_secret_is_shown_by_name_and_version(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    assert!(ui.shows("Secret orders-database-password, version"));
}

fn revisions_of<'a>(name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open_service(name, cx);
    ui.click_label("Revisions");
    until_id(&mut ui, "revision-count");
    ui
}

fn choose(ui: &mut Ui, number: &str) {
    search(ui, number);
    let row = rows(ui)[0].clone();
    ui.click_role(Role::Row, &row);
}

#[gpui_kit::test]
fn enter_compares_a_revision_with_the_one_before(cx: &mut TestAppContext) {
    let mut ui = revisions_of("checkout-api", cx);
    let all = rows(&mut ui);
    let eighth = all[1].clone();
    ui.click_role(Role::Row, &eighth);
    ui.press("enter");
    ui.until("the comparison", |w, _| w.try_find("run-compare").is_some());
    for part in ["NEW_BASKET", "Added", "LEGACY_MODE", "Removed"] {
        assert!(ui.shows(part), "{part}");
    }
    assert!(
        ui.find("compare-variable-payments_api_token").is_none(),
        "what is the same is left out"
    );
    ui.press("escape");
    until_id(&mut ui, "revision-count");
}

#[gpui_kit::test]
fn two_chosen_revisions_are_compared(cx: &mut TestAppContext) {
    let mut ui = revisions_of("checkout-api", cx);
    choose(&mut ui, "00006");
    ui.click("run-mark");
    assert!(ui.shows("Choose a second revision"));
    choose(&mut ui, "00009");
    ui.press("enter");
    ui.until("the comparison", |w, _| w.try_find("run-compare").is_some());
    for part in ["Memory", "512Mi", "1Gi", "Most instances", "Changed"] {
        assert!(ui.shows(part), "{part}");
    }
    assert!(!ui.shows(TOKEN));
}

fn open_job<'a>(name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("cmd-k");
    ui.input(name);
    ui.press("enter");
    until_id(&mut ui, "run-count");
    ui
}

fn open_first(ui: &mut Ui) {
    let first = rows(ui)[0].clone();
    ui.click_role(Role::Row, &first);
    ui.press("enter");
}

#[gpui_kit::test]
fn a_job_lists_its_runs_newest_first_with_what_came_of_them(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    assert!(says(&mut ui, "run-count").starts_with("3 runs, newest first"));
    let all = rows(&mut ui);
    assert_eq!(all[0], "invoice-run-b3hzc");
    for counts in ["7 of 10 succeeded, 3 failed", "10 of 10 succeeded"] {
        assert!(ui.shows(counts), "{counts}");
    }
    assert!(ui.shows("3 of 10 tasks failed"));
    ui.press("escape");
    until_id(&mut ui, "job-count");
}

#[gpui_kit::test]
fn a_run_shows_its_failed_tasks_first_with_the_exit_code_and_why(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    open_first(&mut ui);
    until_id(&mut ui, "task-count");
    assert!(says(&mut ui, "task-count").starts_with("10 tasks, failed first"));
    assert_eq!(rows(&mut ui)[0], "Task 7");
    assert!(ui.shows("Exit code"));
    for part in ["Failed", "could not reach the accounting system"] {
        assert!(ui.shows(part), "{part}");
    }
    ui.press("escape");
    until_id(&mut ui, "run-count");
}

#[gpui_kit::test]
fn a_job_that_never_ran_says_so(cx: &mut TestAppContext) {
    let mut ui = open_job("cleanup-temp", cx);
    assert!(ui.shows("This job never ran"));
}

#[gpui_kit::test]
fn the_logs_of_a_run_open_in_the_logs_tool(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    let first = rows(&mut ui)[0].clone();
    ui.click_role(Role::Row, &first);
    ui.click("run-logs");
    ui.until("the logs", |w, _| w.try_find("logs").is_some());
    assert!(ui.shows("invoice-run-b3hzc"));
}

#[gpui_kit::test]
fn a_job_has_its_settings(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    ui.click_label("Settings");
    until_id(&mut ui, "run-settings");
    // The list is longer than the window.
    for id in [
        "settings-running",
        "setting-running-tasks-at-once",
        "setting-running-retries",
        "setting-variable-payments_api_token",
    ] {
        assert!(ui.find(id).is_some(), "{id}");
    }
    assert!(!ui.shows(TOKEN));
}

fn open_access<'a>(name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open_service(name, cx);
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    ui
}

#[gpui_kit::test]
fn a_service_says_who_can_call_it_and_who_can_change_it(cx: &mut TestAppContext) {
    let mut ui = open_access("checkout-api", cx);
    for part in [
        "support@northwind.example",
        "priya@northwind.example",
        "Call",
        "This service",
    ] {
        assert!(ui.shows(part), "{part}: {:?}", rows(&mut ui));
    }
    assert!(ui.find("access-public").is_none());
}

#[gpui_kit::test]
fn a_service_that_anybody_can_call_says_so(cx: &mut TestAppContext) {
    let mut ui = open_access("storefront-web", cx);
    assert!(says(&mut ui, "access-public").contains("anybody who can reach"));
    assert!(ui.shows("Public"), "{:?}", rows(&mut ui));
    assert!(!ui.shows("Unknown"), "the role of the public was not read");
}

fn graph(ui: &mut Ui, id: &'static str) -> String {
    for _ in 0..200 {
        until_id(ui, id);
        let said = says(ui, id);
        if !said.ends_with("Reading") {
            return said;
        }
        ui.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{id} is still being read");
}

#[gpui_kit::test]
fn the_overview_shows_how_a_service_has_been_doing(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    for (id, unit) in [
        ("run-graph-requests", "a second"),
        ("run-graph-errors", "a second"),
        ("run-graph-latency", "ms"),
        ("run-graph-instances", "highest"),
    ] {
        let said = graph(&mut ui, id);
        assert!(said.contains("Latest") && said.contains(unit), "{said}");
    }
    ui.click_role(Role::Tab, "6 hours");
    assert!(graph(&mut ui, "run-graph-requests").contains("Latest"));
    assert!(ui.shows("6 hours ago"));
    ui.click_role(Role::Tab, "24 hours");
    assert!(graph(&mut ui, "run-graph-requests").contains("Latest"));
    assert!(ui.shows("24 hours ago"));
}

#[gpui_kit::test]
fn a_service_with_no_requests_says_so_instead_of_drawing_nothing(cx: &mut TestAppContext) {
    let mut ui = open_service("search-api", cx);
    assert!(graph(&mut ui, "run-graph-requests").ends_with("Nothing in this time"));
}

#[gpui_kit::test]
fn the_settings_of_a_second_container_are_told_apart_and_covered(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    assert!(ui.find("setting-variable-export_token-of-metrics-agent").is_some());
    assert!(ui.shows("EXPORT_TOKEN of metrics-agent"));
    assert!(!ui.shows("not-a-real-agent-token-4481"));
}

#[gpui_kit::test]
fn cmd_8_opens_cloud_run_on_the_page_that_was_left(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    ui.press("cmd-7");
    ui.until("the secrets", |w, _| w.try_find("run-service").is_none());
    ui.press("cmd-8");
    until_id(&mut ui, "run-service");
    assert!(ui.shows("Serves 70%"));
    ui.click("tool-spanner");
    ui.until("Spanner", |w, _| w.try_find("run-service").is_none());
    ui.click("tool-run");
    until_id(&mut ui, "run-service");
}

#[gpui_kit::test]
fn the_list_is_written_to_a_file(cx: &mut TestAppContext) {
    let settings = settings(PROD);
    let folder = std::path::PathBuf::from(settings.download_folder.clone().unwrap());
    let mut ui = Ui::start(settings, None, FakeCloud::start(), cx);
    until_id(&mut ui, "service-count");
    ui.press("cmd-e");
    let written = || std::fs::read_dir(&folder).ok()?.flatten().next().map(|f| f.path());
    ui.until("the file", |_, _| written().is_some());
    let text = std::fs::read_to_string(written().unwrap()).unwrap();
    assert!(text.contains("orders-api") && text.contains("us-central1"), "{text}");
    assert_eq!(text.lines().count(), 121);
}

#[gpui_kit::test]
fn an_empty_project_offers_the_command_that_creates_the_first_service(cx: &mut TestAppContext) {
    let mut ui = start(EMPTY, FakeCloud::start(), cx);
    ui.until("empty", |w, _| w.try_find("copy-create").is_some());
    ui.click("copy-create");
    let command = clipboard(&mut ui);
    assert!(command.starts_with("gcloud run deploy"), "{command}");
    assert!(command.contains(EMPTY), "{command}");
}

fn logs_name(ui: &mut Ui, what: &[&str]) {
    ui.until("the logs", |w, _| w.try_find("logs").is_some());
    for _ in 0..200 {
        if ui
            .fake
            .asked_filter()
            .is_some_and(|f| what.iter().all(|part| f.contains(part)))
        {
            break;
        }
        ui.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(ui.settings().last_tool.as_deref(), Some("logging"));
    assert!(ui.shows(PROD), "the logs are those of the same project");
    let filter = ui.fake.asked_filter().unwrap_or_default();
    for part in what {
        assert!(filter.contains(part), "{part} is not in {filter}");
    }
}

#[gpui_kit::test]
fn the_logs_of_the_chosen_service_open_from_the_list(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    search(&mut ui, "checkout");
    ui.click_role(Role::Row, "checkout-api");
    ui.press("cmd-l");
    logs_name(&mut ui, &["cloud_run_revision", "checkout-api", "europe-west1"]);
    // Google counts every read: the Logs page asks nothing else on the way.
    std::thread::sleep(Duration::from_millis(300));
    ui.settle();
    let asked = ui.fake.asked_filters();
    assert!(asked.iter().all(|f| f.contains("cloud_run_revision")), "{asked:#?}");
}

#[gpui_kit::test]
fn the_logs_of_a_revision_open_with_its_name(cx: &mut TestAppContext) {
    let mut ui = revisions_of("checkout-api", cx);
    let newest = rows(&mut ui)[0].clone();
    ui.click_role(Role::Row, &newest);
    ui.press("cmd-l");
    logs_name(&mut ui, &["checkout-api-00009", "europe-west1"]);
}

#[gpui_kit::test]
fn the_logs_of_a_job_open_with_its_name(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    ui.press("cmd-l");
    logs_name(&mut ui, &["cloud_run_job", "invoice-run", "europe-west1"]);
}

#[gpui_kit::test]
fn the_logs_of_one_task_are_its_own_lines(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    ui.click_label("Runs");
    until_id(&mut ui, "run-count");
    open_first(&mut ui);
    until_id(&mut ui, "task-count");
    let first = rows(&mut ui)[0].clone();
    let number = first.split([' ', ',']).nth(1).unwrap().to_string();
    ui.click_role(Role::Row, &first);
    ui.press("enter");
    let task = format!("task_index\"=\"{number}\"");
    logs_name(&mut ui, &["cloud_run_job", "execution_name", &task]);
}

#[gpui_kit::test]
fn a_failed_deploy_leads_to_the_logs_of_its_revision(cx: &mut TestAppContext) {
    let mut ui = open_service("orders-api", cx);
    ui.click("run-reason-logs");
    logs_name(&mut ui, &["cloud_run_revision", "orders-api", "revision_name"]);
}

#[gpui_kit::test]
fn the_web_console_opens_on_the_service_or_job_that_is_open(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    ui.press("cmd-shift-o");
    let url = ui.cx.opened_url().unwrap();
    assert!(url.contains("/run/detail/europe-west1/checkout-api?"), "{url}");
    ui.press("cmd-k");
    ui.input("invoice-run");
    ui.press("enter");
    until_id(&mut ui, "run-count");
    ui.press("cmd-shift-o");
    let url = ui.cx.opened_url().unwrap();
    assert!(url.contains("/run/jobs/details/europe-west1/invoice-run?"), "{url}");
}

#[gpui_kit::test]
fn a_refused_revision_list_names_its_permission_and_offers_no_comparison(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new("revisions", FaultKind::Forbidden));
    search(&mut ui, "checkout-api");
    ui.click_role(Role::Row, "checkout-api");
    ui.press("enter");
    until_id(&mut ui, "run-service");
    ui.click_label("Revisions");
    ui.until("the refusal", |w, _| w.try_find("run-revisions-error").is_some());
    assert!(ui.shows("run.revisions.list"));
    ui.click("run-mark");
    ui.settle();
    assert!(!ui.shows("compare with"), "there is nothing to compare from");
}

fn asked(ui: &Ui, part: &str) -> usize {
    ui.fake.requests().iter().filter(|r| r.contains(part)).count()
}

#[gpui_kit::test]
fn graphs_that_can_not_be_read_say_so_once_with_one_way_to_try_again(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.fake
        .fault(Fault::new("monitoring.googleapis.com", FaultKind::Unavailable));
    search(&mut ui, "checkout-api");
    ui.click_role(Role::Row, "checkout-api");
    ui.press("enter");
    until_id(&mut ui, "run-graphs-error");
    assert!(ui.find("run-graph-errors").is_none(), "one message, not one a graph");
    ui.fake.clear_faults();
    ui.click_role(Role::Button, "Try again");
    assert!(graph(&mut ui, "run-graph-requests").contains("a second"));
    assert!(ui.find("run-graphs-error").is_none());
}

#[gpui_kit::test]
fn the_graphs_are_read_only_while_the_overview_is_open(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    graph(&mut ui, "run-graph-requests");
    let read = asked(&ui, "timeSeries");
    assert_eq!(read, 4, "{:?}", ui.fake.requests());
    ui.click_role(Role::Tab, "Revisions");
    until_id(&mut ui, "revision-count");
    ui.press("cmd-r");
    wait(&mut ui, 600);
    until_id(&mut ui, "revision-count");
    assert_eq!(asked(&ui, "timeSeries"), read);
}

#[gpui_kit::test]
fn a_secret_that_a_setting_points_at_is_never_read(cx: &mut TestAppContext) {
    let ui = settings_of("checkout-api", cx);
    assert_eq!(asked(&ui, ":access"), 0);
}

#[gpui_kit::test]
fn a_service_with_the_sign_in_check_off_is_said_to_be_open(cx: &mut TestAppContext) {
    let mut ui = open_service("ledger-sync", cx);
    assert!(ui.shows("Not needed: anybody who can reach it can call it"));
    ui.click_role(Role::Tab, "Access");
    until_id(&mut ui, "access-count");
    assert!(says(&mut ui, "access-public").contains("anybody who can reach"));
    assert!(!ui.shows("Public"), "no role is given to everybody here");
}

#[gpui_kit::test]
fn a_run_that_is_still_going_is_said_to_be_running(cx: &mut TestAppContext) {
    let mut ui = open_job("reindex-catalog", cx);
    assert!(ui.shows("Running"), "{:?}", rows(&mut ui));
    assert!(ui.shows("9 running"));
}

#[gpui_kit::test]
fn the_logs_of_the_chosen_job_open_from_the_list(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.click_label("Jobs");
    until_id(&mut ui, "job-count");
    ui.click_role(Role::Row, "invoice-run");
    ui.press("cmd-l");
    logs_name(&mut ui, &["cloud_run_job", "invoice-run", "europe-west1"]);
}

#[gpui_kit::test]
fn the_settings_of_a_service_stand_by_group(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    for id in ["settings-container", "settings-variable"] {
        assert!(ui.find(id).is_some(), "{id}");
    }
}

#[gpui_kit::test]
fn the_path_starts_at_the_list_and_goes_back_to_it(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    ui.click("path-services");
    until_id(&mut ui, "service-count");
    assert!(ui.find("path-service").is_none() && ui.find("path-services").is_some());
    ui.click_label("Jobs");
    ui.until("the jobs in the path", |w, _| w.try_find("path-jobs").is_some());
}

fn refused_refresh(ui: &mut Ui, part: &str) {
    ui.fake.fault(Fault::new(part, FaultKind::Unavailable));
    ui.press("cmd-r");
    until_id(ui, "run-stale");
}

#[gpui_kit::test]
fn a_failed_refresh_of_the_revisions_is_said_above_the_old_ones(cx: &mut TestAppContext) {
    let mut ui = revisions_of("checkout-api", cx);
    let before = rows(&mut ui);
    refused_refresh(&mut ui, "revisions");
    assert_eq!(rows(&mut ui), before);
}

#[gpui_kit::test]
fn a_failed_refresh_of_the_runs_and_tasks_is_said_too(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    refused_refresh(&mut ui, "executions");
    ui.fake.clear_faults();
    open_first(&mut ui);
    until_id(&mut ui, "task-count");
    refused_refresh(&mut ui, "tasks");
}

#[gpui_kit::test]
fn a_clicked_setting_is_the_one_that_copy_copies(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    ui.click("setting-variable-region_group");
    ui.settle();
    ui.cx
        .write_to_clipboard(gpui_kit::ClipboardItem::new_string(String::new()));
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "eu");
}

#[gpui_kit::test]
fn comparing_with_no_revision_chosen_starts_from_the_newest(cx: &mut TestAppContext) {
    let mut ui = revisions_of("checkout-api", cx);
    let newest = rows(&mut ui)[0].clone();
    ui.click("run-mark");
    ui.settle();
    assert!(ui.shows(&format!("compare with {newest}")));
}

#[gpui_kit::test]
fn the_search_everywhere_offers_what_the_open_service_can_do(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    ui.press("cmd-k");
    ui.input("Copy address");
    ui.press("enter");
    ui.settle();
    assert!(clipboard(&mut ui).ends_with(".europe-west1.run.app"));
    ui.press("cmd-k");
    ui.input("logs of checkout-api");
    ui.press("enter");
    logs_name(&mut ui, &["cloud_run_revision", "checkout-api"]);
}

#[gpui_kit::test]
fn a_tag_address_is_copied_from_the_overview_and_from_the_search(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    ui.click_label("Copy: Tag canary");
    let copied = clipboard(&mut ui);
    assert!(copied.starts_with("https://canary---checkout-api-"), "{copied}");
    assert!(ui.shows("Copied the address"));
    ui.cx
        .write_to_clipboard(gpui_kit::ClipboardItem::new_string(String::new()));
    ui.press("cmd-k");
    ui.input("address of tag canary");
    ui.press("enter");
    assert_eq!(clipboard(&mut ui), copied);
}

#[gpui_kit::test]
fn copying_an_address_says_so(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    search(&mut ui, "checkout");
    ui.click_role(Role::Row, "checkout-api");
    ui.press("cmd-c");
    assert!(ui.shows("Copied the address"));
}

#[gpui_kit::test]
fn going_back_keeps_the_search_and_the_open_row_chosen(cx: &mut TestAppContext) {
    let mut ui = open_service("reports-web", cx);
    ui.press("escape");
    ui.settle();
    let left = rows(&mut ui);
    assert!(
        left.iter().all(|r| r == "reports-web"),
        "the search is as it was left: {left:?}"
    );
    ui.press("enter");
    until_id(&mut ui, "run-service");
}

#[gpui_kit::test]
fn a_revealed_value_is_covered_after_a_look_at_another_tool(cx: &mut TestAppContext) {
    let mut ui = settings_of("checkout-api", cx);
    ui.click("reveal-payments_api_token");
    assert!(ui.labels_of(Role::Button).iter().any(|l| l.starts_with("Hide")));
    ui.press("cmd-4");
    ui.settle();
    ui.press("cmd-8");
    until_id(&mut ui, "run-settings");
    assert!(!ui.labels_of(Role::Button).iter().any(|l| l.starts_with("Hide")));
}

#[gpui_kit::test]
fn the_menu_of_a_service_row_opens_its_logs_and_copies_its_address(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    search(&mut ui, "checkout");
    ui.click_role(Role::Row, "checkout-api");
    ui.press("shift-f10");
    ui.click_label("Copy address");
    assert!(clipboard(&mut ui).starts_with("https://checkout-api-"));
    ui.press("shift-f10");
    ui.click_label("Open logs");
    ui.settle();
    logs_name(&mut ui, &["checkout-api"]);
}

#[gpui_kit::test]
fn a_job_lists_only_what_a_job_has(cx: &mut TestAppContext) {
    let mut ui = open_job("nightly-export", cx);
    ui.click_label("Settings");
    ui.until("the settings", |w, _| w.try_find("run-settings").is_some());
    assert!(ui.shows("Time limit"));
    for not in ["Port", "Fewest instances", "Most instances", "Requests at once"] {
        assert!(!ui.shows(not), "{not}");
    }
}

#[gpui_kit::test]
fn the_logs_of_a_failed_run_say_which_task_failed(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    ui.click_label("Runs");
    until_id(&mut ui, "run-count");
    open_first(&mut ui);
    until_id(&mut ui, "task-count");
    ui.press("cmd-l");
    logs_name(&mut ui, &["invoice-run-b3hzc"]);
    ui.until("the lines of the run", |w, _| w.try_find("refreshing").is_none());
    ui.settle();
    assert!(ui.shows("Task 9 failed"));
    ui.press("cmd-8");
    until_id(&mut ui, "task-count");
    let failed = rows(&mut ui)[0].clone();
    ui.click_role(Role::Row, &failed);
    ui.press("cmd-l");
    logs_name(&mut ui, &["invoice-run-b3hzc", "task_index"]);
    ui.until("the lines of the task", |w, _| w.try_find("refreshing").is_none());
    ui.settle();
    assert!(ui.shows("failed"), "the failed task's own lines");
}

#[gpui_kit::test]
fn a_region_that_stops_answering_keeps_what_was_read_of_it(cx: &mut TestAppContext) {
    let mut ui = open_service("checkout-api", cx);
    ui.fake
        .fault(Fault::new("europe-west1/services", FaultKind::Unavailable));
    ui.press("cmd-r");
    until_id(&mut ui, "run-missed");
    assert!(ui.find("run-service").is_some());
    assert!(ui.shows("europe-west1.run.app"), "the address is still there");
    assert!(ui.shows("read earlier"));
    ui.press("escape");
    ui.settle();
    assert!(rows(&mut ui).contains(&"checkout-api".to_string()));
    assert!(
        says(&mut ui, "service-count").contains("120 services"),
        "none are dropped"
    );
    assert!(ui.shows("read earlier"));
}

#[gpui_kit::test]
fn a_region_that_stops_answering_keeps_its_jobs(cx: &mut TestAppContext) {
    let mut ui = open_job("invoice-run", cx);
    ui.fake.fault(Fault::new("europe-west1/jobs", FaultKind::Unavailable));
    ui.press("cmd-r");
    until_id(&mut ui, "run-missed");
    assert!(ui.find("run-job").is_some());
    assert!(ui.shows("read earlier"));
    ui.press("escape");
    ui.settle();
    assert!(rows(&mut ui).contains(&"invoice-run".to_string()));
}

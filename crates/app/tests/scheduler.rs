//! Cloud Scheduler and Cloud Tasks as a user meets them: a real window, real key presses, a fake
//! cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, PROD, STAGING};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use support::{Ui, settings_for};

fn settings(project: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("scheduler".into());
    // What a table shows is tested in the list. The columns have tests of their own.
    s.set_tool_state(project, "scheduler", serde_json::json!({ "list": true }));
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

/// The jobs of a project, read.
fn open<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = start(project, fake, cx);
    until_id(&mut ui, "job-count");
    ui
}

fn queues<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(project, fake, cx);
    ui.click_label("Task queues");
    until_id(&mut ui, "queue-count");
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

fn enter(ui: &mut Ui, name: &str) {
    ui.click_role(Role::Row, name);
    ui.press("enter");
}

#[gpui_kit::test]
fn the_key_of_the_tool_opens_the_jobs(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-6");
    until_id(&mut ui, "job-count");
    assert_eq!(rows(&mut ui).len(), 5);
}

#[gpui_kit::test]
fn the_rail_and_cmd_k_open_the_tool_too(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.click_label("Scheduler and Tasks");
    until_id(&mut ui, "job-count");

    ui.press("cmd-1");
    ui.until("another tool", |w, _| w.try_find("job-count").is_none());
    ui.press("cmd-k");
    ui.input("Scheduler and Tasks");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "job-count");
}

#[gpui_kit::test]
fn the_jobs_of_every_location_are_listed_failed_first(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    assert_eq!(
        rows(&mut ui),
        [
            "nightly-invoice-run",
            "expire-baskets",
            "rebuild-search-index",
            "sync-exchange-rates",
            "weekly-report"
        ]
    );
    assert_eq!(
        says(&mut ui, "job-count"),
        "5 jobs in europe-west1 and us-central1, failed first"
    );
    for part in [
        "Builds the invoices of the day",
        "Every day at 02:00",
        "0 2 * * *, Europe/Berlin",
        "Every 30 minutes from 09:00 to 17:30, Monday to Friday",
        "Failed: Deadline exceeded",
        "Succeeded",
        "Never ran",
        "Not while paused",
        "Paused",
        "Running",
    ] {
        assert!(ui.shows(part), "{part} is not on screen");
    }
    assert!(!ui.shows("not-to-be-read"));
}

#[gpui_kit::test]
fn a_job_is_found_by_part_of_its_name_description_or_target(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.input("sales");
    assert_eq!(rows(&mut ui), ["weekly-report"]);
    assert_eq!(says(&mut ui, "job-count"), "1 of 5 jobs");
    ui.press("escape");
    ui.input("basket-expiry");
    assert_eq!(rows(&mut ui), ["expire-baskets"]);
    ui.press("escape");
    ui.input("zzz");
    assert!(ui.shows("No job matches"));
}

#[gpui_kit::test]
fn the_panel_of_a_job_shows_its_last_run_schedule_and_target(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "nightly-invoice-run");
    until_id(&mut ui, "job-panel");
    for part in [
        "Last run",
        "Earlier runs in Logs",
        "Schedule",
        "Europe/Berlin",
        "POST https://invoice-render.internal.northwind.example/run",
    ] {
        assert!(ui.shows(part), "{part} is not on screen");
    }
    ui.press("escape");
    assert!(ui.find("job-panel").is_none());
}

#[gpui_kit::test]
fn the_panel_leads_to_the_log_of_the_runs_of_the_job(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "nightly-invoice-run");
    until_id(&mut ui, "job-panel");
    ui.click("job-logs");
    ui.until_asked("entries:list");
    ui.settle();
    assert!(ui.shows("nightly-invoice-run"));
    assert!(ui.shows("cloud_scheduler_job"));
    assert!(ui.shows("resource.labels.job_id"));
}

#[gpui_kit::test]
fn the_queues_are_listed_with_what_waits(cx: &mut TestAppContext) {
    let mut ui = queues(PROD, FakeCloud::start(), cx);
    assert_eq!(rows(&mut ui), ["emails", "payment-capture", "reindex", "webhooks"]);
    assert_eq!(says(&mut ui, "queue-count"), "4 queues in europe-west1 and us-central1");
    for part in ["1,284", "50 per second", "Paused", "Running"] {
        assert!(ui.shows(part), "{part} is not on screen");
    }
}

#[gpui_kit::test]
fn queues_without_numbers_say_why(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/v2beta3/", FaultKind::Unavailable));
    let mut ui = queues(PROD, fake, cx);
    assert_eq!(rows(&mut ui).len(), 4);
    assert!(ui.find("scheduler-numbers").is_some());
    assert!(!ui.shows("1,284"));
}

#[gpui_kit::test]
fn a_queue_lists_its_tasks_next_first(cx: &mut TestAppContext) {
    let mut ui = queues(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "payment-capture");
    until_id(&mut ui, "task-count");
    assert_eq!(
        rows(&mut ui),
        ["capture-ord_77120", "capture-ord_77188", "capture-ord_77190"]
    );
    assert_eq!(says(&mut ui, "task-count"), "3 tasks");
    // What the queue is set to is asked for, not written over the list.
    assert!(!ui.shows("10 per second"));
    ui.click("queue-details");
    ui.settle();
    assert!(ui.shows("10 per second") && ui.shows("Up to 20"), "{:#?}", ui.labels());
    // Tab does not leave the box open behind: Escape still closes it.
    ui.press("tab");
    ui.press("escape");
    ui.until_faded();
    assert!(!ui.shows("10 per second"), "the box is stuck open");
    assert!(ui.find("path-queue").is_some());
    ui.input("77188");
    ui.until("the search", |w, _| {
        w.try_find("task-count")
            .and_then(|c| c.label().map(|l| l == "1 of 3 tasks"))
            == Some(true)
    });
    // The search is cleared first, then the page is left.
    ui.press("escape");
    ui.press("escape");
    until_id(&mut ui, "queue-count");
}

#[gpui_kit::test]
fn the_panel_of_a_task_shows_its_body_and_copies_it(cx: &mut TestAppContext) {
    let mut ui = queues(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "payment-capture");
    until_id(&mut ui, "task-count");
    enter(&mut ui, "capture-ord_77120");
    until_id(&mut ui, "copy-body");
    assert!(ui.shows("Unavailable: HTTP 503 Service unavailable"));
    ui.click("copy-body");
    let copied = ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap();
    assert!(copied.contains("\"order\": \"ord_77120\""), "{copied}");
}

#[gpui_kit::test]
fn a_body_that_may_not_be_read_names_the_permission(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("responseView=FULL", FaultKind::Forbidden));
    let mut ui = queues(PROD, fake, cx);
    enter(&mut ui, "payment-capture");
    until_id(&mut ui, "task-count");
    enter(&mut ui, "capture-ord_77120");
    ui.until("the refusal", |w, _| w.try_find("task-body-error").is_some());
    assert!(ui.shows("cloudtasks.tasks.fullView"));
}

#[gpui_kit::test]
fn a_project_without_jobs_or_queues_says_what_they_are(cx: &mut TestAppContext) {
    let mut ui = start(EMPTY, FakeCloud::start(), cx);
    until_id(&mut ui, "copy-create");
    assert!(ui.shows("No scheduled jobs"));
    ui.click_label("Task queues");
    ui.until_text("No task queues");
    assert!(ui.find("copy-create").is_some());
}

#[gpui_kit::test]
fn an_api_that_is_off_is_told_for_each_of_the_two_on_its_own(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("cloudscheduler", FaultKind::SwitchedOff));
    let mut ui = start(PROD, fake, cx);
    ui.until("the failure", |w, _| w.try_find("scheduler-error").is_some());
    assert!(ui.shows("Enable in the console"));
    ui.click_label("Task queues");
    until_id(&mut ui, "queue-count");
    assert_eq!(rows(&mut ui).len(), 4);
}

#[gpui_kit::test]
fn the_api_of_the_queues_can_be_off_while_the_jobs_are_listed(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("cloudtasks", FaultKind::SwitchedOff));
    let mut ui = open(PROD, fake, cx);
    assert_eq!(rows(&mut ui).len(), 5);
    ui.click_label("Task queues");
    ui.until("the failure", |w, _| w.try_find("scheduler-error").is_some());
    assert!(ui.shows("Enable in the console"));
}

#[gpui_kit::test]
fn a_refused_list_of_queues_and_an_empty_queue_have_their_own_pages(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("cloudtasks", FaultKind::Forbidden));
    let mut ui = open(PROD, fake, cx);
    ui.click_label("Task queues");
    ui.until("the refusal", |w, _| w.try_find("scheduler-barred").is_some());
    assert!(ui.shows("cloudtasks.queues.list") || ui.shows("Cloud Tasks Viewer"));
    ui.fake.clear_faults();
    ui.press("cmd-r");
    until_id(&mut ui, "queue-count");
    enter(&mut ui, "reindex");
    ui.until_text("No tasks");
}

#[gpui_kit::test]
fn a_refused_list_of_jobs_names_the_role(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("cloudscheduler", FaultKind::Forbidden));
    let mut ui = start(PROD, fake, cx);
    ui.until("the refusal", |w, _| w.try_find("scheduler-barred").is_some());
    assert!(ui.shows("cloudscheduler.jobs.list") || ui.shows("Cloud Scheduler Viewer"));
}

#[gpui_kit::test]
fn a_location_that_is_not_read_has_a_bar_and_the_others_are_listed(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("locations/us-central1/jobs", FaultKind::Unavailable));
    let mut ui = open(PROD, fake, cx);
    assert_eq!(rows(&mut ui).len(), 4);
    assert!(ui.find("scheduler-missed").is_some());
    assert!(says(&mut ui, "job-count").starts_with("At least 4 jobs"));
}

#[gpui_kit::test]
fn a_refresh_that_fails_keeps_the_rows(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    assert!(ui.shows("Read just now"));
    ui.fake.fault(Fault::new("cloudscheduler", FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the old age", |w, _| w.try_find("scheduler-stale").is_some());
    assert_eq!(rows(&mut ui).len(), 5);
}

#[gpui_kit::test]
fn the_page_one_was_on_is_restored(cx: &mut TestAppContext) {
    let mut ui = queues(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "payment-capture");
    until_id(&mut ui, "task-count");
    let kept = ui.settings().tool_state(PROD, "scheduler").cloned().unwrap();
    assert_eq!(kept["place"]["queue"], "europe-west1/payment-capture");
    assert_eq!(ui.settings().last_tool.as_deref(), Some("scheduler"));
}

#[gpui_kit::test]
fn what_was_read_is_found_with_cmd_k(cx: &mut TestAppContext) {
    let mut ui = queues(PROD, FakeCloud::start(), cx);
    ui.press("cmd-k");
    ui.input("payment-capture");
    ui.until_text("Task queue");
    ui.press("enter");
    until_id(&mut ui, "task-count");
}

/// Without the question that switches editing on, which the shell has tests of.
fn edit(ui: &mut Ui, project: &'static str) {
    // The stand-in's main project is the production one.
    if project == PROD {
        ui.cx
            .update(|cx| gcloud_ui::shell::questions::mark_as_production(PROD, cx));
    }
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, project, true));
    ui.with(|w, _| w.refresh());
    ui.settle();
}

fn off(ui: &mut Ui, id: &str) -> bool {
    let button = ui.find(id).unwrap_or_else(|| panic!("{id} is not on screen"));
    button.disabled() == Some(true)
}

fn tip(ui: &mut Ui, id: &str) -> String {
    let button = ui.find(id).unwrap_or_else(|| panic!("{id} is not on screen"));
    button.description().unwrap_or_default().to_string()
}

fn sent(ui: &Ui, part: &str) -> usize {
    let all = ui.fake.requests();
    all.iter()
        .filter(|r| r.starts_with("POST ") && r.contains(part))
        .count()
}

/// Presses a button and waits for its question.
fn ask(ui: &mut Ui, id: &str) {
    ui.click(id);
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
}

fn yes(ui: &mut Ui) {
    ui.click("confirm-ok");
    ui.until_faded();
}

fn open_job<'a>(project: &'static str, job: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(project, fake, cx);
    edit(&mut ui, project);
    enter(&mut ui, job);
    until_id(&mut ui, "job-run");
    ui
}

fn open_queue<'a>(queue: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = queues(PROD, fake, cx);
    edit(&mut ui, PROD);
    enter(&mut ui, queue);
    until_id(&mut ui, "task-count");
    ui
}

#[gpui_kit::test]
fn a_read_only_project_offers_nothing_and_says_why(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "nightly-invoice-run");
    until_id(&mut ui, "job-run");
    assert!(off(&mut ui, "job-run") && off(&mut ui, "job-pause"));
    // The top bar says read-only. The reason is at the buttons, not a line of its own.
    let why = "Read-only. Switch editing on to run or pause";
    assert!(!ui.shows(why));
    assert!(tip(&mut ui, "job-run").contains(why));
    edit(&mut ui, PROD);
    assert!(!off(&mut ui, "job-run") && !off(&mut ui, "job-pause"));
    assert!(!tip(&mut ui, "job-run").contains(why));
}

#[gpui_kit::test]
fn in_production_the_name_of_the_project_is_typed(cx: &mut TestAppContext) {
    let mut ui = open_job(PROD, "nightly-invoice-run", FakeCloud::start(), cx);
    ask(&mut ui, "job-run");
    for part in [
        "Run nightly-invoice-run now?",
        "It sends the request once, straight away. The schedule does not change.",
        "This is a production project.",
    ] {
        assert!(ui.shows(part), "{part}");
    }
    assert!(off(&mut ui, "confirm-ok"));
    ui.press("enter");
    assert_eq!(sent(&ui, ":run"), 0);
    ui.input(PROD);
    yes(&mut ui);
    ui.until_asked("jobs/nightly-invoice-run:run");
}

#[gpui_kit::test]
fn outside_production_each_action_asks_once_and_starts_on_cancel(cx: &mut TestAppContext) {
    let mut ui = open_job(STAGING, "nightly-invoice-run", FakeCloud::start(), cx);
    ask(&mut ui, "job-pause");
    assert!(ui.shows("Pause nightly-invoice-run?"));
    assert!(ui.shows("No runs until someone resumes it. Runs that are missed are not made up."));
    assert!(ui.has_keyboard("confirm-cancel"));
    ui.press("enter");
    ui.until_faded();
    assert_eq!(sent(&ui, ":pause"), 0);
}

#[gpui_kit::test]
fn run_now_sends_the_job_once_and_shows_the_new_last_run(cx: &mut TestAppContext) {
    let mut ui = open_job(STAGING, "nightly-invoice-run", FakeCloud::start(), cx);
    assert!(ui.shows("Failed"));
    ask(&mut ui, "job-run");
    yes(&mut ui);
    ui.until_text("Started nightly-invoice-run");
    ui.until_gone("Deadline exceeded");
    assert_eq!(sent(&ui, "jobs/nightly-invoice-run:run"), 1);
}

#[gpui_kit::test]
fn a_job_is_paused_and_resumed_and_its_row_says_so(cx: &mut TestAppContext) {
    let mut ui = open_job(STAGING, "nightly-invoice-run", FakeCloud::start(), cx);
    assert!(!ui.shows("Not while paused"));
    ask(&mut ui, "job-pause");
    yes(&mut ui);
    ui.until_text("Paused nightly-invoice-run");
    ui.until_text("Not while paused");
    until_id(&mut ui, "job-resume");
    ask(&mut ui, "job-resume");
    assert!(ui.shows("It runs again at its next scheduled time."));
    yes(&mut ui);
    ui.until_gone("Not while paused");
    until_id(&mut ui, "job-pause");
}

#[gpui_kit::test]
fn a_queue_is_paused_and_resumed_and_the_page_says_so(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    ask(&mut ui, "queue-pause");
    assert!(ui.shows("Pause the queue payment-capture?"));
    ui.input(PROD);
    yes(&mut ui);
    ui.until("paused", |w, _| w.try_find("queue-resume").is_some());
    assert!(says(&mut ui, "task-count").ends_with(", paused"));
    ask(&mut ui, "queue-resume");
    ui.input(PROD);
    yes(&mut ui);
    ui.until("running", |w, _| w.try_find("queue-pause").is_some());
}

#[gpui_kit::test]
fn a_task_that_is_run_leaves_the_list(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    enter(&mut ui, "capture-ord_77120");
    until_id(&mut ui, "task-run");
    ask(&mut ui, "task-run");
    assert!(ui.shows("If it succeeds, the task is gone."));
    ui.input(PROD);
    yes(&mut ui);
    ui.until_text("Sent capture-ord_77120");
    ui.until("the list", |w, _| {
        w.try_find("task-panel").is_none() && w.try_find("refreshing").is_none()
    });
    ui.until_text("2 tasks");
}

#[gpui_kit::test]
fn a_task_that_is_already_gone_says_so(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    enter(&mut ui, "capture-ord_77120");
    until_id(&mut ui, "task-run");
    ui.fake.send_task(&format!(
        "projects/{PROD}/locations/europe-west1/queues/payment-capture/tasks/capture-ord_77120"
    ));
    ask(&mut ui, "task-run");
    ui.input(PROD);
    yes(&mut ui);
    ui.until_text("capture-ord_77120 is gone");
    ui.until_text("2 tasks");
}

#[gpui_kit::test]
fn a_lost_answer_says_it_may_have_happened_and_is_not_sent_again(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("jobs/nightly-invoice-run:run", FaultKind::DropAfter));
    let mut ui = open_job(STAGING, "nightly-invoice-run", fake, cx);
    ask(&mut ui, "job-run");
    yes(&mut ui);
    ui.until_text("The answer was lost. nightly-invoice-run may or may not have been started.");
    // Read again, which shows that it was.
    ui.until_gone("Deadline exceeded");
    assert_eq!(sent(&ui, ":run"), 1);
}

#[gpui_kit::test]
fn a_refused_action_names_the_role_and_changes_nothing(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(":pause", FaultKind::Forbidden));
    let mut ui = open_job(STAGING, "nightly-invoice-run", fake, cx);
    ask(&mut ui, "job-pause");
    yes(&mut ui);
    ui.until_text("cloudscheduler.jobs.pause");
    assert!(ui.shows("Cloud Scheduler Admin"));
    assert!(!ui.shows("Not while paused"));
    assert!(!off(&mut ui, "job-pause"));
}

fn offer(ui: &mut Ui, words: &str) {
    ui.press("cmd-k");
    ui.input(words);
    ui.settle();
    ui.press("enter");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
}

#[gpui_kit::test]
fn cmd_k_offers_what_can_be_done_with_the_open_job(cx: &mut TestAppContext) {
    let mut ui = open_job(STAGING, "nightly-invoice-run", FakeCloud::start(), cx);
    offer(&mut ui, "pause");
    assert!(ui.shows("Pause nightly-invoice-run?"));
}

#[gpui_kit::test]
fn cmd_k_offers_the_queue_and_the_open_task(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    offer(&mut ui, "pause queue");
    assert!(ui.shows("Pause the queue payment-capture?"));
    ui.press("escape");
    ui.until_faded();
    enter(&mut ui, "capture-ord_77120");
    until_id(&mut ui, "task-run");
    offer(&mut ui, "run now");
    assert!(ui.shows("Run capture-ord_77120 now?"));
}

fn exported(ui: &mut Ui) -> String {
    ui.press("cmd-e");
    ui.until_text("Exported");
    let folder = ui.settings().download_folder.clone().unwrap();
    let file = std::fs::read_dir(folder).unwrap().next().unwrap().unwrap().path();
    std::fs::read_to_string(&file).unwrap()
}

/// Every column is clicked; at least one of the two directions must move the rows.
fn sorts_by_every_column(ui: &mut Ui, columns: &[&str]) {
    for column in columns {
        ui.click_role(Role::ColumnHeader, column);
        ui.settle();
        let first = rows(ui);
        ui.click_role(Role::ColumnHeader, column);
        ui.settle();
        assert_ne!(rows(ui), first, "{column} does not sort");
    }
}

#[gpui_kit::test]
fn the_jobs_sort_by_every_column_and_go_into_a_file(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    sorts_by_every_column(&mut ui, &["Job", "Schedule", "Next run", "Last run", "State"]);
    let text = exported(&mut ui);
    assert!(text.lines().next().unwrap().contains("Schedule"), "{text}");
    assert_eq!(text.lines().count(), rows(&mut ui).len() + 1);
}

#[gpui_kit::test]
fn the_queues_sort_by_every_column_and_go_into_a_file(cx: &mut TestAppContext) {
    let mut ui = queues(PROD, FakeCloud::start(), cx);
    sorts_by_every_column(
        &mut ui,
        &["Queue", "Waiting", "Oldest task", "Sends at most", "At once", "State"],
    );
    let text = exported(&mut ui);
    assert!(text.lines().next().unwrap().contains("Waiting"), "{text}");
    assert_eq!(text.lines().count(), 5);
}

#[gpui_kit::test]
fn the_tasks_sort_by_every_column_and_go_into_a_file(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    sorts_by_every_column(&mut ui, &["Task", "Next try", "Tries", "Answer"]);
    let text = exported(&mut ui);
    assert!(text.lines().next().unwrap().contains("Tries"), "{text}");
    assert_eq!(text.lines().count(), 4);
}

#[gpui_kit::test]
fn the_keys_move_open_close_search_and_read_again(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "job-run");
    ui.press("escape");
    assert!(ui.find("job-run").is_none());
    ui.press("cmd-f");
    ui.input("nightly");
    ui.settle();
    assert_eq!(rows(&mut ui).len(), 1);
    let before = ui.fake.requests().len();
    ui.press("cmd-r");
    ui.until("a second read", |w, _| w.try_find("refreshing").is_none());
    ui.settle();
    assert!(ui.fake.requests().len() > before);

    ui.press("escape");
    ui.click_label("Task queues");
    until_id(&mut ui, "queue-count");
    enter(&mut ui, "payment-capture");
    until_id(&mut ui, "task-count");
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "task-run");
    ui.press("escape");
    assert!(ui.find("task-run").is_none());
    ui.press("cmd-f");
    ui.input("77120");
    ui.settle();
    assert_eq!(rows(&mut ui).len(), 1);
    ui.press("escape");
    ui.press("escape");
    until_id(&mut ui, "queue-count");
}

#[gpui_kit::test]
fn a_body_with_a_token_is_copied_but_not_kept(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    enter(&mut ui, "capture-ord_77188");
    until_id(&mut ui, "copy-body");
    ui.click("copy-body");
    ui.until_text("not kept in Copies");
    let kept = ui.cx.update(|cx| gcloud_ui::state::AppState::copies(cx).all().len());
    assert_eq!(kept, 0);
}

#[gpui_kit::test]
fn numbers_of_a_queue_are_said_the_short_way(cx: &mut TestAppContext) {
    let mut ui = queues(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "reindex");
    until_id(&mut ui, "task-count");
    assert_eq!(says(&mut ui, "task-count"), "No tasks, paused");
    ui.click("queue-details");
    ui.settle();
    assert!(ui.shows("1,000"), "{:#?}", ui.labels());
    assert!(ui.shows("1 s") && !ui.shows("1 s to 1 s"));
}

#[gpui_kit::test]
fn nothing_to_list_is_counted_as_no_jobs_and_no_queues(cx: &mut TestAppContext) {
    let mut ui = open(EMPTY, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "job-count"), "No jobs");
    ui.click_label("Task queues");
    until_id(&mut ui, "queue-count");
    assert_eq!(says(&mut ui, "queue-count"), "No queues");
}

#[gpui_kit::test]
fn the_tasks_of_a_paused_queue_have_no_next_try(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    assert!(!ui.shows("Not while paused"));
    ask(&mut ui, "queue-pause");
    ui.input(PROD);
    yes(&mut ui);
    ui.until("the tasks of a paused queue", |w, _| {
        w.try_find("queue-resume").is_some()
    });
    ui.settle();
    assert!(ui.shows("Not while paused"));
}

#[gpui_kit::test]
fn a_change_that_is_slow_says_at_once_that_it_is_being_sent(cx: &mut TestAppContext) {
    let mut ui = open_job(PROD, "nightly-invoice-run", FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(":run", FaultKind::Slow(1500)));
    ask(&mut ui, "job-run");
    ui.input(PROD);
    yes(&mut ui);
    let sending = "Asking Google to run nightly-invoice-run…";
    assert!(ui.shows(sending), "nothing says that it is on its way");
    ui.until_text("Started nightly-invoice-run");
    assert!(!ui.shows(sending));
}

#[gpui_kit::test]
fn what_went_wrong_before_is_not_said_beside_a_success(cx: &mut TestAppContext) {
    let mut ui = open_job(PROD, "nightly-invoice-run", FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(":run", FaultKind::Forbidden));
    ask(&mut ui, "job-run");
    ui.input(PROD);
    yes(&mut ui);
    ui.until_text("Could not run nightly-invoice-run");
    ui.fake.clear_faults();
    ask(&mut ui, "job-run");
    ui.input(PROD);
    yes(&mut ui);
    ui.until_text("Started nightly-invoice-run");
    assert!(!ui.shows("Could not run"));
    assert!(!ui.shows("Asking Google"), "still said to be on its way");
}

#[gpui_kit::test]
fn a_first_load_can_be_stopped_at_once(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("cloudscheduler", FaultKind::Slow(3000)));
    let mut ui = start(PROD, fake, cx);
    ui.until("the loading", |w, _| w.try_find("cancel-loading").is_some());
    assert!(ui.shows("Loading jobs"));
    assert!(
        !ui.shows("This is taking longer than usual."),
        "only there after a long wait"
    );
    ui.click("cancel-loading");
    ui.settle();
    assert!(ui.shows("Loading was cancelled"));
}

#[gpui_kit::test]
fn the_path_leads_from_a_queue_back_to_the_queues(cx: &mut TestAppContext) {
    let mut ui = queues(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "payment-capture");
    until_id(&mut ui, "task-count");
    ui.click("path-queues");
    until_id(&mut ui, "queue-count");
}

#[gpui_kit::test]
fn a_change_made_by_keyboard_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let mut ui = open_job(STAGING, "nightly-invoice-run", FakeCloud::start(), cx);
    let on_run = |ui: &mut Ui| ui.find("job-run").and_then(|b| b.focused()) == Some(true);
    for _ in 0..40 {
        if on_run(&mut ui) {
            break;
        }
        ui.press("tab");
    }
    assert!(on_run(&mut ui), "Tab never reaches Run now");
    ui.press("enter");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    yes(&mut ui);
    ui.until_text("Started nightly-invoice-run");
    assert!(on_run(&mut ui), "the keyboard went elsewhere");
}

#[gpui_kit::test]
fn a_token_in_a_body_is_hidden_until_it_is_asked_for(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    enter(&mut ui, "capture-ord_77188");
    until_id(&mut ui, "copy-body");
    assert!(!ui.shows("ya29."), "the token is in the clear");
    assert!(ui.shows("ord_77188"), "the rest of the body is hidden too");
    ui.click("show-secrets");
    assert!(ui.shows("ya29."));
    // The next task starts hidden again.
    ui.click_role(Role::Row, "capture-ord_77190");
    ui.press("enter");
    ui.click_role(Role::Row, "capture-ord_77188");
    ui.press("enter");
    until_id(&mut ui, "show-secrets");
    assert!(!ui.shows("ya29."));
}

#[gpui_kit::test]
fn the_times_of_a_job_name_their_zones(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "nightly-invoice-run");
    until_id(&mut ui, "job-panel");
    let has = |labels: &[String], start: &str, part: &str| labels.iter().any(|l| l.contains(start) && l.contains(part));
    let labels = ui.labels();
    assert!(has(&labels, "Next run", "UTC"), "{labels:#?}");
    assert!(has(&labels, "Started", "UTC"), "{labels:#?}");
    assert!(has(&labels, "Job's time", "in Europe/Berlin"), "{labels:#?}");
}

#[gpui_kit::test]
fn cmd_k_leads_with_this_tool_and_switches_to_its_queues(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("cmd-k");
    ui.settle();
    let labels = ui.labels();
    let first = labels.iter().find(|l| l.starts_with("ListBoxOption"));
    assert_eq!(
        first.map(String::as_str),
        Some("ListBoxOption Task queues"),
        "{labels:#?}"
    );
    ui.press("enter");
    until_id(&mut ui, "queue-count");
}

#[gpui_kit::test]
fn enter_in_the_search_opens_the_first_match(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("cmd-f");
    ui.input("weekly");
    ui.press("enter");
    until_id(&mut ui, "job-panel");
    assert!(ui.shows("Mails the sales report"));
    ui.click_role(Role::Tab, "Task queues");
    until_id(&mut ui, "queue-count");
    ui.press("cmd-f");
    ui.input("payment");
    ui.press("enter");
    until_id(&mut ui, "task-count");
    ui.press("cmd-f");
    ui.input("77188");
    ui.press("enter");
    until_id(&mut ui, "copy-body");
}

#[gpui_kit::test]
fn secrets_that_were_shown_hide_again(cx: &mut TestAppContext) {
    let mut ui = open_queue("payment-capture", FakeCloud::start(), cx);
    enter(&mut ui, "capture-ord_77188");
    until_id(&mut ui, "show-secrets");
    ui.click("show-secrets");
    // Laid out as it was while hidden.
    assert!(ui.shows("{\n  \""), "{:#?}", ui.labels());
    ui.click("hide-secrets");
    assert!(!ui.shows("ya29."));
    ui.click("show-secrets");
    for _ in 0..31 {
        ui.cx.executor().advance_clock(std::time::Duration::from_secs(1));
        ui.settle();
    }
    assert!(!ui.shows("ya29."), "still in the clear after half a minute");
}

#[gpui_kit::test]
fn a_task_that_cmd_k_cannot_find_is_explained(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("cmd-k");
    ui.input("capture-ord_77");
    ui.settle();
    assert!(ui.shows("Nothing matches"));
    assert!(ui.shows("Tasks are found once their queue was opened."));
    ui.press("escape");
    ui.until_faded();
    ui.press("cmd-k");
    ui.input("zzz qqq");
    ui.settle();
    assert!(!ui.shows("Tasks are found"));
}

/// Tabs or name on the left, the search in the middle, what can be done on the right.
fn headed(ui: &mut Ui, lead: &'static str) {
    let header = ui.find("scheduler-bar").expect("the header").bounds();
    let lead = ui.find(lead).expect("what stands left").bounds();
    let search = ui.find("search-scheduler").expect("the search").bounds();
    let export = ui.find("export").expect("Export").bounds();
    for part in [lead, search, export] {
        assert!(header.contains(&part.center()), "{part:?} stands in the header");
    }
    assert!(lead.right() < search.left() && search.right() < export.left());
    let off = search.center().x - header.center().x;
    assert!(off.abs() < gpui_kit::px(2.), "the search is {off:?} from the middle");
}

#[gpui_kit::test]
fn every_page_of_the_tool_has_the_same_header(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    headed(&mut ui, "scheduler-view");
    let count = ui.find("job-count").unwrap().bounds();
    let header = ui.find("scheduler-bar").unwrap().bounds();
    assert!(
        count.top() > header.bottom(),
        "the count is below the list, not beside the tabs"
    );
    ui.click_label("Task queues");
    until_id(&mut ui, "queue-count");
    headed(&mut ui, "scheduler-view");
    enter(&mut ui, "payment-capture");
    until_id(&mut ui, "task-count");
    // The path names the queue, so the header does not.
    assert!(ui.find("scheduler-bar-name").is_none());
    let count = ui.find("task-count").unwrap().bounds();
    let header = ui.find("scheduler-bar").unwrap().bounds();
    assert!(count.top() > header.bottom(), "the count is below the list");
}

/// As the tool opens when nobody has chosen: columns.
fn in_columns<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings(PROD);
    s.set_tool_state(PROD, "scheduler", serde_json::json!({}));
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    until_id(&mut ui, "job-count");
    ui
}

/// `last` stands after `column` and fills the page to its right edge.
fn fills(ui: &mut Ui, column: &'static str, last: &'static str) {
    let column = ui.find(column).unwrap_or_else(|| panic!("no {column}")).bounds();
    let last = ui.find(last).unwrap_or_else(|| panic!("no {last}")).bounds();
    let page = ui.find("scheduler-bar").unwrap().bounds();
    let gap = last.left() - column.right();
    assert!(
        gap >= gpui_kit::px(0.) && gap < gpui_kit::px(12.),
        "{gap:?} between them"
    );
    let left_over = page.right() - last.right();
    assert!(left_over < gpui_kit::px(2.), "{left_over:?} left over at the right");
}

#[gpui_kit::test]
fn a_job_and_its_details_stand_side_by_side(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    assert!(ui.find("column-0").is_some(), "columns are the default");
    assert!(ui.labels_of(Role::ColumnHeader).is_empty(), "there is no table");
    // One click leads on.
    ui.click_role(Role::Row, "expire-baskets");
    until_id(&mut ui, "job-panel");
    fills(&mut ui, "column-0", "job-panel");
    ui.press("escape");
    ui.settle();
    assert!(ui.find("job-panel").is_none());
}

#[gpui_kit::test]
fn a_queue_its_tasks_and_a_task_stand_side_by_side(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    ui.click_label("Task queues");
    until_id(&mut ui, "queue-count");
    ui.click_role(Role::Row, "payment-capture");
    until_id(&mut ui, "task-count");
    let queues = ui.find("column-0").expect("the queues stay").bounds();
    let tasks = ui.find("column-1").expect("its tasks").bounds();
    assert!(queues.right() < tasks.left());
    ui.click_role(Role::Row, "capture-ord_77120");
    until_id(&mut ui, "task-panel");
    fills(&mut ui, "column-1", "task-panel");
    // Another queue is one click away.
    ui.click_role(Role::Row, "webhooks");
    ui.until("the other queue", |w, _| w.try_find("task-panel").is_none());
    assert!(ui.find("column-0").is_some());
}

#[gpui_kit::test]
fn the_arrow_keys_walk_a_column_and_enter_leads_on(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    ui.press("down");
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "job-panel");
    assert_eq!(says(&mut ui, "panel-title"), "expire-baskets");
    // With the keyboard in the column itself.
    ui.click_role(Role::Row, "expire-baskets");
    ui.press("down");
    ui.press("enter");
    ui.until("the next job", |w, _| {
        w.try_find("panel-title")
            .is_some_and(|t| t.label() != Some("expire-baskets"))
    });
}

#[gpui_kit::test]
fn the_list_is_one_click_away_and_stays(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    ui.click_label("List");
    ui.until("the table", |w, _| !w.find_all_by_role(Role::ColumnHeader).is_empty());
    assert!(ui.find("column-0").is_none());
    ui.click_label("Task queues");
    until_id(&mut ui, "queue-count");
    assert!(ui.find("column-0").is_none(), "the choice is for the whole tool");
    ui.click_label("Columns");
    ui.until("the columns", |w, _| w.try_find("column-0").is_some());
}

#[gpui_kit::test]
fn a_small_window_keeps_one_header_line_and_room_for_the_reason(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    let small = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, small);
    ui.click_label("Task queues");
    ui.until_text("payment-capture");
    ui.click_role(Role::Row, "payment-capture");
    ui.until_text("capture-ord_77120");
    ui.settle();
    let at = |ui: &mut Ui, id: &str| ui.find(id).unwrap_or_else(|| panic!("no {id}")).bounds();
    let (bar, export) = (at(&mut ui, "scheduler-bar"), at(&mut ui, "export"));
    assert!(
        bar.size.height < export.size.height * 2.5,
        "one line: {bar:?} {export:?}"
    );
    let reasons = at(&mut ui, "column-1");
    assert!(
        reasons.size.width >= gpui_kit::px(280.),
        "the reason is cut: {reasons:?}"
    );
}

#[gpui_kit::test]
fn the_first_column_says_only_the_names(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    assert!(ui.find("under").is_none(), "jobs");
    ui.click_label("Task queues");
    until_id(&mut ui, "queue-count");
    assert!(ui.find("under").is_none(), "queues");
}

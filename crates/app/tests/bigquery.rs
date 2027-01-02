//! BigQuery as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind, PROD};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use support::{Ui, settings_for};

fn settings() -> Settings {
    let mut s = settings_for(PROD);
    s.last_tool = Some("bigquery".into());
    // Never into the real Downloads folder.
    s.download_folder = Some(tempfile::tempdir().unwrap().keep().display().to_string());
    s
}

fn start<'a>(fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    Ui::start(settings(), None, fake, cx)
}

fn until_id(ui: &mut Ui, id: &'static str) {
    ui.until(id, |w, _| w.try_find(id).is_some());
}

fn open<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = start(FakeCloud::start(), cx);
    ui.until_text("analytics");
    ui
}

fn fail(fake: &FakeCloud, matches: &str, kind: FaultKind, times: Option<u32>) {
    fake.fault(Fault {
        matches: matches.into(),
        kind,
        times,
        skip: 0,
    });
}

/// The names of the lines of the explorer, from the top.
fn lines(ui: &mut Ui) -> Vec<String> {
    ui.labels_of(Role::TreeItem)
}

fn line(ui: &mut Ui, starts: &str) {
    let found = lines(ui).into_iter().find(|l| l.starts_with(starts));
    let found = found.unwrap_or_else(|| panic!("no line {starts} in {:?}", lines(ui)));
    ui.click_role(Role::TreeItem, &found);
    ui.settle();
}

fn dataset(ui: &mut Ui, name: &str, table: &str) {
    line(ui, &format!("Dataset {name}"));
    ui.until_text(table);
}

/// Opens a table and waits for its page.
fn table<'a>(dataset_name: &str, name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(cx);
    dataset(&mut ui, dataset_name, name);
    line(&mut ui, &format!("Table {name}"));
    until_id(&mut ui, "table-name");
    ui.until("the table", |w, _| w.try_find("schema").is_some());
    ui
}

#[gpui_kit::test]
fn the_datasets_load_and_are_found_by_name(cx: &mut TestAppContext) {
    let mut ui = open(cx);
    let names = lines(&mut ui);
    assert_eq!(names.len(), 4, "{names:?}");
    assert!(names[0].starts_with("Dataset analytics"), "{names:?}");
    ui.press("cmd-f");
    ui.input("sal");
    ui.settle();
    let names = lines(&mut ui);
    assert!(names.len() == 1 && names[0].starts_with("Dataset sales"), "{names:?}");
}

#[gpui_kit::test]
fn the_tables_of_a_dataset_load_in_pages(cx: &mut TestAppContext) {
    let mut ui = open(cx);
    dataset(&mut ui, "archive", "log_00000");
    assert!(
        ui.fake.count("/datasets/archive/tables") == 1,
        "only the first page was asked for"
    );
    // The button is the last line of a long list.
    ui.press("cmd-f");
    ui.input("log_0099");
    ui.settle();
    assert!(lines(&mut ui).iter().any(|l| l.starts_with("Table log_00999")));
    assert!(ui.shows("1,000 tables loaded"), "{:?}", ui.labels());
    // Thousands stay smooth because only the lines in sight are made.
    ui.press("cmd-f");
    ui.press("cmd-a");
    ui.press("backspace");
    ui.settle();
    let drawn = lines(&mut ui).len();
    assert!(drawn < 100, "{drawn} lines were made for 1,000 tables");
    ui.press("cmd-a");
    ui.input("log_0099");
    ui.settle();
    ui.click("load-more-archive");
    ui.press("cmd-f");
    ui.press("cmd-a");
    ui.input("log_0199");
    ui.until_text("log_01999");
    assert_eq!(ui.fake.count("/datasets/archive/tables"), 2);
}

#[gpui_kit::test]
fn datasets_that_cannot_be_listed_say_so(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fail(&fake, "/datasets", FaultKind::Forbidden, None);
    let mut ui = start(fake, cx);
    until_id(&mut ui, "datasets-error");
    assert!(!ui.shows("No datasets"), "a failure is not an empty project");
}

#[gpui_kit::test]
fn tables_that_cannot_be_listed_name_the_permission_and_the_datasets_stay(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fail(&fake, "/datasets/sales/tables", FaultKind::Forbidden, None);
    let mut ui = start(fake, cx);
    ui.until_text("analytics");
    line(&mut ui, "Dataset sales");
    ui.until_text("bigquery.tables.list");
    assert!(!ui.shows("No tables"), "a failure is not an empty dataset");
    assert!(ui.shows("analytics"), "what was loaded stays");
    ui.fake.clear_faults();
    ui.click("retry-sales");
    ui.until_text("customers");
}

#[gpui_kit::test]
fn the_schema_is_a_tree_of_nested_and_repeated_columns(cx: &mut TestAppContext) {
    let mut ui = table("sales", "orders", cx);
    let lines = |ui: &mut Ui| ui.labels_of(Role::ListItem).join("\n");
    let all = lines(&mut ui);
    assert!(all.contains("order_id, INT64, Required, Number of the order"), "{all}");
    assert!(all.contains("items, STRUCT, Repeated, One line per product"), "{all}");
    assert!(all.contains("city, STRING, Nullable"), "{all}");
    assert!(ui.with(|w, _| w.try_find("field-customer.address.city").is_some()));
    ui.click("field-customer");
    ui.settle();
    assert!(
        !lines(&mut ui).contains("city, STRING"),
        "a folded record hides its fields"
    );
    ui.click("field-customer");
    ui.settle();
    assert!(lines(&mut ui).contains("city, STRING"));
}

#[gpui_kit::test]
fn the_details_tell_rows_size_partitioning_and_clustering(cx: &mut TestAppContext) {
    let mut ui = table("analytics", "events", cx);
    ui.click_label("Details");
    ui.settle();
    for part in [
        "4,200,000,000",
        "412",
        "GB",
        "EU",
        "Partitioning",
        "Clustering",
        "Expires",
    ] {
        assert!(ui.shows(part), "{part} is missing in {:?}", ui.labels());
    }
}

#[gpui_kit::test]
fn the_details_give_the_values_of_partitioning_clustering_and_expiry(cx: &mut TestAppContext) {
    let mut ui = table("sales", "orders", cx);
    ui.click_label("Details");
    ui.settle();
    for part in ["2,500", "1.5 GB", "EU", "By day on ordered_at", "country", "2030"] {
        assert!(ui.shows(part), "{part} is missing in {:?}", ui.labels());
    }
}

#[gpui_kit::test]
fn a_view_shows_its_sql_and_has_no_preview(cx: &mut TestAppContext) {
    let mut ui = open(cx);
    dataset(&mut ui, "analytics", "daily_revenue");
    line(&mut ui, "View daily_revenue");
    until_id(&mut ui, "schema");
    ui.click_label("Details");
    until_id(&mut ui, "view-sql");
    let sql = ui.find("view-sql").and_then(|e| e.label().map(str::to_string)).unwrap();
    assert!(sql.contains("GROUP BY day"), "{sql}");
    ui.click_label("Preview");
    until_id(&mut ui, "no-preview");
    assert_eq!(ui.fake.count("daily_revenue/data"), 0);
}

#[gpui_kit::test]
fn the_preview_shows_rows_without_a_query_and_reads_on_when_asked(cx: &mut TestAppContext) {
    let mut ui = table("sales", "orders", cx);
    assert_eq!(
        ui.fake.count("/orders/data"),
        0,
        "nothing is read before it is asked for"
    );
    ui.click_label("Preview");
    until_id(&mut ui, "read-more");
    assert!(ui.shows("No query ran"), "{:?}", ui.labels());
    assert!(ui.shows("500 of 2,500 rows"), "{:?}", ui.labels());
    assert_eq!(ui.fake.count("/orders/data"), 1);
    assert_eq!(ui.fake.count("/queries"), 0);
    assert_eq!(ui.fake.count("/jobs"), 0);
    ui.click("read-more");
    ui.until_text("1,000 of 2,500 rows");
    assert_eq!(ui.fake.count("/orders/data"), 2);
}

#[gpui_kit::test]
fn a_preview_that_fails_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
    let mut ui = table("sales", "orders", cx);
    fail(&ui.fake, "/orders/data", FaultKind::Forbidden, Some(1));
    ui.click_label("Preview");
    until_id(&mut ui, "preview-error");
    assert!(ui.shows("bigquery.tables.getData"), "{:?}", ui.labels());
    assert!(!ui.shows("No rows"));
    ui.click("preview-error-action");
    until_id(&mut ui, "read-more");
}

#[gpui_kit::test]
fn null_empty_and_nested_values_are_told_apart_and_nothing_is_lost(cx: &mut TestAppContext) {
    let mut ui = table("sales", "orders", cx);
    ui.click_label("Preview");
    until_id(&mut ui, "read-more");
    // Wide enough for every column: only those in sight are drawn.
    let wide = gpui_kit::size(gpui_kit::px(3200.), gpui_kit::px(800.));
    ui.cx.simulate_window_resize(ui.window, wide);
    ui.settle();
    let cells = ui.labels_of(Role::GridCell).join("\n");
    for part in [
        "NULL",
        "empty text",
        "Leave at the door",
        "9007199254740993",
        "12345678901234567890.123456789",
        "POINT(5.12 52.09)",
        "\"city\":",
        "2026-11-02T00:01:01.000123Z",
    ] {
        assert!(cells.contains(part), "{part} is missing in {cells}");
    }
}

#[gpui_kit::test]
fn the_name_of_a_table_copies_as_sql_takes_it(cx: &mut TestAppContext) {
    let mut ui = table("sales", "orders", cx);
    ui.click("copy-table-name");
    let copied = ui.with(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some("`northwind-prod-4481.sales.orders`"));
}

// The editor

/// The text of the editor that is shown.
fn sql(ui: &mut Ui) -> String {
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::MultilineTextInput);
        all.iter()
            .find(|e| e.visible())
            .and_then(|e| e.value().map(|v| v.to_string()))
            .unwrap_or_default()
    })
}

/// Types letter by letter, as a person does.
fn typed(ui: &mut Ui, text: &str) {
    for c in text.chars() {
        ui.input(&c.to_string());
    }
}

fn offered(ui: &mut Ui) -> Vec<String> {
    ui.until("the offers", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
    ui.labels_of(Role::MenuItem)
}

/// A new query, with the keyboard in its editor.
fn query<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(cx);
    ui.press("cmd-t");
    ui.settle();
    ui
}

/// The jobs that were sent to run, without the dry runs, which run nothing.
fn ran(ui: &Ui) -> Vec<serde_json::Value> {
    let sent = ui.fake.jobs_sent().into_iter();
    sent.filter(|j| j["configuration"]["dryRun"] != true).collect()
}

fn sql_sent(job: &serde_json::Value) -> String {
    job["configuration"]["query"]["query"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn limit_sent(job: &serde_json::Value) -> u64 {
    let limit = job["configuration"]["query"]["maximumBytesBilled"].as_str();
    limit.and_then(|l| l.parse().ok()).expect("a limit was sent")
}

/// Nothing was sent that runs SQL.
fn nothing_ran(ui: &Ui) {
    assert_eq!(ui.fake.count("/queries"), 0);
    assert!(ran(ui).is_empty(), "{:?}", ran(ui));
}

#[gpui_kit::test]
fn datasets_tables_columns_and_nested_fields_are_completed(cx: &mut TestAppContext) {
    let mut ui = query(cx);
    typed(&mut ui, "SELECT * FROM sal");
    assert_eq!(offered(&mut ui)[0], "sales");
    ui.press("enter");
    typed(&mut ui, ".ord");
    assert_eq!(offered(&mut ui)[0], "orders");
    ui.press("enter");
    typed(&mut ui, " AS o WHERE o.coun");
    assert_eq!(offered(&mut ui)[0], "country");
    ui.press("enter");
    typed(&mut ui, " = '' AND o.customer.addr");
    assert_eq!(offered(&mut ui)[0], "address");
    ui.press("enter");
    ui.settle();
    assert_eq!(
        sql(&mut ui),
        "SELECT * FROM sales.orders AS o WHERE o.country = '' AND o.customer.address"
    );
    nothing_ran(&ui);
}

#[gpui_kit::test]
fn a_reserved_word_is_quoted_when_it_is_completed(cx: &mut TestAppContext) {
    let mut ui = query(cx);
    typed(&mut ui, "SELECT * FROM frankfurt_logs.ord");
    assert_eq!(offered(&mut ui)[0], "order");
    ui.press("enter");
    ui.settle();
    assert_eq!(sql(&mut ui), "SELECT * FROM frankfurt_logs.`order`");
}

#[gpui_kit::test]
fn formatting_changes_the_layout_and_not_the_text(cx: &mut TestAppContext) {
    let mut ui = query(cx);
    ui.input("select order_id from `northwind-prod-4481.sales.orders` where country = 'from  where'");
    ui.press("cmd-shift-f");
    ui.settle();
    let after = sql(&mut ui);
    assert!(after.contains('\n'), "{after}");
    assert!(after.contains("'from  where'"), "{after}");
    assert!(after.contains("`northwind-prod-4481.sales.orders`"), "{after}");
    nothing_ran(&ui);
}

#[gpui_kit::test]
fn saved_queries_are_kept_for_the_project(cx: &mut TestAppContext) {
    let mut ui = query(cx);
    ui.input("SELECT 1 AS one");
    ui.press("cmd-s");
    ui.until_text("Save the query");
    ui.input("Daily check");
    ui.press("enter");
    ui.until_text("Saved as “Daily check”");
    assert_eq!(ui.settings().queries["bigquery"].saved[PROD][0].sql, "SELECT 1 AS one");
    ui.press("cmd-w");
    assert!(ui.shows("Daily check"), "the list has it");
    // Another project has its own. The SQL is looked for, because a message still says the name.
    let shell = ui.shell.clone();
    ui.with(|window, cx| shell.update(cx, |s, cx| s.open_project(fakecloud::STAGING, window, cx)));
    ui.until_text("analytics");
    assert!(!ui.shows("SELECT 1 AS one"));
    ui.with(|window, cx| shell.update(cx, |s, cx| s.open_project(PROD, window, cx)));
    ui.until_text("SELECT 1 AS one");
    let settings = ui.settings();
    let mut again = Ui::start(settings, None, FakeCloud::start(), ui.cx);
    again.until_text("Daily check");
}

#[gpui_kit::test]
fn named_parameters_are_asked_for_with_their_types(cx: &mut TestAppContext) {
    let mut ui = query(cx);
    ui.input("SELECT * FROM sales.orders WHERE country = @country AND total > @least");
    ui.until_label("Type of @least, STRING");
    assert!(ui.labels().iter().any(|l| l.contains("Type of @country, STRING")));
    ui.click("param-type-least");
    ui.until("the types", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
    ui.click_role(Role::MenuItem, "NUMERIC");
    ui.until_label("Type of @least, NUMERIC");
    ui.click("param-least");
    ui.input("12.50");
    ui.settle();
    let settings = ui.settings();
    let mut again = Ui::start(settings, None, FakeCloud::start(), ui.cx);
    again.until_label("Type of @least, NUMERIC");
    nothing_ran(&again);
}

#[gpui_kit::test]
fn the_location_of_a_query_is_shown_and_can_be_chosen(cx: &mut TestAppContext) {
    let mut ui = query(cx);
    ui.until_label("Location: Automatic");
    ui.input("SELECT * FROM sales.orders");
    ui.until_label("Location: EU, where sales is");
    ui.click_label("Choose a location");
    ui.until("the locations", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
    ui.click_role(Role::MenuItem, "europe-west3");
    ui.until_label("Location: europe-west3");
    let settings = ui.settings();
    let mut again = Ui::start(settings, None, FakeCloud::start(), ui.cx);
    again.until_label("Location: europe-west3");
}

#[gpui_kit::test]
fn tabs_and_their_text_come_back_after_a_restart(cx: &mut TestAppContext) {
    let mut ui = table("sales", "orders", cx);
    ui.press("cmd-t");
    ui.input("SELECT 'not saved'");
    ui.settle();
    let tabs = |ui: &mut Ui| ui.labels_of(Role::Tab);
    let (settings, before) = (ui.settings(), tabs(&mut ui));
    let mut again = Ui::start(settings, None, FakeCloud::start(), ui.cx);
    again.until("the editor", |w, _| {
        !w.find_all_by_role(Role::MultilineTextInput).is_empty()
    });
    assert_eq!(tabs(&mut again), before);
    assert_eq!(sql(&mut again), "SELECT 'not saved'");
    nothing_ran(&again);
}

/// A new query with this SQL in its editor.
fn written<'a>(sql: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = query(cx);
    typed(&mut ui, sql);
    ui
}

/// Waits for the rows to have come, and answers with the line above them.
fn done(ui: &mut Ui) -> String {
    ui.until_text("billed");
    status(ui)
}

fn status(ui: &mut Ui) -> String {
    ui.with(|w, _| {
        w.try_find("run-status")
            .and_then(|e| e.label().map(|l| l.to_string()))
            .unwrap_or_default()
    })
}

#[gpui_kit::test]
fn the_statement_at_the_cursor_runs_and_several_selected_do_not(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.orders;SELECT * FROM sales.customers", cx);
    nothing_ran(&ui);
    ui.press("cmd-enter");
    assert!(done(&mut ui).starts_with("40 rows"), "{}", status(&mut ui));
    assert_eq!(ran(&ui).len(), 1);
    assert_eq!(sql_sent(&ran(&ui)[0]), "SELECT * FROM sales.customers");
    ui.press("cmd-a");
    ui.press("cmd-enter");
    ui.until_text("Run one statement at a time");
    assert_eq!(ran(&ui).len(), 1);
}

#[gpui_kit::test]
fn what_it_reads_shows_after_a_pause_without_running(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.orders", cx);
    ui.until_text("Reads at most 1.5 GB");
    nothing_ran(&ui);
}

#[gpui_kit::test]
fn a_wrong_query_is_said_before_running(cx: &mut TestAppContext) {
    let mut ui = written("SELEC 1", cx);
    ui.until_text("Unexpected identifier");
    assert!(ui.shows("No estimate"));
    nothing_ran(&ui);
}

#[gpui_kit::test]
fn a_failed_estimate_never_reads_as_zero(cx: &mut TestAppContext) {
    let mut ui = query(cx);
    fail(&ui.fake, "/jobs", FaultKind::Forbidden, None);
    typed(&mut ui, "SELECT * FROM sales.orders");
    ui.until_text("No estimate");
    assert!(!ui.shows("0 B"), "{:?}", ui.labels());
    assert!(!ui.shows("Reads"), "{:?}", ui.labels());
}

#[gpui_kit::test]
fn every_query_is_sent_with_the_limit_that_is_chosen(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.customers", cx);
    ui.press("cmd-enter");
    done(&mut ui);
    assert_eq!(limit_sent(&ran(&ui)[0]), 100 << 30);
    ui.click_label("Choose the limit for one query");
    ui.click_label("10.0 GB");
    ui.until_text("Limit: 10.0 GB");
    ui.click("run-query");
    ui.until_text("from cache");
    assert_eq!(limit_sent(&ran(&ui)[1]), 10 << 30);
}

/// A query over the limit, in a project that is production or not.
fn over<'a>(production: bool, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings();
    s.set_production(PROD, production);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("analytics");
    ui.press("cmd-t");
    ui.settle();
    typed(&mut ui, "SELECT * FROM analytics.events");
    ui.press("cmd-enter");
    ui.until_text("This query reads 412.0 GB. Run it?");
    ui
}

#[gpui_kit::test]
fn above_the_limit_it_asks_and_cancel_runs_nothing(cx: &mut TestAppContext) {
    let mut ui = over(false, cx);
    ui.press("enter");
    ui.until_gone("This query reads");
    nothing_ran(&ui);
}

#[gpui_kit::test]
fn above_the_limit_a_yes_raises_the_limit_for_this_run_only(cx: &mut TestAppContext) {
    let mut ui = over(false, cx);
    ui.click_label("Run and read 412.0 GB");
    done(&mut ui);
    assert_eq!(limit_sent(&ran(&ui)[0]), 413 << 30);
}

#[gpui_kit::test]
fn in_production_the_name_of_the_project_is_typed_too(cx: &mut TestAppContext) {
    let mut ui = over(true, cx);
    ui.click_label("Run and read 412.0 GB");
    ui.settle();
    nothing_ran(&ui);
    typed(&mut ui, PROD);
    ui.click_label("Run and read 412.0 GB");
    done(&mut ui);
    assert_eq!(ran(&ui).len(), 1);
}

#[gpui_kit::test]
fn what_is_not_a_select_is_not_sent(cx: &mut TestAppContext) {
    let mut ui = written("UPDATE sales.orders SET total = 0", cx);
    ui.press("cmd-enter");
    ui.until("why", |w, _| w.try_find("run-error").is_some());
    assert!(ui.shows("Only SELECT queries run here. This is an UPDATE."));
    nothing_ran(&ui);
}

#[gpui_kit::test]
fn a_running_query_shows_its_time_and_stops_in_the_cloud(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.orders", cx);
    ui.fake.hold_jobs();
    ui.press("cmd-enter");
    ui.until_text("Running for");
    ui.click("stop-query");
    ui.until_text("The query was stopped");
    assert_eq!(ui.fake.count("/cancel"), 1);
}

/// A query whose start is answered late, and stopped before that.
fn stopped_while_starting<'a>(sql: &str, lost: bool, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = written(sql, cx);
    ui.until_text("Reads");
    ui.fake.hold_jobs();
    // The dry run of the question and the one of the client come before the start.
    let start = |kind, times| Fault {
        matches: "/jobs".into(),
        kind,
        times: Some(times),
        skip: 2,
    };
    ui.fake.fault(start(FaultKind::Slow(1500), 1));
    if lost {
        // Every try at the start.
        ui.fake.fault(start(FaultKind::DropAfter, 5));
    }
    ui.press("cmd-enter");
    ui.until_text("Starting");
    ui.click("stop-query");
    ui
}

#[gpui_kit::test]
fn stop_while_the_job_is_starting_cancels_it(cx: &mut TestAppContext) {
    let mut ui = stopped_while_starting("SELECT * FROM sales.orders", false, cx);
    ui.until_text("The query was stopped");
    assert_eq!(ui.fake.count("/cancel"), 1);
    assert_eq!(ran(&ui).len(), 1);
}

#[gpui_kit::test]
fn stop_while_starting_cancels_the_job_even_when_the_answer_is_lost(cx: &mut TestAppContext) {
    let mut ui = stopped_while_starting("SELECT * FROM sales.orders", true, cx);
    ui.until_text("The query was stopped");
    assert_eq!(ui.fake.count("/cancel"), 1);
}

#[gpui_kit::test]
fn a_regional_job_is_cancelled_where_it_runs_when_the_answer_is_lost(cx: &mut TestAppContext) {
    // No location is chosen: the estimate says where the job will run.
    let mut ui = stopped_while_starting("SELECT * FROM frankfurt_logs.requests", true, cx);
    ui.until_text("The query was stopped");
    assert_eq!(ui.fake.count("/cancel?location=europe-west3"), 1);
}

#[gpui_kit::test]
fn a_lost_connection_finds_the_job_again_and_starts_no_second_one(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.customers", cx);
    ui.until_text("Reads");
    ui.fake.hold_jobs();
    ui.press("cmd-enter");
    ui.until_text("Running for");
    fail(&ui.fake, "/jobs/ui_", FaultKind::Unavailable, None);
    ui.until("the failure", |w, _| w.try_find("query-error").is_some());
    ui.fake.clear_faults();
    ui.fake.finish_jobs();
    ui.click_label("Try again");
    done(&mut ui);
    assert_eq!(ran(&ui).len(), 1);
}

#[gpui_kit::test]
fn a_start_whose_answer_was_lost_is_one_job(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.customers", cx);
    ui.until_text("Reads");
    // The dry run of the question and the one of the client come before the start.
    ui.fake.fault(Fault {
        matches: "/jobs".into(),
        kind: FaultKind::DropAfter,
        times: Some(1),
        skip: 2,
    });
    ui.press("cmd-enter");
    done(&mut ui);
    let ids: std::collections::HashSet<_> = ran(&ui)
        .iter()
        .map(|j| j["jobReference"]["jobId"].to_string())
        .collect();
    assert_eq!(ids.len(), 1, "{:?}", ran(&ui));
}

#[gpui_kit::test]
fn results_show_what_was_billed_the_time_and_the_cache(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.customers", cx);
    ui.press("cmd-enter");
    let first = done(&mut ui);
    assert!(first.contains("12.0 KB billed") && !first.contains("cache"), "{first}");
    assert!(first.contains(" s ·") || first.contains(" ms"), "{first}");
    ui.press("cmd-enter");
    ui.until_text("from cache");
}

#[gpui_kit::test]
fn results_come_in_pages_and_a_sort_says_what_it_covers(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.orders", cx);
    ui.press("cmd-enter");
    let first = done(&mut ui);
    assert!(first.contains("of 2,500 rows"), "{first}");
    let column = ui.labels_of(Role::ColumnHeader);
    let column = column.iter().find(|l| l.starts_with("order_id")).cloned().unwrap();
    ui.click_role(Role::ColumnHeader, &column);
    ui.until_text("only the rows held here are sorted");
    let cell = ui.labels_of(Role::GridCell)[0].clone();
    ui.click_role(Role::GridCell, &cell);
    ui.press("cmd-down");
    ui.until("the next page", |w, _| {
        let line = w.try_find("run-status").and_then(|e| e.label().map(|l| l.to_string()));
        line.is_some_and(|l| !l.starts_with(&first[..first.find(" of").unwrap()]))
    });
}

#[gpui_kit::test]
fn an_ended_login_keeps_the_text_and_the_rows_from_before(cx: &mut TestAppContext) {
    let mut ui = written("SELECT * FROM sales.customers", cx);
    ui.press("cmd-enter");
    done(&mut ui);
    fail(&ui.fake, "/jobs", FaultKind::Expired, None);
    ui.press("cmd-enter");
    ui.until("the failure", |w, _| w.try_find("query-error").is_some());
    assert!(ui.shows("from the run before"));
    assert!(!ui.labels_of(Role::GridCell).is_empty());
    assert_eq!(sql(&mut ui), "SELECT * FROM sales.customers");
}

// Export and copy

/// A query of the orders, with its first rows in sight.
fn found<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = written("SELECT * FROM sales.orders", cx);
    ui.press("cmd-enter");
    done(&mut ui);
    ui
}

fn two_rows(ui: &mut Ui) {
    ui.click_role(Role::GridCell, "9007199254740993");
    ui.press("shift-space");
    ui.press("shift-down");
    ui.until("two rows", |w, _| w.try_find("copy-rows").is_some());
}

fn copied_as(ui: &mut Ui, form: &str) -> String {
    ui.click("copy-rows");
    ui.click_role(Role::MenuItem, &format!("Copy as {form}"));
    ui.settle();
    ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

#[gpui_kit::test]
fn rows_of_a_result_are_copied_in_every_form(cx: &mut TestAppContext) {
    let mut ui = found(cx);
    two_rows(&mut ui);
    let text = copied_as(&mut ui, "text");
    assert!(text.lines().next().unwrap().contains("order_id\tordered_at"), "{text}");
    let csv = copied_as(&mut ui, "CSV");
    assert!(csv.starts_with("\"order_id\",\"ordered_at\""), "{csv}");
    let insert = copied_as(&mut ui, "INSERT statements");
    assert!(insert.starts_with("INSERT INTO `results` ("), "{insert}");
    let json: serde_json::Value = serde_json::from_str(&copied_as(&mut ui, "JSON")).unwrap();
    assert_eq!(json.as_array().map(Vec::len), Some(2), "{json}");
    // What is nested stays nested, not a text that holds JSON.
    assert_eq!(json[0]["customer"]["name"], "Buyer 0", "{json}");
    assert!(json[1]["items"].is_array(), "{json}");
}

fn export_to(ui: &mut Ui, what: &str, form: &str) {
    ui.until("no question on screen", |w, _| w.try_find("export-start").is_none());
    ui.click("export");
    ui.until_text("Export the results");
    ui.click_label(form);
    ui.click_label(what);
    let folder = ui.dir.path().to_string_lossy().to_string();
    ui.click("export-folder");
    ui.press("cmd-a");
    ui.input(&folder);
    ui.click("export-start");
}

#[gpui_kit::test]
fn every_row_is_exported_from_the_job_and_nothing_runs_again(cx: &mut TestAppContext) {
    let mut ui = found(cx);
    export_to(&mut ui, "Every row of the result", "CSV");
    ui.until_text("Exported 2,500 rows to results");
    let csv = std::fs::read_to_string(ui.dir.path().join("results.csv")).unwrap();
    // A nested value takes several lines, so the rows are counted by their first field.
    assert_eq!(csv.lines().filter(|l| l.starts_with("\"9007")).count(), 2500);
    ui.until_faded();
    export_to(&mut ui, "The 500 loaded rows", "JSON Lines");
    ui.until_text("Exported 500 rows to results");
    let lines = std::fs::read_to_string(ui.dir.path().join("results.jsonl")).unwrap();
    let first: serde_json::Value = serde_json::from_str(lines.lines().next().unwrap()).unwrap();
    assert_eq!(first["customer"]["name"], "Buyer 0", "{first}");
    ui.until_faded();
    export_to(&mut ui, "The 500 loaded rows", "INSERT statements");
    ui.until_text("results.sql");
    let sql = std::fs::read_to_string(ui.dir.path().join("results.sql")).unwrap();
    assert!(sql.starts_with("INSERT INTO `results` ("), "{}", &sql[..60]);
    assert_eq!(ran(&ui).len(), 1, "the query ran once");
}

#[gpui_kit::test]
fn an_export_of_results_can_be_stopped(cx: &mut TestAppContext) {
    let mut ui = found(cx);
    // The first page of rows comes, the second is held back: the export is still under way at the
    // click, however fast or slow the computer is.
    ui.fake.fault(Fault {
        skip: 1,
        ..Fault::new("/queries/", FaultKind::Slow(60_000))
    });
    export_to(&mut ui, "Every row of the result", "CSV");
    ui.until_text("Exporting");
    let half = ui.dir.path().join("results.csv.part");
    ui.until("the half file", |_, _| half.exists());
    ui.click("export-stop");
    ui.until_gone("Exporting");
    let folder = ui.dir.path().to_path_buf();
    ui.until("the half file to go", |_, _| {
        let mut files = std::fs::read_dir(&folder).unwrap();
        !files.any(|f| f.unwrap().file_name().to_string_lossy().starts_with("results"))
    });
}

// History

fn history<'a>(fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = start(fake, cx);
    ui.until_text("analytics");
    ui.press("cmd-y");
    until_id(&mut ui, "job-count");
    ui
}

fn counted(ui: &mut Ui) -> String {
    let found = ui.find("job-count").expect("a count");
    found.label().unwrap_or_default().to_string()
}

fn open_first_job(ui: &mut Ui) {
    ui.press("down");
    ui.press("enter");
    until_id(ui, "open-job");
}

#[gpui_kit::test]
fn the_history_lists_the_query_jobs(cx: &mut TestAppContext) {
    let mut ui = history(FakeCloud::start(), cx);
    for part in [
        "sales.orders WHERE week = 0",
        "ana@northwind.example",
        "Running",
        "Failed",
        "Cancelled",
    ] {
        ui.until_text(part);
    }
    assert!(ui.shows("Everyone's query jobs"), "{:?}", ui.labels());
    // The load job among them is not a query.
    assert!(!ui.shows("week = 4 "), "{:?}", ui.labels());
    assert!(counted(&mut ui).ends_with("jobs loaded"), "{}", counted(&mut ui));
}

#[gpui_kit::test]
fn the_history_says_when_only_your_own_jobs_are_shown(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fail(&fake, "/jobs", FaultKind::Forbidden, Some(1));
    let mut ui = history(fake, cx);
    ui.until_text("Only your own query jobs");
    assert!(!ui.shows("ana@northwind.example"), "{:?}", ui.labels());
}

#[gpui_kit::test]
fn more_jobs_load_when_asked(cx: &mut TestAppContext) {
    let mut ui = history(FakeCloud::start(), cx);
    assert!(counted(&mut ui).ends_with("jobs loaded"), "{}", counted(&mut ui));
    let before = counted(&mut ui);
    ui.click("more-jobs");
    ui.until("the rest", |w, _| w.try_find("more-jobs").is_none());
    let after = counted(&mut ui);
    assert!(after == "69 jobs" && after != before, "{before} then {after}");
}

#[gpui_kit::test]
fn jobs_are_filtered_by_state_and_by_text(cx: &mut TestAppContext) {
    let mut ui = history(FakeCloud::start(), cx);
    ui.click("state-failed");
    ui.settle();
    assert!(counted(&mut ui).starts_with("1 of "), "{}", counted(&mut ui));
    ui.click("state-failed");
    ui.settle();
    assert!(counted(&mut ui).ends_with("jobs loaded"), "{}", counted(&mut ui));
    ui.click("search-jobs");
    ui.input("week = 12 GROUP");
    ui.settle();
    assert!(counted(&mut ui).starts_with("1 of "), "{}", counted(&mut ui));
    ui.click("state-failed");
    ui.settle();
    ui.until_text("No job matches");
}

#[gpui_kit::test]
fn a_jobs_sql_opens_in_a_new_tab(cx: &mut TestAppContext) {
    let mut ui = history(FakeCloud::start(), cx);
    open_first_job(&mut ui);
    ui.until_text("WHERE week = 0");
    assert!(ui.find("cancel-job").is_none(), "a finished job can't be cancelled");
    ui.click("open-job");
    until_id(&mut ui, "run-query");
    assert!(
        sql(&mut ui).contains("WHERE week = 0"),
        "the job's SQL is in the editor"
    );
    assert!(ran(&ui).is_empty(), "opening runs nothing");
}

#[gpui_kit::test]
fn a_running_job_is_cancelled_after_a_question(cx: &mut TestAppContext) {
    let mut ui = history(FakeCloud::start(), cx);
    // The stand-in's main project is the production one, and starts read-only.
    ui.cx.update(|cx| {
        gcloud_ui::shell::questions::mark_as_production(PROD, cx);
        gcloud_ui::state::AppState::set_editing(cx, PROD, true);
    });
    ui.press("down");
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "cancel-job");
    ui.click("cancel-job");
    ui.until_text("Cancel this query job?");
    ui.click("confirm-cancel");
    ui.until_gone("Cancel this query job?");
    assert_eq!(ui.fake.count("/cancel"), 0);
    ui.click("cancel-job");
    ui.until_text("Cancel this query job?");
    ui.input(PROD);
    ui.click("confirm-ok");
    ui.until("the job to stop", |w, _| w.try_find("cancel-job").is_none());
    assert_eq!(ui.fake.count("/cancel"), 1);
    ui.until_text("Cancelled");
}

// Fitting in.

/// Waits for the palette to offer it first.
fn until_offered(ui: &mut Ui, starts: &str) {
    ui.until(starts, |w, _| {
        let first = w.find_all_by_role(Role::ListBoxOption);
        first
            .first()
            .is_some_and(|o| o.label().is_some_and(|l| l.starts_with(starts)))
    });
}

#[gpui_kit::test]
fn cmd_k_finds_datasets_and_tables(cx: &mut TestAppContext) {
    let mut ui = open(cx);
    // A table of a dataset that was never opened.
    ui.press("cmd-k");
    ui.input("frankfurt_logs.order");
    ui.settle();
    until_offered(&mut ui, "frankfurt_logs.order");
    ui.press("enter");
    until_id(&mut ui, "table-name");

    let before = lines(&mut ui).len();
    ui.press("cmd-k");
    ui.input("analytics");
    until_offered(&mut ui, "analytics BigQuery dataset");
    ui.press("enter");
    ui.until("the dataset's tables", |w, _| {
        w.find_all_by_role(Role::TreeItem).len() > before
    });
}

#[gpui_kit::test]
fn the_console_opens_at_the_table_or_the_job(cx: &mut TestAppContext) {
    let leads = |ui: &mut Ui| {
        ui.press("cmd-shift-o");
        ui.cx.opened_url().unwrap()
    };
    let console = "https://console.cloud.google.com/bigquery";
    let mut ui = table("sales", "orders", cx);
    assert_eq!(
        leads(&mut ui),
        format!("{console}?project={PROD}&p={PROD}&d=sales&t=orders&page=table")
    );

    ui.press("cmd-y");
    until_id(&mut ui, "job-count");
    assert_eq!(leads(&mut ui), format!("{console}?project={PROD}"));
    open_first_job(&mut ui);
    let url = leads(&mut ui);
    let job = format!("{console}?project={PROD}&j=bq%3AEU%3Aearlier_000&page=queryresults");
    assert_eq!(url, job);
}

#[gpui_kit::test]
fn the_facts_of_a_table_and_of_a_job_are_explained(cx: &mut TestAppContext) {
    let explained = |ui: &mut Ui, names: &[&str]| {
        for name in names {
            let help = cloud_core::explain::bigquery(name);
            assert!(help.is_some(), "{name} has no explanation");
            let id: &'static str =
                Box::leak(format!("fact-{}-name", name.to_lowercase().replace(' ', "-")).into_boxed_str());
            let found = ui.find(id).unwrap_or_else(|| panic!("{id} is not on screen"));
            assert_eq!(found.description(), help, "{name}");
        }
    };
    let mut ui = table("sales", "orders", cx);
    ui.click_label("Details");
    until_id(&mut ui, "fact-type");
    explained(
        &mut ui,
        &[
            "Type",
            "Rows",
            "Size",
            "Location",
            "Partitioning",
            "Clustering",
            "Expires",
        ],
    );
    ui.press("cmd-y");
    until_id(&mut ui, "job-count");
    open_first_job(&mut ui);
    explained(
        &mut ui,
        &["State", "Started", "User", "Billed", "Duration", "Location", "Job ID"],
    );
}

#[gpui_kit::test]
fn everything_is_reached_with_the_keyboard_alone(cx: &mut TestAppContext) {
    let mut ui = open(cx);
    ui.press("cmd-k");
    ui.input("sales.customers");
    until_offered(&mut ui, "sales.customers");
    ui.press("enter");
    until_id(&mut ui, "table-name");

    ui.press("cmd-t");
    ui.settle();
    ui.input("SELECT * FROM sales.customers");
    ui.settle();
    ui.press("cmd-enter");
    until_id(&mut ui, "export");

    ui.press("cmd-y");
    until_id(&mut ui, "job-count");
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "open-job");
    ui.press("escape");
    ui.until("the panel shut", |w, _| w.try_find("open-job").is_none());
    ui.press("cmd-t");
    ui.settle();
    assert!(ui.find("run-query").is_some(), "a new query from the history");
}

#[gpui_kit::test]
fn stopping_a_slow_history_keeps_the_page(cx: &mut TestAppContext) {
    let mut ui = open(cx);
    fail(&ui.fake, "/jobs", FaultKind::Slow(20_000), None);
    ui.press("cmd-y");
    ui.until_label("Stop refreshing");
    ui.click_label("Stop refreshing");
    ui.until("the reading stopped", |w, _| {
        w.find_all_by_label("Stop refreshing").is_empty()
    });
    assert!(ui.find("search-jobs").is_some());
}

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

/// Nothing was sent that runs SQL.
fn nothing_ran(ui: &Ui) {
    assert_eq!(ui.fake.count("/queries"), 0);
    assert_eq!(ui.fake.count("/jobs"), 0);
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

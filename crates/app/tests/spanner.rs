//! The Spanner tool as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind};
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext, Window};
use support::{Edge, Ui, settings_for};

const PROD: &str = fakecloud::PROD;
const STAGING: &str = fakecloud::STAGING;
/// The statements of a query or the schema.
const SQL: &str = "executeStreamingSql";

fn database(project: &str, instance: &str, id: &str) -> String {
    format!("projects/{project}/instances/{instance}/databases/{id}")
}

pub(crate) fn with_database(project: &str, instance: &str, id: &str) -> Settings {
    let mut s = settings_for(project);
    let memory = serde_json::json!({"database": database(project, instance, id)});
    s.set_tool_state(project, "spanner", memory);
    s
}

/// The app with the orders database open and its tables listed.
pub(crate) fn orders(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = Ui::start(
        with_database(PROD, "commerce-main", "orders"),
        None,
        FakeCloud::start(),
        cx,
    );
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui
}

/// The tables listed in the explorer, from top to bottom.
fn listed(ui: &mut Ui) -> Vec<String> {
    ui.labels_of(Role::TreeItem)
}

fn tabs(ui: &mut Ui) -> Vec<String> {
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::Tab);
        let docs = all.iter().filter(|t| t.label().is_some_and(|l| l.contains(" in ")));
        docs.filter_map(|t| t.label().map(str::to_string)).collect()
    })
}

fn active_tab(ui: &mut Ui) -> String {
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::Tab);
        let active = all
            .iter()
            .find(|t| t.selected() == Some(true) && t.label().is_some_and(|l| l.contains(" in ")));
        active.and_then(|t| t.label().map(str::to_string)).unwrap_or_default()
    })
}

/// The text in the editor.
fn sql(ui: &mut Ui) -> String {
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::MultilineTextInput);
        all.iter()
            .find(|e| e.visible())
            .and_then(|e| e.value().map(|v| v.to_string()))
            .unwrap_or_default()
    })
}

// The database

#[gpui_kit::test]
fn instances_and_databases_are_listed_and_one_is_opened(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("orders in Commerce main");
    let seen = ui.labels_of(Role::ListBoxOption);
    assert!(
        seen[0].contains("Commerce main") && seen[0].contains("nam-eur-asia1") && seen[0].contains("3 nodes"),
        "{seen:?}"
    );
    assert!(
        seen.iter()
            .any(|l| l.contains("legacy-billing") && l.contains("PostgreSQL")),
        "{seen:?}"
    );
    ui.until_text("No databases in Migration target");
    ui.input("ware");
    assert!(ui.labels_of(Role::ListBoxOption)[0].starts_with("warehouse"));
    ui.press("enter");
    ui.until_text("CarrierAllocation");
    assert!(ui.shows("Database warehouse in Commerce main"));
}

#[gpui_kit::test]
fn the_name_of_the_database_opens_its_page(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.click("path-database");
    ui.until("the page of the database", |w, _| w.try_find("parts").is_some());
    assert!(ui.shows("Database orders in Commerce main"));
    // A page takes the place of the list of all databases.
    ui.click("path-tool");
    ui.until_label("orders in Commerce main, open now");
    assert!(ui.find("path-database").is_none());
    ui.press("enter");
    ui.until("the page again", |w, _| w.try_find("parts").is_some());
}

#[gpui_kit::test]
fn a_table_opened_from_the_palette_takes_the_place_of_the_list(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.click("path-tool");
    ui.until_label("orders in Commerce main, open now");
    ui.press("cmd-k");
    ui.input("Orders");
    ui.press("enter");
    ui.until("the rows", |w, _| w.try_find("path-database").is_some());
}

#[gpui_kit::test]
fn another_instance_is_chosen_from_a_list_of_instances(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.click("switch-instance");
    ui.until_label("Analytics replica, instance, regional-europe-west1, 1 node");
    let offered = ui.labels_of(Role::ListBoxOption);
    assert!(offered.iter().all(|l| l.contains(", instance, ")), "{offered:?}");
    assert!(offered[0].ends_with(", open now"), "{offered:?}");
    ui.input("analytics");
    ui.press("enter");
    ui.until_label("Instance Analytics replica");
    ui.until_text("regional-europe-west1");
    // The open database is in another instance, so the path doesn't name it.
    assert!(ui.find("path-database").is_none());
    assert!(ui.has_keyboard("switch-instance"), "the keyboard is back");
}

#[gpui_kit::test]
fn the_path_changes_the_database_and_the_instance(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let part = |ui: &mut Ui, id: &str| ui.find(id).unwrap().label().unwrap().to_string();
    ui.click("switch-database");
    ui.until_label("warehouse in Commerce main");
    ui.input("web-events");
    ui.press("enter");
    ui.until_label("Database web-events in Analytics replica");
    assert!(ui.has_keyboard("switch-database"), "the keyboard is back");
    assert_eq!(part(&mut ui, "path-instance"), "Instance Analytics replica");
    ui.until_gone("table-Orders");
    // The instance leads to its databases.
    ui.click("path-instance");
    ui.until("the page of the instance", |w, _| w.try_find("parts").is_some());
    ui.until_text("regional-europe-west1");
}

#[gpui_kit::test]
fn a_failed_database_list_is_told_in_its_place_and_can_be_repeated(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("analytics-replica/databases", FaultKind::Forbidden));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_text("The databases of Analytics replica did not load");
    assert!(ui.shows("orders in Commerce main"), "the others are there");
    ui.fake.clear_faults();
    ui.input("did not load");
    ui.press("enter");
    ui.press("cmd-a");
    ui.press("backspace");
    ui.until_text("web-events in Analytics replica");
}

#[gpui_kit::test]
fn one_failed_refresh_is_told_once_and_the_databases_stay(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("orders in Commerce main");
    ui.until_text("web-events in Analytics replica");
    // The instances load again, only their databases do not.
    ui.fake.fault(Fault::new("/databases", FaultKind::Forbidden));
    ui.press("cmd-r");
    ui.until_text("Showing what was loaded");
    ui.settle();
    assert!(ui.shows("orders in Commerce main") && !ui.shows("did not load"));
    let bars = ui
        .labels()
        .iter()
        .filter(|l| l.contains("Showing what was loaded"))
        .count();
    assert_eq!(bars, 1);
    ui.fake.clear_faults();
    ui.click("instances-stale-action");
    ui.until_gone("Showing what was loaded");
}

#[gpui_kit::test]
fn a_project_without_instances_says_so(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/instances", FaultKind::Empty));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_text("No Spanner instances");
}

#[gpui_kit::test]
fn the_picker_changes_the_database(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-o");
    ui.until_text("warehouse in Commerce main");
    ui.input("scratch");
    ui.press("enter");
    ui.until_text("No tables yet");
    assert!(ui.shows("Database scratch in Commerce main"));
}

// The list of tables

#[gpui_kit::test]
fn tables_are_grouped_and_interleaved_ones_follow_their_parent(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let all = listed(&mut ui);
    assert_eq!(all[0], "Tables, 11");
    let at = |name: &str| {
        all.iter()
            .position(|l| l == name)
            .unwrap_or_else(|| panic!("{name} in {all:?}"))
    };
    assert_eq!(at("OrderLines, inside Orders"), at("Orders") + 1);
    assert_eq!(at("OrderLineSerials, inside OrderLines"), at("Orders") + 2);
    assert!(at("Views, 1") < at("OpenOrders"));
    assert_eq!(at("Manage"), at("System tables, 9") + 1, "system tables are folded");
    let (parent, child) = (
        ui.find("table-name-Orders").unwrap(),
        ui.find("table-name-OrderLines").unwrap(),
    );
    assert!(child.bounds().left() > parent.bounds().left());
    ui.click("group-System tables");
    assert!(listed(&mut ui).len() > all.len());
}

#[gpui_kit::test]
fn one_table_among_300_is_found_by_part_or_initials(cx: &mut TestAppContext) {
    let mut ui = Ui::start(
        with_database(PROD, "commerce-main", "warehouse"),
        None,
        FakeCloud::start(),
        cx,
    );
    ui.until_text("CarrierAllocation");
    ui.press("cmd-f");
    ui.input("iah");
    assert!(listed(&mut ui).contains(&"InventoryAllocationHistory".to_string()));
    assert!(listed(&mut ui).len() < 6, "{:?}", listed(&mut ui));
    ui.press("cmd-a");
    ui.input("allocationhist inv");
    ui.press("enter");
    assert_eq!(active_tab(&mut ui), "InventoryAllocationHistory in warehouse");
    ui.press("cmd-f");
    ui.press("cmd-a");
    ui.input("nothing like this");
    assert!(ui.shows("No table or query matches"));
}

#[gpui_kit::test]
fn a_failed_schema_is_not_an_empty_one_and_queries_still_run(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(SQL, FaultKind::Forbidden).times(5));
    let mut ui = Ui::start(with_database(PROD, "commerce-main", "orders"), None, fake, cx);
    ui.until("the error", |w, _| w.try_find("schema-error").is_some());
    assert!(!ui.shows("No tables yet"));
    ui.press("cmd-t");
    assert_eq!(active_tab(&mut ui), "Query 1 in orders");
    ui.fake.clear_faults();
    ui.click("schema-error-action");
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
}

#[gpui_kit::test]
fn the_explorer_works_from_the_keyboard_and_can_be_hidden(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-f");
    for _ in 0..3 {
        ui.press("down");
    }
    let cursor = |ui: &mut Ui| {
        ui.with(|w, _| {
            let all = w.find_all_by_role(Role::TreeItem);
            all.iter()
                .find(|e| e.selected() == Some(true))
                .and_then(|e| e.label().map(str::to_string))
        })
    };
    let third = listed(&mut ui)[2].clone();
    assert_eq!(cursor(&mut ui).as_ref(), Some(&third));
    ui.press("enter");
    assert_eq!(
        active_tab(&mut ui),
        format!("{} in orders", third.split(',').next().unwrap())
    );
    ui.press("cmd-b");
    assert!(listed(&mut ui).is_empty());
    ui.press("cmd-b");
    assert!(!listed(&mut ui).is_empty());
}

// Tabs

#[gpui_kit::test]
fn looking_at_tables_keeps_one_tab_until_it_is_kept(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.click("table-Orders");
    ui.click("table-Customers");
    assert_eq!(tabs(&mut ui), ["Customers in orders"]);
    let marks = |ui: &mut Ui| ui.labels_of(Role::Label).iter().filter(|l| *l == "preview").count();
    assert_eq!(marks(&mut ui), 1);
    ui.with(|w, cx| w.double_click("table-Customers", cx));
    ui.settle();
    assert_eq!(marks(&mut ui), 0, "it is kept now");
    ui.click("table-Payments");
    assert_eq!(tabs(&mut ui), ["Customers in orders", "Payments in orders"]);
    ui.click("table-Customers");
    assert_eq!(active_tab(&mut ui), "Customers in orders");
    assert_eq!(tabs(&mut ui).len(), 2, "an open table is found again");
}

#[gpui_kit::test]
fn a_new_query_never_replaces_a_tab_and_keeps_its_database(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-t");
    ui.press("cmd-o");
    ui.until_text("warehouse in Commerce main");
    ui.input("warehouse");
    ui.press("enter");
    ui.until_text("CarrierAllocation");
    ui.press("cmd-t");
    assert_eq!(tabs(&mut ui), ["Query 1 in orders", "Query 2 in warehouse"]);
    ui.press("ctrl-tab");
    assert_eq!(active_tab(&mut ui), "Query 1 in orders");
    assert!(ui.shows("Runs in orders"), "the tab says where it runs");
}

#[gpui_kit::test]
fn tabs_are_renamed_closed_and_opened_again(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-t");
    ui.input("SELECT 1 AS first");
    ui.press("cmd-t");
    ui.press("cmd-t");
    let menu = |ui: &mut Ui, tab: &str, item: &str| {
        let ix = tabs(ui).iter().position(|t| t == tab).unwrap();
        ui.with(|w, cx| w.within("doc-tabs").right_click(ix, cx));
        ui.click_label(item);
    };
    menu(&mut ui, "Query 2 in orders", "Rename…");
    ui.press("cmd-a");
    ui.input("late refunds");
    ui.press("enter");
    assert_eq!(
        tabs(&mut ui),
        ["Query 1 in orders", "late refunds in orders", "Query 3 in orders"]
    );
    menu(&mut ui, "late refunds in orders", "Close the others");
    assert_eq!(tabs(&mut ui), ["late refunds in orders"]);
    ui.press("cmd-shift-t");
    ui.press("cmd-shift-t");
    assert_eq!(tabs(&mut ui).len(), 3);
    let texts: Vec<String> = (0..3)
        .map(|_| {
            ui.press("ctrl-tab");
            sql(&mut ui)
        })
        .collect();
    assert!(texts.contains(&"SELECT 1 AS first".to_string()), "{texts:?}");
    ui.press("cmd-w");
    assert_eq!(tabs(&mut ui).len(), 2);
}

#[gpui_kit::test]
fn tabs_and_unsaved_text_come_back_after_a_restart_without_running(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.with(|w, cx| w.double_click("table-Customers", cx));
    ui.press("cmd-t");
    ui.input("SELECT 'not saved'");
    let (settings, before) = (ui.settings(), tabs(&mut ui));
    let mut again = Ui::start(settings, None, FakeCloud::start(), ui.cx);
    again.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    assert_eq!(tabs(&mut again), before);
    assert_eq!(active_tab(&mut again), "Query 1 in orders");
    assert_eq!(sql(&mut again), "SELECT 'not saved'");
    let ran = again.fake.requests().iter().filter(|r| r.contains("not saved")).count();
    assert_eq!(ran, 0);
}

#[gpui_kit::test]
fn coming_back_to_a_project_finds_everything_as_it_was(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-t");
    ui.input("SELECT 42");
    let before = tabs(&mut ui);
    for project in [STAGING, PROD] {
        ui.press("cmd-p");
        ui.input(project);
        ui.press("enter");
    }
    assert_eq!(tabs(&mut ui), before);
    assert_eq!(sql(&mut ui), "SELECT 42");
}

#[gpui_kit::test]
fn the_open_tab_stays_in_sight_when_the_window_gets_smaller(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let to = |ui: &mut Ui, width: f32| {
        let size = gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.));
        ui.cx.simulate_window_resize(ui.window, size);
        ui.settle();
    };
    to(&mut ui, 1440.);
    for _ in 0..6 {
        ui.press("cmd-t");
    }
    to(&mut ui, 1000.);
    let tab = ui.with(|w, _| w.find_by_label("Query 6 in orders").bounds());
    // The list of all tabs stands between the tabs and this button.
    let button = ui.find("new-query").expect("the button").bounds();
    let end = button.left() - button.size.width;
    assert!(tab.right() <= end, "cut: {tab:?}, {button:?}");
}

#[gpui_kit::test]
fn the_question_for_an_export_has_even_room_around_its_buttons(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click("export");
    ui.until("the question", |w, _| w.try_find("export-start").is_some());
    ui.settle();
    let button = ui.find("export-start").expect("the button").bounds();
    let mut window = gpui_kit::VisualTestContext::from_window(ui.window, ui.cx);
    let around = window.debug_bounds("dialog-0").expect("the question");
    let (beside, below) = (around.right() - button.right(), around.bottom() - button.bottom());
    assert!(
        (beside - below).abs() <= gpui_kit::px(1.),
        "{beside:?} beside, {below:?} below"
    );
}

#[gpui_kit::test]
fn tabs_are_put_in_another_order_and_closed_to_the_right(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    for _ in 0..3 {
        ui.press("cmd-t");
    }
    ui.with(|w, cx| {
        let of = |label: &str| w.find_by_label(label).bounds();
        let (from, to) = (of("Query 3 in orders"), of("Query 1 in orders"));
        let left_half = gpui_kit::point(to.left() + to.size.width * 0.2, to.center().y);
        w.drag(from.center(), left_half, cx);
    });
    assert_eq!(
        tabs(&mut ui),
        ["Query 3 in orders", "Query 1 in orders", "Query 2 in orders"]
    );
    assert_eq!(active_tab(&mut ui), "Query 3 in orders");
    ui.with(|w, cx| w.within("doc-tabs").right_click(0usize, cx));
    ui.click_label("Close those to the right");
    assert_eq!(tabs(&mut ui), ["Query 3 in orders"]);
}

#[gpui_kit::test]
fn the_explorer_keeps_the_width_it_was_given(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let width = |ui: &mut Ui| ui.find("explorer").unwrap().bounds().size.width;
    let before = width(&mut ui);
    ui.with(|w, cx| {
        let b = w.find("explorer").bounds();
        let from = gpui_kit::point(b.right(), b.center().y);
        w.drag(from, from + gpui_kit::point(gpui_kit::px(80.), gpui_kit::px(0.)), cx);
    });
    let after = width(&mut ui);
    assert!(
        (after - before - gpui_kit::px(80.)).abs() < gpui_kit::px(3.),
        "{before:?} to {after:?}"
    );
    let settings = ui.settings();
    let mut again = Ui::start(settings, None, FakeCloud::start(), ui.cx);
    assert!((width(&mut again) - after).abs() < gpui_kit::px(3.));
}

// The rows of a table

fn open_table(ui: &mut Ui, name: &str) {
    ui.click(&format!("table-{name}"));
    ui.until("rows", |w, _| {
        w.find_all_by_role(Role::GridCell).iter().any(|c| c.visible())
    });
}

/// The visible cells under a column header, from top to bottom.
fn column(ui: &mut Ui, header: &str) -> Vec<String> {
    ui.with(|w, _| column_in(w, header))
}

fn column_in(w: &Window, header: &str) -> Vec<String> {
    let heads = w.find_all_by_role(Role::ColumnHeader);
    let head = heads.iter().find(|h| h.label() == Some(header) && h.visible());
    let x = head.unwrap_or_else(|| panic!("no column {header}")).bounds().center().x;
    let all = w.find_all_by_role(Role::GridCell);
    let mut cells: Vec<_> = all
        .iter()
        .filter(|c| c.visible() && c.bounds().left() <= x && x < c.bounds().right())
        .map(|c| (c.bounds().top(), c.label().unwrap_or_default().to_string()))
        .collect();
    cells.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    cells.into_iter().map(|c| c.1).collect()
}

fn status(ui: &mut Ui) -> String {
    ui.find("grid-status")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

fn shown_sql(ui: &mut Ui) -> String {
    ui.find("shown-sql")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

fn header(ui: &mut Ui, name: &str) {
    let id = format!("header-{name}");
    ui.click(&id);
}

#[gpui_kit::test]
fn rows_come_in_the_order_of_the_key_and_nothing_looks_like_null_but_null(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    let ids = column(&mut ui, "OrderId");
    assert_eq!(ids[..3], ["ORD-1000000", "ORD-1000001", "ORD-1000002"]);
    assert!(
        status(&mut ui).starts_with("100 rows loaded, more below"),
        "{}",
        status(&mut ui)
    );
    assert!(
        shown_sql(&mut ui).contains("ORDER BY OrderId LIMIT 100"),
        "{}",
        shown_sql(&mut ui)
    );
    ui.press("cmd-t");
    open_table(&mut ui, "SensorReadings");
    assert_eq!(column(&mut ui, "Region")[0], "NULL");
    header(&mut ui, "Region");
    header(&mut ui, "Region");
    ui.until("sorted", |w, _| support::shows(w, "south"));
}

#[gpui_kit::test]
fn every_page_follows_the_last_row(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "SensorReadings");
    ui.click_label("NULL");
    ui.until("the last page", |w, cx| {
        w.press("cmd-down", cx);
        support::shows(w, "360 rows, all loaded")
    });
    ui.press("cmd-down");
    ui.until("the last row", |w, _| support::shows(w, "Row 360"));
    let read = ui.fake.requests().iter().filter(|r| r.contains(SQL)).count();
    assert!(read >= 4, "{read}");
}

#[gpui_kit::test]
fn a_click_on_a_header_sorts_and_keeps_the_tab(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    header(&mut ui, "Order");
    ui.until("ascending", |w, _| support::shows(w, "Sorted by Order, ascending"));
    ui.until_text("ORDER BY `Order`, GroupId LIMIT");
    ui.until("rows", |w, _| support::shows(w, "12 rows, all loaded"));
    assert_eq!(column(&mut ui, "Order")[..3], ["1", "2", "3"]);
    header(&mut ui, "Order");
    ui.until("descending", |w, _| support::shows(w, "Sorted by Order, descending"));
    ui.until_text("ORDER BY `Order` DESC, GroupId LIMIT");
    // The rows of before stay until the new ones are there.
    ui.until("rows", |w, _| column_in(w, "Order").first().is_some_and(|c| c == "12"));
    assert_eq!(column(&mut ui, "Order")[..2], ["12", "11"]);
    assert!(ui.shows("12 rows, all loaded"));
    ui.click("table-Orders");
    assert_eq!(tabs(&mut ui), ["Group in orders", "Orders in orders"]);
}

#[gpui_kit::test]
fn the_statement_of_a_table_opens_as_a_new_query(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    ui.click("open-as-query");
    assert_eq!(active_tab(&mut ui), "Query 1 in orders");
    let text = sql(&mut ui);
    assert!(
        text.contains("FROM `Group`") && text.contains("ORDER BY GroupId"),
        "{text}"
    );
}

#[gpui_kit::test]
fn the_page_size_is_chosen_and_remembered(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click("page-size");
    ui.click_label("500 at a time");
    ui.until_text("500 rows loaded, more below");
    assert!(shown_sql(&mut ui).contains("LIMIT 500"));
    let state = ui.settings();
    let state = state.tool_state(PROD, "spanner").unwrap();
    assert_eq!(state["prefs"]["page_size"], 500);
}

#[gpui_kit::test]
fn a_table_that_does_not_load_says_why_and_can_be_repeated(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.fake.fault(Fault::new(SQL, FaultKind::Forbidden));
    ui.click("table-Orders");
    ui.until("the error", |w, _| w.try_find("rows-error-action").is_some());
    assert!(!ui.shows("No rows"));
    ui.fake.clear_faults();
    ui.click("rows-error-action");
    ui.until_text("100 rows loaded");
}

// Filters

/// Fills in the filter line: a column, an operator, and a value.
fn add_filter(ui: &mut Ui, column: &str, op: &str, value: &str) {
    ui.press("alt-cmd-f");
    choose(ui, "filter-column", column);
    choose(ui, "filter-op", op);
    if !value.is_empty() {
        ui.click("filter-value");
        ui.input(value);
    }
}

fn choose(ui: &mut Ui, id: &str, option: &str) {
    ui.click(id);
    ui.until(option, |w, _| {
        w.find_all_by_role(Role::ListItem)
            .iter()
            .any(|o| o.label() == Some(option) && o.visible())
    });
    ui.click_role(Role::ListItem, option);
}

#[gpui_kit::test]
fn a_filter_is_built_checked_switched_off_and_cleared(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    add_filter(&mut ui, "Status", "is", "LATE");
    ui.press("enter");
    ui.until_text("Status is LATE");
    ui.until("only late ones", |w, _| {
        !support::shows(w, "PAID") && support::shows(w, "LATE") && support::shows(w, "rows loaded")
    });
    assert!(
        shown_sql(&mut ui).contains("WHERE Status = 'LATE' ORDER BY"),
        "{}",
        shown_sql(&mut ui)
    );
    assert!(ui.shows("Orders in orders"));
    ui.click("filter-on-0");
    ui.until_gone("WHERE");
    assert!(ui.shows("Status is LATE"), "it is still there");
    ui.click("filter-on-0");
    ui.until_text("WHERE Status");
    ui.click("clear-filters");
    ui.until_gone("Status is LATE");
    assert!(!shown_sql(&mut ui).contains("WHERE"));
}

#[gpui_kit::test]
fn a_value_that_does_not_fit_is_explained_and_not_sent(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    let before = ui.fake.count(SQL);
    add_filter(&mut ui, "DeliverOn", "at least", "tomorrow");
    ui.press("enter");
    ui.until_text("Type a date, such as 2026-12-24");
    assert_eq!(ui.fake.count(SQL), before);
    ui.press("cmd-a");
    ui.input("2026-12-30");
    ui.press("enter");
    ui.until_text("DeliverOn at least 2026-12-30");
    ui.until_text("WHERE DeliverOn >= DATE '2026-12-30'");
}

#[gpui_kit::test]
fn a_filter_reaches_into_json_and_messages(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("alt-cmd-f");
    choose(&mut ui, "filter-column", "Meta");
    ui.click("filter-path");
    ui.input("device.os");
    ui.click("filter-value");
    ui.input("Android");
    ui.press("enter");
    ui.until_text("Meta.device.os is Android");
    ui.until_text("WHERE JSON_VALUE(Meta, '$.device.os') = 'Android'");
    ui.until_text("rows loaded");
    ui.press("alt-cmd-f");
    choose(&mut ui, "filter-column", "Detail");
    ui.click("filter-path");
    ui.input("ship_to.city");
    ui.click("filter-value");
    ui.input("Lagos");
    ui.press("enter");
    ui.until_text("CAST(Detail.ship_to.city AS STRING) = 'Lagos'");
}

#[gpui_kit::test]
fn nothing_left_by_a_filter_is_not_an_empty_table(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    add_filter(&mut ui, "Note", "contains", "no such note");
    ui.press("enter");
    ui.until_text("No rows fit the filters");
    ui.click("show-all");
    ui.until_text("100 rows loaded");
    add_filter(&mut ui, "Note", "is NULL", "");
    assert!(ui.find("filter-value").is_none(), "NULL needs no value");
    ui.click("filter-apply");
    ui.until_text("WHERE Note IS NULL");
}

#[gpui_kit::test]
fn rows_are_counted_on_request(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click("count");
    ui.until_text("5,000 in total");
    ui.fake.fault(Fault::new(SQL, FaultKind::Slow(3_000)));
    ui.click("count");
    ui.click("stop-count");
    assert!(ui.find("count").is_some(), "it stopped");
}

// Columns

#[gpui_kit::test]
fn columns_are_hidden_found_and_remembered(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click("columns");
    ui.until_text("Show CustomerId");
    ui.input("curr");
    ui.until_gone("Show CustomerId");
    ui.click_label("Show Currency");
    let heads = ui.labels_of(Role::ColumnHeader);
    assert!(
        !heads.contains(&"Currency".to_string()) && heads.contains(&"Total".to_string()),
        "{heads:?}"
    );
    ui.press("escape");
    let state = ui.settings();
    let state = state.tool_state(PROD, "spanner").unwrap();
    let key = format!("{}#Orders", database(PROD, "commerce-main", "orders"));
    assert_eq!(state["prefs"]["columns"][key]["hidden"][0], "Currency");
    ui.click("columns");
    ui.click("all-columns");
    ui.until("the column", |w, _| {
        w.find_all_by_role(Role::ColumnHeader)
            .iter()
            .any(|h| h.label() == Some("Currency"))
    });
}

// Menus

/// Right clicks the first visible cell with this label, and waits for its menu.
fn cell_menu(ui: &mut Ui, label: &str) {
    ui.with(|w, cx| {
        let all = w.find_all_by_role(Role::GridCell);
        let cell = all.iter().find(|c| c.visible() && c.label() == Some(label));
        let at = cell.unwrap_or_else(|| panic!("no cell {label}")).bounds().center();
        w.pointer_down(at, gpui_kit::MouseButton::Right, cx);
        w.pointer_up(at, gpui_kit::MouseButton::Right, cx);
    });
    ui.until("the menu", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
}

fn pick(ui: &mut Ui, item: &str) {
    ui.click_role(Role::MenuItem, item);
}

fn clipboard(ui: &mut Ui) -> String {
    ui.settle();
    ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

#[gpui_kit::test]
fn a_cell_offers_filters_and_a_query_from_its_value(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    cell_menu(&mut ui, "SHIPPED");
    pick(&mut ui, "Only rows with this value");
    ui.until_text("Status is SHIPPED");
    ui.until_text("WHERE Status = 'SHIPPED'");
    ui.until_text("rows loaded");
    cell_menu(&mut ui, "NULL");
    pick(&mut ui, "Hide rows with NULL here");
    ui.until_text("IS NOT NULL");
    ui.until_text("rows loaded");
    cell_menu(&mut ui, "SHIPPED");
    pick(&mut ui, "Query from here in a new tab");
    assert_eq!(
        sql(&mut ui),
        "SELECT *\nFROM Orders\nWHERE Status = 'SHIPPED'\nLIMIT 100"
    );
    assert_eq!(tabs(&mut ui).len(), 2);
}

#[gpui_kit::test]
fn a_header_offers_sorting_hiding_and_counting(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    let menu = |ui: &mut Ui, name: &str| {
        let id = gpui_kit::SharedString::from(format!("header-{name}"));
        ui.with(|w, cx| w.right_click(id, cx));
        ui.until("the menu", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
    };
    menu(&mut ui, "Status");
    pick(&mut ui, "Sort descending");
    ui.until_text("ORDER BY Status DESC, OrderId");
    ui.until_text("rows loaded");
    menu(&mut ui, "CustomerId");
    pick(&mut ui, "Hide this column");
    ui.until_text("Columns, 1 hidden");
    menu(&mut ui, "Status");
    pick(&mut ui, "Copy the name");
    assert_eq!(clipboard(&mut ui), "Status");
    menu(&mut ui, "Status");
    pick(&mut ui, "Move left");
    let heads = ui.labels_of(Role::ColumnHeader);
    assert_eq!(heads[..3], ["Row", "Status", "OrderId"]);
    menu(&mut ui, "Status");
    pick(&mut ui, "Count the distinct values in a new tab");
    assert!(sql(&mut ui).starts_with("SELECT Status AS Status, COUNT(*) AS n\nFROM Orders\nGROUP BY 1"));
}

#[gpui_kit::test]
fn the_menu_of_a_cell_opens_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click_role(Role::GridCell, "ORD-1000001");
    ui.press("shift-f10");
    ui.until("the menu", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
    ui.press("escape");
    ui.until("no menu", |w, _| w.find_all_by_role(Role::MenuItem).is_empty());
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "ORD-1000001", "the cell has the keyboard again");
}

#[gpui_kit::test]
fn a_foreign_key_opens_the_row_it_points_at(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    let customer = column(&mut ui, "CustomerId")[0].clone();
    cell_menu(&mut ui, &customer);
    pick(&mut ui, "Open the row in Customers");
    ui.until_text("1 row, all loaded");
    assert_eq!(active_tab(&mut ui), "Customers in orders");
    assert_eq!(column(&mut ui, "CustomerId"), [customer]);
    assert_eq!(tabs(&mut ui).len(), 2, "the orders are still there");
}

// How values look

#[gpui_kit::test]
fn null_empty_and_the_word_null_are_told_apart(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click("columns");
    ui.until_text("Show OrderId");
    for c in ["CustomerId", "Total", "Currency", "State", "Detail", "Meta"] {
        ui.click(&format!("column-{c}"));
    }
    ui.press("escape");
    let notes = column(&mut ui, "Note");
    for look in ["NULL", "empty text", "the text NULL"] {
        assert!(notes.iter().any(|n| n == look), "{look}: {notes:?}");
    }
    cell_menu(&mut ui, "empty text");
    pick(&mut ui, "Copy the value as SQL");
    assert_eq!(clipboard(&mut ui), "''");
    cell_menu(&mut ui, "the text NULL");
    pick(&mut ui, "Copy the value as SQL");
    assert_eq!(clipboard(&mut ui), "'NULL'");
}

#[gpui_kit::test]
fn messages_and_enums_are_decoded_and_times_follow_the_switch(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    let state = column(&mut ui, "State");
    assert!(state.iter().any(|s| s == "PAID" || s == "SHIPPED"), "{state:?}");
    let detail = column(&mut ui, "Detail");
    assert!(
        detail
            .iter()
            .any(|d| d.contains("\"ship_to\"") && d.contains("Harbour Street")),
        "{detail:?}"
    );
    open_table(&mut ui, "SensorReadings");
    ui.until("readings", |w, _| {
        w.find_all_by_role(Role::ColumnHeader)
            .iter()
            .any(|h| h.label() == Some("ReadAt"))
    });
    ui.click("zone");
    assert_eq!(ui.find("zone").unwrap().label(), Some("UTC"));
    // The first reading was taken at 08:00 UTC, the one of sequence 89 then 89 minutes before.
    let (sequence, at) = (column(&mut ui, "Sequence"), column(&mut ui, "ReadAt"));
    assert_eq!((sequence[0].as_str(), at[0].as_str()), ("89", "2026-12-24 06:31:00"));
}

// The row panel

fn panel(ui: &mut Ui) -> Vec<String> {
    ui.with(|w, _| {
        let left = w.find("row-panel").bounds().left();
        w.find_all_by_role(Role::TreeItem)
            .iter()
            .filter(|e| e.visible() && e.bounds().left() >= left)
            .filter_map(|e| e.label().map(str::to_string))
            .collect()
    })
}

#[gpui_kit::test]
fn the_row_panel_keeps_the_width_it_was_given_also_with_larger_text(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    customer(&mut ui);
    let (before, _) = ui.in_text_sizes("row-panel");
    ui.drag_edge("row-panel", Edge::Left, -70.);
    let (wide, _) = ui.in_text_sizes("row-panel");
    assert!(wide > before + 3., "{before} {wide}");
    ui.press("cmd-=");
    let (larger, _) = ui.in_text_sizes("row-panel");
    assert!((larger - wide).abs() < 0.2, "{wide} {larger}");
    // Closed and opened again it is as wide.
    ui.press("space");
    assert!(ui.find("row-panel").is_none());
    ui.press("space");
    let (again, _) = ui.in_text_sizes("row-panel");
    assert!((again - wide).abs() < 0.2, "{wide} {again}");
}

#[gpui_kit::test]
fn the_sql_keeps_the_height_it_was_given_also_with_larger_text(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-t");
    ui.input("SELECT 42");
    ui.press("cmd-enter");
    ui.until_label("42");
    let (_, before) = ui.in_text_sizes("editor");
    ui.drag_edge("editor", Edge::Bottom, 60.);
    let (_, high) = ui.in_text_sizes("editor");
    assert!(high > before + 3., "{before} {high}");
    ui.press("cmd-=");
    let (_, larger) = ui.in_text_sizes("editor");
    assert!((larger - high).abs() < 0.2, "{high} {larger}");
}

/// Opens the row panel on the second customer, who has an address and tags.
fn customer(ui: &mut Ui) {
    open_table(ui, "Customers");
    header(ui, "Name");
    ui.until_text("ORDER BY Name, CustomerId");
    ui.until("rows", |w, _| {
        !w.find("grid-status").label().unwrap_or_default().contains("Loading")
    });
    let id = column(ui, "CustomerId")[1].clone();
    ui.click_role(Role::GridCell, &id);
    ui.press("space");
    ui.until_text("Row 2");
}

#[gpui_kit::test]
fn the_row_panel_shows_everything_and_follows_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    customer(&mut ui);
    let all = panel(&mut ui);
    assert!(all[0].starts_with("CustomerId: "), "{all:?}");
    assert!(all.iter().any(|l| l == "Address, 4 parts"), "{all:?}");
    ui.press("down");
    ui.until_text("Row 3");
    ui.press("escape");
    assert!(ui.find("row-panel").is_none());
    ui.press("enter");
    ui.until_text("Row 3");
    ui.click("previous-row");
    ui.until_text("Row 2");
    ui.click("close-row");
    ui.press("down");
    ui.press("space");
    ui.until_text("Row 3");
}

#[gpui_kit::test]
fn nested_values_fold_are_found_and_make_filters(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    customer(&mut ui);
    ui.click("value-Address");
    assert!(panel(&mut ui).iter().all(|l| !l.starts_with("city")), "folded");
    ui.click("row-search");
    ui.input("city");
    let found = panel(&mut ui);
    assert_eq!(found[0], "Address, 4 parts");
    assert!(found[1..].iter().any(|l| l.starts_with("city: ")), "{found:?}");
    assert!(!found.iter().any(|l| l.starts_with("CustomerId")), "{found:?}");
    let city = ui
        .find("value-Address.city")
        .unwrap()
        .label()
        .unwrap()
        .replace("city: ", "");
    ui.with(|w, cx| w.right_click("value-Address.history.0.city", cx));
    pick(&mut ui, "Copy the path");
    assert_eq!(clipboard(&mut ui), "Address.history[0].city");
    ui.with(|w, cx| w.right_click("value-Address.city", cx));
    pick(&mut ui, "Only rows with this value");
    ui.until_text(&format!("Address.city is {city}"));
    ui.until_text("JSON_VALUE(Address, '$.city') = ");
}

#[gpui_kit::test]
fn the_row_panel_works_from_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    customer(&mut ui);
    ui.click("row-search");
    ui.input("Address");
    ui.press("down");
    ui.press("left");
    assert_eq!(panel(&mut ui), ["Address, 4 parts"]);
    ui.click("row-search");
    ui.press("backspace");
    assert!(panel(&mut ui).len() > 4, "another search starts with everything open");
    ui.press("cmd-a");
    ui.press("escape");
    assert!(ui.find("row-panel").is_none(), "Escape closes it");
}

#[gpui_kit::test]
fn an_empty_field_of_a_row_stands_in_its_place_with_null(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click_role(Role::GridCell, "ORD-1000000");
    ui.press("space");
    ui.until("the panel", |w, _| w.try_find("row-panel").is_some());
    let fields = panel(&mut ui);
    let name = |f: &String| f.split([':', ',']).next().unwrap_or_default().to_string();
    let names: Vec<String> = fields.iter().map(name).collect();
    let at = |wanted: &str| {
        names
            .iter()
            .position(|n| n == wanted)
            .unwrap_or_else(|| panic!("{wanted} in {names:?}"))
    };
    // The order of the table, whether a field holds something or not.
    assert!(at("Currency") < at("State") && at("State") < at("Detail"), "{names:?}");
    assert_eq!(fields[at("State")], "State: NULL");
    assert!(!ui.shows("empty field"), "nothing is folded away");
    // Each one starts where the one before it ends, line included.
    let place = |ui: &mut Ui, id: &str| ui.find(id).unwrap().bounds();
    let (above, below) = (place(&mut ui, "value-Total"), place(&mut ui, "value-Currency"));
    assert_eq!(above.bottom(), below.top());
}

#[gpui_kit::test]
fn several_rows_turn_the_toolbar_into_their_count(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    let first = |ui: &mut Ui| {
        ui.with(|w, _| {
            let all = w.find_all_by_role(Role::GridCell);
            let cell = all.iter().find(|c| c.label() == Some("Group 1")).unwrap();
            cell.bounds().top()
        })
    };
    let before = first(&mut ui);
    ui.click_role(Role::GridCell, "Group 1");
    ui.press("shift-space");
    assert!(ui.find("selected").is_none(), "one row is no selection yet");
    ui.press("shift-down");
    assert_eq!(ui.find("selected").unwrap().label(), Some("2 rows selected"));
    assert_eq!(first(&mut ui), before, "the rows stay where they are");
    assert!(ui.find("add-filter").is_none_or(|b| !b.visible()));

    ui.click("copy-rows");
    pick(&mut ui, "Copy as CSV");
    assert_eq!(
        clipboard(&mut ui),
        "\"GroupId\",\"Order\",\"Name\"\r\n\"1\",\"11\",\"Group 1\"\r\n\"2\",\"10\",\"Group 2\"\r\n"
    );
    // Only these two go into the file.
    ui.click("export-rows");
    ui.until_text("Export 2 rows of Group");
    ui.click_label("CSV");
    let folder = ui.dir.path().to_string_lossy().to_string();
    ui.click("export-folder");
    ui.press("cmd-a");
    ui.input(&folder);
    ui.click("export-start");
    ui.until_text("Exported 2 rows to Group");
    ui.until_faded();
    let file = ui.dir.path().join("Group.csv");
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 3, "{text}");
    assert!(text.contains("Group 1") && text.contains("Group 2"), "{text}");

    ui.click_role(Role::GridCell, "Group 1");
    assert!(ui.find("selected").is_none());
    ui.press("shift-space");
    ui.press("shift-down");
    assert!(ui.find("selected").is_some());
    ui.press("escape");
    assert!(ui.find("selected").is_none(), "Escape brings the toolbar back");
    assert!(ui.find("add-filter").is_some_and(|b| b.visible()));
    ui.click_role(Role::GridCell, "Group 1");
    ui.press("shift-space");
    ui.press("shift-down");
    ui.click("clear-selection");
    assert!(ui.find("selected").is_none());
}

// Copies

#[gpui_kit::test]
fn cells_and_rows_are_copied_in_every_form(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    ui.click_role(Role::GridCell, "Group 1");
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "Group 1");
    // Once in the history of copies, under the name the grid gives it.
    ui.settle();
    let kept: Vec<String> = ui.cx.update(|cx| {
        let copies = gcloud_ui::state::AppState::copies(cx).all();
        copies.iter().map(|c| c.from.what.clone()).collect()
    });
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_ne!(kept[0], "Selected text");
    ui.press("alt-cmd-c");
    assert_eq!(
        clipboard(&mut ui),
        "{\n  \"GroupId\": \"1\",\n  \"Order\": \"11\",\n  \"Name\": \"Group 1\"\n}"
    );
    ui.press("shift-space");
    ui.press("shift-down");
    ui.press("cmd-c");
    assert_eq!(
        clipboard(&mut ui),
        "\"GroupId\",\"Order\",\"Name\"\r\n\"1\",\"11\",\"Group 1\"\r\n\"2\",\"10\",\"Group 2\"\r\n"
    );
    ui.until_text("Copied 2 rows as CSV");
    ui.press("shift-f10");
    pick(&mut ui, "Copy the 2 rows as CSV");
    assert_eq!(
        clipboard(&mut ui),
        "\"GroupId\",\"Order\",\"Name\"\r\n\"1\",\"11\",\"Group 1\"\r\n\"2\",\"10\",\"Group 2\"\r\n"
    );
    ui.press("shift-f10");
    pick(&mut ui, "Copy the 2 rows as INSERT");
    assert_eq!(
        clipboard(&mut ui),
        "INSERT INTO `Group` (GroupId, `Order`, Name)\nVALUES (1, 11, 'Group 1');\nINSERT INTO `Group` (GroupId, `Order`, Name)\nVALUES (2, 10, 'Group 2');\n"
    );
}

#[gpui_kit::test]
fn a_row_becomes_a_statement_in_a_new_tab(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    cell_menu(&mut ui, "Group 1");
    pick(&mut ui, "Write an UPDATE of Name in this row");
    assert_eq!(
        sql(&mut ui),
        "UPDATE `Group`\nSET Name = 'Group 1'\nWHERE GroupId = 1",
        "only what was pointed at, so nobody's newer value is written over"
    );
    ui.press("ctrl-shift-tab");
    ui.settle();
    cell_menu(&mut ui, "1");
    pick(&mut ui, "Write an UPDATE of this row");
    assert_eq!(
        sql(&mut ui),
        "UPDATE `Group`\nSET `Order` = 11,\n    Name = 'Group 1'\nWHERE GroupId = 1"
    );
}

// Protobuf types that the user picks

#[gpui_kit::test]
fn bytes_are_read_as_a_type_that_is_picked_and_remembered(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "RawMessages");
    let raw = column(&mut ui, "Body");
    assert!(raw[0].starts_with("5 B"), "{raw:?}");
    cell_menu(&mut ui, &raw[1]);
    ui.press("escape");
    ui.with(|w, cx| w.right_click("header-Body", cx));
    pick(&mut ui, "Read as a protobuf type…");
    ui.until_text("Read Body as");
    choose(&mut ui, "message-type", "shop.v1.Money");
    ui.click("read-as-ok");
    ui.until("decoded", |w, _| support::shows(w, "\"currency\":\"EUR\""));
    ui.until("no question on screen", |w, _| w.try_find("read-as-ok").is_none());
    let read = column(&mut ui, "Body");
    assert_eq!(read[0], raw[0], "bytes that are no such message stay bytes");
    ui.click_role(Role::GridCell, &raw[0]);
    ui.press("space");
    ui.until_text("These bytes are not a shop.v1.Money");
    let state = ui.settings();
    let state = state.tool_state(PROD, "spanner").unwrap();
    let key = format!("{}#RawMessages", database(PROD, "commerce-main", "orders"));
    assert_eq!(state["prefs"]["columns"][key]["read_as"]["Body"], "shop.v1.Money");
}

#[gpui_kit::test]
fn types_can_come_from_a_descriptor_file(cx: &mut TestAppContext) {
    let mut ui = Ui::start(
        with_database(PROD, "analytics-replica", "web-events"),
        None,
        FakeCloud::start(),
        cx,
    );
    ui.until("the tables", |w, _| w.try_find("table-BeaconFrames").is_some());
    let file = ui.dir.path().join("shop.binpb");
    std::fs::write(&file, fakecloud::descriptors()).unwrap();
    let broken = ui.dir.path().join("notes.txt");
    std::fs::write(&broken, "not descriptors").unwrap();
    open_table(&mut ui, "BeaconFrames");
    ui.with(|w, cx| w.right_click("header-Frame", cx));
    pick(&mut ui, "Read as a protobuf type…");
    ui.until_text("This database brings no protobuf types");
    ui.click("descriptor-file");
    ui.cx.simulate_path_prompt_response(|_| Some(vec![broken]));
    ui.until_text("notes.txt is not a descriptor set");
    ui.click("descriptor-file");
    ui.cx.simulate_path_prompt_response(|_| Some(vec![file]));
    ui.until_text("shop.binpb");
    choose(&mut ui, "message-type", "shop.v1.Money");
    ui.click("read-as-ok");
    ui.until("decoded", |w, _| support::shows(w, "\"currency\":\"SEK\""));
}

// Widths

#[gpui_kit::test]
fn a_column_is_made_wider_and_stays_so(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    let edge = |ui: &mut Ui| {
        ui.with(|w, _| {
            let heads = w.find_all_by_role(Role::ColumnHeader);
            let b = heads.iter().find(|h| h.label() == Some("Order")).unwrap().bounds();
            (b.right(), b.center().y)
        })
    };
    let (right, y) = edge(&mut ui);
    let from = gpui_kit::point(right - gpui_kit::px(2.), y);
    ui.with(|w, cx| w.drag(from, from + gpui_kit::point(gpui_kit::px(90.), gpui_kit::px(0.)), cx));
    assert!(edge(&mut ui).0 > right + gpui_kit::px(70.));
    let state = ui.settings();
    let state = state.tool_state(PROD, "spanner").unwrap();
    let key = format!("{}#Group", database(PROD, "commerce-main", "orders"));
    assert!(state["prefs"]["columns"][key]["widths"]["Order"].as_f64().unwrap() > 8.);
}

// Export

#[gpui_kit::test]
fn a_notice_covers_no_command(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    export(&mut ui, "The 100 loaded rows", "CSV");
    ui.click("export-start");
    ui.until_text("Exported 100 rows to Orders");
    // The outer one of the two, with its edge, takes the clicks. It slides in first.
    let mut last = None;
    ui.until("the notice at rest", |w, _| {
        std::thread::sleep(std::time::Duration::from_millis(60));
        let all = w.find_all_by_role(Role::Alert);
        let now = all.iter().map(|a| a.bounds()).max_by_key(|b| b.size.height);
        now.is_some() && std::mem::replace(&mut last, now) == now
    });
    let notice = last.unwrap();
    ui.with(|w, _| {
        for id in ["export", "columns", "page-size", "zone", "account"] {
            let at = w.find(id).bounds();
            assert!(!at.intersects(&notice), "{id} at {at:?} is covered by {notice:?}");
        }
    });
}

fn export(ui: &mut Ui, what: &str, format: &str) {
    ui.until("no question on screen", |w, _| w.try_find("export-start").is_none());
    ui.click("export");
    ui.until_text("Export Orders");
    ui.click_label(format);
    ui.click_label(what);
    let folder = ui.dir.path().to_string_lossy().to_string();
    ui.click("export-folder");
    ui.press("cmd-a");
    ui.input(&folder);
}

#[gpui_kit::test]
fn loaded_rows_and_whole_tables_are_exported(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    export(&mut ui, "The 100 loaded rows", "CSV");
    ui.click("export-start");
    ui.until_text("Exported 100 rows to Orders");
    export(&mut ui, "Every row of Orders", "JSON Lines");
    ui.click("export-start");
    ui.until_text("Exported 5,000 rows to Orders");
    let mut files: Vec<_> = std::fs::read_dir(ui.dir.path())
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort();
    let find = |end: &str| {
        files
            .iter()
            .find(|f| f.to_string_lossy().ends_with(end))
            .cloned()
            .unwrap()
    };
    let csv = std::fs::read_to_string(find(".csv")).unwrap();
    assert_eq!(csv.lines().next().unwrap().split(',').next(), Some("\"OrderId\""));
    assert!(csv.contains("\"'=SUM(A1:A9)\""), "no formulas");
    let lines = std::fs::read_to_string(find(".jsonl")).unwrap();
    assert_eq!(lines.lines().count(), 5000);
    let first: serde_json::Value = serde_json::from_str(lines.lines().next().unwrap()).unwrap();
    assert_eq!(first["OrderId"], "ORD-1000000");
    assert!(!files.iter().any(|f| f.to_string_lossy().ends_with(".part")));
}

#[gpui_kit::test]
fn an_export_can_be_stopped_and_leaves_nothing_behind(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    export(&mut ui, "Every row of Orders", "CSV");
    ui.fake.fault(Fault::new(SQL, FaultKind::Drip(200)));
    ui.click("export-start");
    ui.until_text("Exporting");
    ui.until("the question to be gone", |w, _| w.try_find("export-start").is_none());
    ui.click("export-stop");
    ui.until_gone("Exporting");
    // The half file is removed by the thread that wrote it.
    let folder = ui.dir.path().to_path_buf();
    ui.until("the half file to go", |_, _| {
        let mut files = std::fs::read_dir(&folder).unwrap();
        !files.any(|f| f.unwrap().file_name().to_string_lossy().starts_with("Orders"))
    });
}

#[gpui_kit::test]
fn rows_that_could_not_be_read_are_not_counted_as_none(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.fake.fault(Fault::new(SQL, FaultKind::Forbidden).times(9));
    ui.with(|w, cx| w.click("table-Orders", cx));
    ui.until("the error", |w, _| w.try_find("rows-error-action").is_some());
    assert_eq!(status(&mut ui), "Not loaded");
}

// What a daily user runs into

#[gpui_kit::test]
fn a_filter_takes_a_list_of_values(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    add_filter(&mut ui, "Status", "is one of", "NEW, LATE");
    ui.press("enter");
    ui.until_text("WHERE Status IN UNNEST(['NEW', 'LATE'])");
    // The rows of before stay in view until the new ones are there.
    let mut seen = vec![];
    for _ in 0..500 {
        seen = column(&mut ui, "Status");
        if !seen.contains(&"PAID".to_string()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(["NEW", "LATE"].iter().all(|s| seen.iter().any(|v| v == s)), "{seen:?}");
    assert!(seen.iter().all(|s| s == "NEW" || s == "LATE"), "{seen:?}");
}

#[gpui_kit::test]
fn the_row_panel_gives_a_time_to_its_last_digit(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click_role(Role::GridCell, "ORD-1000001");
    ui.press("space");
    ui.click("row-search");
    ui.input("PlacedAt");
    // As Spanner gave it, whatever the switch says.
    let exact = ui.find("note-PlacedAt").unwrap().label().unwrap().to_string();
    assert!(
        exact.contains('T') && exact.ends_with('Z') && exact.starts_with("20"),
        "{exact}"
    );
}

#[gpui_kit::test]
fn long_values_stay_on_their_row(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::GridCell);
        let heights: Vec<_> = all
            .iter()
            .filter(|c| c.visible())
            .map(|c| c.bounds().size.height)
            .collect();
        assert!(heights.windows(2).all(|h| h[0] == h[1]), "{heights:?}");
        let long = all
            .iter()
            .find(|c| c.label().is_some_and(|l| l.contains("ship_to")))
            .unwrap();
        assert!(!long.label().unwrap().contains('\n'));
        assert!(long.bounds().size.width <= gpui_kit::px(24. * 16. + 1.));
    });
}

#[gpui_kit::test]
fn a_row_becomes_an_insert_or_a_delete(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    cell_menu(&mut ui, "Group 1");
    pick(&mut ui, "Write a DELETE of this row");
    assert_eq!(sql(&mut ui), "DELETE FROM `Group`\nWHERE GroupId = 1");
    ui.click("table-Group");
    cell_menu(&mut ui, "Group 2");
    pick(&mut ui, "Write an INSERT like this row");
    assert_eq!(
        sql(&mut ui),
        "INSERT INTO `Group` (GroupId, `Order`, Name)\nVALUES (2, 10, 'Group 2')"
    );
    assert!(ui.fake.open_transactions() == 0, "nothing ran");
}

#[gpui_kit::test]
fn the_statement_of_a_table_is_copied(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    ui.click("copy-sql");
    assert_eq!(
        clipboard(&mut ui),
        "SELECT GroupId, `Order`, Name\nFROM `Group`\nORDER BY GroupId\nLIMIT 100"
    );
}

#[gpui_kit::test]
fn a_hundred_thousand_rows_scroll_without_waiting(cx: &mut TestAppContext) {
    support::alone();
    let mut ui = orders(cx);
    open_table(&mut ui, "Events");
    ui.click("page-size");
    ui.click_label("1000 at a time");
    ui.until_text("1,000 rows loaded, more below");
    ui.click_role(Role::GridCell, "1");
    let started = std::time::Instant::now();
    while !status(&mut ui).starts_with("100,000 rows, all loaded") {
        ui.press("cmd-down");
        assert!(started.elapsed().as_secs() < 90, "{}", status(&mut ui));
    }
    ui.press("cmd-down");
    ui.until_text("Row 100000");
    // Each step draws the whole window, in a build without optimisation.
    // The middle one counts, so that other work on this computer does not decide.
    let mut steps = vec![];
    for _ in 0..31 {
        let started = std::time::Instant::now();
        ui.press("pageup");
        steps.push(started.elapsed());
    }
    steps.sort();
    let each = steps[15];
    eprintln!("each step took {each:?}");
    assert!(each.as_millis() < 100, "{each:?}");
}

#[gpui_kit::test]
fn a_right_click_selects_its_cell_and_can_hide_its_value(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    cell_menu(&mut ui, "ORD-1000003");
    ui.press("escape");
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "ORD-1000003");
    cell_menu(&mut ui, "SHIPPED");
    pick(&mut ui, "Hide rows with this value");
    ui.until_text("Status is not SHIPPED");
    ui.until_text("rows loaded");
    let seen = column(&mut ui, "Status");
    assert!(!seen.is_empty() && !seen.contains(&"SHIPPED".to_string()), "{seen:?}");
}

#[gpui_kit::test]
fn a_nested_table_is_found_with_its_parents(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-f");
    ui.input("serials");
    let seen = listed(&mut ui);
    assert_eq!(
        seen,
        [
            "Tables, 3",
            "Orders",
            "OrderLines, inside Orders",
            "OrderLineSerials, inside OrderLines"
        ]
    );
}

// Queries

/// A new query tab on the database in front, with this text.
fn write(ui: &mut Ui, text: &str) {
    ui.press("cmd-t");
    ui.input(text);
    assert_eq!(sql(ui), text);
}

/// What the footer says about the result.
fn result(ui: &mut Ui) -> String {
    ui.find("result-status")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

#[gpui_kit::test]
fn a_query_shows_its_rows_the_time_and_where_they_came_from(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT Name FROM Customers ORDER BY Name LIMIT 7");
    ui.press("cmd-enter");
    ui.until("the rows", |w, _| {
        w.try_find("result-status")
            .is_some_and(|e| e.label().unwrap().starts_with("7 rows"))
    });
    let said = result(&mut ui);
    assert!(
        said.contains(" ms") && said.contains("from orders") && said.contains("read "),
        "{said}"
    );
    assert!(ui.shows("Name"));
}

#[gpui_kit::test]
fn the_statement_at_the_cursor_or_the_selection_runs(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT 1 AS first; SELECT 2 AS second; SELECT 3 AS third");
    ui.press("cmd-enter");
    ui.until_label("Ran SELECT 3 AS third");
    ui.press("cmd-up");
    ui.press("cmd-enter");
    ui.until_label("Ran SELECT 1 AS first");
    assert_eq!(
        ui.labels_of(Role::Tab)
            .iter()
            .filter(|l| l.starts_with("Result"))
            .count(),
        0
    );
    ui.press("cmd-a");
    ui.press("cmd-enter");
    ui.until_text("Result 3");
}

#[gpui_kit::test]
fn several_statements_give_a_result_each_and_stop_at_a_failure(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT 1 AS a; SELECT * FROM Nowhere; SELECT 3 AS c");
    ui.press("cmd-shift-enter");
    ui.until_text("Result 2, failed");
    let seen: Vec<String> = ui
        .labels_of(Role::Tab)
        .into_iter()
        .filter(|l| l.starts_with("Result"))
        .collect();
    assert_eq!(seen, ["Result 1, 1 row", "Result 2, failed", "Result 3, not run"]);
    ui.until_text("Table not found: Nowhere");
    ui.click_role(Role::Tab, "Result 3, not run");
    ui.until_text("A statement before it failed");
    ui.click_role(Role::Tab, "Result 1, 1 row");
    ui.until("the first", |w, _| {
        w.try_find("result-status")
            .is_some_and(|e| e.label().unwrap().starts_with("1 row "))
    });
}

#[gpui_kit::test]
fn a_running_query_keeps_the_old_rows_and_can_be_stopped(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT Name FROM Customers LIMIT 7");
    ui.press("cmd-enter");
    ui.until("the rows", |w, _| {
        w.try_find("result-status")
            .is_some_and(|e| e.label().unwrap().starts_with("7 rows"))
    });
    ui.fake.fault(Fault::new(SQL, FaultKind::Slow(60_000)));
    let gone = ui.fake.abandoned().len();
    ui.press("cmd-enter");
    ui.until_text("Running");
    assert!(ui.shows("Rows"), "the old rows are still there");
    ui.press("escape");
    ui.until_text("Stopped");
    assert!(ui.shows("Rows"));
    let started = std::time::Instant::now();
    while ui.fake.abandoned().len() == gone {
        assert!(started.elapsed().as_secs() < 5, "the server was not told");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    ui.fake.clear_faults();
    ui.click_label("Run again");
    ui.until("the rows", |w, _| {
        w.try_find("result-status")
            .is_some_and(|e| e.label().unwrap().starts_with("7 rows"))
    });
}

#[gpui_kit::test]
fn rows_appear_while_others_still_come(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT * FROM Orders");
    ui.fake.fault(Fault::new(SQL, FaultKind::Drip(300)));
    ui.press("cmd-enter");
    ui.until("some rows", |w, _| {
        w.try_find("result-status")
            .is_some_and(|e| e.label().unwrap().starts_with("Running") && e.label().unwrap().contains("rows so far"))
    });
    ui.press("escape");
    ui.until_text("Stopped");
}

#[gpui_kit::test]
fn a_long_result_stops_at_ten_thousand_rows_and_goes_on_when_asked(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT * FROM Events");
    ui.press("cmd-enter");
    ui.until_text("First 10,000 rows");
    ui.click_label("Load more");
    ui.until_text("First 20,000 rows");
}

#[gpui_kit::test]
fn a_lost_connection_keeps_the_rows_and_says_that_some_are_missing(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT * FROM Orders");
    ui.fake.fault(Fault::new(SQL, FaultKind::Cut));
    ui.press("cmd-enter");
    ui.until_text("Not all rows came");
    assert!(ui.shows("Rows"));
    assert!(result(&mut ui).contains("incomplete"), "{}", result(&mut ui));
}

#[gpui_kit::test]
fn a_mistake_in_the_sql_is_told_once_and_its_place_can_be_reached(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT 1;\nSELECT *\nFROM Ordrs");
    ui.press("cmd-enter");
    ui.until_text("Table not found: Ordrs");
    let said = ui.labels().iter().filter(|l| l.contains("Table not found")).count();
    assert_eq!(said, 1);
    assert!(!ui.shows("[at"), "the place is shown in words");
    ui.click_label("Line 3, column 6");
    ui.input("Orders");
    assert_eq!(
        sql(&mut ui),
        "SELECT 1;\nSELECT *\nFROM Orders",
        "the wrong name was selected"
    );
}

#[gpui_kit::test]
fn queries_run_while_the_schema_is_not_there(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("orders/ddl", FaultKind::Forbidden));
    let mut ui = Ui::start(with_database(PROD, "commerce-main", "orders"), None, fake, cx);
    // Before that the app looks who is signed in, and there is nowhere to write.
    ui.until_label("New query");
    ui.press("cmd-t");
    ui.input("SELECT 5 AS five");
    ui.press("cmd-enter");
    ui.until_text("from orders");
}

#[gpui_kit::test]
fn each_query_tab_runs_on_its_own_database(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT 1 AS a");
    ui.press("cmd-o");
    ui.until_text("warehouse in Commerce main");
    ui.input("scratch");
    ui.press("enter");
    ui.until_text("Database scratch in Commerce main");
    write(&mut ui, "SELECT 2 AS b");
    ui.press("cmd-enter");
    ui.until_text("from scratch");
    ui.press("ctrl-shift-tab");
    ui.until_text("Runs in orders");
    ui.press("cmd-enter");
    ui.until_text("from orders");
    // Another choice in this tab leaves the other one alone, and says where the rows came from.
    ui.click("query-database");
    ui.until_text("warehouse in Commerce main");
    ui.input("warehouse");
    ui.press("enter");
    ui.until_text("Runs in warehouse");
    assert!(ui.shows("from orders"), "the rows are still those of orders");
    ui.press("ctrl-tab");
    ui.until_text("Runs in scratch");
}

/// Waits for a finished result that starts like this.
fn until_result(ui: &mut Ui, start: &str) {
    let start = start.to_string();
    ui.until(&start.clone(), move |w, _| {
        w.try_find("result-status")
            .is_some_and(|e| e.label().is_some_and(|l| l.starts_with(&start) && l.contains("read ")))
    });
}

/// Types letter by letter, as a person does.
fn typed(ui: &mut Ui, text: &str) {
    for c in text.chars() {
        ui.input(&c.to_string());
    }
}

fn offered(ui: &mut Ui) -> Vec<String> {
    // The menu asks for its list a moment after the key.
    ui.until("the offers", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
    ui.labels_of(Role::MenuItem)
}

#[gpui_kit::test]
fn names_are_completed_from_the_tables_in_the_query(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-t");
    typed(&mut ui, "SELECT * FROM Cust");
    assert_eq!(offered(&mut ui)[0], "Customers");
    ui.press("enter");
    ui.until("the name", |w, _| {
        w.find_all_by_role(Role::MultilineTextInput)
            .iter()
            .any(|e| e.visible() && e.value().is_some_and(|v| v == "SELECT * FROM Customers"))
    });
    typed(&mut ui, " AS c WHERE c.Bal");
    assert_eq!(offered(&mut ui).len(), 1, "only the columns of that table");
    ui.press("enter");
    ui.settle();
    assert!(sql(&mut ui).ends_with("WHERE c.Balance"), "{}", sql(&mut ui));
    ui.press("cmd-a");
    ui.press("backspace");
    typed(&mut ui, "SELECT * FROM Grou");
    assert!(offered(&mut ui).contains(&"Group".to_string()));
    ui.press("enter");
    ui.settle();
    assert_eq!(sql(&mut ui), "SELECT * FROM `Group`", "a reserved word is quoted");
}

#[gpui_kit::test]
fn offers_can_be_asked_for_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT * FROM ");
    ui.press("escape");
    ui.press("ctrl-space");
    assert!(offered(&mut ui).contains(&"Orders".to_string()));
    ui.press("escape");
    assert_eq!(sql(&mut ui), "SELECT * FROM ");
}

#[gpui_kit::test]
fn parameters_are_asked_with_their_type_and_kept_for_the_tab(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(
        &mut ui,
        "SELECT COUNT(*) AS n FROM OrderLines WHERE Sku = @sku AND Quantity >= @least",
    );
    ui.until_label("Type of @least, INT64");
    assert!(ui.shows("Type of @sku, STRING"));
    ui.press("cmd-enter");
    ui.until_text("Type a value, or choose NULL");
    assert!(ui.find("result-status").is_none(), "nothing ran");
    // The keyboard is already in the first field that needs a value.
    ui.input("nothing");
    ui.click("param-least");
    ui.input("two");
    ui.press("cmd-enter");
    ui.until_text("whole number");
    ui.press("cmd-a");
    ui.input("2");
    ui.press("cmd-enter");
    until_result(&mut ui, "1 row");
    ui.click_label("@sku is NULL");
    ui.press("cmd-t");
    ui.press("ctrl-shift-tab");
    assert_eq!(ui.find("param-least").unwrap().value().unwrap(), "2");
    assert!(ui.find("param-null-sku").unwrap().checked() == Some(true));
}

#[gpui_kit::test]
fn the_plan_is_shown_without_running_and_leaves_out_what_was_not_measured(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(
        &mut ui,
        "SELECT Status, COUNT(*) FROM Orders GROUP BY Status ORDER BY Status",
    );
    ui.press("alt-cmd-enter");
    ui.until_text("Plan, nothing ran");
    let steps: Vec<String> = ui
        .labels_of(Role::TreeItem)
        .into_iter()
        .filter(|l| l.contains("Scan"))
        .collect();
    assert!(
        steps[0].contains("Table Orders") && steps[0].contains("Reads the whole table"),
        "{steps:?}"
    );
    assert!(!steps[0].contains(" 0 "), "no invented numbers: {steps:?}");
}

#[gpui_kit::test]
fn a_measured_run_shows_rows_and_the_time_of_each_step(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT Status, COUNT(*) AS n FROM Orders GROUP BY Status");
    ui.click_label("More ways to run");
    ui.until_text("Run and measure each step");
    pick(&mut ui, "Run and measure each step");
    ui.until_text("ran 1 times");
    assert!(ui.shows("CPU time "), "the totals");
    ui.click_role(Role::Tab, "Rows");
    ui.until_gone("ran 1 times");
    assert!(result(&mut ui).contains("rows"));
}

#[gpui_kit::test]
fn sql_is_formatted_and_that_can_be_undone(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "select a, 'x  y' from t where b = 1");
    ui.press("cmd-shift-f");
    ui.settle();
    let after = sql(&mut ui);
    assert!(
        after.contains("SELECT") && after.contains('\n') && after.contains("'x  y'"),
        "{after}"
    );
    ui.press("cmd-z");
    assert_eq!(sql(&mut ui), "select a, 'x  y' from t where b = 1");
}

#[gpui_kit::test]
fn results_are_sorted_here_as_numbers_and_exported(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT Quantity FROM OrderLines LIMIT 300");
    ui.press("cmd-enter");
    until_result(&mut ui, "300 rows");
    header(&mut ui, "Quantity");
    ui.settle();
    let up: Vec<i64> = column(&mut ui, "Quantity")
        .iter()
        .filter_map(|v| v.parse().ok())
        .collect();
    assert!(up.is_sorted() && up.len() > 5, "{up:?}");
    header(&mut ui, "Quantity");
    ui.settle();
    let down: Vec<i64> = column(&mut ui, "Quantity")
        .iter()
        .filter_map(|v| v.parse().ok())
        .collect();
    assert!(
        down[0] >= up[up.len() - 1] && down.is_sorted_by(|a, b| a >= b),
        "{down:?}"
    );
    ui.click("export");
    ui.until_text("Export query");
    let folder = ui.dir.path().to_string_lossy().to_string();
    ui.click("export-folder");
    ui.press("cmd-a");
    ui.input(&folder);
    ui.click("export-start");
    let file = ui.dir.path().join("query.csv");
    ui.until("the file", |_, _| file.exists());
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 301);
}

#[gpui_kit::test]
fn every_row_of_a_long_query_is_exported(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT EventId FROM Events WHERE EventId IS NOT NULL");
    ui.press("cmd-enter");
    ui.until_text("First 10,000 rows");
    ui.click("export");
    ui.until_text("Export query");
    ui.click_label("Every row of the query, which runs again");
    let folder = ui.dir.path().to_string_lossy().to_string();
    ui.click("export-folder");
    ui.press("cmd-a");
    ui.input(&folder);
    ui.click("export-start");
    let file = ui.dir.path().join("query.csv");
    ui.until("the file", |_, _| file.exists());
    assert_eq!(std::fs::read_to_string(&file).unwrap().lines().count(), 100_001);
}

#[gpui_kit::test]
fn a_change_is_refused_while_editing_is_off(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let before = ui.fake.count(SQL);
    write(
        &mut ui,
        "/* SELECT */ UPDATE Customers SET Name = 'x' WHERE CustomerId = 'none'",
    );
    ui.press("cmd-enter");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    assert_eq!(ui.fake.count(SQL), before, "nothing was sent");
    // The question shows what runs then, and its button says so. The change waits for Commit.
    assert!(
        ui.labels_of(Role::Code)
            .iter()
            .any(|l| l.contains("UPDATE Customers SET Name = 'x'"))
    );
    ui.click_label("Switch on and run");
    ui.until_text("0 rows changed");
    assert!(ui.fake.count(SQL) > before);
}

#[gpui_kit::test]
fn the_question_counts_the_statements_and_all_of_them_can_be_read(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let one = "UPDATE Orders SET Note = 'checked by hand, once more, with a note that is long enough to need more than one line in the question, and then some' WHERE OrderId = 'none'";
    write(
        &mut ui,
        &format!("{one}; {one}; {one}; DELETE FROM OrderLines WHERE TRUE"),
    );
    ui.press("cmd-shift-enter");
    ui.until_text("Switch on and run 4 statements");
    ui.settle();
    let words = |ui: &mut Ui| ui.find("confirm-code-text").expect("the statements").bounds();
    let all = ui.find("confirm-code").expect("the box").bounds();
    let before = words(&mut ui);
    assert!(before.bottom() > all.bottom(), "there is more than fits");
    // The box takes the keyboard, and goes to the end.
    for _ in 0..5 {
        if !ui.has_keyboard("confirm-code") {
            ui.press("tab");
        }
    }
    assert!(ui.has_keyboard("confirm-code"));
    ui.press("end");
    ui.settle();
    let (end, all) = (words(&mut ui), ui.find("confirm-code").expect("the box").bounds());
    assert!(
        end.bottom() <= all.bottom(),
        "the last statement is in sight: {end:?} in {all:?}, before {before:?}"
    );
    // Reading is no answer.
    ui.press("enter");
    ui.settle();
    // One that closes is still drawn for a moment, so what is drawn proves nothing.
    assert!(ui.with(gpui_kit::component::WindowExt::has_active_dialog));
    assert!(!ui.can_edit(PROD));
    ui.press("escape");
    assert!(!ui.can_edit(PROD));
}

#[gpui_kit::test]
fn the_path_follows_the_tab_one_works_in(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("cmd-o");
    ui.until_label("Search databases");
    ui.input("warehouse");
    ui.settle();
    ui.press("enter");
    ui.until_label("Database warehouse in Commerce main");
    // The tab says that it belongs to another database than the path.
    ui.until_label("· orders");
    ui.click_role(Role::GridCell, "ORD-1000001");
    ui.until_label("Database orders in Commerce main");
    ui.until_gone("· orders");
}

#[gpui_kit::test]
fn a_right_click_inside_the_selection_keeps_it(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    ui.click_role(Role::GridCell, "Group 1");
    ui.press("shift-space");
    ui.press("shift-down");
    ui.press("shift-down");
    let right = |ui: &mut Ui, name: &str| {
        ui.with(|w, cx| {
            let all = w.find_all_by_role(Role::GridCell);
            let at = all.iter().find(|c| c.label() == Some(name)).unwrap().bounds().center();
            w.pointer_down(at, gpui_kit::MouseButton::Right, cx);
            w.pointer_up(at, gpui_kit::MouseButton::Right, cx);
        });
        ui.settle();
    };
    right(&mut ui, "Group 2");
    ui.until_text("Copy the 3 rows as text");
    ui.press("escape");
    assert!(ui.shows("3 rows selected"));
    // Outside of it, the click is about that row.
    right(&mut ui, "Group 7");
    ui.until_text("Copy the row as text");
}

#[gpui_kit::test]
fn a_query_that_ran_is_found_again_in_the_history(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT 41 AS earlier");
    ui.press("cmd-enter");
    until_result(&mut ui, "1 row");
    ui.press("cmd-a");
    ui.input("SELECT * FROM Missing");
    ui.press("cmd-enter");
    ui.until_text("Table not found");
    ui.press("cmd-y");
    ui.until_text("SELECT 41 AS earlier, 1 row");
    let seen = ui.labels_of(Role::ListItem);
    assert!(
        seen[0].contains("Missing") && seen[0].contains("Table not found") && seen[0].contains("orders"),
        "{seen:?}"
    );
    ui.input("earlier");
    ui.until_gone("SELECT * FROM Missing, ");
    ui.press("down");
    ui.press("enter");
    ui.settle();
    assert_eq!(sql(&mut ui), "SELECT 41 AS earlier");
    assert_eq!(tabs(&mut ui).len(), 2, "in a tab of its own");
}

#[gpui_kit::test]
fn one_history_line_or_all_of_it_can_be_deleted(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    for text in ["SELECT 1 AS one", "SELECT 2 AS two", "SELECT 3 AS three"] {
        write(&mut ui, text);
        ui.press("cmd-enter");
        until_result(&mut ui, "1 row");
    }
    ui.press("cmd-y");
    ui.until_text("SELECT 3 AS three, ");
    // The button shows on the line under the pointer.
    ui.with(|w, cx| w.hover("query-1", cx));
    ui.click_label("Delete SELECT 2 AS two");
    ui.until_gone("SELECT 2 AS two, ");
    assert_eq!(ui.settings().history[PROD].len(), 2);
    ui.click("clear-history");
    ui.until_text("Delete the whole history?");
    ui.click_label("Delete");
    ui.until_text("No queries yet");
    assert!(ui.settings().history.get(PROD).is_none_or(|h| h.is_empty()));
}

#[gpui_kit::test]
fn nothing_is_written_while_history_is_off(cx: &mut TestAppContext) {
    let mut s = with_database(PROD, "commerce-main", "orders");
    s.keep_history = false;
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    write(&mut ui, "SELECT 1 AS one");
    ui.press("cmd-enter");
    until_result(&mut ui, "1 row");
    assert!(ui.settings().history.is_empty());
    ui.press("cmd-y");
    ui.until_text("History is switched off");
}

#[gpui_kit::test]
fn a_query_is_saved_found_renamed_and_deleted(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT 1 AS one");
    ui.press("cmd-s");
    ui.until_text("Save the query");
    ui.input("Daily check");
    ui.press("enter");
    ui.until_text("Saved as “Daily check”");
    assert_eq!(active_tab(&mut ui), "Daily check in orders");
    // Saving again does not ask again.
    ui.input(" ");
    ui.press("cmd-s");
    ui.settle();
    assert_eq!(ui.settings().saved_queries[PROD][0].sql, "SELECT 1 AS one ");
    ui.press("cmd-w");
    ui.press("alt-cmd-s");
    ui.until_text("Daily check, SELECT 1 AS one");
    ui.click_label("Rename Daily check");
    ui.until_text("Rename the saved query");
    ui.input("Weekly check");
    ui.press("enter");
    ui.until_text("Weekly check, SELECT 1 AS one");
    ui.input("week");
    ui.press("down");
    ui.press("enter");
    ui.settle();
    assert_eq!(active_tab(&mut ui), "Weekly check in orders");
    ui.press("alt-cmd-s");
    ui.click_label("Delete Weekly check");
    ui.until_gone("Weekly check, SELECT 1 AS one");
    ui.until_text("No saved queries");
    ui.click_label("Undo");
    ui.until_text("Weekly check, SELECT 1 AS one");
}

#[gpui_kit::test]
fn one_column_leads_to_tables_queries_and_pages(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let all = listed(&mut ui);
    let at = |name: &str| {
        let found = all.iter().position(|l| l.starts_with(name));
        found.unwrap_or_else(|| panic!("{name} in {all:?}"))
    };
    let order = [
        "Tables, 11",
        "Views, 1",
        "Queries, 0",
        "No saved queries",
        "History, 0",
        "System tables, 9",
        "Manage",
        "DDL of orders",
        "Backups of orders",
        "Operations on orders",
    ];
    assert!(order.map(at).is_sorted(), "{all:?}");

    // Every group folds.
    ui.click("group-Queries");
    assert!(ui.find("history-row").is_none());
    ui.click("group-Queries");
    ui.click("group-Manage");
    assert!(ui.find("manage-Backups").is_none() && ui.find("group-Manage").is_some());
    ui.click("group-Manage");

    // A page is marked while it is in front.
    ui.click("manage-Backups");
    ui.until("the page", |w, _| w.try_find("parts").is_some());
    assert_eq!(active_tab(&mut ui), "orders in orders");
    let marked = |ui: &mut Ui, id: &str| {
        let row = ui.find(id).unwrap();
        row.description() == Some("Open")
    };
    assert!(marked(&mut ui, "manage-Backups") && !marked(&mut ui, "manage-DDL"));
    ui.click("table-Orders");
    ui.until("the table in front", |w, _| w.try_find("grid-status").is_some());
    assert!(marked(&mut ui, "table-Orders") && !marked(&mut ui, "manage-Backups"));

    // One search finds a table, a query and a page.
    write(&mut ui, "SELECT 41 AS earlier");
    ui.press("cmd-s");
    ui.until_text("Save the query");
    ui.input("Payment check");
    ui.press("enter");
    ui.until_text("Saved as “Payment check”");
    ui.until_faded();
    // In the text of a query Cmd+F finds words of the query.
    ui.click_label("Find a table or query");
    ui.input("payment");
    let found = listed(&mut ui);
    assert!(found.iter().any(|l| l.starts_with("Payments")), "{found:?}");
    assert!(found.iter().any(|l| l.starts_with("Payment check")), "{found:?}");
    assert!(!found.iter().any(|l| l.starts_with("Manage")), "{found:?}");
    ui.press("cmd-a");
    ui.input("backups");
    ui.press("enter");
    ui.settle();
    assert_eq!(active_tab(&mut ui), "orders in orders");

    // The history takes the place of the list, and Escape leads back.
    ui.press("cmd-f");
    ui.press("escape");
    ui.click("history-row");
    assert!(ui.find("history").is_some() && ui.find("table-Orders").is_none());
    ui.input("earlier");
    ui.press("escape");
    assert!(ui.find("history").is_some(), "first the search is cleared");
    ui.press("escape");
    assert!(ui.find("history").is_none() && ui.find("table-Orders").is_some());
    ui.press("cmd-y");
    ui.click("leave-history");
    assert!(ui.find("table-Orders").is_some());
}

#[gpui_kit::test]
fn what_is_there_to_manage_stays_in_sight_below_300_tables(cx: &mut TestAppContext) {
    let mut ui = Ui::start(
        with_database(PROD, "commerce-main", "warehouse"),
        None,
        FakeCloud::start(),
        cx,
    );
    ui.until_text("CarrierAllocation");
    let bottom = ui.with(|w, _| w.viewport_size().height);
    let last = ui.find("manage-Operations").unwrap().bounds();
    assert!(last.bottom() <= bottom, "{last:?}");
    // The keys walk through both parts.
    ui.press("cmd-f");
    ui.press("cmd-a");
    ui.press("backspace");
    ui.press("up");
    ui.press("enter");
    ui.until("the page", |w, _| w.try_find("parts").is_some());
}

#[gpui_kit::test]
fn queries_and_pages_are_there_while_the_tables_are_not(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(SQL, FaultKind::Forbidden).times(5));
    let mut ui = Ui::start(with_database(PROD, "commerce-main", "orders"), None, fake, cx);
    ui.until("the error", |w, _| w.try_find("schema-error").is_some());
    let error = ui.find("schema-error").unwrap().bounds();
    for id in ["history-row", "manage-Backups"] {
        let line = ui.find(id).unwrap_or_else(|| panic!("no {id}")).bounds();
        assert!(line.top() >= error.bottom(), "{id}: {line:?} {error:?}");
    }
}

#[gpui_kit::test]
fn running_closes_the_list_of_offers(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-t");
    typed(&mut ui, "SELECT Status AS n FROM Orders ORDER BY n");
    assert!(!offered(&mut ui).is_empty());
    ui.press("cmd-enter");
    until_result(&mut ui, "5,000 rows");
    assert!(ui.labels_of(Role::MenuItem).is_empty(), "it would lie over the rows");
}

// Changes and transactions

const ONE_ORDER: &str = "UPDATE Orders SET Note = 'checked' WHERE OrderId = 'ORD-1000001'";
const COUNT_CHECKED: &str = "SELECT COUNT(*) AS n FROM Orders WHERE Note = 'checked'";

/// The orders database with editing switched on.
fn editing(production: bool, cx: &mut TestAppContext) -> Ui<'_> {
    let ui = orders(cx);
    ui.cx.update(|cx| {
        gcloud_ui::state::AppState::edit_settings(cx, |s| s.set_production(PROD, production));
        gcloud_ui::state::AppState::set_editing(cx, PROD, true);
    });
    ui
}

fn replace_sql(ui: &mut Ui, text: &str) {
    ui.press("cmd-a");
    ui.input(text);
    ui.press("escape");
}

/// Runs what is at the cursor and waits for its line in the footer.
fn run_and_wait(ui: &mut Ui, text: &str, footer: &str) {
    replace_sql(ui, text);
    ui.press("cmd-enter");
    until_status(ui, footer);
}

fn until_status(ui: &mut Ui, start: &str) {
    let start = start.to_string();
    ui.until(&start.clone(), move |w, _| {
        w.try_find("result-status")
            .is_some_and(|e| e.label().is_some_and(|l| l.starts_with(&start)))
    });
}

fn bar(ui: &mut Ui, id: &str) -> String {
    ui.find(id)
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

/// How many orders carry the note, as another tab sees it.
fn checked(ui: &mut Ui) -> String {
    ui.press("cmd-t");
    ui.input(COUNT_CHECKED);
    ui.press("cmd-enter");
    ui.until_text("from orders");
    let n = ui.with(|w, _| {
        let cells = w.find_all_by_role(Role::GridCell);
        cells
            .iter()
            .filter(|c| c.visible())
            .filter_map(|c| c.label().map(str::to_string))
            .next_back()
    });
    n.unwrap_or_default()
}

/// The button is there while the statement still runs, but does nothing yet.
fn can_commit(ui: &mut Ui) {
    ui.until("a transaction that can be committed", |w, _| {
        w.try_find("commit").is_some_and(|e| e.disabled() != Some(true))
    });
}

/// What cannot be undone stands first in the question, with a sign.
fn marked(ui: &mut Ui, text: &str) {
    ui.until(text, |w, _| {
        let mark = w.try_find("confirm-warning");
        mark.is_some_and(|m| m.label().is_some_and(|l| l.contains(text)))
    });
}

fn end_waits(ui: &mut Ui) {
    let started = std::time::Instant::now();
    while ui.fake.open_transactions() > 0 {
        ui.settle();
        assert!(started.elapsed().as_secs() < 5, "the transaction is still open");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[gpui_kit::test]
fn a_change_waits_with_its_rows_until_it_is_committed(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    assert!(ui.shows("ORD-1000001"), "the changed row is shown");
    let heads = ui.labels_of(Role::ColumnHeader);
    let place = |name: &str| heads.iter().position(|h| h.starts_with(name));
    assert!(
        place("OrderId") < place("Note") && place("Note") < place("CustomerId"),
        "{heads:?}"
    );
    assert!(ui.shows("checked"));
    let said = bar(&mut ui, "transaction");
    assert!(said.starts_with("Not saved yet. 1 row in Orders, open for"), "{said}");
    assert!(active_tab(&mut ui).ends_with("not saved yet"));
    assert_eq!(ui.fake.open_transactions(), 1);
    assert_eq!(checked(&mut ui), "0", "nobody else sees it");
    ui.press("ctrl-shift-tab");
    ui.click("commit");
    ui.until_text("Saved at");
    assert!(bar(&mut ui, "transaction-ended").ends_with("1 row in Orders"));
    assert_eq!(ui.fake.open_transactions(), 0);
    assert_eq!(checked(&mut ui), "1");
}

#[gpui_kit::test]
fn a_waiting_change_is_not_saved_after_editing_was_switched_off(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    can_commit(&mut ui);
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, false));
    ui.click("commit");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    assert_eq!(ui.fake.count(":commit"), 0, "nothing was saved");
    assert_eq!(ui.fake.open_transactions(), 1, "the change still waits");
}

#[gpui_kit::test]
fn rolling_back_changes_nothing(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    ui.press("ctrl-cmd-backspace");
    ui.until_text("Rolled back. Nothing was changed");
    assert!(result(&mut ui).starts_with("1 row, undone"), "{}", result(&mut ui));
    end_waits(&mut ui);
    assert_eq!(ui.fake.count(":commit"), 0);
    assert_eq!(checked(&mut ui), "0");
}

#[gpui_kit::test]
fn changes_and_reads_join_one_transaction(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    run_and_wait(&mut ui, COUNT_CHECKED, "1 row ·");
    let seen = ui.labels_of(Role::GridCell);
    assert_eq!(seen.last().map(String::as_str), Some("1"), "a read sees the change");
    run_and_wait(
        &mut ui,
        "DELETE FROM LateRefunds WHERE true;\nUPDATE Customers SET Name = 'Renamed' WHERE CustomerId IS NOT NULL AND Country = 'IS'",
        "",
    );
    // Any status may still be the one of the read before. Nothing else runs until this is done.
    ui.until_text("rows in Customers");
    ui.press("cmd-shift-enter");
    // The UPDATE of just before is not made twice.
    ui.until_text("Some of this is in the open transaction already");
    ui.click("confirm-ok");
    ui.until_text("rows in LateRefunds");
    let said = bar(&mut ui, "transaction");
    assert!(said.contains("1 row in Orders"), "{said}");
    assert!(said.contains("0 rows in LateRefunds"), "{said}");
    assert_eq!(ui.fake.count(":beginTransaction"), 1, "all in the same one");
    // A mistake leaves the changes before it alone.
    run_and_wait(&mut ui, "UPDATE Ordrs SET Note = 'x' WHERE true", "Failed");
    assert!(bar(&mut ui, "transaction").contains("1 row in Orders"));
    ui.press("ctrl-cmd-enter");
    ui.until_text("Saved at");
}

#[gpui_kit::test]
fn a_change_of_no_rows_leaves_nothing_open(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(
        &mut ui,
        "UPDATE Orders SET Note = 'x' WHERE OrderId = 'none'",
        "0 rows changed",
    );
    ui.until_text("No rows changed");
    assert!(ui.find("transaction").is_none());
    end_waits(&mut ui);
}

#[gpui_kit::test]
fn a_delete_in_production_asks_for_the_table(cx: &mut TestAppContext) {
    let mut ui = editing(true, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, "DELETE FROM Payments WHERE true", "");
    ui.until_text("in Payments");
    assert!(ui.find("transaction-production").is_some());
    let said = bar(&mut ui, "transaction");
    assert!(said.contains("The DELETE reaches every row of Payments"), "{said}");
    ui.click("commit");
    ui.until_text("Delete from Payments in production?");
    marked(&mut ui, "cannot be undone");
    ui.input("Payment");
    ui.press("enter");
    ui.settle();
    assert_eq!(ui.fake.count(":commit"), 0, "the name is not complete");
    assert!(ui.find("confirm-ok").unwrap().disabled() == Some(true));
    ui.input("s");
    ui.press("enter");
    ui.until_text("Saved at");
    assert_eq!(ui.fake.count(":commit"), 1);
}

#[gpui_kit::test]
fn an_open_transaction_is_kept_alive_and_ends_when_forgotten(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    let before = ui.fake.count(SQL);
    let pass = |ui: &mut Ui, seconds: u64| {
        for _ in 0..seconds {
            ui.cx.executor().advance_clock(std::time::Duration::from_secs(1));
            ui.settle();
        }
    };
    pass(&mut ui, 11);
    ui.until("two signs of life", |_, _| true);
    let started = std::time::Instant::now();
    while ui.fake.count(SQL) < before + 1 {
        ui.settle();
        assert!(started.elapsed().as_secs() < 5, "no sign of life");
    }
    assert!(!bar(&mut ui, "transaction").contains("keeps others"));
    pass(&mut ui, 50);
    let said = bar(&mut ui, "transaction");
    assert!(
        said.contains("open for 1 min") && said.contains("keeps others"),
        "{said}"
    );
    pass(&mut ui, 245);
    ui.until_text("It was open for 5 minutes. Nothing was changed");
    end_waits(&mut ui);
    assert_eq!(checked(&mut ui), "0");
}

#[gpui_kit::test]
fn closing_or_switching_asks_while_something_is_not_saved(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    ui.press("cmd-w");
    ui.until_label("Not saved Query 1: 1 row in Orders");
    // Enter means no.
    ui.press("enter");
    ui.until_gone("Roll back and close?");
    assert_eq!(ui.fake.open_transactions(), 1);

    ui.click("query-database");
    ui.until_text("warehouse in Commerce main");
    ui.input("warehouse");
    ui.press("enter");
    ui.until_text("Roll back and switch to warehouse?");
    ui.press("escape");
    ui.until_gone("Roll back and switch to warehouse?");
    assert!(ui.shows("Runs in orders"));
    assert_eq!(ui.fake.open_transactions(), 1);

    ui.press("cmd-q");
    ui.until_text("Roll back and quit?");
    ui.press("escape");
    ui.until_gone("Roll back and quit?");
    assert_eq!(ui.fake.open_transactions(), 1);

    ui.press("cmd-w");
    ui.until_text("Roll back and close?");
    ui.click("confirm-ok");
    ui.until_gone("Roll back and close?");
    end_waits(&mut ui);
    assert_eq!(ui.fake.count(":commit"), 0);
}

#[gpui_kit::test]
fn a_lost_transaction_says_so_and_can_run_again(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    ui.fake.fault(Fault::new(":commit", FaultKind::Aborted).times(1));
    ui.click("commit");
    ui.until_text("Nothing was saved");
    assert!(ui.find("transaction").is_none());
    ui.click("run-lost");
    ui.until_text("Not saved yet");
    until_status(&mut ui, "1 row changed");
    ui.click("commit");
    ui.until_text("Saved at");
    assert_eq!(checked(&mut ui), "1");
}

#[gpui_kit::test]
fn a_commit_without_an_answer_is_not_repeated(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    ui.fake.fault(Fault::new(":commit", FaultKind::DropAfter));
    ui.click("commit");
    ui.until_text("It is not known whether this was saved");
    assert_eq!(ui.fake.count(":commit"), 1);
    assert!(ui.find("run-lost").is_none(), "running it again could change it twice");
    ui.click("check-rows");
    ui.settle();
    assert_eq!(sql(&mut ui), "SELECT *\nFROM Orders\nWHERE OrderId = 'ORD-1000001'");
}

#[gpui_kit::test]
fn stopping_a_change_undoes_all_of_it(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    ui.fake.fault(Fault::new(SQL, FaultKind::Slow(3000)));
    replace_sql(&mut ui, "UPDATE Orders SET Note = 'checked' WHERE true");
    ui.press("cmd-enter");
    ui.until_text("Running");
    ui.fake.clear_faults();
    ui.press("escape");
    ui.until_text("stopped half way");
    assert_eq!(checked(&mut ui), "0");
}

#[gpui_kit::test]
fn a_change_in_pieces_is_explained_first_and_tells_the_least_number(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    replace_sql(&mut ui, "UPDATE Customers SET Vip = true WHERE Country = 'IS'");
    ui.click_label("More ways to run");
    ui.click_role(Role::MenuItem, "Run in pieces, without a transaction…");
    marked(&mut ui, "cannot be rolled back");
    assert_eq!(ui.fake.count(":beginTransaction"), 0);
    ui.click("confirm-ok");
    ui.until_text("At least ");
    assert!(result(&mut ui).starts_with("At least "), "{}", result(&mut ui));
    assert!(!result(&mut ui).starts_with("At least 0"), "{}", result(&mut ui));
    assert!(ui.find("transaction").is_none());
}

#[gpui_kit::test]
fn a_schema_change_shows_its_statements_and_refreshes_the_tables(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    replace_sql(
        &mut ui,
        "CREATE TABLE Couriers (Id STRING(36)) PRIMARY KEY(Id); SELECT 1",
    );
    ui.press("cmd-shift-enter");
    ui.until_text("cannot run together");
    replace_sql(&mut ui, "CREATE TABLE Couriers (Id STRING(36)) PRIMARY KEY(Id)");
    ui.press("cmd-enter");
    ui.until_text("Change the schema of orders?");
    assert!(ui.labels_of(Role::Code)[0].starts_with("CREATE TABLE Couriers"));
    assert_eq!(ui.fake.count("PATCH"), 0);
    ui.click("confirm-ok");
    ui.until("the new table", |w, _| w.try_find("table-Couriers").is_some());
    ui.until_text("The schema was changed");
}

#[gpui_kit::test]
fn a_drop_in_production_asks_for_the_name(cx: &mut TestAppContext) {
    let mut ui = editing(true, cx);
    ui.press("cmd-t");
    replace_sql(&mut ui, "DROP TABLE LateRefunds");
    ui.press("cmd-enter");
    marked(&mut ui, "LateRefunds will be gone");
    ui.input("Late");
    ui.press("enter");
    ui.settle();
    assert_eq!(ui.fake.count("PATCH"), 0);
    ui.input("Refunds");
    ui.press("enter");
    ui.until("the table to go", |w, _| w.try_find("table-LateRefunds").is_none());
}

#[gpui_kit::test]
fn run_again_goes_to_the_database_beside_run(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT * FROM Events");
    ui.fake.fault(Fault::new(SQL, FaultKind::Cut).times(1));
    ui.press("cmd-enter");
    ui.until_text("Not all rows came");
    ui.click("query-database");
    ui.until_text("warehouse in Commerce main");
    ui.input("scratch");
    ui.press("enter");
    ui.until_text("Runs in scratch");
    ui.click("run-again");
    ui.until_text("in scratch");
    ui.until_text("Table not found: Events");
}

// Schema

/// The texts of the cells on screen.
fn cells(ui: &mut Ui) -> Vec<String> {
    ui.labels_of(Role::Cell)
}

fn look(ui: &mut Ui, name: &str) {
    ui.click_role(Role::Tab, name);
    ui.settle();
}

#[gpui_kit::test]
fn the_schema_lists_every_column_with_all_that_is_known(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    look(&mut ui, "Schema");
    ui.until_label("Columns 11");
    let all = cells(&mut ui);
    assert_eq!(all[..5], ["OrderId", "STRING(20)", "Never", "1", ""], "{all:?}");
    let at = |name: &str| all.iter().position(|c| c == name).unwrap();
    assert_eq!(all[at("Status") + 4], "'NEW'", "the default");
    assert_eq!(all[at("Note") + 2], "Allowed", "NULL");
    open_table(&mut ui, "Customers");
    look(&mut ui, "Schema");
    ui.until_label("Columns 10");
    assert!(cells(&mut ui).contains(&"allow_commit_timestamp = true".to_string()));
    // Sorted by its header, and found by name.
    ui.click("sort-Columns-Column");
    assert_eq!(cells(&mut ui)[0], "Address");
    ui.click_label("Find a column");
    ui.input("vip");
    ui.until_label("Columns 1 of 10");
}

#[gpui_kit::test]
fn the_schema_lists_indexes_keys_checks_and_family(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    look(&mut ui, "Schema");
    ui.until_label("Indexes 2");
    ui.press("cmd-b");
    ui.settle();
    let all = cells(&mut ui);
    let index = all.iter().position(|c| c == "OrdersByCustomer").unwrap();
    assert_eq!(
        all[index..index + 5],
        [
            "OrdersByCustomer",
            "CustomerId, PlacedAt DESC",
            "Status, Total",
            "",
            "Ready"
        ]
    );
    let key = all.iter().position(|c| c == "Points at").unwrap();
    assert_eq!(all[key + 1..key + 4], ["CustomerId", "Customers", "CustomerId"]);
    // The checks are below; a search brings together all that has to do with a column.
    ui.press("alt-cmd-f");
    ui.input("total");
    ui.until_label("Indexes 1 of 2");
    let found = cells(&mut ui);
    assert!(found.iter().any(|c| c == "Total >= 0"), "{found:?}");
    ui.press("cmd-a");
    ui.press("backspace");
    ui.click("go-OrderLines");
    ui.until("the other table", |w, _| w.try_find("shown-sql").is_some());
    assert!(active_tab(&mut ui).starts_with("OrderLines"), "{}", active_tab(&mut ui));
    look(&mut ui, "Schema");
    let family = ui.find("fact-Interleaved in").unwrap().label().unwrap().to_string();
    assert!(family.contains("ON DELETE CASCADE"), "{family}");
    // The other end of the foreign key.
    ui.press("cmd-b");
    open_table(&mut ui, "Customers");
    look(&mut ui, "Schema");
    let all = cells(&mut ui);
    let key = all.iter().position(|c| c == "Pointed at by").unwrap();
    assert_eq!(all[key + 2], "Orders");
    ui.click_label("Open Orders");
    assert!(active_tab(&mut ui).starts_with("Orders"), "{}", active_tab(&mut ui));
}

#[gpui_kit::test]
fn the_ddl_of_a_table_comes_with_its_indexes_and_is_copied(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("alt-cmd-3");
    ui.until("the DDL", |w, _| {
        !w.find_all_by_role(Role::MultilineTextInput).is_empty()
    });
    let text = sql(&mut ui);
    assert!(text.starts_with("CREATE TABLE Orders ("), "{text}");
    assert!(text.contains("CREATE INDEX OrdersByStatus ON Orders(Status);"));
    assert!(!text.contains("CREATE TABLE OrderLines"));
    ui.click("copy-ddl");
    assert_eq!(clipboard(&mut ui), text);
    ui.input("nothing is changed");
    assert_eq!(sql(&mut ui), text);
}

#[gpui_kit::test]
fn a_table_tab_opens_again_on_what_it_showed(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("alt-cmd-2");
    ui.until_label("Columns 11");
    open_table(&mut ui, "Customers");
    ui.press("ctrl-shift-tab");
    ui.until_label("Columns 11");
    let asked = ui.fake.count(SQL);
    ui.press("alt-cmd-1");
    ui.settle();
    assert!(ui.find("shown-sql").is_some());
    assert_eq!(ui.fake.count(SQL), asked, "the rows were still there");
}

#[gpui_kit::test]
fn a_ddl_that_could_not_be_read_says_why(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("alt-cmd-3");
    ui.fake.fault(Fault::new("/ddl", FaultKind::Forbidden).times(1));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("ddl-stale").is_some());
    assert!(sql(&mut ui).starts_with("CREATE TABLE Orders"), "the old text stays");
}

// The pages of a database and an instance

/// Opens one from the side column, or the instance from the path at the top.
fn page(ui: &mut Ui, item: &str) {
    ui.click_label(item);
    ui.until("the page", |w, _| w.try_find("parts").is_some());
}

/// The line of a list that starts with this text.
fn line(ui: &mut Ui, first: &str, wide: usize) -> Vec<String> {
    let all = cells(ui);
    let at = all
        .iter()
        .position(|c| c == first)
        .unwrap_or_else(|| panic!("no {first} in {all:?}"));
    all[at..at + wide].to_vec()
}

fn says(ui: &mut Ui) -> String {
    ui.find("form-says")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

#[gpui_kit::test]
fn the_database_page_has_the_whole_ddl_and_finds_text_in_it(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    page(&mut ui, "DDL of orders");
    ui.until("the DDL", |w, _| {
        !w.find_all_by_role(Role::MultilineTextInput).is_empty()
    });
    let text = sql(&mut ui);
    assert!(text.starts_with("CREATE PROTO BUNDLE"), "{text}");
    assert!(text.contains("CREATE TABLE sales.Invoices") && text.contains("CREATE VIEW OpenOrders"));
    ui.press("alt-cmd-f");
    ui.settle();
    ui.input("OrderLineSerials");
    ui.settle();
    let finds = |ui: &mut Ui| ui.find("ddl-finds").and_then(|e| e.label().map(str::to_string));
    assert_eq!(finds(&mut ui).as_deref(), Some("Find 1 of 1"));
    ui.press("cmd-a");
    ui.input("CREATE TABLE");
    ui.press("enter");
    ui.settle();
    assert_eq!(finds(&mut ui).as_deref(), Some("Find 2 of 11"));
    ui.press("cmd-a");
    ui.input("Nowhere");
    ui.settle();
    assert_eq!(finds(&mut ui).as_deref(), Some("Not found"));
}

#[gpui_kit::test]
fn protobuf_types_are_listed_with_the_columns_that_use_them(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    page(&mut ui, "DDL of orders");
    ui.click_role(Role::Tab, "Protobuf types");
    ui.settle();
    assert_eq!(line(&mut ui, "shop.v1.OrderDetail", 2)[1], "Orders.Detail");
    assert_eq!(line(&mut ui, "shop.v1.OrderState", 2)[1], "Orders.State");
}

#[gpui_kit::test]
fn backups_are_listed_sorted_and_found(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    page(&mut ui, "Backups of orders");
    ui.until_label("nightly-2026-12-23");
    let row = line(&mut ui, "nightly-2026-12-23", 5);
    assert_eq!(row[1..3], ["Ready", "39.0 GB"]);
    assert!(row[3].starts_with("9 hours ago, "), "{row:?}");
    assert!(row[4].starts_with("in 29 days, "), "{row:?}");
    ui.click("sort-Backups-Size");
    ui.settle();
    assert!(cells(&mut ui)[0].starts_with("quarterly-archive"), "the smallest first");
    ui.press("alt-cmd-f");
    ui.input("pricing");
    ui.settle();
    assert_eq!(cells(&mut ui).len(), 5);
    ui.input("zzz");
    ui.until_label("Nothing fits the search");
}

#[gpui_kit::test]
fn a_list_that_failed_is_not_an_empty_list(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.fake.fault(Fault::new("/backups", FaultKind::Forbidden).times(1));
    ui.fake
        .fault(Fault::new("/backupOperations", FaultKind::Forbidden).times(1));
    page(&mut ui, "Backups of orders");
    ui.until("the error", |w, _| w.try_find("place-error").is_some());
    assert!(!ui.shows("No backups"));
    ui.click("place-error-action");
    ui.until_label("nightly-2026-12-23");
    ui.click_role(Role::Tab, "Operations");
    ui.until("the error", |w, _| w.try_find("place-error").is_some());
    assert!(!ui.shows("No operations"));
    // And nothing really is nothing.
    ui.click("place-error-action");
    ui.until_label("Schema change");
}

#[gpui_kit::test]
fn a_backup_is_made_with_a_name_and_a_time_that_are_checked(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    page(&mut ui, "Backups of orders");
    ui.until_label("nightly-2026-12-23");
    ui.click("act-back-up");
    ui.until_label("Keep for how many days");
    ui.input("Before Launch");
    ui.settle();
    assert_eq!(says(&mut ui), "Start with a small letter");
    ui.press("enter");
    ui.press("cmd-a");
    ui.input("nightly-2026-12-23");
    ui.settle();
    assert_eq!(says(&mut ui), "There is a backup nightly-2026-12-23 already");
    ui.press("cmd-a");
    ui.input("before-launch");
    ui.click_label("Keep for how many days");
    ui.press("cmd-a");
    ui.input("400");
    ui.settle();
    assert_eq!(says(&mut ui), "Keep it for 1 to 366 days");
    ui.press("enter");
    ui.settle();
    assert_eq!(ui.fake.count("backupId"), 0, "nothing was sent yet");
    ui.press("cmd-a");
    ui.input("14");
    ui.settle();
    assert!(
        says(&mut ui).starts_with("The backup of orders is deleted by itself on "),
        "{}",
        says(&mut ui)
    );
    ui.press("enter");
    ui.until_label("Being made");
    assert!(line(&mut ui, "before-launch", 5)[4].starts_with("in 13 days, "));
}

#[gpui_kit::test]
fn changing_backups_needs_editing(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    page(&mut ui, "Backups of orders");
    ui.until_label("nightly-2026-12-23");
    ui.click("act-back-up");
    ui.until_label("Switch editing on");
    ui.press("escape");
    ui.until_gone("Switch editing on");
    ui.click_role(Role::Cell, "nightly-2026-12-23");
    for act in ["act-restore", "act-delete"] {
        ui.click(act);
        ui.until_label("Switch editing on");
        ui.press("escape");
        ui.until_gone("Switch editing on");
    }
    ui.click_role(Role::Tab, "Operations");
    ui.until_label("Schema change");
    ui.click_role(Role::Cell, "Schema change");
    ui.click("act-cancel");
    ui.until_label("Switch editing on");
    assert_eq!(ui.fake.count("backupId"), 0);
    // Then the question that was asked for comes.
    ui.click_label("Switch editing on");
    ui.until_faded();
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    assert_eq!(ui.fake.count(":cancel"), 0);
}

#[gpui_kit::test]
fn a_backup_that_is_made_is_an_operation_on_its_database(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    page(&mut ui, "Operations on orders");
    ui.until_label("Schema change");
    assert_eq!(line(&mut ui, "Backup", 3)[1..], ["nightly-2026-12-23", "Done"]);
}

#[gpui_kit::test]
fn a_backup_is_restored_to_a_new_database(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    page(&mut ui, "Backups of orders");
    ui.until_label("nightly-2026-12-23");
    ui.click_role(Role::Cell, "nightly-2026-12-23");
    ui.click("act-restore");
    ui.until("the form", |w, _| w.try_find("form-says").is_some());
    let text = says(&mut ui);
    assert!(
        text == "Makes the new database orders-restored. No other database changes.",
        "{text}"
    );
    ui.until_label("In Commerce main");
    ui.until_text("As it was on ");
    ui.until_text("Restore nightly-2026-12-23");
    ui.input("orders");
    ui.settle();
    assert!(says(&mut ui).starts_with("There is a database orders already"));
    ui.press("cmd-a");
    ui.input("orders-check");
    ui.press("enter");
    // Not "Restore": the button of the form has that name too.
    ui.until_label("orders-check");
    let row = line(&mut ui, "Restore", 3);
    assert_eq!(row[1], "orders-check");
    assert!(row[2].starts_with("Running"), "{row:?}");
    assert!(
        active_tab(&mut ui).starts_with("Commerce main"),
        "{}",
        active_tab(&mut ui)
    );
}

#[gpui_kit::test]
fn a_backup_in_production_is_deleted_after_its_name_is_typed(cx: &mut TestAppContext) {
    let mut ui = editing(true, cx);
    page(&mut ui, "Backups of orders");
    ui.until_label("before-pricing-migration");
    ui.click_role(Role::Cell, "before-pricing-migration");
    ui.click("act-delete");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    marked(&mut ui, "gone for good");
    ui.press("enter");
    ui.input("before-pricing");
    ui.press("enter");
    ui.settle();
    assert_eq!(
        ui.fake
            .count("DELETE /v1/projects/northwind-prod-4481/instances/commerce-main/backups"),
        0
    );
    ui.input("-migration");
    ui.press("enter");
    ui.until("the backup to go", |w, _| {
        !w.find_all_by_role(Role::Cell)
            .iter()
            .any(|e| e.label() == Some("before-pricing-migration"))
    });
    assert_eq!(cells(&mut ui).len(), 15, "the others stay");
}

#[gpui_kit::test]
fn operations_show_their_progress_and_refresh_while_one_runs(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    page(&mut ui, "Operations on orders");
    ui.until_label("Schema change");
    let row = line(&mut ui, "Schema change", 6);
    assert_eq!(row[1], "orders");
    assert!(row[2].starts_with("Running, 3"), "{row:?}");
    assert!(row[4].ends_with("so far"), "{row:?}");
    assert!(row[5].contains("CREATE INDEX EventsByKind"), "{row:?}");
    let all = cells(&mut ui);
    assert!(
        all.iter().any(|c| c == "Failed") && all.iter().any(|c| c.starts_with("Found uniqueness")),
        "{all:?}"
    );
    let asked = ui.fake.count("databaseOperations");
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(6));
    ui.until("another look", |_, _| true);
    let started = std::time::Instant::now();
    while ui.fake.count("databaseOperations") == asked {
        ui.settle();
        assert!(started.elapsed().as_secs() < 5, "it did not look again");
    }
    // Not while another tab is in front.
    ui.press("cmd-t");
    ui.settle();
    let asked = ui.fake.count("databaseOperations");
    for _ in 0..6 {
        ui.cx.executor().advance_clock(std::time::Duration::from_secs(30));
        ui.settle();
    }
    let more = ui.fake.count("databaseOperations") - asked;
    assert!(more <= 1, "one look was on its way, not {more}");
}

#[gpui_kit::test]
fn a_running_operation_is_cancelled_after_a_question(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    page(&mut ui, "Operations on orders");
    ui.until_label("Schema change");
    ui.click_role(Role::Cell, "Schema change");
    ui.click("act-cancel");
    ui.until("the question", |w, _| w.try_find("confirm-code").is_some());
    ui.press("escape");
    ui.until("no question", |w, _| w.try_find("confirm-code").is_none());
    assert_eq!(ui.fake.count(":cancel"), 0);
    ui.click("act-cancel");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    ui.click("confirm-ok");
    ui.until_label("Cancelled");
    assert_eq!(ui.fake.count(":cancel"), 1);
}

#[gpui_kit::test]
fn an_instance_lists_its_databases_and_leads_to_them(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    page(&mut ui, "Instance Commerce main");
    ui.until_label("legacy-billing");
    assert_eq!(line(&mut ui, "legacy-billing", 3)[1..], ["PostgreSQL", "Ready"]);
    let row = line(&mut ui, "orders", 6);
    assert_eq!((row[3].as_str(), row[5].as_str()), ("Kept for 3 days", "Protected"));
    let facts = ui.find("place").unwrap().label().unwrap().to_string();
    assert!(facts.contains("3 nodes"), "{facts}");
    let parts = ui.find("parts").unwrap().bounds();
    let foot = ui.find("place").unwrap().bounds();
    assert!(
        foot.top() > parts.bottom() + gpui_kit::px(100.),
        "below the list: {foot:?}"
    );
    ui.click_role(Role::Tab, "Backups");
    ui.until_label("nightly-2026-12-23");
    let backup = line(&mut ui, "nightly-2026-12-23", 6);
    assert_eq!((backup[1].as_str(), backup[5].as_str()), ("Ready", "orders"));
    ui.click_role(Role::Tab, "Databases");
    ui.click_label("Open orders");
    ui.until("the DDL", |w, _| {
        !w.find_all_by_role(Role::MultilineTextInput).is_empty()
    });
    assert!(active_tab(&mut ui).starts_with("orders"), "{}", active_tab(&mut ui));
}

// Cmd+K

fn find_anything(ui: &mut Ui, text: &str) {
    ui.press("cmd-k");
    ui.input(text);
    ui.settle();
}

#[gpui_kit::test]
fn the_palette_opens_tables_databases_tabs_and_saved_queries(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    find_anything(&mut ui, "payments");
    ui.press("enter");
    ui.until("the table", |w, _| w.try_find("shown-sql").is_some());
    assert_eq!(active_tab(&mut ui), "Payments in orders");
    // A query, kept under a name.
    find_anything(&mut ui, "new query");
    ui.press("enter");
    ui.settle();
    ui.input("SELECT 7 AS Seven");
    ui.press("cmd-s");
    ui.until_label("Name");
    ui.press("cmd-a");
    ui.input("Seven dwarfs");
    ui.press("enter");
    ui.settle();
    // A tab that is open.
    find_anything(&mut ui, "payments open tab");
    ui.press("enter");
    ui.settle();
    assert_eq!(active_tab(&mut ui), "Payments in orders");
    // The saved query again, after its tab was closed.
    find_anything(&mut ui, "seven dwarfs open tab");
    ui.press("enter");
    ui.settle();
    ui.press("cmd-w");
    ui.settle();
    assert_eq!(tabs(&mut ui).len(), 1);
    find_anything(&mut ui, "seven dwarfs");
    ui.press("enter");
    ui.settle();
    assert_eq!(sql(&mut ui), "SELECT 7 AS Seven");
    // A database of another instance, not looked at before.
    ui.press("cmd-k");
    ui.until("the list", |w, _| w.try_find("palette-gap-0").is_none());
    ui.input("web-events");
    ui.settle();
    ui.press("enter");
    ui.until("the other tables", |w, _| {
        w.find_all_by_role(Role::Button)
            .iter()
            .any(|e| e.label() == Some("Database web-events in Analytics replica"))
    });
}

#[gpui_kit::test]
fn a_page_of_the_palette_lists_only_tables(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-k");
    ui.until("the list", |w, _| w.try_find("palette-gap-0").is_none());
    ui.input("open a tab");
    ui.press("enter");
    ui.settle();
    assert!(ui.find("page-back").is_some());
    let offered = ui.labels_of(Role::ListBoxOption);
    assert!(
        offered.len() > 3 && offered.iter().all(|o| o.ends_with("in orders")),
        "{offered:?}"
    );
    ui.input("paym");
    ui.press("enter");
    ui.until("the table", |w, _| w.try_find("shown-sql").is_some());
    assert_eq!(active_tab(&mut ui), "Payments in orders");
}

#[gpui_kit::test]
fn a_page_of_the_palette_lists_only_databases(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-k");
    ui.until("the list", |w, _| w.try_find("palette-gap-0").is_none());
    ui.input("choose a database");
    ui.press("enter");
    ui.settle();
    let offered = ui.labels_of(Role::ListBoxOption);
    assert!(
        offered.len() > 3 && offered.iter().all(|o| o.to_lowercase().contains("database in")),
        "{offered:?}"
    );
}

#[gpui_kit::test]
fn the_palette_does_what_the_tab_in_front_can(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    find_anything(&mut ui, "schema of this");
    ui.press("enter");
    ui.until("the schema", |w, _| w.try_find("schema").is_some());
    find_anything(&mut ui, "new query");
    ui.press("enter");
    ui.settle();
    ui.input("select 1 as One");
    find_anything(&mut ui, "format the sql");
    ui.press("enter");
    ui.settle();
    assert_eq!(sql(&mut ui), "SELECT 1 AS One");
    find_anything(&mut ui, "run the statement");
    ui.press("enter");
    ui.until_text("1 row");
    find_anything(&mut ui, "backups of orders");
    ui.press("enter");
    ui.until_label("nightly-2026-12-23");
    find_anything(&mut ui, "hide the table list");
    ui.press("enter");
    ui.settle();
    assert!(!ui.shows("Find a table or query"));
}

#[gpui_kit::test]
fn the_palette_says_when_something_of_the_tool_is_missing(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.fake
        .fault(Fault::new("analytics-replica/databases", FaultKind::Forbidden));
    ui.press("cmd-k");
    ui.until("the note", |w, _| {
        w.try_find("palette-gap-0")
            .is_some_and(|e| e.label().is_some_and(|l| l.contains("did not load")))
    });
    ui.input("web-events");
    ui.settle();
    assert!(ui.shows("Nothing matches yet"));
}

#[gpui_kit::test]
fn many_tables_do_not_hide_the_rest_of_the_palette(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    find_anything(&mut ui, "warehouse");
    ui.until("the databases", |w, _| w.try_find("palette-gap-0").is_none());
    ui.press("enter");
    ui.until_text("Tables, 3");
    ui.press("cmd-k");
    ui.settle();
    let offered = ui.labels_of(Role::ListBoxOption);
    assert!(offered.iter().any(|o| o.starts_with("New query")), "{offered:?}");
    // On to the last one, which is a project and not table number 60. Every tool adds its
    // own entries before the projects.
    for _ in 0..100 {
        ui.press("down");
        if ui
            .labels_of(Role::ListBoxOption)
            .iter()
            .any(|o| o.ends_with("services-prod"))
        {
            return;
        }
    }
    panic!("{:?}", ui.labels_of(Role::ListBoxOption));
}

#[gpui_kit::test]
fn the_palette_waits_for_instances_that_are_still_loading(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    // Every request, because which one comes first is chance.
    fake.fault(Fault::new("instances", FaultKind::Slow(700)));
    let mut ui = Ui::start(with_database(PROD, "commerce-main", "orders"), None, fake, cx);
    ui.press("cmd-k");
    assert!(ui.find("palette-gap-0").is_some(), "the instances are not there yet");
    ui.input("web-events");
    ui.until("the database", |w, _| {
        let all = w.find_all_by_role(Role::ListBoxOption);
        all.iter().any(|o| o.label().is_some_and(|l| l.contains("web-events")))
    });
    ui.until("everything", |w, _| w.try_find("palette-gap-0").is_none());
}

#[gpui_kit::test]
fn the_palette_finds_everything_when_it_opens_before_the_login_is_known(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = support::gcloud(tools.path(), "in");
    let script = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, script.replacen('\n', "\nsleep 1\n", 1)).unwrap();
    let mut ui = Ui::start(
        with_database(PROD, "commerce-main", "orders"),
        Some(path),
        FakeCloud::start(),
        cx,
    );
    ui.press("cmd-k");
    ui.input("web-events");
    assert_eq!(ui.fake.requests(), Vec::<String>::new(), "nothing can be asked yet");
    ui.until("a database of another instance", |w, _| {
        let all = w.find_all_by_role(Role::ListBoxOption);
        all.iter().any(|o| o.label().is_some_and(|l| l.contains("web-events")))
    });
}

// Links, and what stays

fn console_link(ui: &mut Ui) -> String {
    ui.press("cmd-shift-o");
    ui.settle();
    let url = ui.cx.opened_url().unwrap();
    let base = "https://console.cloud.google.com/spanner/instances";
    let end = format!("?project={PROD}");
    let rest = url.strip_prefix(base).and_then(|u| u.strip_suffix(&end));
    rest.unwrap_or_else(|| panic!("{url}")).to_string()
}

#[gpui_kit::test]
fn every_page_has_a_link_to_the_same_place_in_the_console(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let orders = "/commerce-main/databases/orders/details/tables";
    assert_eq!(console_link(&mut ui), orders);
    open_table(&mut ui, "sales.Invoices");
    assert_eq!(console_link(&mut ui), format!("{orders}/sales.Invoices/details"));
    write(&mut ui, "SELECT 1");
    assert_eq!(console_link(&mut ui), orders);
    page(&mut ui, "Backups of orders");
    ui.until_label("nightly-2026-12-23");
    assert_eq!(console_link(&mut ui), "/commerce-main/details/backups");
    page(&mut ui, "DDL of orders");
    assert_eq!(console_link(&mut ui), orders);
    page(&mut ui, "Instance Commerce main");
    assert_eq!(console_link(&mut ui), "/commerce-main/details/databases");
    // A table in the list that is not open.
    ui.with(|w, cx| w.right_click("table-Payments", cx));
    ui.click_role(Role::MenuItem, "Open in the web console");
    let url = ui.cx.opened_url().unwrap();
    assert!(url.contains("/tables/Payments/details?"), "{url}");
}

/// The cells of the rows in view.
fn cell_labels(ui: &mut Ui) -> Vec<String> {
    ui.labels_of(Role::GridCell)
}

fn project(ui: &mut Ui, id: &str) {
    ui.press("cmd-p");
    ui.input(id);
    ui.press("enter");
    ui.settle();
    assert_eq!(ui.project().as_deref(), Some(id));
}

#[gpui_kit::test]
fn another_project_and_back_keeps_everything(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    // A table, sorted and scrolled, with a row selected.
    open_table(&mut ui, "Events");
    let unsorted = cell_labels(&mut ui)[0].clone();
    header(&mut ui, "Kind");
    ui.until("the sorted rows", |w, _| {
        let all = w.find_all_by_role(Role::GridCell);
        // The row numbers have no label.
        let first = all.iter().filter(|c| c.visible()).find_map(|c| c.label());
        first.is_some_and(|l| l != unsorted)
    });
    let first = cell_labels(&mut ui)[0].clone();
    ui.click_role(Role::GridCell, &first);
    for _ in 0..3 {
        ui.press("pagedown");
    }
    let seen = cell_labels(&mut ui);
    assert_ne!(seen[0], first, "it scrolled");
    let table_sql = shown_sql(&mut ui);
    // A query with rows, and a change that is not saved.
    write(&mut ui, "SELECT Name FROM Customers ORDER BY Name LIMIT 7");
    ui.press("cmd-enter");
    until_result(&mut ui, "7 rows");
    write(&mut ui, ONE_ORDER);
    ui.press("cmd-enter");
    can_commit(&mut ui);
    let before = (tabs(&mut ui), active_tab(&mut ui), sql(&mut ui), cell_labels(&mut ui));
    let asked = ui.fake.count(SQL);

    project(&mut ui, STAGING);
    assert!(ui.find("commit").is_none());
    project(&mut ui, PROD);

    let after = (tabs(&mut ui), active_tab(&mut ui), sql(&mut ui), cell_labels(&mut ui));
    assert_eq!(after, before);
    assert_eq!(ui.fake.open_transactions(), 1, "still open");
    ui.click_role(Role::Tab, "Query 1 in orders");
    assert!(result(&mut ui).starts_with("7 rows"), "{}", result(&mut ui));
    ui.click_role(Role::Tab, "Events in orders");
    assert_eq!((cell_labels(&mut ui), shown_sql(&mut ui)), (seen, table_sql));
    assert_eq!(ui.fake.count(SQL), asked, "nothing ran again");
    ui.click_role(Role::Tab, "Query 2 in orders, not saved yet");
    ui.click("commit");
    ui.until("the end of it", |w, _| w.try_find("commit").is_none());
    assert_eq!(ui.fake.open_transactions(), 0);
}

#[gpui_kit::test]
fn an_answer_for_a_table_that_was_left_is_dropped(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.fake.fault(Fault::new(SQL, FaultKind::Slow(1_500)).times(1));
    ui.click("table-Customers");
    ui.settle();
    ui.click("table-Payments");
    ui.until("the payments", |w, _| {
        w.find_all_by_role(Role::GridCell).iter().any(|c| c.visible())
    });
    let sql = shown_sql(&mut ui);
    assert!(sql.contains("FROM Payments"), "{sql}");
    let seen = cell_labels(&mut ui);
    let started = std::time::Instant::now();
    while started.elapsed().as_millis() < 1_800 {
        ui.settle();
    }
    assert_eq!(cell_labels(&mut ui), seen, "the older answer changed nothing");
    assert!(!ui.fake.abandoned().is_empty(), "and its request was stopped");
}

#[gpui_kit::test]
fn a_query_goes_on_after_signing_in_again(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = support::gcloud(tools.path(), "in");
    let settings = with_database(PROD, "commerce-main", "orders");
    let mut ui = Ui::start(settings, Some(path), FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    write(&mut ui, "SELECT Name FROM Customers ORDER BY Name LIMIT 7");
    ui.press("cmd-enter");
    until_result(&mut ui, "7 rows");
    let rows = cell_labels(&mut ui);
    std::fs::write(tools.path().join("login"), "expired").unwrap();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    let text = "SELECT Name FROM Customers ORDER BY Name LIMIT 9";
    replace_sql(&mut ui, text);
    ui.press("cmd-enter");
    ui.until_text("session has expired");
    assert_eq!(sql(&mut ui), text);
    assert_eq!(cell_labels(&mut ui), rows, "the rows of before stay");

    ui.fake.clear_faults();
    ui.click("trouble-action");
    until_result(&mut ui, "9 rows");
    assert_eq!(sql(&mut ui), text);
}

#[gpui_kit::test]
fn a_change_does_not_run_by_itself_after_signing_in(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = support::gcloud(tools.path(), "in");
    let settings = with_database(PROD, "commerce-main", "orders");
    let mut ui = Ui::start(settings, Some(path), FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    std::fs::write(tools.path().join("login"), "expired").unwrap();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    write(&mut ui, ONE_ORDER);
    ui.press("cmd-enter");
    ui.until_text("session has expired");
    ui.fake.clear_faults();
    ui.click("trouble-action");
    ui.until("the login", |w, _| w.try_find("trouble").is_none());
    ui.settle();
    ui.until_text("You are signed in again");
    assert!(ui.shows("It did not run, because the login had ended"));
    assert!(ui.find("run-after-login").is_some());
    assert_eq!(ui.fake.open_transactions(), 0);
    assert_eq!(sql(&mut ui), ONE_ORDER);
}

#[gpui_kit::test]
fn sessions_that_spanner_forgot_are_replaced(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Customers");
    ui.fake.fault(Fault::new(SQL, FaultKind::SessionsLost).times(1));
    write(&mut ui, "SELECT Name FROM Customers ORDER BY Name LIMIT 7");
    ui.press("cmd-enter");
    until_result(&mut ui, "7 rows");
    assert!(ui.find("query-error").is_none() && ui.find("trouble").is_none());
}

// Without a mouse, and in a small window

/// Presses Tab until the keyboard is on the button with this label.
fn tab_to(ui: &mut Ui, label: &str) {
    for _ in 0..60 {
        let on = ui.with(|w, _| {
            let all = w.find_all_by_role(Role::Button);
            let mut mine = all.iter().filter(|e| e.label().is_some_and(|l| l.starts_with(label)));
            mine.any(|e| e.focused() == Some(true))
        });
        if on {
            return;
        }
        ui.press("tab");
    }
    panic!("Tab does not reach {label}");
}

#[gpui_kit::test]
fn a_day_of_work_without_a_mouse(cx: &mut TestAppContext) {
    let mut ui = Ui::start(settings_for(PROD), None, FakeCloud::start(), cx);
    ui.until_text("orders");
    ui.input("orders");
    ui.settle();
    ui.press("enter");
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    // The table, a filter on it, one row and its schema.
    ui.press("cmd-f");
    ui.input("Orders");
    ui.press("enter");
    ui.until("rows", |w, _| {
        w.find_all_by_role(Role::GridCell).iter().any(|c| c.visible())
    });
    ui.press("down");
    ui.press("space");
    ui.until("the row", |w, _| w.try_find("row-panel").is_some());
    ui.press("escape");
    tab_to(&mut ui, "Columns");
    ui.press("alt-cmd-2");
    ui.settle();
    ui.press("alt-cmd-1");
    // A query, by itself and with its plan.
    write(&mut ui, "SELECT Name FROM Customers ORDER BY Name LIMIT 7");
    ui.press("cmd-enter");
    until_result(&mut ui, "7 rows");
    // Out of the editor, where Tab writes a tab, and on to the buttons.
    ui.press("escape");
    ui.press("alt-cmd-enter");
    ui.settle();
    ui.press("ctrl-shift-tab");
    ui.settle();
    assert_eq!(active_tab(&mut ui), "Orders in orders");
    // A backup is deleted: a change, a question and its answer.
    ui.press("cmd-shift-e");
    ui.until_label("Switch editing on");
    tab_to(&mut ui, "Switch editing on");
    ui.press("enter");
    ui.until_label("Editing on");
    find_anything(&mut ui, "backups of orders");
    ui.press("enter");
    ui.until_label("nightly-2026-12-23");
    ui.press("down");
    ui.press("down");
    tab_to(&mut ui, "Delete…");
    ui.press("enter");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    tab_to(&mut ui, "Delete the backup");
    ui.press("enter");
    ui.until("the backup to go", |w, _| {
        w.find_all_by_role(Role::Cell)
            .iter()
            .filter(|c| c.label() == Some("Ready"))
            .count()
            == 3
    });
}

/// Every button that is drawn is inside the window, and none of a row lies on another.
fn nothing_is_cut(ui: &mut Ui, place: &str) {
    let (width, height) = (1000., 700.);
    let buttons: Vec<(String, [f32; 4])> = ui.with(|w, _| {
        let all = w.elements();
        let buttons = all.iter().filter(|e| e.visible() && e.role() == Some(Role::Button));
        let named = buttons.filter_map(|e| {
            let b = e.bounds();
            let sides = [b.left(), b.top(), b.right(), b.bottom()].map(f32::from);
            Some((e.label()?.to_string(), sides))
        });
        // A wide table goes on beside the window, and scrolls.
        let named = named.filter(|(name, _)| !name.starts_with("Sort by"));
        named.collect()
    });
    assert!(buttons.len() > 5, "{place}: {buttons:?}");
    let right = |ui: &mut Ui, role, label: &str| {
        ui.with(|w, _| {
            let all = w.find_all_by_role(role);
            let one = all.iter().find(|e| e.label().is_some_and(|l| l.starts_with(label)));
            one.map(|e| f32::from(e.bounds().right())).unwrap()
        })
    };
    // The column holds what is in it, and its last lines are in the window.
    let column = ui.find("explorer").unwrap().bounds();
    let end = right(ui, Role::TreeItem, "Operations on");
    assert!(
        end <= f32::from(column.right()),
        "{place}: a line ends at {end}, {column:?}"
    );
    let last = ui.find("manage-Operations").unwrap().bounds();
    assert!(f32::from(last.bottom()) <= height, "{place}: {last:?}");
    for (name, [l, t, r, b]) in &buttons {
        assert!(
            *l >= 0. && *t >= 0. && *r <= width + 0.5 && *b <= height + 0.5,
            "{place}: {name} is cut: {l} {t} {r} {b}"
        );
        assert!(
            r - l >= 14. && b - t >= 14.,
            "{place}: {name} is squeezed: {} by {}",
            r - l,
            b - t
        );
    }
}

#[gpui_kit::test]
fn a_small_window_with_large_text_cuts_nothing_off(cx: &mut TestAppContext) {
    let mut s = with_database(PROD, "commerce-main", "orders");
    s.set_production(PROD, true);
    s.window = Some(cloud_core::settings::WindowPlace {
        x: 0.,
        y: 0.,
        width: 1000.,
        height: 700.,
    });
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    for zoom in [0, 4, 8] {
        for _ in 0..if zoom == 0 { 0 } else { 4 } {
            ui.press("cmd-=");
        }
        open_table(&mut ui, "Orders");
        nothing_is_cut(&mut ui, &format!("rows at {zoom}"));
        ui.press("alt-cmd-2");
        ui.settle();
        nothing_is_cut(&mut ui, &format!("schema at {zoom}"));
        ui.press("alt-cmd-1");
        write(&mut ui, "SELECT Name FROM Customers ORDER BY Name LIMIT 7");
        ui.press("cmd-enter");
        until_result(&mut ui, "7 rows");
        nothing_is_cut(&mut ui, &format!("query at {zoom}"));
        ui.press("cmd-w");
        write(&mut ui, ONE_ORDER);
        ui.press("cmd-enter");
        can_commit(&mut ui);
        nothing_is_cut(&mut ui, &format!("transaction at {zoom}"));
        let bar = ui.find("transaction").unwrap().bounds();
        let line = ui.find("result-status").unwrap().bounds();
        assert!(
            bar.top() >= line.bottom(),
            "the bar covers the result at {zoom}: {bar:?}"
        );
        assert!(
            f32::from(bar.size.height) < 700. / 3.,
            "the bar takes the window at {zoom}: {bar:?}"
        );
        // The changed row is there to look at.
        let cell = ui.with(|w, _| {
            let all = w.find_all_by_role(Role::GridCell);
            let one = all.iter().find(|c| c.visible() && c.label() == Some("ORD-1000001"));
            one.map(|c| c.bounds())
        });
        assert!(
            cell.is_some_and(|c| c.bottom() <= line.top()),
            "no changed row at {zoom}: {cell:?} {line:?}"
        );
        // Longer text, with a warning below it.
        ui.press("cmd-a");
        ui.input("DELETE FROM Payments");
        ui.press("cmd-enter");
        ui.until_text("reaches every row");
        // After a minute there is one more line.
        for _ in 0..62 {
            ui.cx.executor().advance_clock(std::time::Duration::from_secs(1));
            ui.settle();
        }
        let (bar, status) = (
            ui.find("transaction").unwrap().bounds(),
            ui.find("result-status").unwrap().bounds(),
        );
        assert!(
            bar.top() >= status.bottom(),
            "it covers the status at {zoom}: {bar:?} {status:?}"
        );
        let mut end = bar.top();
        for i in 0..3 {
            let line = ui.find(&format!("transaction-line-{i}")).unwrap().bounds();
            assert!(
                line.top() >= end && line.bottom() <= bar.bottom(),
                "line {i} at {zoom}: {line:?} in {bar:?}"
            );
            end = line.bottom();
        }
        assert!(
            f32::from(bar.size.height) < 700. * 0.4,
            "the bar takes the window at {zoom}: {bar:?}"
        );
        ui.click("roll-back");
        ui.until("the end of it", |w, _| w.try_find("commit").is_none());
        assert!(!ui.shows("Export query"), "A {zoom}");
        ui.press("cmd-w");
        ui.settle();
        assert!(!ui.shows("Export query"), "B {zoom}");
        for item in ["Backups of orders", "Operations on orders"] {
            page(&mut ui, item);
            ui.settle();
            nothing_is_cut(&mut ui, &format!("{item} at {zoom}"));
        }
    }
}

// Findings of the first review

#[gpui_kit::test]
fn a_change_in_pieces_says_how_far_it_reaches(cx: &mut TestAppContext) {
    let mut ui = editing(true, cx);
    write(&mut ui, "DELETE FROM Payments");
    pieces(&mut ui);
    assert!(ui.shows("The DELETE reaches every row of Payments"));
    ui.until_text("4,138 rows");
    ui.press("escape");
    ui.until("no question", |w, _| w.try_find("confirm-ok").is_none());
    replace_sql(
        &mut ui,
        "UPDATE Orders AS o SET Note = 'x' WHERE o.Total > 890 AND Status = 'LATE'",
    );
    pieces(&mut ui);
    ui.until_text("19 rows");
    assert!(!ui.shows("reaches every row"));
    ui.press("escape");
    ui.until("no question", |w, _| w.try_find("confirm-ok").is_none());
    // A count that fails does not look like none.
    ui.fake.fault(Fault::new(SQL, FaultKind::Forbidden));
    pieces(&mut ui);
    ui.until_text("could not be counted");
}

fn pieces(ui: &mut Ui) {
    ui.settle();
    ui.click_label("More ways to run");
    pick(ui, "Run in pieces, without a transaction…");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
}

#[gpui_kit::test]
fn the_keyboard_goes_on_when_what_it_was_on_disappears(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    add_filter(&mut ui, "CustomerId", "is", "nosuch");
    ui.press("enter");
    ui.until_text("No rows fit the filters");
    ui.press("alt-cmd-2");
    ui.until_label("Find a column");
    ui.press("alt-cmd-1");
    ui.settle();
    ui.press("alt-cmd-f");
    ui.until("the filter", |w, _| w.try_find("filter-line").is_some());
    ui.press("escape");
    ui.settle();
    tab_to(&mut ui, "Clear the filters");
    ui.press("enter");
    ui.until("rows", |w, _| {
        w.find_all_by_role(Role::GridCell).iter().any(|c| c.visible())
    });
    ui.press("cmd-t");
    ui.settle();
    assert_eq!(tabs(&mut ui).len(), 2);
}

#[gpui_kit::test]
fn typing_goes_on_after_a_transaction_was_ended(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    for button in ["roll-back", "commit"] {
        write(&mut ui, ONE_ORDER);
        ui.press("cmd-enter");
        can_commit(&mut ui);
        ui.click_role(Role::GridCell, "ORD-1000001");
        ui.click(button);
        ui.until("the end of it", |w, _| w.try_find("commit").is_none());
        ui.settle();
        ui.press("cmd-a");
        ui.input("SELECT 1");
        assert_eq!(sql(&mut ui), "SELECT 1", "after {button}");
    }
}

#[gpui_kit::test]
fn shortcuts_work_on_when_the_rows_with_the_keyboard_are_gone(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    write(
        &mut ui,
        "UPDATE Orders SET Note = 'z' WHERE OrderId = 'ORD-1000001' AND IFNULL(Note, '') != 'z'",
    );
    ui.press("cmd-enter");
    can_commit(&mut ui);
    ui.until("its row", |w, _| {
        let cells = w.find_all_by_role(Role::GridCell);
        cells.iter().any(|c| c.visible() && c.label() == Some("ORD-1000001"))
    });
    ui.click_role(Role::GridCell, "ORD-1000001");
    ui.press("cmd-enter");
    ui.until_text("No rows changed");
    ui.press("cmd-t");
    ui.settle();
    assert_eq!(tabs(&mut ui).len(), 2);
}

#[gpui_kit::test]
fn an_open_transaction_stays_in_sight_in_every_project(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    write(&mut ui, ONE_ORDER);
    ui.press("cmd-enter");
    can_commit(&mut ui);
    assert!(ui.find("unsaved-elsewhere").is_none(), "its own bar says it here");
    project(&mut ui, STAGING);
    ui.until_label("Not saved in Northwind Production");
    ui.click("unsaved-elsewhere");
    ui.until("the transaction again", |w, _| w.try_find("commit").is_some());
    project(&mut ui, STAGING);
    for _ in 0..305 {
        ui.cx.executor().advance_clock(std::time::Duration::from_secs(1));
        ui.settle();
    }
    end_waits(&mut ui);
    ui.until_text("in Northwind Production was rolled back after 5 minutes");
    assert!(ui.find("unsaved-elsewhere").is_none());
}

#[gpui_kit::test]
fn a_number_of_a_row_is_never_cut(cx: &mut TestAppContext) {
    support::alone();
    let mut ui = orders(cx);
    open_table(&mut ui, "Events");
    let wide = |ui: &mut Ui| ui.with(|w, _| f32::from(w.find_by_label("Row").bounds().size.width));
    let few = wide(&mut ui);
    ui.click("page-size");
    pick(&mut ui, "1000 at a time");
    ui.until_text("1,000 rows loaded");
    let first = cell_labels(&mut ui)[0].clone();
    ui.click_role(Role::GridCell, &first);
    ui.until("five digits", |w, cx| {
        let status = w.find("grid-status").label().unwrap_or_default().to_string();
        w.press("cmd-down", cx);
        status
            .split(',')
            .next()
            .is_some_and(|n| n.parse::<u32>().is_ok_and(|n| n >= 10))
    });
    ui.settle();
    let more = wide(&mut ui);
    assert!(more >= few + 16., "from {few} to {more}");
}

#[gpui_kit::test]
fn tabs_of_the_same_table_name_their_database(cx: &mut TestAppContext) {
    let settings = with_database(PROD, "commerce-main", "warehouse");
    let mut ui = Ui::start(settings, None, FakeCloud::start(), cx);
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    ui.until_label("Find a table or query");
    write(&mut ui, "CREATE TABLE Orders (Id STRING(36)) PRIMARY KEY(Id)");
    ui.press("cmd-enter");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    ui.click("confirm-ok");
    ui.until_text("The schema was changed");
    ui.click_label("Find a table or query");
    ui.input("Orders");
    ui.until("the new table", |w, _| w.try_find("table-Orders").is_some());
    ui.with(|w, cx| w.double_click("table-Orders", cx));
    ui.settle();
    assert!(!ui.shows("· warehouse"), "one goes by its name alone");
    ui.press("cmd-o");
    ui.until_text("warehouse in Commerce main");
    ui.input("orders");
    ui.settle();
    ui.press("enter");
    ui.until("the other tables", |w, _| {
        w.find_all_by_role(Role::Button)
            .iter()
            .any(|b| b.label() == Some("Database orders in Commerce main"))
    });
    ui.until("its list", |w, _| w.try_find("table-Orders").is_some());
    open_table(&mut ui, "Orders");
    ui.until_label("· orders");
    ui.until_label("· warehouse");
}

#[gpui_kit::test]
fn fields_of_a_message_are_offered_and_mistakes_are_named(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("alt-cmd-f");
    choose(&mut ui, "filter-column", "Detail");
    ui.until("the fields", |w, _| w.try_find("field-ship_to").is_some());
    ui.click("filter-path");
    typed(&mut ui, "ship_to.");
    ui.until("the inner fields", |w, _| w.try_find("field-street").is_some());
    typed(&mut ui, "sreet");
    ui.click("filter-value");
    ui.input("x");
    let asked = ui.fake.count(SQL);
    ui.press("enter");
    ui.until_text("There is no field “sreet” in ship_to");
    assert_eq!(ui.fake.count(SQL), asked, "nothing was sent");
    ui.click("filter-path");
    ui.press("cmd-a");
    typed(&mut ui, "ship_to.str");
    ui.click("field-street");
    ui.until("the whole field", |w, _| {
        w.find("filter-path").value().is_some_and(|v| v == "ship_to.street")
    });
    ui.press("escape");
    // The same in the editor, by the name of the table and without it.
    ui.press("cmd-t");
    typed(&mut ui, "SELECT o.Detail.");
    ui.press("escape");
    ui.input(" FROM Orders AS o");
    for _ in 0.." FROM Orders AS o".len() {
        ui.press("left");
    }
    typed(&mut ui, "sh");
    assert!(offered(&mut ui)[0].starts_with("ship_to"), "{:?}", offered(&mut ui));
    ui.press("enter");
    typed(&mut ui, ".str");
    assert!(offered(&mut ui)[0].starts_with("street"), "{:?}", offered(&mut ui));
}

fn expired<'a>(tools: &std::path::Path, text: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let path = support::gcloud(tools, "in");
    let settings = with_database(PROD, "commerce-main", "orders");
    let mut ui = Ui::start(settings, Some(path), FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    std::fs::write(tools.join("login"), "expired").unwrap();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    write(&mut ui, text);
    ui.press("cmd-shift-enter");
    ui.until("why", |w, _| w.try_find("query-error").is_some());
    ui
}

#[gpui_kit::test]
fn several_queries_go_on_after_signing_in_again(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let mut ui = expired(tools.path(), "SELECT 7 AS a; SELECT 8 AS b", cx);
    ui.fake.clear_faults();
    ui.click("query-error-action");
    ui.until("the end of it", |w, _| w.try_find("query-error").is_none());
    until_result(&mut ui, "1 row");
}

#[gpui_kit::test]
fn after_signing_in_a_change_is_offered_again(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let mut ui = expired(tools.path(), &format!("SELECT 7 AS a; {ONE_ORDER}"), cx);
    ui.fake.clear_faults();
    ui.click("query-error-action");
    ui.until_text("You are signed in again");
    assert!(!ui.shows("session has expired"));
    assert_eq!(ui.fake.open_transactions(), 0);
    ui.click("run-after-login");
    can_commit(&mut ui);
}

#[gpui_kit::test]
fn a_transaction_that_could_not_be_released_is_released_after_signing_in(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = support::gcloud(tools.path(), "in");
    let settings = with_database(PROD, "commerce-main", "orders");
    let mut ui = Ui::start(settings, Some(path), FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    write(&mut ui, ONE_ORDER);
    ui.press("cmd-enter");
    can_commit(&mut ui);
    std::fs::write(tools.path().join("login"), "expired").unwrap();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    ui.click("commit");
    ui.until_text("session has expired");
    ui.settle();
    assert_eq!(ui.fake.open_transactions(), 1);
    ui.fake.clear_faults();
    ui.click("trouble-action");
    end_waits(&mut ui);
}

#[gpui_kit::test]
fn the_key_stays_in_view_and_the_folder_is_remembered(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click_role(Role::GridCell, "ORD-1000001");
    for _ in 0..10 {
        ui.press("right");
    }
    ui.settle();
    let key = ui.with(|w, _| {
        let all = w.find_all_by_role(Role::GridCell);
        all.iter().any(|c| c.label() == Some("ORD-1000001") && c.visible())
    });
    assert!(key, "the key left the screen");
    export(&mut ui, "The 100 loaded rows", "CSV");
    ui.click("export-start");
    ui.until_text("Orders.csv");
    let folder = ui.dir.path().to_string_lossy().to_string();
    ui.until("the end", |w, _| w.try_find("export-start").is_none());
    ui.click("export");
    ui.until("the question", |w, _| w.try_find("export-folder").is_some());
    let shown = ui.with(|w, _| w.find("export-folder").value().map(|v| v.to_string()));
    assert_eq!(shown, Some(folder));
}

#[gpui_kit::test]
fn a_column_is_found_by_typing_its_name(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("alt-cmd-f");
    ui.until("the filter", |w, _| w.try_find("filter-line").is_some());
    ui.press("m");
    // Tests have no screen that asks for the next frame.
    ui.with(|w, cx| w.simulate_next_frame(cx));
    ui.until("the columns that fit", |w, _| {
        let all = w.find_all_by_role(Role::ListItem);
        let seen: Vec<_> = all.iter().filter(|o| o.visible()).filter_map(|o| o.label()).collect();
        seen == ["CustomerId", "Meta"]
    });
    ui.press("enter");
    ui.settle();
    ui.click("filter-value");
    ui.input("7");
    ui.press("enter");
    ui.until_text("CustomerId is 7");
}

#[gpui_kit::test]
fn a_refusal_goes_away_and_news_can_be_closed(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    replace_sql(&mut ui, "SELECT 1; CREATE TABLE A (Id STRING(36)) PRIMARY KEY(Id)");
    ui.press("cmd-shift-enter");
    ui.until_text("cannot run together");
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(30));
    ui.until_gone("A schema change cannot run together");
    // What happened while nobody looked stays, with a way to close it in view.
    write(&mut ui, ONE_ORDER);
    ui.press("cmd-enter");
    can_commit(&mut ui);
    for _ in 0..305 {
        ui.cx.executor().advance_clock(std::time::Duration::from_secs(1));
        ui.settle();
    }
    ui.until_text("was rolled back after 5 minutes");
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(60));
    ui.settle();
    assert!(ui.shows("was rolled back after 5 minutes"));
    ui.click_label("Close the message");
    ui.until_gone("The open transaction in");
}

#[gpui_kit::test]
fn history_never_cuts_the_time_and_the_duration(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT * FROM TableWithAVeryLongNameThatDoesNotExist");
    ui.press("cmd-enter");
    ui.until_text("Table not found");
    ui.press("cmd-y");
    ui.until("the line", |w, _| w.try_find("query-when-0").is_some());
    let (row, when) = (ui.find("query-0").unwrap(), ui.find("query-when-0").unwrap());
    let label = when.label().unwrap_or_default().to_string();
    assert!(label.contains(" · ") && label.contains("ms"), "{label}");
    assert!(when.bounds().right() <= row.bounds().right());
    // Its own width is what the text needs: about half a letter height for each letter.
    let wide = f32::from(when.bounds().size.width);
    assert!(wide >= label.chars().count() as f32 * 4.5, "{label} in {wide}");
}

// Findings of the second review

const REFUND: &str = "UPDATE Orders SET Total = Total + 1 WHERE OrderId = 'ORD-1000001'";
const TOTAL: &str = "SELECT Total FROM Orders WHERE OrderId = 'ORD-1000001'";

/// The first value in the result.
fn first_value(ui: &mut Ui) -> String {
    ui.until("a value", |w, _| {
        w.find_all_by_role(Role::GridCell).iter().any(|c| c.visible())
    });
    cell_labels(ui)[0].clone()
}

#[gpui_kit::test]
fn a_list_that_stopped_goes_on_without_repeating_changes(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    // Begins with the UPDATE, and the SELECT after it fails as often as it is tried.
    let mut fault = Fault::new(SQL, FaultKind::Unavailable);
    fault.skip = 1;
    ui.fake.fault(fault);
    write(&mut ui, &format!("{REFUND}; {TOTAL}"));
    ui.press("cmd-shift-enter");
    ui.until("why", |w, _| w.try_find("query-error-action").is_some());
    ui.fake.clear_faults();
    assert!(ui.shows("1 row in Orders"));
    ui.until_label("Go on from here");
    ui.click("query-error-action");
    ui.until("the rest", |w, _| w.try_find("query-error").is_none());
    assert_eq!(first_value(&mut ui), "68.22", "67.22 and once 1");
    assert!(ui.shows("1 row in Orders"), "not 2");
}

#[gpui_kit::test]
fn a_list_that_was_undone_runs_from_the_first_change(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    let mut fault = Fault::new(SQL, FaultKind::Unavailable);
    fault.skip = 1;
    ui.fake.fault(fault);
    write(&mut ui, &format!("{REFUND}; {TOTAL}"));
    ui.press("cmd-shift-enter");
    ui.until_label("Go on from here");
    ui.fake.clear_faults();
    ui.click("roll-back");
    ui.until("the end of it", |w, _| w.try_find("commit").is_none());
    // Nothing is in place any more, so all of it runs.
    ui.until_label("Try again");
    ui.click("query-error-action");
    ui.until("the change", |w, _| w.try_find("commit").is_some());
    ui.until("the rest", |w, _| w.try_find("query-error").is_none());
    ui.until_text("1 row in Orders");
}

#[gpui_kit::test]
fn a_mistake_after_a_change_says_what_is_in_place(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    write(&mut ui, &format!("{REFUND}; SELECT Nope FROM Orders"));
    ui.press("cmd-shift-enter");
    ui.until("why", |w, _| w.try_find("query-mistake").is_some());
    assert!(ui.shows("The changes before it are in the open transaction. Run the list again"));
}

#[gpui_kit::test]
fn one_key_goes_between_the_sql_and_its_rows(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT Name FROM Customers ORDER BY Name LIMIT 7");
    ui.press("cmd-j");
    ui.press("cmd-enter");
    until_result(&mut ui, "7 rows");
    ui.press("cmd-j");
    ui.press("down");
    ui.press("space");
    ui.until("the row", |w, _| w.try_find("row-panel").is_some());
    ui.press("escape");
    ui.press("cmd-j");
    ui.press("cmd-a");
    ui.input("SELECT 1");
    assert_eq!(sql(&mut ui), "SELECT 1");
}

#[gpui_kit::test]
fn arrow_keys_choose_a_cell_at_once(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-f");
    ui.input("Orders");
    ui.press("enter");
    ui.until("rows", |w, _| {
        w.find_all_by_role(Role::GridCell).iter().any(|c| c.visible())
    });
    ui.press("down");
    ui.press("right");
    ui.press("right");
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "PAID");
    // From a whole row as well.
    ui.press("down");
    ui.press("shift-space");
    ui.press("right");
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "ORD-1000001");
}

#[gpui_kit::test]
fn a_filter_is_filled_in_with_the_keyboard_alone(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("alt-cmd-f");
    ui.until("the filter", |w, _| w.try_find("filter-line").is_some());
    ui.press("d");
    ui.with(|w, cx| w.simulate_next_frame(cx));
    ui.press("e");
    ui.press("t");
    ui.settle();
    // Tab takes the choice, as Enter does.
    ui.press("tab");
    ui.settle();
    typed(&mut ui, "sh");
    ui.press("enter");
    typed(&mut ui, "c");
    ui.press("down");
    ui.press("enter");
    let path = ui.with(|w, _| w.find("filter-path").value().map(str::to_string));
    assert_eq!(path.as_deref(), Some("ship_to.country"));
    // The operator follows a letter.
    ui.press("shift-tab");
    ui.press("c");
    ui.until("contains", |w, _| w.find("filter-op").value() == Some("contains"));
}

#[gpui_kit::test]
fn a_text_parameter_without_a_value_asks_once(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT Status FROM Orders WHERE OrderId = @id");
    let before = ui.fake.count(SQL);
    ui.press("cmd-enter");
    ui.until_text("Type a value, choose NULL, or run again for empty text");
    assert_eq!(ui.fake.count(SQL), before, "it did not run");
    ui.press("cmd-enter");
    ui.until_text("No rows");
}

#[gpui_kit::test]
fn cmd_k_finds_what_can_be_done_with_a_table(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    find_anything(&mut ui, "sort by status");
    ui.press("enter");
    ui.until_text("ORDER BY Status, OrderId");
    find_anything(&mut ui, "export");
    ui.press("enter");
    ui.until_text("Export Orders");
}

#[gpui_kit::test]
fn a_selected_cell_stays_in_view_beside_the_row_panel(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-f");
    ui.input("Orders");
    ui.press("enter");
    ui.until("rows", |w, _| {
        w.find_all_by_role(Role::GridCell).iter().any(|c| c.visible())
    });
    for _ in 0..11 {
        ui.press("right");
    }
    ui.press("space");
    ui.until("the row", |w, _| w.try_find("row-panel").is_some());
    ui.with(|w, cx| w.simulate_next_frame(cx));
    ui.settle();
    let panel = ui.find("row-panel").unwrap().bounds();
    ui.with(|w, _| {
        let heads = w.find_all_by_role(Role::ColumnHeader);
        let head = heads.iter().find(|h| h.label() == Some("PlacedAt") && h.visible());
        let sides = head.expect("the last column is drawn").bounds();
        assert!(sides.right() <= panel.left() + gpui_kit::px(1.), "{sides:?} {panel:?}");
        assert!(sides.left() > gpui_kit::px(300.), "{sides:?}");
    });
}

#[gpui_kit::test]
fn the_mark_of_another_project_counts_the_minutes(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    write(&mut ui, ONE_ORDER);
    ui.press("cmd-enter");
    can_commit(&mut ui);
    project(&mut ui, STAGING);
    ui.until_label("Not saved in Northwind Production");
    for _ in 0..125 {
        ui.cx.executor().advance_clock(std::time::Duration::from_secs(1));
        ui.settle();
    }
    ui.until_label("Not saved in Northwind Production for 2 min");
}

#[gpui_kit::test]
fn a_transaction_lost_with_the_login_says_that_you_are_back(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = support::gcloud(tools.path(), "in");
    let settings = with_database(PROD, "commerce-main", "orders");
    let mut ui = Ui::start(settings, Some(path), FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    write(&mut ui, ONE_ORDER);
    ui.press("cmd-enter");
    can_commit(&mut ui);
    std::fs::write(tools.path().join("login"), "expired").unwrap();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    ui.click("commit");
    ui.until("the end of it", |w, _| w.try_find("run-lost").is_some());
    ui.fake.clear_faults();
    ui.click("trouble-action");
    ui.until_text("The login ended before it was saved. You are signed in again");
    assert!(!ui.shows("session has expired"));
}

// Findings of the third review

#[gpui_kit::test]
fn a_corrected_list_asks_before_it_repeats_a_change(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    write(&mut ui, &format!("{REFUND}; SELECT Nope FROM Orders"));
    ui.press("cmd-shift-enter");
    ui.until("why", |w, _| w.try_find("query-mistake").is_some());
    replace_sql(&mut ui, &format!("{REFUND}; {TOTAL}"));
    ui.press("cmd-shift-enter");
    ui.until_text("Some of this is in the open transaction already");
    assert!(ui.shows("1 change of this list worked before"));
    ui.click("confirm-ok");
    ui.until_gone("Some of this is in the open");
    assert_eq!(first_value(&mut ui), "68.22", "67.22 and once 1");
    // From the start: what was there is undone first.
    ui.press("cmd-shift-enter");
    ui.until("the question", |w, _| w.try_find("confirm-other").is_some());
    ui.click("confirm-other");
    // While it fades out it still takes the clicks.
    ui.until("the question to go", |w, _| w.try_find("confirm-other").is_none());
    ui.until("both results", |w, _| {
        w.elements()
            .iter()
            .any(|e| e.label().is_some_and(|l| l.starts_with("Result 2, 1 row")))
    });
    assert!(bar(&mut ui, "transaction").contains("1 row in Orders"));
    ui.click_label("Result 2, 1 row");
    assert_eq!(first_value(&mut ui), "68.22");
    // One statement on its own is clearly meant.
    replace_sql(&mut ui, REFUND);
    ui.press("cmd-enter");
    ui.until_text("2 rows in Orders");
}

#[gpui_kit::test]
fn enter_exports(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    let folder = tempfile::tempdir().unwrap();
    find_anything(&mut ui, "export");
    ui.press("enter");
    ui.until("the question", |w, _| w.try_find("export-folder").is_some());
    ui.click("export-folder");
    ui.press("cmd-a");
    ui.input("/no/such/folder");
    ui.press("enter");
    ui.until_text("There is no folder /no/such/folder");
    ui.press("cmd-a");
    ui.input(folder.path().to_str().unwrap());
    ui.press("enter");
    ui.until_text("Exported 100 rows");
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[gpui_kit::test]
fn a_filter_without_a_value_asks_once(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Customers");
    ui.press("alt-cmd-f");
    ui.until("the filter", |w, _| w.try_find("filter-line").is_some());
    for key in ["a", "d", "d"] {
        ui.press(key);
        ui.with(|w, cx| w.simulate_next_frame(cx));
    }
    ui.press("enter");
    ui.settle();
    typed(&mut ui, "city");
    let before = shown_sql(&mut ui);
    ui.press("enter");
    ui.until_text("Type a value, or press Enter again for empty text");
    assert_eq!(shown_sql(&mut ui), before);
    // The keyboard is in the value.
    typed(&mut ui, "Bergen");
    ui.press("enter");
    ui.until("the filter", |w, _| w.try_find("filter-line").is_none());
    assert_ne!(shown_sql(&mut ui), before);
}

#[gpui_kit::test]
fn shortcuts_work_from_the_title_bar(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    tab_to(&mut ui, "Project and app menu");
    ui.press("cmd-t");
    ui.settle();
    assert_eq!(active_tab(&mut ui), "Query 1 in orders");
    ui.input("SELECT 1");
    assert_eq!(sql(&mut ui), "SELECT 1");
}

#[gpui_kit::test]
fn a_large_answer_proves_that_the_connection_works(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let mut fault = Fault::new(SQL, FaultKind::Cut);
    fault.times = Some(9);
    ui.fake.fault(fault);
    write(&mut ui, "SELECT * FROM Events");
    ui.press("cmd-enter");
    ui.until_text("Can't reach Google Cloud");
    ui.fake.clear_faults();
    ui.press("cmd-enter");
    until_result(&mut ui, "First 10,000 rows");
    ui.until_gone("Can't reach Google Cloud");
}

#[gpui_kit::test]
fn the_actions_stay_on_the_first_line_when_the_filters_need_two(cx: &mut TestAppContext) {
    let mut s = with_database(PROD, "commerce-main", "orders");
    s.window = Some(cloud_core::settings::WindowPlace {
        x: 0.,
        y: 0.,
        width: 1000.,
        height: 700.,
    });
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    open_table(&mut ui, "Orders");
    add_filter(&mut ui, "Status", "is", "SHIPPED");
    ui.press("enter");
    ui.until("the filter", |w, _| w.try_find("clear-filters").is_some());
    let place = |ui: &mut Ui, id: &str| ui.find(id).unwrap().bounds();
    let (first, second) = (place(&mut ui, "add-filter"), place(&mut ui, "clear-filters"));
    assert!(
        second.top() >= first.bottom(),
        "there are two lines: {first:?} {second:?}"
    );
    let columns = place(&mut ui, "columns");
    let apart = f32::from(columns.center().y - first.center().y).abs();
    assert!(apart < 5., "{first:?} {columns:?}");
}

#[gpui_kit::test]
fn values_and_pages_fit_a_small_window_with_large_text(cx: &mut TestAppContext) {
    let mut s = with_database(PROD, "commerce-main", "orders");
    s.window = Some(cloud_core::settings::WindowPlace {
        x: 0.,
        y: 0.,
        width: 1000.,
        height: 700.,
    });
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    for _ in 0..8 {
        ui.press("cmd-=");
    }
    write(&mut ui, "SELECT * FROM Orders WHERE OrderId = @id");
    ui.press("cmd-enter");
    ui.until("why", |w, _| w.try_find("param-problem-id").is_some());
    ui.input("ORD-1000001");
    ui.press("cmd-enter");
    until_result(&mut ui, "1 row");
    let place = |ui: &mut Ui, id: &str| {
        let b = ui.find(id).unwrap_or_else(|| panic!("no {id}")).bounds();
        [b.left(), b.top(), b.right(), b.bottom()].map(f32::from)
    };
    let form = place(&mut ui, "params");
    let editor = ui.with(|w, _| {
        let all = w.find_all_by_label("SQL");
        let b = all.iter().find(|e| e.visible()).unwrap().bounds();
        [b.left(), b.top(), b.right(), b.bottom()].map(f32::from)
    });
    assert!(form[3] <= editor[1] || form[1] >= editor[3], "{form:?} {editor:?}");
    let null = place(&mut ui, "param-null-id");
    assert!(null[2] <= 1000. && null[3] <= form[3] + 1., "{null:?} {form:?}");
    // Changes in several tables, each with a warning.
    write(
        &mut ui,
        "DELETE FROM Payments; DELETE FROM LateRefunds; UPDATE Customers SET Name = 'x' WHERE true; UPDATE `Group` SET Name = 'x' WHERE true; UPDATE Orders SET Note = 'x' WHERE true; UPDATE OrderLines SET Quantity = 1 WHERE true; UPDATE RawMessages SET Body = NULL WHERE true",
    );
    ui.press("cmd-shift-enter");
    ui.until_text(
        "These changes reach every row of Payments, LateRefunds, Customers, Group, Orders, OrderLines, RawMessages",
    );
    let (save, status) = (place(&mut ui, "transaction"), place(&mut ui, "result-status"));
    assert!(save[1] >= status[3], "{save:?} {status:?}");
    assert!(place(&mut ui, "commit")[3] <= 700., "the buttons stay");
    ui.click("roll-back");
    ui.settle();
    // With this little room the actions of the toolbar get a line of their own.
    open_table(&mut ui, "Orders");
    let (looks, columns) = (place(&mut ui, "looks"), place(&mut ui, "columns"));
    assert!(
        looks[2] <= columns[0] || looks[3] <= columns[1],
        "{looks:?} {columns:?}"
    );
    assert!(place(&mut ui, "export")[2] <= 1000.);
    page(&mut ui, "Operations on orders");
    ui.settle();
    for name in ["Backups", "Operations"] {
        let right = ui.with(|w, _| {
            let all = w.find_all_by_role(Role::Tab);
            let one = all.iter().find(|t| t.label() == Some(name)).unwrap();
            f32::from(one.bounds().right())
        });
        assert!(right <= 1000., "{name} ends at {right}");
    }
    assert!(place(&mut ui, "parts")[2] <= 1000.);
}

#[gpui_kit::test]
fn rows_under_a_failure_say_which_query_they_come_from(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT Name FROM Customers ORDER BY Name LIMIT 7");
    ui.press("cmd-enter");
    until_result(&mut ui, "7 rows");
    ui.fake.fault(Fault::new(SQL, FaultKind::Unavailable));
    ui.press("cmd-enter");
    ui.until_text("These rows are from the run before");
    replace_sql(&mut ui, "SELECT COUNT(*) FROM Orders");
    ui.press("cmd-enter");
    ui.until_text("These rows are from the run before: SELECT Name FROM Customers ORDER BY Name LIMIT 7");
}

#[gpui_kit::test]
fn the_menu_key_works_without_a_selected_cell(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("cmd-f");
    ui.input("Orders");
    ui.press("enter");
    ui.settle();
    ui.press("shift-f10");
    for _ in 0..3 {
        ui.with(|w, cx| w.simulate_next_frame(cx));
    }
    ui.until_text("Show every value of the row");
}

// Findings of the fourth review

#[gpui_kit::test]
fn a_formatted_or_changed_list_asks_as_well(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    write(&mut ui, &format!("{REFUND}; SELECT Nope FROM Orders"));
    ui.press("cmd-shift-enter");
    ui.until("why", |w, _| w.try_find("query-mistake").is_some());
    ui.press("cmd-shift-f");
    assert!(sql(&mut ui).contains('\n'), "it is written differently now");
    ui.press("cmd-shift-enter");
    ui.until_text("Some of this is in the open transaction already");
    ui.click("confirm-cancel");
    ui.until_gone("Some of this is in the open");
    replace_sql(&mut ui, &format!("{}; {TOTAL}", REFUND.replace("+ 1", "+ 2")));
    ui.press("cmd-shift-enter");
    ui.until_label("It holds 1 row in Orders");
    ui.until_text("These statements would come on top of them.");
    ui.click("confirm-other");
    assert_eq!(first_value(&mut ui), "69.22", "67.22 and once 2");
}

#[gpui_kit::test]
fn long_numbers_and_columns_without_a_name_are_shown_in_full(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    let mut wide = |number: &str| {
        write(&mut ui, &format!("SELECT {number} AS id"));
        ui.press("cmd-enter");
        until_result(&mut ui, "1 row");
        let head = ui.find("header-id").unwrap().bounds();
        f32::from(head.size.width)
    };
    let (ones, eights) = (wide("1111111111111111111"), wide("8888888888888888888"));
    assert_eq!(ones, eights, "a 1 takes as much room as an 8");
    write(&mut ui, "SELECT COUNT(*) FROM Orders");
    ui.press("cmd-enter");
    ui.until("the header", |w, _| w.try_find("header-").is_some());
}

#[gpui_kit::test]
fn a_refresh_keeps_the_place_and_the_rows(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Events");
    ui.press("cmd-f");
    ui.input("Events");
    ui.press("enter");
    ui.settle();
    let held = |ui: &mut Ui| -> usize {
        let status = status(ui).replace(',', "");
        status.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0)
    };
    // Each time at the end the next 100 rows are asked for.
    for more in [200, 300, 400] {
        ui.press("cmd-down");
        ui.until("the next rows", |w, _| {
            let status = w.find("grid-status").label().unwrap_or_default().replace(',', "");
            let held = status.split(' ').next().and_then(|n| n.parse::<usize>().ok());
            held.is_some_and(|n| n >= more)
        });
    }
    let rows = held(&mut ui);
    assert!(rows >= 400, "{rows}");
    ui.press("cmd-c");
    let before = clipboard(&mut ui);
    assert!(before.parse::<usize>().unwrap() > 200, "{before}");
    let asked = ui.fake.count(SQL);
    ui.press("cmd-r");
    ui.until("the answer", |w, _| support::shows(w, "rows loaded"));
    ui.settle();
    assert!(ui.fake.count(SQL) > asked, "it was read again");
    assert_eq!(held(&mut ui), rows);
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), before, "the same cell is selected");
    let labels = cell_labels(&mut ui);
    assert!(labels.contains(&before), "{before} is in view: {labels:?}");
}

#[gpui_kit::test]
fn the_row_panel_starts_at_the_selected_column_and_has_a_menu_by_key(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("cmd-f");
    ui.input("Orders");
    ui.press("enter");
    ui.settle();
    for _ in 0..3 {
        ui.press("right");
    }
    ui.press("space");
    ui.until("the row", |w, _| w.try_find("row-panel").is_some());
    let chosen = |ui: &mut Ui| {
        ui.with(|w, _| {
            let all = w.find_all_by_role(Role::TreeItem);
            let mut mine = all.iter().filter(|l| l.selected() == Some(true));
            mine.find_map(|l| l.label().filter(|l| l.contains(": ")).map(str::to_string))
        })
    };
    assert_eq!(chosen(&mut ui).as_deref(), Some("Status: PAID"));
    ui.click("row-search");
    ui.press("down");
    ui.press("shift-f10");
    ui.until_text("Copy the value");
    ui.press("escape");
    ui.until_gone("Copy the value");
}

#[gpui_kit::test]
fn small_things_of_the_fourth_review(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    // Esc clears the search of the table list.
    ui.press("cmd-f");
    ui.input("Order");
    ui.press("escape");
    ui.until("every table", |w, _| w.try_find("table-Customers").is_some());
    // From a value to the rows, and the first missing value gets the keyboard.
    write(
        &mut ui,
        "SELECT Status FROM Orders WHERE OrderId = @id AND Total > @min",
    );
    ui.press("cmd-enter");
    ui.until("why", |w, _| w.try_find("param-problem-id").is_some());
    ui.input("ORD-1000001");
    ui.click("param-min");
    ui.input("1");
    ui.press("cmd-enter");
    until_result(&mut ui, "1 row");
    ui.press("cmd-j");
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "DELIVERED");
    // A tab with changes says so.
    write(&mut ui, ONE_ORDER);
    ui.press("cmd-enter");
    can_commit(&mut ui);
    open_table(&mut ui, "Customers");
    assert!(ui.labels_of(Role::Label).iter().any(|l| l == "not saved"));
}

#[gpui_kit::test]
fn cmd_k_finds_what_can_be_done_with_a_backup(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    page(&mut ui, "Backups of orders");
    ui.settle();
    ui.press("down");
    ui.press("down");
    find_anything(&mut ui, "restore");
    ui.press("enter");
    ui.until("the question", |w, _| {
        w.elements()
            .iter()
            .any(|e| e.label().is_some_and(|l| l.starts_with("Restore ")))
    });
}

#[gpui_kit::test]
fn looking_at_another_result_keeps_the_keyboard_in_the_sql(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT 1 AS One; SELECT 2 AS Two");
    ui.press("cmd-shift-enter");
    ui.until("both results", |w, _| {
        w.elements()
            .iter()
            .any(|e| e.label().is_some_and(|l| l.starts_with("Result 2, 1 row")))
    });
    ui.click_label("Result 1, 1 row");
    assert_eq!(first_value(&mut ui), "1");
    replace_sql(&mut ui, "SELECT 3 AS Three");
    assert_eq!(sql(&mut ui), "SELECT 3 AS Three");
}

// After the fifth review

/// The selected rows, as they would be pasted.
fn copied_rows(ui: &mut Ui) -> Vec<String> {
    ui.click("copy-rows");
    pick(ui, "Copy as CSV");
    let mut lines: Vec<String> = clipboard(ui).lines().skip(1).map(str::to_string).collect();
    lines.sort();
    lines
}

fn selected_row(ui: &mut Ui) -> Option<String> {
    ui.settle();
    ui.find("selected").and_then(|e| e.label().map(str::to_string))
}

#[gpui_kit::test]
fn selected_rows_of_a_result_stay_the_same_ones_in_another_order(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT Name, `Order` FROM `Group` ORDER BY GroupId");
    ui.press("cmd-enter");
    until_result(&mut ui, "12 rows");
    ui.click_role(Role::GridCell, "Group 1");
    ui.press("shift-space");
    ui.press("shift-down");
    // The rows of a query can be copied and exported like those of a table.
    assert_eq!(selected_row(&mut ui).as_deref(), Some("2 rows selected"));
    let rows = copied_rows(&mut ui);
    assert_eq!(rows.len(), 2);
    header(&mut ui, "Order");
    ui.settle();
    assert_eq!(column(&mut ui, "Order")[0], "1", "it is another order now");
    assert_eq!(copied_rows(&mut ui), rows);
    ui.click("export-rows");
    ui.until_text("Export 2 rows of query");
    ui.press("escape");
    ui.until_gone("Export 2 rows of query");
    // One cell goes with its row as well.
    ui.click_role(Role::GridCell, "Group 1");
    header(&mut ui, "Order");
    ui.settle();
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "Group 1");
}

#[gpui_kit::test]
fn a_table_in_another_order_starts_at_its_first_row_with_nothing_selected(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.click_role(Role::GridCell, "ORD-1000001");
    ui.press("shift-space");
    ui.press("shift-down");
    assert!(selected_row(&mut ui).is_some());
    ui.press("cmd-down");
    let top = |ui: &mut Ui| ui.with(|w, _| w.try_find(("row-number", 0usize)).is_some_and(|r| r.visible()));
    ui.settle();
    assert!(!top(&mut ui), "far below the first row");
    header(&mut ui, "OrderId");
    ui.until_text("Sorted by OrderId, ascending");
    header(&mut ui, "OrderId");
    ui.until_text("ORDER BY OrderId DESC");
    ui.until("the first row", |w, _| {
        w.try_find(("row-number", 0usize)).is_some_and(|r| r.visible())
    });
    assert_eq!(selected_row(&mut ui), None);
}

#[gpui_kit::test]
fn a_refresh_keeps_the_rows_selected_when_others_are_gone(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    open_table(&mut ui, "Group");
    ui.click_role(Role::GridCell, "Group 3");
    ui.press("shift-space");
    ui.press("shift-down");
    let rows = copied_rows(&mut ui);
    assert!(rows[0].contains("Group 3") && rows[1].contains("Group 4"), "{rows:?}");
    ui.press("cmd-t");
    run_and_wait(&mut ui, "DELETE FROM `Group` WHERE GroupId = 1", "1 row changed");
    ui.press("ctrl-cmd-enter");
    ui.until_text("Saved at");
    ui.press("ctrl-shift-tab");
    ui.press("cmd-r");
    ui.until_text("11 rows, all loaded");
    assert_eq!(copied_rows(&mut ui), rows);
    // A row that is gone takes its selection with it.
    ui.click_role(Role::GridCell, "Group 2");
    ui.press("ctrl-tab");
    run_and_wait(&mut ui, "DELETE FROM `Group` WHERE GroupId = 2", "1 row changed");
    ui.press("ctrl-cmd-enter");
    ui.until_text("Saved at");
    ui.press("ctrl-shift-tab");
    ui.press("cmd-r");
    ui.until_text("10 rows, all loaded");
    ui.cx
        .write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".into()));
    ui.press("cmd-c");
    assert_eq!(
        clipboard(&mut ui),
        "before",
        "nothing is selected, so nothing is copied"
    );
}

#[gpui_kit::test]
fn sorting_a_part_of_a_result_says_that_it_is_a_part(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(&mut ui, "SELECT * FROM Events");
    ui.press("cmd-enter");
    ui.until_text("First 10,000 rows");
    assert!(ui.find("sorted-part").is_none());
    let first = ui
        .labels_of(Role::ColumnHeader)
        .into_iter()
        .find(|h| h.starts_with("EventId"));
    header(&mut ui, &first.expect("a column"));
    ui.until_text("Only these rows are sorted");
    // Selected rows don't hide it.
    ui.click_role(Role::GridCell, "2");
    ui.press("shift-space");
    ui.press("shift-down");
    ui.until_text("2 rows selected");
    assert!(ui.find("sorted-part").is_some_and(|e| e.visible()));
    ui.click("clear-selection");
    // In a small window the buttons stay together at the end of the second line.
    let small = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, small);
    ui.settle();
    let at = |ui: &mut Ui, id: &str| ui.find(id).unwrap_or_else(|| panic!("no {id}")).bounds();
    let (status, export, zone) = (at(&mut ui, "result-status"), at(&mut ui, "export"), at(&mut ui, "zone"));
    assert_eq!(export.top(), zone.top(), "one line");
    assert!(zone.right() > gpui_kit::px(960.), "at the end: {zone:?}");
    assert!(
        zone.top() < status.bottom() + status.size.height,
        "the second line at most: {status:?} {zone:?}"
    );
}

#[gpui_kit::test]
fn a_search_for_a_table_takes_the_place_of_the_last_one(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.press("cmd-f");
    ui.input("Customers");
    ui.until_gone("SensorReadings");
    ui.press("cmd-f");
    ui.input("Sensor");
    ui.until_text("SensorReadings");
}

#[gpui_kit::test]
fn one_key_goes_between_the_table_list_and_the_rows(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.press("cmd-f");
    ui.press("cmd-j");
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "ORD-1000000");
    ui.press("cmd-j");
    ui.input("Sensor");
    ui.until_gone("table-Customers");
    ui.until_gone("RawMessages");
}

#[gpui_kit::test]
fn a_table_changed_twice_says_that_rows_may_count_twice(cx: &mut TestAppContext) {
    let mut ui = editing(false, cx);
    ui.press("cmd-t");
    run_and_wait(&mut ui, ONE_ORDER, "1 row changed");
    assert!(!bar(&mut ui, "transaction").contains("counted twice"));
    replace_sql(
        &mut ui,
        "UPDATE Orders SET Note = 'again' WHERE OrderId = 'ORD-1000001'",
    );
    ui.press("cmd-enter");
    ui.until_text("2 rows in Orders");
    ui.until_text("A row that two statements change is counted twice");
}

#[gpui_kit::test]
fn rows_are_picked_with_their_tick_boxes(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Group");
    let tick = |ui: &mut Ui, row: usize| {
        ui.with(|w, cx| w.hover(("row-number", row), cx));
        ui.settle();
        let id = gpui_kit::SharedString::from(format!("tick-{row}"));
        ui.with(|w, cx| w.click(id, cx));
        selected_row(ui)
    };
    assert_eq!(tick(&mut ui, 0), None, "one row leaves the toolbar as it is");
    assert_eq!(tick(&mut ui, 2).as_deref(), Some("2 rows selected"));
    let rows = copied_rows(&mut ui);
    assert!(rows[0].contains("Group 0") && rows[1].contains("Group 2"), "{rows:?}");
    assert_eq!(tick(&mut ui, 2), None, "a second time takes it out");
}

#[gpui_kit::test]
fn a_retry_beside_the_rows_brings_the_table_list_back_too(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    open_table(&mut ui, "Orders");
    ui.fake.fault(Fault::new(SQL, FaultKind::Forbidden));
    ui.press("cmd-r");
    ui.until("both messages", |w, _| {
        w.try_find("rows-stale").is_some() && w.try_find("schema-stale").is_some()
    });
    ui.fake.clear_faults();
    ui.click("rows-stale-action");
    ui.until("no message", |w, _| {
        w.try_find("rows-stale").is_none() && w.try_find("schema-stale").is_none()
    });
}

#[gpui_kit::test]
fn the_values_of_a_query_start_below_each_other(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    write(
        &mut ui,
        "SELECT * FROM OrderLines WHERE Sku = @sku AND Quantity >= @least",
    );
    ui.until_label("Type of @least, INT64");
    let left = |ui: &mut Ui, id: &str| ui.find(id).unwrap().bounds().left();
    assert_eq!(left(&mut ui, "param-sku"), left(&mut ui, "param-least"));
}

// The picture of the schema

fn picture<'a>(id: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = Ui::start(with_database(PROD, "commerce-main", id), None, FakeCloud::start(), cx);
    ui.until_label(&format!("Schema of {id}"));
    page(&mut ui, &format!("Schema of {id}"));
    ui.until("the picture", |w, _| {
        w.try_find("picture-map").is_some() || w.try_find("node-Orders").is_some()
    });
    ui
}

fn node(ui: &mut Ui, table: &str) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let id = format!("node-{table}");
    ui.find(&id)
        .unwrap_or_else(|| panic!("{table} is not in sight"))
        .bounds()
}

fn label(ui: &mut Ui, id: &str) -> String {
    ui.find(id)
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

#[gpui_kit::test]
fn a_picture_of_three_hundred_tables_moves_without_waiting(cx: &mut TestAppContext) {
    support::alone();
    let mut ui = picture("warehouse", cx);
    for (what, key) in [("near", "1"), ("all", "0")] {
        ui.press(key);
        let mut steps = vec![];
        for i in 0..31 {
            let started = std::time::Instant::now();
            ui.press(if i % 2 == 0 { "shift-right" } else { "shift-left" });
            steps.push(started.elapsed());
        }
        steps.sort();
        eprintln!("{what}: each step took {:?}", steps[15]);
        assert!(steps[15].as_millis() < 100, "{what}: {:?}", steps[15]);
    }
}

fn focus_picture(ui: &mut Ui) {
    let size = label(ui, "picture-choice");
    assert_eq!(size, "Nothing chosen");
    assert!(ui.has_keyboard("picture"), "the keys work at once");
}

fn zoomed(ui: &mut Ui) -> u32 {
    let shown = ui.labels_of(Role::Button);
    let size = shown.iter().find_map(|l| l.strip_suffix('%')).expect("the size");
    size.parse().unwrap()
}

#[gpui_kit::test]
fn a_table_in_the_picture_shows_its_links(cx: &mut TestAppContext) {
    let mut ui = picture("orders", cx);
    ui.click("node-Orders");
    assert!(label(&mut ui, "picture-choice").starts_with("Orders, 11 columns, "));
    assert_eq!(label(&mut ui, "picture-chosen"), "Orders");
    ui.until_text("CustomerId of Orders must exist as CustomerId of Customers.");
    ui.until_text("Rows of OrderLines are stored inside their row of Orders.");
    ui.click("go-Customers");
    assert_eq!(label(&mut ui, "picture-chosen"), "Customers");
    ui.click("picture-close");
    assert!(ui.find("picture-chosen").is_none());
    assert_eq!(label(&mut ui, "picture-choice"), "Nothing chosen");
}

#[gpui_kit::test]
fn a_line_of_the_picture_says_what_it_means(cx: &mut TestAppContext) {
    let mut ui = picture("orders", cx);
    ui.press("1");
    ui.click("node-Orders");
    ui.click("picture-close");
    // Just beside the pointed-at table, somewhere along its edge, the line arrives.
    let b = node(&mut ui, "Customers");
    let mut y = b.top();
    while ui.find("picture-chosen").is_none() && y < b.bottom() {
        ui.with(|w, cx| {
            let at = gpui_kit::point(b.right() + gpui_kit::px(14.), y);
            w.pointer_down(at, gpui_kit::MouseButton::Left, cx);
            w.pointer_up(at, gpui_kit::MouseButton::Left, cx);
        });
        y += gpui_kit::px(5.);
    }
    assert_eq!(label(&mut ui, "picture-chosen"), "Orders to Customers");
    assert_eq!(
        label(&mut ui, "picture-choice"),
        "CustomerId of Orders must exist as CustomerId of Customers."
    );
    // A click beside everything lets go.
    ui.press("0");
    let area = ui.find("picture").unwrap().bounds();
    let empty = area.bottom_left() + gpui_kit::point(gpui_kit::px(6.), gpui_kit::px(-6.));
    ui.with(|w, cx| {
        w.pointer_down(empty, gpui_kit::MouseButton::Left, cx);
        w.pointer_up(empty, gpui_kit::MouseButton::Left, cx);
    });
    assert_eq!(label(&mut ui, "picture-choice"), "Nothing chosen");
}

#[gpui_kit::test]
fn the_picture_works_without_a_mouse(cx: &mut TestAppContext) {
    let mut ui = picture("orders", cx);
    focus_picture(&mut ui);
    ui.press("right");
    let first = label(&mut ui, "picture-chosen");
    assert!(!first.is_empty());
    ui.press("down");
    let second = label(&mut ui, "picture-chosen");
    assert_ne!(first, second);
    ui.press("up");
    assert_eq!(label(&mut ui, "picture-chosen"), first);
    ui.press("1");
    assert_eq!(zoomed(&mut ui), 100);
    ui.press("+");
    assert_eq!(zoomed(&mut ui), 125);
    ui.press("-");
    assert_eq!(zoomed(&mut ui), 100);
    let before = node(&mut ui, &first);
    ui.press("shift-right");
    assert!(node(&mut ui, &first).left() < before.left());
    ui.press("escape");
    assert_eq!(label(&mut ui, "picture-choice"), "Nothing chosen");
    ui.press("0");
    assert!(ui.find("picture-map").is_none(), "everything is in sight");
    ui.press("right");
    let table = label(&mut ui, "picture-chosen");
    ui.press("enter");
    ui.until("the table", |w, _| w.try_find("picture").is_none());
    assert_eq!(active_tab(&mut ui), format!("{table} in orders"));
}

#[gpui_kit::test]
fn dragging_moves_the_picture_and_chooses_nothing(cx: &mut TestAppContext) {
    let mut ui = picture("orders", cx);
    ui.press("1");
    let from = node(&mut ui, "Orders");
    let by = gpui_kit::point(gpui_kit::px(-60.), gpui_kit::px(-40.));
    ui.with(|w, cx| w.drag(from.center(), from.center() + by, cx));
    let to = node(&mut ui, "Orders");
    assert!(
        (to.left() - from.left() - by.x).abs() < gpui_kit::px(1.),
        "{from:?} {to:?}"
    );
    assert!(
        (to.top() - from.top() - by.y).abs() < gpui_kit::px(1.),
        "{from:?} {to:?}"
    );
    assert_eq!(label(&mut ui, "picture-choice"), "Nothing chosen");
    ui.click("node-Orders");
    assert_eq!(label(&mut ui, "picture-chosen"), "Orders", "the next click works again");
}

#[gpui_kit::test]
fn the_wheel_moves_the_picture_and_with_command_makes_it_larger(cx: &mut TestAppContext) {
    let mut ui = picture("orders", cx);
    ui.press("1");
    let before = node(&mut ui, "Customers");
    let wheel = |y: f32| gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(y)));
    ui.with(|w, cx| w.scroll("picture", wheel(-50.), cx));
    let after = node(&mut ui, "Customers");
    assert_eq!(after.top(), before.top() - gpui_kit::px(50.));
    let area = ui.find("picture").unwrap().bounds();
    ui.with(|w, cx| {
        w.dispatch_event(
            gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                position: area.center(),
                delta: wheel(60.),
                modifiers: gpui_kit::Modifiers::command(),
                ..Default::default()
            }),
            cx,
        );
    });
    ui.settle();
    assert_eq!(zoomed(&mut ui), 128);
}

#[gpui_kit::test]
fn a_table_is_found_in_the_picture_by_its_column(cx: &mut TestAppContext) {
    let mut ui = picture("orders", cx);
    ui.press("cmd-f");
    assert!(!ui.has_keyboard("picture"), "the keyboard is in the side column");
    ui.click("picture-find");
    ui.input("serialnum");
    ui.until_label("OrderLineSerials, has SerialNumber");
    ui.press("enter");
    ui.until("the choice", |w, _| w.try_find("picture-chosen").is_some());
    assert_eq!(label(&mut ui, "picture-chosen"), "OrderLineSerials");
    node(&mut ui, "OrderLineSerials");
    assert!(ui.has_keyboard("picture"), "the arrows go on from there");
    ui.press("f");
    ui.input("zeppelin");
    ui.until_text("No table matches");
}

#[gpui_kit::test]
fn the_chosen_table_stays_in_sight_when_the_picture_gets_larger(cx: &mut TestAppContext) {
    let mut ui = picture("orders", cx);
    ui.click("node-Customers");
    ui.settle();
    ui.press("1");
    ui.press("=");
    ui.press("=");
    ui.settle();
    let (room, table) = (ui.find("picture").unwrap().bounds(), node(&mut ui, "Customers"));
    assert!(
        table.left() >= room.left() && table.right() <= room.right(),
        "{table:?} in {room:?}"
    );
    assert!(
        table.top() >= room.top() && table.bottom() <= room.bottom(),
        "{table:?} in {room:?}"
    );
}

#[gpui_kit::test]
fn a_table_found_in_a_large_picture_can_be_read(cx: &mut TestAppContext) {
    let mut ui = picture("warehouse", cx);
    ui.click("picture-all");
    let small = node(&mut ui, "CarrierManifest").size.width;
    ui.click("picture-find");
    ui.input("carriermanifestid");
    ui.until_label("CarrierManifest, has CarrierManifestId");
    ui.press("enter");
    ui.until("the choice", |w, _| w.try_find("picture-chosen").is_some());
    let large = node(&mut ui, "CarrierManifest").size.width;
    assert!(large > small * 5., "{small:?} became {large:?}");
}

#[gpui_kit::test]
fn the_map_goes_to_another_part_of_a_large_picture(cx: &mut TestAppContext) {
    let mut ui = picture("warehouse", cx);
    let shown = |ui: &mut Ui| -> Vec<String> {
        let all = ui.labels_of(Role::Button);
        all.into_iter().filter(|l| l.contains(" columns")).collect()
    };
    let first = shown(&mut ui);
    let all = ui.labels_of(Role::Button);
    assert!(
        !first.is_empty() && first.len() < 60,
        "{} are in sight: {all:?}",
        first.len()
    );
    let map = ui.find("picture-map").unwrap().bounds();
    let far = map.origin + gpui_kit::point(map.size.width * 0.25, map.size.height * 0.85);
    ui.with(|w, cx| {
        w.pointer_down(far, gpui_kit::MouseButton::Left, cx);
        w.pointer_up(far, gpui_kit::MouseButton::Left, cx);
    });
    let second = shown(&mut ui);
    assert!(!second.is_empty() && second != first);
    ui.click("picture-all");
    assert_eq!(shown(&mut ui).len(), 313);
    assert!(ui.find("picture-map").is_none());
}

#[gpui_kit::test]
fn a_picture_keeps_its_choice_and_says_when_it_is_old(cx: &mut TestAppContext) {
    let mut ui = picture("orders", cx);
    ui.press("1");
    ui.click("node-Orders");
    let before = node(&mut ui, "Orders");
    ui.fake.fault(Fault::new(SQL, FaultKind::Forbidden).times(1));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("place-stale").is_some());
    assert_eq!(label(&mut ui, "picture-chosen"), "Orders");
    ui.press("cmd-r");
    ui.until("the bar to go", |w, _| w.try_find("place-stale").is_none());
    assert_eq!(label(&mut ui, "picture-chosen"), "Orders");
    assert_eq!(node(&mut ui, "Orders"), before, "nothing has moved");
}

#[gpui_kit::test]
fn the_page_of_a_database_starts_with_its_parts(cx: &mut TestAppContext) {
    let mut ui = orders(cx);
    ui.click("path-database");
    ui.until("the page of the database", |w, _| w.try_find("parts").is_some());
    // The path already names it: no strip with its name stands above the parts.
    assert!(ui.find("place").is_none());
}

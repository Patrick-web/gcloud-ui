//! The Spanner tool as a user meets it: a real window, real key presses, a fake cloud over HTTP.

mod support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use support::{Ui, settings_for};

const PROD: &str = fakecloud::PROD;
const STAGING: &str = fakecloud::STAGING;
/// The statements of a query or the schema.
const SQL: &str = "executeStreamingSql";

fn database(project: &str, instance: &str, id: &str) -> String {
    format!("projects/{project}/instances/{instance}/databases/{id}")
}

fn with_database(project: &str, instance: &str, id: &str) -> Settings {
    let mut s = settings_for(project);
    let memory = serde_json::json!({"database": database(project, instance, id)});
    s.set_tool_state(project, "spanner", memory);
    s
}

/// The app with the orders database open and its tables listed.
fn orders(cx: &mut TestAppContext) -> Ui<'_> {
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
    assert_eq!(all.last().unwrap(), "System tables, 8", "system tables are folded");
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
    assert!(ui.shows("No table matches"));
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
    ui.with(|w, cx| w.double_click("table-Customers", cx));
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

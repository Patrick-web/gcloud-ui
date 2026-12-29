//! The longer explanations: the "?", the first visit, "What is this?" and the guide.

use crate::spanner::with_database;
use crate::{iam, logging, storage, support};

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, PROD};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use support::{Ui, settings_for};

/// Nothing has been read yet, as on a first visit.
fn first() -> Settings {
    let mut s = settings_for(PROD);
    s.read_cards.clear();
    s
}

/// The settings, with the orders database open.
fn orders(mut s: Settings) -> Settings {
    let from = with_database(PROD, "commerce-main", "orders");
    s.projects = from.projects;
    s
}

/// The Orders table, open.
fn table<'a>(settings: Settings, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = Ui::start(orders(settings), None, FakeCloud::start(), cx);
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    ui.click("table-Orders");
    ui.until("rows", |w, _| w.try_find("card-looks/Data").is_some());
    ui
}

fn has(ui: &mut Ui, id: &str) -> bool {
    ui.settle();
    ui.find(id).is_some()
}

#[gpui_kit::test]
fn the_shown_tab_has_a_card_that_opens_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = table(settings_for(PROD), cx);
    for _ in 0..80 {
        if ui.has_keyboard("card-looks/Data") {
            break;
        }
        ui.press("tab");
    }
    assert!(ui.has_keyboard("card-looks/Data"), "Tab reaches the \"?\"");
    ui.press("enter");
    ui.until_text("You want to see what is stored.");
    ui.press("escape");
    ui.until_gone("You want to see what is stored.");
    // The keyboard is on the "?" again.
    assert!(ui.has_keyboard("card-looks/Data"));
    ui.press("enter");
    ui.until_text("You want to see what is stored.");
}

#[gpui_kit::test]
fn a_first_visit_says_what_a_tab_is_until_it_is_put_away(cx: &mut TestAppContext) {
    let mut ui = table(first(), cx);
    ui.until_label("The rows of the table, read a page at a time.");
    ui.click("card-strip-dismiss");
    ui.until("gone", |w, _| w.try_find("card-strip").is_none());
    assert!(ui.settings().read_cards.contains("looks/Data"));
}

#[gpui_kit::test]
fn what_is_this_explains_a_tab_instead_of_showing_it(cx: &mut TestAppContext) {
    let mut ui = table(settings_for(PROD), cx);
    ui.press("shift-/");
    ui.click_role(Role::Tab, "Schema");
    ui.until_text("You are about to write a query and need the names and types.");
    ui.press("escape");
    ui.until_gone("You are about to write a query");
    assert!(has(&mut ui, "card-looks/Data"), "the data is still shown");
    // Once: the next click shows the tab.
    ui.click_role(Role::Tab, "Schema");
    ui.until("the schema", |w, _| w.try_find("card-looks/Schema").is_some());
}

#[gpui_kit::test]
fn escape_leaves_what_is_this(cx: &mut TestAppContext) {
    let mut ui = table(settings_for(PROD), cx);
    ui.press("shift-/");
    ui.until_text("Click a tab or a ?");
    ui.press("escape");
    ui.until_gone("Click a tab or a ?");
    ui.click_role(Role::Tab, "Schema");
    ui.until("the schema", |w, _| w.try_find("card-looks/Schema").is_some());
}

#[gpui_kit::test]
fn the_guide_is_searched_and_shows_where_a_card_is_about(cx: &mut TestAppContext) {
    let mut ui = table(settings_for(PROD), cx);
    ui.press("cmd-k");
    ui.input("guide");
    ui.press("enter");
    ui.until("the guide", |w, _| w.try_find("guide-find").is_some());
    ui.click("guide-find");
    ui.input("exact definition");
    ui.until("only two", |w, _| w.try_find("show-looks/Data").is_none());
    assert!(has(&mut ui, "show-looks/DDL") && has(&mut ui, "show-parts/DDL"));
    ui.click("show-looks/DDL");
    ui.until("the DDL of the table", |w, _| w.try_find("card-looks/DDL").is_some());
}

/// Asks "What is this?" about each tab: the card that opens is that tab's.
fn explains(ui: &mut Ui, tabs: &[(&str, &str)]) {
    for (tab, one) in tabs {
        // From Cmd+K: in a search box "?" is only a character.
        ui.press("cmd-k");
        ui.input("what is this");
        ui.press("enter");
        ui.until_faded();
        ui.click_role(Role::Tab, tab);
        ui.until_text(one);
        ui.press("escape");
        ui.until_gone(one);
        ui.until_faded();
    }
}

#[gpui_kit::test]
fn every_tab_of_a_table_has_a_card(cx: &mut TestAppContext) {
    let mut ui = table(settings_for(PROD), cx);
    explains(
        &mut ui,
        &[
            ("Data", "The rows of the table"),
            ("Schema", "The columns"),
            ("DDL", "The statements"),
        ],
    );
}

#[gpui_kit::test]
fn every_tab_of_a_bucket_and_of_a_file_has_a_card(cx: &mut TestAppContext) {
    let mut ui = storage::looking("northwind-media-assets", "photos/pier.jpg", cx);
    let file = [
        ("Details", "What Google records"),
        ("Versions", "Older copies"),
        ("Preview", "What is inside"),
    ];
    explains(&mut ui, &file);
    let bucket = [
        ("Settings", "How the whole bucket"),
        ("Access", "Who may read"),
        ("Files", "The files of the bucket"),
    ];
    explains(&mut ui, &bucket);
}

#[gpui_kit::test]
fn every_page_of_iam_has_a_card(cx: &mut TestAppContext) {
    let mut ui = iam::access(PROD, FakeCloud::start(), cx);
    let pages = [
        ("Service accounts", "Accounts that programs use"),
        ("Changes", "Who gave or took"),
        ("Access", "Every account with a role"),
    ];
    explains(&mut ui, &pages);
}

#[gpui_kit::test]
fn every_tab_of_a_log_line_has_a_card(cx: &mut TestAppContext) {
    let mut ui = logging::logs(PROD, FakeCloud::start(), cx);
    logging::search(&mut ui, "severity>=ERROR");
    logging::until_foot(&mut ui, "lines in the last hour");
    ui.press("down");
    ui.press("enter");
    ui.until("the number of its request", |w, _| {
        let all = w.find_all_by_role(Role::Tab);
        all.iter()
            .any(|t| t.label().is_some_and(|l| l.starts_with("This request, ")))
    });
    let tabs: Vec<String> = ui
        .labels_of(Role::Tab)
        .into_iter()
        .filter(|t| t.starts_with("This request") || t.starts_with("Same time"))
        .collect();
    assert_eq!(tabs.len(), 2, "{tabs:?}");
    let ones = [
        ("JSON", "The same line as Google"),
        (tabs[0].as_str(), "Every log entry your program recorded"),
        (tabs[1].as_str(), "What was logged just before"),
    ];
    explains(&mut ui, &ones);
    explains(&mut ui, &[("Fields", "Everything one log line holds")]);
    assert!(has(&mut ui, "card-field/Severity"));
}

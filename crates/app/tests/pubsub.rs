//! Pub/Sub as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind, PROD};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Role, TestAppContext};
use support::{Ui, settings_for};

fn settings(project: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("pubsub".into());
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

/// The subscriptions of a project, read with their numbers.
fn open<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = start(project, fake, cx);
    until_id(&mut ui, "subscription-count");
    ui
}

fn topics<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(project, fake, cx);
    ui.click_label("Topics");
    until_id(&mut ui, "topic-count");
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

/// What the cells of the rows on screen say, from left to right.
fn cells(ui: &mut Ui) -> Vec<String> {
    ui.labels_of(Role::Cell)
}

fn find(ui: &mut Ui, text: &str) {
    ui.press("cmd-f");
    ui.input(text);
    ui.settle();
}

#[gpui_kit::test]
fn the_key_of_the_tool_opens_the_subscriptions(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-9");
    until_id(&mut ui, "subscription-count");
}

#[gpui_kit::test]
fn every_subscription_of_every_page_of_the_answer_is_listed(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    let mut ui = open(PROD, fake, cx);
    assert_eq!(says(&mut ui, "subscription-count"), "140 subscriptions");
    assert!(ui.fake.count("/subscriptions?") >= 3, "the answer has pages of 50");
}

#[gpui_kit::test]
fn every_topic_of_every_page_of_the_answer_is_listed(cx: &mut TestAppContext) {
    let mut ui = topics(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "topic-count"), "60 topics");
}

#[gpui_kit::test]
fn a_row_shows_name_topic_delivery_waiting_and_oldest(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    find(&mut ui, "click-archive");
    assert_eq!(rows(&mut ui), ["click-archive"]);
    let shown = cells(&mut ui);
    assert_eq!(shown[..3], ["click-archive", "click-stream", "Pull"]);
    assert_eq!(shown[3], "2,000,000");
    assert_eq!(shown[4], "5 hours");
}

#[gpui_kit::test]
fn the_rows_start_with_the_most_waiting(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    assert_eq!(rows(&mut ui)[0], "click-archive");
}

#[gpui_kit::test]
fn sorting_by_oldest_keeps_the_unknown_last_both_ways(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    // The one without numbers, one young and one old.
    find(&mut ui, "-reader");
    let head = "Oldest";
    ui.click_role(Role::ColumnHeader, head);
    ui.settle();
    assert_eq!(rows(&mut ui), ["idle-reader", "new-reader"]);
    ui.click_role(Role::ColumnHeader, head);
    ui.settle();
    assert_eq!(rows(&mut ui), ["idle-reader", "new-reader"]);

    // Of all of them, one way has the oldest first. The unknown never does.
    ui.press("escape");
    let mut firsts = vec![];
    for _ in 0..3 {
        ui.click_role(Role::ColumnHeader, head);
        ui.settle();
        firsts.push(rows(&mut ui)[0].clone());
    }
    assert!(firsts.contains(&"old-reports".to_string()), "{firsts:?}");
    assert!(!firsts.contains(&"new-reader".to_string()), "{firsts:?}");
}

#[gpui_kit::test]
fn a_number_that_is_not_there_is_a_dash(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    find(&mut ui, "new-reader");
    assert_eq!(cells(&mut ui)[3..5], ["—", "—"]);
}

#[gpui_kit::test]
fn numbers_that_cannot_be_read_leave_the_list_and_say_why(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("monitoring.googleapis.com", FaultKind::Forbidden));
    let mut ui = open(PROD, fake, cx);
    assert_eq!(says(&mut ui, "subscription-count"), "140 subscriptions");
    assert!(says(&mut ui, "pubsub-numbers").contains("could not be read"));
    assert!(says(&mut ui, "pubsub-numbers").contains("monitoring.timeSeries.list"));
    find(&mut ui, "click-archive");
    assert_eq!(cells(&mut ui)[3..5], ["—", "—"]);
}

#[gpui_kit::test]
fn cmd_r_reads_the_numbers_again_while_the_old_rows_stay(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    assert!(says(&mut ui, "read-at").starts_with("Read "));
    let read = ui.fake.count("timeSeries");
    ui.fake
        .fault(Fault::new("monitoring.googleapis.com", FaultKind::Slow(700)));
    ui.press("cmd-r");
    ui.until("reading again", |w, _| w.try_find("refreshing").is_some());
    assert_eq!(rows(&mut ui)[0], "click-archive");
    until_id(&mut ui, "subscription-count");
    assert_eq!(ui.fake.count("timeSeries"), read * 2);
}

#[gpui_kit::test]
fn the_filter_finds_by_name_and_by_topic_and_offers_to_clear(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    find(&mut ui, "orders-dead");
    assert_eq!(rows(&mut ui), ["orders-failed"]);
    ui.press("escape");
    find(&mut ui, "nothing-like-this");
    assert!(ui.shows("No subscription matches"));
    ui.click_label("Clear filter");
    ui.until("all of them", |w, _| {
        w.try_find("subscription-count")
            .is_some_and(|e| e.label() == Some("140 subscriptions"))
    });
}

#[gpui_kit::test]
fn return_opens_a_row_and_escape_comes_back_to_it(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    find(&mut ui, "orders");
    ui.click_role(Role::Row, "warehouse-orders");
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui.press("escape");
    until_id(&mut ui, "subscription-count");
    assert!(says(&mut ui, "subscription-count").ends_with("of 140 subscriptions"));
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    assert!(ui.shows("warehouse-orders"));
}

#[gpui_kit::test]
fn a_topic_shows_how_many_subscriptions_it_has_and_none_is_marked(cx: &mut TestAppContext) {
    let mut ui = topics(PROD, FakeCloud::start(), cx);
    find(&mut ui, "audit-events");
    assert_eq!(cells(&mut ui)[1], "2");
    ui.press("escape");
    find(&mut ui, "cart-abandoned");
    ui.until("asked for", |w, _| support::shows(w, "No subscriptions"));
    assert_eq!(cells(&mut ui)[1], "No subscriptions");
}

#[gpui_kit::test]
fn cmd_k_finds_every_topic_and_subscription_and_opens_its_page(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.press("cmd-k");
    ui.input("idle-reader");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "subscription-page");

    ui.press("cmd-k");
    ui.input("cart-abandoned");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "topic-page");
}

/// The page of one subscription, by way of the filter.
fn subscription<'a>(id: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    find(&mut ui, id);
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui
}

fn topic<'a>(id: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = topics(PROD, FakeCloud::start(), cx);
    find(&mut ui, id);
    ui.press("enter");
    until_id(&mut ui, "topic-page");
    ui
}

#[gpui_kit::test]
fn a_subscription_says_its_settings_in_words(cx: &mut TestAppContext) {
    let mut ui = subscription("billing-orders", cx);
    assert!(says(&mut ui, "fact-delivery").contains("Pull"));
    assert!(says(&mut ui, "fact-acknowledgement-deadline").contains("seconds"));
    assert!(says(&mut ui, "fact-keeps-unread-messages").contains("day"));
    assert!(says(&mut ui, "fact-dead-letters").contains("To orders-dead-letters after about 5 tries"));
    assert!(says(&mut ui, "fact-retry").contains("up to"));
    for fact in ["fact-ordering", "fact-exactly-once", "fact-filter", "fact-expires"] {
        says(&mut ui, fact);
    }
}

#[gpui_kit::test]
fn a_push_subscription_says_where_it_delivers(cx: &mut TestAppContext) {
    let mut ui = subscription("crm-signups", cx);
    assert!(says(&mut ui, "fact-delivery").contains("https://crm.internal.northwind.example/hooks/signup"));
}

#[gpui_kit::test]
fn an_export_subscription_says_where_it_writes(cx: &mut TestAppContext) {
    let mut ui = subscription("audit-to-bigquery", cx);
    assert!(says(&mut ui, "fact-delivery").contains("northwind-prod-4481.audit.events"));
}

#[gpui_kit::test]
fn waiting_and_oldest_have_their_time_and_a_graph_each(cx: &mut TestAppContext) {
    let mut ui = subscription("mail-signups", cx);
    let waiting = says(&mut ui, "fact-waiting");
    assert!(waiting.contains("38") && waiting.contains("measured"), "{waiting}");
    let oldest = says(&mut ui, "fact-oldest");
    assert!(oldest.contains("4 days") && oldest.contains("measured"), "{oldest}");
    ui.until("graphs", |w, _| support::shows(w, "Latest"));
    assert!(says(&mut ui, "pubsub-graph-waiting").contains("Latest"));
    assert!(says(&mut ui, "pubsub-graph-oldest").contains("Latest"));
}

#[gpui_kit::test]
fn numbers_nobody_measured_are_said_to_be_unknown_on_the_page(cx: &mut TestAppContext) {
    let mut ui = subscription("new-reader", cx);
    assert!(says(&mut ui, "fact-waiting").contains("Not measured"));
    assert!(says(&mut ui, "fact-oldest").contains("Not measured"));
}

#[gpui_kit::test]
fn a_subscription_whose_topic_was_deleted_says_so(cx: &mut TestAppContext) {
    let mut ui = subscription("old-reports", cx);
    assert!(says(&mut ui, "topic-deleted").contains("was deleted"));
}

#[gpui_kit::test]
fn a_topic_lists_its_subscriptions_with_their_backlog_and_each_opens(cx: &mut TestAppContext) {
    let mut ui = topic("audit-events", cx);
    ui.until("the subscriptions", |w, _| support::shows(w, "audit-to-bucket"));
    let shown = rows(&mut ui);
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert!(cells(&mut ui).len() >= 8, "a name, the delivery and two numbers each");
    let shown = cells(&mut ui);
    assert!(shown.contains(&"12".to_string()), "{shown:?}");
    assert!(shown.contains(&"8 seconds".to_string()), "{shown:?}");
    ui.click_role(Role::Row, "audit-to-bucket");
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    assert!(says(&mut ui, "fact-delivery").contains("northwind-audit-archive"));
    // Back is the list the subscription belongs to.
    ui.press("escape");
    until_id(&mut ui, "subscription-count");
}

#[gpui_kit::test]
fn a_topic_without_subscriptions_warns_that_messages_are_lost(cx: &mut TestAppContext) {
    let mut ui = topic("cart-abandoned", cx);
    ui.until("the warning", |w, _| w.try_find("no-subscriptions").is_some());
    assert!(says(&mut ui, "no-subscriptions").contains("lost"));
}

#[gpui_kit::test]
fn access_shows_who_has_which_role(cx: &mut TestAppContext) {
    for (page, who, role) in [("s", "billing", "Subscriber"), ("t", "checkout", "Publisher")] {
        let mut ui = match page {
            "s" => open(PROD, FakeCloud::start(), cx),
            _ => topics(PROD, FakeCloud::start(), cx),
        };
        let (name, id) = match page {
            "s" => ("billing-orders", "subscription-page"),
            _ => ("orders", "topic-page"),
        };
        find(&mut ui, name);
        ui.press("enter");
        until_id(&mut ui, id);
        ui.click_label("Access");
        ui.until("who", |w, _| support::shows(w, who));
        assert!(ui.shows(role), "{role}");
    }
}

#[gpui_kit::test]
fn without_permission_it_is_named_and_nothing_looks_empty(cx: &mut TestAppContext) {
    let mut ui = start("locked-analytics", FakeCloud::start(), cx);
    ui.until("the refusal", |w, _| w.try_find("pubsub-barred").is_some());
    assert!(ui.shows("pubsub.subscriptions.list"));
    assert!(ui.shows("locked-analytics"));
    assert!(!ui.shows("No subscriptions"));
    ui.click_label("Topics");
    ui.until("the refusal", |w, _| support::shows(w, "pubsub.topics.list"));
    assert!(!ui.shows("No topics"));
}

#[gpui_kit::test]
fn a_project_with_none_says_what_pubsub_is_for_and_how_to_make_a_topic(cx: &mut TestAppContext) {
    let mut ui = start(fakecloud::EMPTY, FakeCloud::start(), cx);
    ui.until("empty", |w, _| w.try_find("copy-create").is_some());
    ui.click_label("Topics");
    ui.until("empty", |w, _| support::shows(w, "No topics"));
    assert!(ui.shows("carries messages"));
    ui.click_label("Copy the command that creates one");
    let copied = ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap();
    assert!(copied.starts_with("gcloud pubsub topics create "), "{copied}");
}

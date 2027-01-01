//! Pub/Sub as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind, PROD};
use gcloud_ui::state::AppState;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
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

const ONCE: &str = "The real reader gets these messages again.";

/// The Messages tab of one subscription.
fn messages<'a>(id: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = subscription(id, cx);
    ui.click_label("Messages");
    until_id(&mut ui, "messages-page");
    ui
}

/// Presses Peek and answers the question, if there is one.
fn peek(ui: &mut Ui) {
    let before = ui.fake.count(":pull");
    ui.press("cmd-enter");
    ui.until_faded();
    if ui.find("confirm-ok").is_some() {
        ui.click("confirm-ok");
    }
    ui.until("received", |w, _| {
        w.try_find("peek-count").is_some() && w.try_find("peek-loading").is_none()
    });
    assert!(ui.fake.count(":pull") > before, "nothing was pulled");
    ui.until_faded();
}

/// Opens the first message of the list in the panel.
fn first_message(ui: &mut Ui) {
    ui.press("down");
    ui.press("enter");
    until_id(ui, "message-panel");
}

/// What the question says, and the keyboard on Cancel. Then it is closed.
fn question(ui: &mut Ui) -> String {
    ui.press("cmd-enter");
    ui.until_faded();
    assert!(ui.has_keyboard("confirm-cancel"), "Cancel has the keyboard");
    let said = ui.labels().join("\n");
    ui.press("enter");
    ui.until_faded();
    assert!(ui.find("confirm-ok").is_none(), "Return cancels");
    said
}

#[gpui_kit::test]
fn peek_shows_the_messages_with_what_is_known_about_them(cx: &mut TestAppContext) {
    let mut ui = messages("shipment-tracker", cx);
    assert_eq!(ui.fake.count(":pull"), 0, "opening the tab receives nothing");
    peek(&mut ui);
    assert_eq!(says(&mut ui, "peek-count"), "Showing 4 received");
    let shown = cells(&mut ui);
    assert!(shown.iter().any(|c| c == "parcel-900"), "{shown:?}");
    for head in ["Published", "Ordering key", "Size", "Deliveries", "Start of the text"] {
        assert!(ui.labels_of(Role::ColumnHeader).iter().any(|h| h == head), "{head}");
    }
    first_message(&mut ui);
    assert!(says(&mut ui, "fact-published").contains(':'));
    assert!(says(&mut ui, "fact-ordering-key").contains("parcel-900"));
    says(&mut ui, "fact-size");
    says(&mut ui, "fact-deliveries");
    says(&mut ui, "message-no-attributes");
}

#[gpui_kit::test]
fn the_attributes_of_a_message_are_shown(cx: &mut TestAppContext) {
    let mut ui = messages("orders-failed", cx);
    peek(&mut ui);
    first_message(&mut ui);
    let said = says(&mut ui, "message-attributes");
    assert!(said.contains("kind: paid"), "{said}");
}

#[gpui_kit::test]
fn peek_takes_at_most_ten(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.add_pull_subscription(PROD, "busy", "busy-reader");
    fake.hold_messages(PROD, "busy-reader", 12);
    let mut ui = open(PROD, fake, cx);
    find(&mut ui, "busy-reader");
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui.click_label("Messages");
    until_id(&mut ui, "messages-page");
    peek(&mut ui);
    assert_eq!(ui.fake.count(":pull"), 1);
    let shown = says(&mut ui, "peek-count");
    assert!(shown.starts_with("Showing 10 received"), "{shown}");
}

#[gpui_kit::test]
fn peek_hands_everything_back_and_acknowledges_nothing(cx: &mut TestAppContext) {
    let mut ui = messages("billing-orders", cx);
    for _ in 0..2 {
        peek(&mut ui);
        // The same three are there again, so they were handed back.
        assert_eq!(says(&mut ui, "peek-count"), "Showing 3 received");
    }
    assert_eq!(ui.fake.count(":modifyAckDeadline"), 2);
    assert_eq!(ui.fake.count(":acknowledge"), 0);
}

#[gpui_kit::test]
fn a_peek_that_is_stopped_still_hands_back(cx: &mut TestAppContext) {
    let mut ui = messages("mail-signups", cx);
    ui.fake.fault(Fault::new(":pull", FaultKind::Slow(800)));
    ui.press("cmd-enter");
    ui.until_faded();
    ui.click("confirm-ok");
    ui.until_asked(":pull");
    ui.press("escape");
    assert!(ui.find("peek-count").is_none());
    ui.until_asked(":modifyAckDeadline");
    assert_eq!(ui.fake.count(":acknowledge"), 0);
}

#[gpui_kit::test]
fn a_peek_that_is_left_still_hands_back(cx: &mut TestAppContext) {
    let mut ui = messages("mail-signups", cx);
    ui.fake.fault(Fault::new(":pull", FaultKind::Slow(800)));
    ui.press("cmd-enter");
    ui.until_faded();
    ui.click("confirm-ok");
    ui.until_asked(":pull");
    ui.press("cmd-k");
    ui.input("idle-reader");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui.until_asked(":modifyAckDeadline");
}

#[gpui_kit::test]
fn the_first_peek_of_a_session_says_that_the_reader_gets_them_again(cx: &mut TestAppContext) {
    let mut ui = messages("mail-signups", cx);
    assert!(question(&mut ui).contains(ONCE));
    assert_eq!(ui.fake.count(":pull"), 0);
    peek(&mut ui);
    ui.press("cmd-enter");
    ui.until_faded();
    assert!(ui.find("confirm-ok").is_none(), "it was said once");
    ui.until_asked(":pull");
}

#[gpui_kit::test]
fn with_a_dead_letter_rule_every_peek_asks_and_gives_the_limit(cx: &mut TestAppContext) {
    let mut ui = messages("billing-orders", cx);
    peek(&mut ui);
    let said = question(&mut ui);
    assert!(said.contains("After about 5 deliveries"), "{said}");
    assert!(said.contains("orders-dead-letters"), "{said}");
    assert_eq!(ui.fake.count(":pull"), 1);
}

#[gpui_kit::test]
fn with_ordering_every_peek_asks_and_says_what_is_delivered_again(cx: &mut TestAppContext) {
    let mut ui = messages("shipment-tracker", cx);
    peek(&mut ui);
    let said = question(&mut ui);
    assert!(said.contains("same ordering key are delivered again"), "{said}");
}

#[gpui_kit::test]
fn a_refused_hand_back_says_which_messages_are_still_held(cx: &mut TestAppContext) {
    let mut ui = messages("payments-ledger", cx);
    // All together, and then the first one alone.
    let mut fault = Fault::new(":modifyAckDeadline", FaultKind::Aborted);
    fault.times = Some(2);
    ui.fake.fault(fault);
    peek(&mut ui);
    let said = says(&mut ui, "peek-held");
    assert!(said.contains("1 message is still held"), "{said}");
    assert!(said.contains("seconds"), "{said}");
    // Which one: its id is in the words, and it is one of the list.
    let id = said
        .split(": ")
        .nth(1)
        .and_then(|s| s.split('.').next())
        .unwrap()
        .to_string();
    find(&mut ui, &id);
    assert_eq!(rows(&mut ui).len(), 1, "{said}");
}

#[gpui_kit::test]
fn a_failed_hand_back_says_how_long_the_messages_stay_hidden(cx: &mut TestAppContext) {
    let mut ui = messages("mail-signups", cx);
    ui.fake.fault(Fault::new(":modifyAckDeadline", FaultKind::Forbidden));
    peek(&mut ui);
    let said = says(&mut ui, "peek-held");
    assert!(said.contains("stays hidden from the reader for up to"), "{said}");
    assert!(said.contains("seconds"), "{said}");
}

#[gpui_kit::test]
fn a_push_subscription_can_not_be_peeked(cx: &mut TestAppContext) {
    let mut ui = messages("crm-signups", cx);
    assert!(says(&mut ui, "peek-off").contains("Push delivery"));
    ui.press("cmd-enter");
    ui.click("peek");
    ui.until_faded();
    assert!(ui.find("confirm-ok").is_none());
    assert_eq!(ui.fake.count(":pull"), 0);
}

#[gpui_kit::test]
fn an_export_subscription_can_not_be_peeked(cx: &mut TestAppContext) {
    let mut ui = messages("audit-to-bigquery", cx);
    assert!(says(&mut ui, "peek-off").contains("BigQuery delivery"));
}

#[gpui_kit::test]
fn json_is_formatted_and_other_text_stays_as_it_is(cx: &mut TestAppContext) {
    let mut ui = messages("billing-orders", cx);
    peek(&mut ui);
    first_message(&mut ui);
    let body = says(&mut ui, "message-body");
    assert!(body.starts_with("{\n  \""), "{body}");

    ui.press("cmd-k");
    ui.input("mail-signups");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui.click_label("Messages");
    until_id(&mut ui, "messages-page");
    peek(&mut ui);
    first_message(&mut ui);
    assert_eq!(says(&mut ui, "message-body"), "welcome: ada@northwind.example");
}

#[gpui_kit::test]
fn what_is_not_text_shows_its_size_and_can_be_saved(cx: &mut TestAppContext) {
    let mut ui = messages("thumbnail-worker", cx);
    peek(&mut ui);
    first_message(&mut ui);
    assert!(says(&mut ui, "message-binary").contains("4.0 KB"));
    assert!(ui.find("message-body").is_none());
    let folder = tempfile::tempdir().unwrap();
    let target = folder.path().join("picture.bin");
    ui.click("save-message");
    let to = target.clone();
    ui.cx.simulate_new_path_selection(move |_| Some(to));
    ui.until("the file", |_, _| {
        std::fs::metadata(&target).is_ok_and(|m| m.len() == 4096)
    });
}

#[gpui_kit::test]
fn a_very_large_body_is_cut_and_says_how_much_is_left_out(cx: &mut TestAppContext) {
    let mut ui = messages("report-builder", cx);
    peek(&mut ui);
    let line = ui.labels_of(Role::Cell).join(" ");
    assert!(line.contains('…'), "a cut start of the text says so: {line}");
    first_message(&mut ui);
    let said = says(&mut ui, "message-cut");
    assert!(said.contains("is not shown"), "{said}");
    assert!(says(&mut ui, "message-body").len() < 30_000);
    says(&mut ui, "save-message");
}

#[gpui_kit::test]
fn receiving_none_while_messages_wait_is_explained(cx: &mut TestAppContext) {
    let mut ui = messages("mail-signups", cx);
    ui.fake.fault(Fault::new(":pull", FaultKind::Empty));
    peek(&mut ui);
    assert_eq!(says(&mut ui, "peek-count"), "Showing 0 received");
    ui.until_text("That is normal");
    ui.fake.clear_faults();
    ui.click("peek-again");
    ui.until_text("Showing 1 received");
}

#[gpui_kit::test]
fn without_the_permission_to_pull_it_is_named(cx: &mut TestAppContext) {
    let mut ui = messages("mail-signups", cx);
    assert!(!ui.can_edit(PROD), "peek needs no editing");
    ui.fake.fault(Fault::new(":pull", FaultKind::Forbidden));
    ui.press("cmd-enter");
    ui.until_faded();
    ui.click("confirm-ok");
    ui.until_text("pubsub.subscriptions.consume");
    assert!(ui.shows("Pub/Sub Subscriber"));
    assert_eq!(ui.fake.count(":modifyAckDeadline"), 0);
    ui.click_label("Overview");
    ui.until_text("Waiting");
}

// Publishing.

fn editing(ui: &mut Ui, on: bool) {
    ui.with(move |_, cx| AppState::set_editing(cx, PROD, on));
}

/// A topic's page in a project where editing is on.
fn publishing<'a>(id: &str, production: bool, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings(PROD);
    s.set_production(PROD, production);
    let mut ui = Ui::start(s, None, fake, cx);
    until_id(&mut ui, "subscription-count");
    editing(&mut ui, true);
    ui.press("cmd-k");
    ui.input(id);
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "topic-page");
    ui
}

fn write(ui: &mut Ui, field: &str, text: &str) {
    ui.click(field);
    ui.input(text);
}

/// The publish form with this data in it.
fn filled(ui: &mut Ui, data: &str) {
    ui.click("publish");
    ui.until_faded();
    write(ui, "publish-data", data);
}

/// From the form to the question, and what the question says.
fn ask_to_publish(ui: &mut Ui) -> String {
    ui.click("publish-send");
    ui.until_faded();
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    ui.labels().join("\n")
}

fn published(ui: &mut Ui) {
    ui.click("confirm-ok");
    ui.until_faded();
    ui.until("an answer", |w, _| w.try_find("publish-said").is_some());
}

#[gpui_kit::test]
fn publish_is_off_while_editing_is_off_and_says_why(cx: &mut TestAppContext) {
    let mut ui = topic("signups", cx);
    assert!(says(&mut ui, "publish-off").contains("editing"));
    ui.click("publish");
    ui.until_faded();
    assert!(ui.find("publish-data").is_none());
    editing(&mut ui, true);
    ui.settle();
    assert!(ui.find("publish-off").is_none());
}

#[gpui_kit::test]
fn publish_sends_data_attributes_and_an_ordering_key_and_shows_the_id(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.add_pull_subscription(PROD, "signups", "checker");
    let mut ui = publishing("signups", false, fake, cx);
    filled(&mut ui, "hello from a test");
    write(&mut ui, "publish-attributes", "kind=welcome");
    write(&mut ui, "publish-key", "user-7");
    ask_to_publish(&mut ui);
    assert_eq!(ui.fake.count(":publish"), 0, "nothing goes before the answer");
    published(&mut ui);
    assert!(says(&mut ui, "publish-said").contains("Message ID: "));
    assert_eq!(ui.fake.count(":publish"), 1);
    assert_eq!(says(&mut ui, "publish-cancel"), "Close", "nothing is left to cancel");
    ui.press("escape");
    ui.until_faded();
    ui.press("cmd-k");
    ui.input("checker");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui.click_label("Messages");
    until_id(&mut ui, "messages-page");
    peek(&mut ui);
    first_message(&mut ui);
    assert_eq!(says(&mut ui, "message-body"), "hello from a test");
    assert!(says(&mut ui, "message-attributes").contains("kind: welcome"));
    assert!(says(&mut ui, "fact-ordering-key").contains("user-7"));
}

#[gpui_kit::test]
fn the_question_names_the_topic_and_who_listens(cx: &mut TestAppContext) {
    let mut ui = publishing("signups", false, FakeCloud::start(), cx);
    filled(&mut ui, "x");
    write(&mut ui, "publish-attributes", "kind=welcome");
    let said = ask_to_publish(&mut ui);
    let size = says(&mut ui, "fact-message");
    assert!(size.ends_with("1 attribute"), "{size}");
    assert!(said.contains("Publish a message to signups?"), "{said}");
    assert!(says(&mut ui, "fact-topic").ends_with("signups"));
    // The page behind lists them too, so only the question's own line counts.
    let reaches = says(&mut ui, "fact-reaches");
    for part in ["mail-signups", "crm-signups"] {
        assert!(reaches.contains(part), "{part}: {reaches}");
    }
    assert!(ui.has_keyboard("confirm-cancel"));
    ui.press("enter");
    ui.until_faded();
    assert_eq!(ui.fake.count(":publish"), 0);
}

#[gpui_kit::test]
fn in_production_the_topic_name_is_typed_to_publish(cx: &mut TestAppContext) {
    let mut ui = publishing("signups", true, FakeCloud::start(), cx);
    filled(&mut ui, "x");
    ask_to_publish(&mut ui);
    ui.click("confirm-ok");
    ui.until_faded();
    assert_eq!(ui.fake.count(":publish"), 0, "not before the name is typed");
    assert!(ui.find("confirm-ok").is_some(), "the question waits for the name");
    ui.input("signups");
    published(&mut ui);
    assert_eq!(ui.fake.count(":publish"), 1);
}

#[gpui_kit::test]
fn a_message_over_a_limit_is_refused_before_sending_with_the_limit(cx: &mut TestAppContext) {
    let mut ui = publishing("signups", false, FakeCloud::start(), cx);
    filled(&mut ui, "x");
    write(&mut ui, "publish-key", &"k".repeat(1025));
    ui.click("publish-send");
    ui.settle();
    assert!(
        says(&mut ui, "publish-said").contains("1,024"),
        "{}",
        says(&mut ui, "publish-said")
    );
    assert!(ui.find("confirm-ok").is_none());
    assert_eq!(ui.fake.count(":publish"), 0);
}

#[gpui_kit::test]
fn what_was_typed_stays_after_a_failure(cx: &mut TestAppContext) {
    let mut ui = publishing("signups", false, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(":publish", FaultKind::Aborted));
    filled(&mut ui, "keep me");
    ask_to_publish(&mut ui);
    published(&mut ui);
    assert!(says(&mut ui, "publish-said").starts_with("Not published."));
    // Asked again without typing anything: it is still there.
    ui.fake.clear_faults();
    ask_to_publish(&mut ui);
    published(&mut ui);
    assert!(says(&mut ui, "publish-said").contains("Message ID: "));
}

#[gpui_kit::test]
fn a_lost_answer_is_not_sent_again_and_is_said_to_be_possibly_sent(cx: &mut TestAppContext) {
    let mut ui = publishing("signups", false, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(":publish", FaultKind::DropAfter));
    filled(&mut ui, "x");
    ask_to_publish(&mut ui);
    published(&mut ui);
    let said = says(&mut ui, "publish-said");
    assert!(said.contains("may or may not have been published"), "{said}");
    ui.settle();
    assert_eq!(ui.fake.count(":publish"), 1);
}

#[gpui_kit::test]
fn without_the_permission_to_publish_it_is_named(cx: &mut TestAppContext) {
    let mut ui = publishing("signups", false, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(":publish", FaultKind::Forbidden));
    filled(&mut ui, "x");
    ask_to_publish(&mut ui);
    published(&mut ui);
    let said = says(&mut ui, "publish-said");
    assert!(said.contains("pubsub.topics.publish"), "{said}");
    assert!(said.contains("Pub/Sub Publisher"), "{said}");
}

/// Right clicks the first cell whose words hold this, and takes the command from the menu.
fn cell_menu(ui: &mut Ui, holding: &str, command: &str) {
    ui.until("no menu", |w, _| w.find_all_by_role(Role::MenuItem).is_empty());
    ui.with(|w, cx| {
        let cells = w.find_all_by_role(Role::Cell);
        let cell = cells.iter().find(|c| c.label().is_some_and(|l| l.contains(holding)));
        let at = cell
            .unwrap_or_else(|| panic!("no cell with {holding}"))
            .bounds()
            .center();
        w.pointer_down(at, gpui_kit::MouseButton::Right, cx);
        w.pointer_up(at, gpui_kit::MouseButton::Right, cx);
    });
    ui.click_role(Role::MenuItem, command);
}

/// What was just copied is on the clipboard, and nowhere on the disk.
fn copied_and_not_kept(ui: &mut Ui, path: &str, holding: &str) {
    ui.settle();
    let pasted = ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
    assert!(pasted.contains(holding), "{path}: {pasted}");
    ui.cx.executor().advance_clock(std::time::Duration::from_millis(400));
    ui.settle();
    let kept: Vec<String> = ui
        .cx
        .update(|cx| AppState::copies(cx).all().iter().map(|c| c.text.clone()).collect());
    assert!(
        kept.iter().all(|t| !t.contains(holding)),
        "{path} is in Copies: {kept:?}"
    );
    for file in std::fs::read_dir(ui.dir.path()).unwrap().flatten() {
        let text = std::fs::read_to_string(file.path()).unwrap_or_default();
        assert!(!text.contains(holding), "{path} is written to {:?}", file.path());
    }
}

#[gpui_kit::test]
fn nothing_copied_out_of_a_message_is_saved(cx: &mut TestAppContext) {
    let mut ui = messages("shipment-tracker", cx);
    peek(&mut ui);
    // A click on a line gives the list the keyboard.
    ui.with(|w, cx| {
        let cells = w.find_all_by_role(Role::Cell);
        let cell = cells.iter().find(|c| c.label().is_some_and(|l| l.contains("packed")));
        let at = cell.expect("a line with its text").bounds().center();
        w.pointer_down(at, gpui_kit::MouseButton::Left, cx);
        w.pointer_up(at, gpui_kit::MouseButton::Left, cx);
    });
    ui.press("cmd-c");
    copied_and_not_kept(&mut ui, "cmd-c on the row", "parcel-900");
    cell_menu(&mut ui, "parcel-900", "Copy ordering key");
    copied_and_not_kept(&mut ui, "the ordering key cell", "parcel-900");
    cell_menu(&mut ui, "packed", "Copy start of the text");
    copied_and_not_kept(&mut ui, "the text cell", "packed");
    cell_menu(&mut ui, "parcel-900", "Copy the row");
    copied_and_not_kept(&mut ui, "the row menu", "packed");
    ui.cx
        .write_to_clipboard(gpui_kit::ClipboardItem::new_string(String::new()));
    ui.cx
        .write_to_clipboard(gpui_kit::ClipboardItem::new_string(String::new()));
    first_message(&mut ui);
    ui.click("copy-message");
    copied_and_not_kept(&mut ui, "the panel", "packed");
}

/// The messages of the dead-letter subscription, received, with editing on or off.
fn dead_letters<'a>(production: bool, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings(PROD);
    s.set_production(PROD, production);
    let mut ui = Ui::start(s, None, fake, cx);
    until_id(&mut ui, "subscription-count");
    editing(&mut ui, true);
    find(&mut ui, "orders-failed");
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui.click_label("Messages");
    until_id(&mut ui, "messages-page");
    peek(&mut ui);
    ui
}

/// Presses "Send again" and answers with what the question says, once it is whole.
fn ask_to_replay(ui: &mut Ui) -> String {
    ui.click("replay");
    ui.until_faded();
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    for _ in 0..100 {
        if !ui.labels().iter().any(|l| l.contains("Finding the subscriptions")) {
            break;
        }
        ui.settle();
    }
    ui.labels().join("\n")
}

fn replayed(ui: &mut Ui) -> String {
    ui.click("confirm-ok");
    ui.until_faded();
    ui.until("the counts", |w, _| w.try_find("replay-said").is_some());
    says(ui, "replay-said")
}

#[gpui_kit::test]
fn replay_is_offered_on_a_subscription_of_a_dead_letter_topic(cx: &mut TestAppContext) {
    let mut ui = dead_letters(false, FakeCloud::start(), cx);
    assert!(ui.find("replay").is_none(), "nothing is picked yet");
    ui.click("pick-0");
    ui.settle();
    assert!(ui.find("replay").is_some());
    assert!(
        ui.labels().iter().any(|l| l.ends_with(" 1 message picked")),
        "{:?}",
        ui.labels()
    );
    ui.click("clear-selection");
    ui.settle();
    assert!(ui.find("replay").is_none());
}

#[gpui_kit::test]
fn an_ordinary_subscription_has_no_boxes_to_tick(cx: &mut TestAppContext) {
    let mut ui = messages("billing-orders", cx);
    peek(&mut ui);
    assert!(ui.find("pick-0").is_none());
}

#[gpui_kit::test]
fn a_message_is_picked_with_the_space_key(cx: &mut TestAppContext) {
    let mut ui = dead_letters(false, FakeCloud::start(), cx);
    // A click on a line gives the list the keyboard. The click opens the first message.
    ui.with(|w, cx| {
        let cells = w.find_all_by_role(Role::Cell);
        let cell = cells.iter().find(|c| c.label().is_some_and(|l| l.contains("NW-48301")));
        let at = cell.expect("a line with its text").bounds().center();
        w.pointer_down(at, gpui_kit::MouseButton::Left, cx);
        w.pointer_up(at, gpui_kit::MouseButton::Left, cx);
    });
    ui.settle();
    ui.press("space");
    ui.settle();
    assert!(
        ui.labels().iter().any(|l| l.ends_with(" 1 message picked")),
        "{:?}",
        ui.labels()
    );
    ui.press("down");
    ui.press("space");
    ui.settle();
    assert!(
        ui.labels().iter().any(|l| l.ends_with(" 2 messages picked")),
        "{:?}",
        ui.labels()
    );
    ui.press("escape");
    ui.settle();
    assert!(ui.find("replay").is_none(), "Escape drops the picks");
}

#[gpui_kit::test]
fn the_replay_question_names_the_topic_its_subscriptions_and_the_number(cx: &mut TestAppContext) {
    let mut ui = dead_letters(false, FakeCloud::start(), cx);
    ui.click("pick-0");
    ui.click("pick-1");
    let said = ask_to_replay(&mut ui);
    assert!(said.contains("Send 2 messages again?"), "{said}");
    assert!(says(&mut ui, "fact-topic").ends_with("orders"), "{said}");
    let reaches = says(&mut ui, "fact-reaches");
    assert!(
        reaches.contains("billing-orders") && reaches.contains("warehouse-orders"),
        "{reaches}"
    );
    assert!(ui.has_keyboard("confirm-cancel"));
    assert_eq!(ui.fake.count(":publish"), 0);
}

#[gpui_kit::test]
fn in_production_the_topic_name_is_typed_to_replay(cx: &mut TestAppContext) {
    let mut ui = dead_letters(true, FakeCloud::start(), cx);
    ui.click("pick-0");
    ask_to_replay(&mut ui);
    ui.click("confirm-ok");
    ui.until_faded();
    assert_eq!(ui.fake.count(":publish"), 0, "the name was not typed");
    assert!(ui.find("confirm-ok").is_some(), "the question waits for the name");
    ui.input("orders");
    assert!(replayed(&mut ui).starts_with("1 message sent again."));
}

#[gpui_kit::test]
fn a_dead_letter_is_acknowledged_only_after_the_publish_was_accepted(cx: &mut TestAppContext) {
    let mut ui = dead_letters(false, FakeCloud::start(), cx);
    ui.click("pick-0");
    ask_to_replay(&mut ui);
    ui.fake.fault(Fault::new(":publish", FaultKind::Forbidden));
    let said = replayed(&mut ui);
    assert!(said.starts_with("0 messages sent again. 1 remain."), "{said}");
    assert_eq!(ui.fake.count(":acknowledge"), 0);
}

#[gpui_kit::test]
fn a_replayed_message_arrives_without_the_dead_letter_attributes(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.add_pull_subscription(PROD, "orders", "checker");
    let mut ui = dead_letters(false, fake, cx);
    ui.click("pick-0");
    ask_to_replay(&mut ui);
    replayed(&mut ui);
    ui.press("cmd-k");
    ui.input("checker");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui.click_label("Messages");
    until_id(&mut ui, "messages-page");
    peek(&mut ui);
    first_message(&mut ui);
    let shown = ui.labels().join("\n");
    assert!(shown.contains("web-shop") || shown.contains("paid"), "{shown}");
    assert!(!shown.contains("CloudPubSubDeadLetter"), "{shown}");
}

#[gpui_kit::test]
fn replay_stops_at_the_first_failure_and_says_how_far_it_came(cx: &mut TestAppContext) {
    let mut ui = dead_letters(false, FakeCloud::start(), cx);
    for row in ["pick-0", "pick-1", "pick-2"] {
        ui.click(row);
        ui.settle();
    }
    ask_to_replay(&mut ui);
    ui.fake.fault(Fault {
        skip: 1,
        ..Fault::new(":publish", FaultKind::Forbidden)
    });
    let said = replayed(&mut ui);
    assert!(said.starts_with("1 message sent again. 2 remain."), "{said}");
    assert_eq!(ui.fake.count(":publish"), 2);
}

#[gpui_kit::test]
fn replay_hands_back_what_was_not_picked(cx: &mut TestAppContext) {
    let mut ui = dead_letters(false, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "peek-count"), "Showing 6 received");
    ui.click("pick-0");
    ui.click("pick-1");
    ask_to_replay(&mut ui);
    assert!(replayed(&mut ui).starts_with("2 messages sent again."));
    peek(&mut ui);
    assert_eq!(says(&mut ui, "peek-count"), "Showing 4 received");
}

#[gpui_kit::test]
fn a_picked_message_that_is_gone_is_counted_and_not_sent(cx: &mut TestAppContext) {
    let mut ui = dead_letters(false, FakeCloud::start(), cx);
    ui.click("pick-0");
    ask_to_replay(&mut ui);
    ui.fake.fault(Fault::new(":pull", FaultKind::Empty));
    let said = replayed(&mut ui);
    assert!(said.contains("1 could not be received again."), "{said}");
    assert_eq!(ui.fake.count(":publish"), 0);
}

#[gpui_kit::test]
fn a_message_of_an_unknown_topic_is_not_replayed_and_the_reason_is_said(cx: &mut TestAppContext) {
    let mut ui = publishing("orders-dead-letters", false, FakeCloud::start(), cx);
    filled(&mut ui, "from elsewhere");
    let claims = format!(
        "CloudPubSubDeadLetterSourceSubscription=click-archive\nCloudPubSubDeadLetterSourceSubscriptionProject={PROD}"
    );
    write(&mut ui, "publish-attributes", &claims);
    ask_to_publish(&mut ui);
    published(&mut ui);
    ui.press("escape");
    ui.until_faded();
    ui.press("cmd-k");
    ui.input("orders-failed");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "subscription-page");
    ui.click_label("Messages");
    until_id(&mut ui, "messages-page");
    peek(&mut ui);
    ui.click("pick-6");
    ui.click("replay");
    ui.until_faded();
    assert!(ui.find("confirm-ok").is_none());
    let said = says(&mut ui, "replay-said");
    assert!(said.contains("does not send its failed messages here"), "{said}");
    assert_eq!(ui.fake.count(":publish"), 1, "only the one from the form");
}

#[gpui_kit::test]
fn replay_is_off_while_editing_is_off(cx: &mut TestAppContext) {
    let mut ui = dead_letters(false, FakeCloud::start(), cx);
    editing(&mut ui, false);
    ui.click("pick-0");
    ui.settle();
    assert!(says(&mut ui, "replay-off").contains("editing"));
    ui.click("replay");
    ui.until_faded();
    assert!(ui.find("confirm-ok").is_none());
}

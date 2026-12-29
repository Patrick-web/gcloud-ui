//! The history of what was copied.

use crate::support;

use cloud_core::copies::Origin;
use gcloud_ui::state::AppState;
use gcloud_ui::{clock, ui as shared};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Role, TestAppContext};
use std::time::Duration;
use support::Ui;

use fakecloud::PROD;

const JSON: &str = r#"{"code":"DeadlineExceeded","attempt":3}"#;
const SIGNED: &str = "https://storage.googleapis.com/b/o?X-Goog-Algorithm=GOOG4&X-Goog-Signature=0a1b2c3d";

fn app(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui
}

/// Copies as a tool would.
fn copy(ui: &mut Ui, what: &str, text: &str) {
    ui.with(|_, cx| shared::copy(what, text, cx));
}

/// A copy that was made in another tool.
fn kept(ui: &mut Ui, tool: &str, of: &str, what: &str, text: &str) {
    let from = Origin {
        tool: tool.into(),
        project: PROD.into(),
        of: of.into(),
        what: what.into(),
        place: String::new(),
    };
    ui.with(|_, cx| AppState::keep_copy(text, from, cx));
}

fn texts(ui: &mut Ui) -> Vec<String> {
    ui.cx
        .update(|cx| AppState::copies(cx).all().iter().map(|c| c.text.clone()).collect())
}

fn clipboard(ui: &mut Ui) -> String {
    ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

fn written(ui: &mut Ui) {
    ui.cx.executor().advance_clock(Duration::from_millis(400));
    ui.settle();
}

/// The cards, from the first.
fn cards(ui: &mut Ui) -> Vec<String> {
    let cards = ui.labels_of(Role::Article);
    cards.into_iter().filter(|c| !c.is_empty()).collect()
}

fn three<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = app(cx);
    kept(
        &mut ui,
        "storage",
        "northwind-invoices",
        "Address",
        "gs://northwind-invoices/a.pdf",
    );
    kept(&mut ui, "iam", "ci-deployer", "Account", "ci-deployer@example.com");
    kept(&mut ui, "logging", "checkout-api", "Value", JSON);
    ui.click("rail-copies");
    ui
}

#[gpui_kit::test]
fn a_copy_is_kept_with_where_it_was_made_and_only_you_can_read_it(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    copy(&mut ui, "Name", "orders");
    assert_eq!(clipboard(&mut ui), "orders");
    let from = ui.cx.update(|cx| AppState::copies(cx).all()[0].from.clone());
    assert_eq!(
        (from.tool.as_str(), from.project.as_str(), from.what.as_str()),
        ("spanner", PROD, "Name")
    );
    written(&mut ui);
    let file = ui.dir.path().join("copies.json");
    assert!(std::fs::read_to_string(&file).unwrap().contains("orders"));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(file).unwrap().permissions().mode() & 0o777, 0o600);
}

#[gpui_kit::test]
fn a_signed_link_is_copied_but_never_written(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    copy(&mut ui, "Link", SIGNED);
    written(&mut ui);
    assert_eq!(clipboard(&mut ui), SIGNED);
    assert!(texts(&mut ui).is_empty());
    let file = std::fs::read_to_string(ui.dir.path().join("copies.json")).unwrap_or_default();
    assert!(!file.contains("X-Goog"), "{file}");
}

#[gpui_kit::test]
fn the_side_bar_leads_to_copies_only_when_there_are_some(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    assert!(ui.find("rail-copies").is_none());
    copy(&mut ui, "Name", "orders");
    ui.click("rail-copies");
    assert_eq!(cards(&mut ui), ["Name"]);
    ui.press("escape");
    assert!(ui.find("copies").is_none());
}

#[gpui_kit::test]
fn copies_are_still_there_after_a_restart(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    gcloud_ui::store::save(dir.path(), &support::settings_for(PROD)).unwrap();
    let mut copies = cloud_core::copies::Copies::default();
    copies.add(
        "from yesterday",
        Origin::default(),
        clock::now() - time::Duration::days(1),
    );
    copies.add(
        "from last month",
        Origin::default(),
        clock::now() - time::Duration::days(30),
    );
    gcloud_ui::store::save_copies(dir.path(), &copies).unwrap();
    let mut ui = Ui::start_in(dir, None, fakecloud::FakeCloud::start(), cx);
    assert_eq!(texts(&mut ui), ["from yesterday"]);
    let file = std::fs::read_to_string(ui.dir.path().join("copies.json")).unwrap();
    assert!(
        !file.contains("last month"),
        "what is too old is taken off the disk too"
    );
}

#[gpui_kit::test]
fn the_cards_say_where_each_copy_is_from_and_can_be_searched_and_narrowed(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    assert_eq!(
        cards(&mut ui),
        [
            "Value in checkout-api",
            "Account in ci-deployer",
            "Address in northwind-invoices"
        ]
    );
    ui.click_role(Role::Tab, "IAM");
    assert_eq!(cards(&mut ui), ["Account in ci-deployer"]);
    ui.click_role(Role::Tab, "All");
    ui.click("copies-find");
    ui.input("invoices");
    assert_eq!(cards(&mut ui), ["Address in northwind-invoices"]);
    ui.input("zzz");
    assert!(cards(&mut ui).is_empty());
    assert!(ui.shows("No copy matches"));
}

#[gpui_kit::test]
fn a_pinned_copy_comes_first_and_outlives_the_seven_days(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    ui.click("pin-1");
    assert_eq!(cards(&mut ui)[0], "Address in northwind-invoices");
    clock::pass(time::Duration::days(8));
    ui.press("escape");
    ui.click("rail-copies");
    assert_eq!(cards(&mut ui), ["Address in northwind-invoices"]);
}

#[gpui_kit::test]
fn one_copy_can_be_deleted_and_clearing_all_asks_first(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    ui.click("delete-2");
    assert_eq!(cards(&mut ui).len(), 2);
    ui.click("copies-clear");
    assert!(ui.shows("Delete all 2 copies?"));
    assert!(ui.has_keyboard("confirm-cancel"));
    ui.press("enter");
    assert_eq!(cards(&mut ui).len(), 2);
    ui.click("copies-clear");
    ui.click_role(Role::Button, "Delete");
    assert!(texts(&mut ui).is_empty());
    assert!(ui.shows("No copies yet"));
    assert!(ui.find("rail-copies").is_none());
}

#[gpui_kit::test]
fn a_card_opens_where_json_is_laid_out_and_a_changed_text_is_kept_as_a_new_copy(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    ui.click("copy-3");
    ui.click("copy-lay");
    ui.click("copy-again");
    let laid = "{\n  \"code\": \"DeadlineExceeded\",\n  \"attempt\": 3\n}";
    assert_eq!(clipboard(&mut ui), laid);
    let all = texts(&mut ui);
    assert_eq!((all.len(), all[0].as_str(), all[1].as_str()), (4, laid, JSON));
    // The new one has the origin of the old one, not of the screen.
    let from = ui.cx.update(|cx| AppState::copies(cx).all()[0].from.clone());
    assert_eq!((from.tool.as_str(), from.of.as_str()), ("logging", "checkout-api"));
    ui.press("escape");
    assert_eq!(cards(&mut ui).len(), 4);
}

#[gpui_kit::test]
fn two_copies_stand_side_by_side_with_the_differing_lines_marked(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    kept(&mut ui, "logging", "checkout-api", "Value", "one\ntwo\nthree");
    kept(&mut ui, "logging", "billing", "Value", "one\nzwei\nthree");
    ui.click("rail-copies");
    ui.click("copy-2");
    ui.click("copy-compare");
    let entry = ui
        .labels_of(Role::MenuItem)
        .into_iter()
        .find(|l| l.starts_with("Value in checkout-api"));
    ui.click_role(Role::MenuItem, &entry.expect("the other value is offered"));
    let marked: Vec<String> = ui
        .labels_of(Role::Label)
        .into_iter()
        .filter(|l| l.starts_with("Differs: "))
        .collect();
    assert_eq!(marked, ["Differs: zwei", "Differs: two"]);
    ui.click("copy-compare-end");
    assert!(ui.find("copy-left").is_none());
}

#[gpui_kit::test]
fn a_card_leads_to_the_tool_it_is_from(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    ui.click("source-1");
    assert!(ui.find("copies").is_none());
    ui.until_label("Buckets");
    // And from the copy opened.
    ui.click("rail-copies");
    ui.click("copy-2");
    ui.click("source");
    assert!(ui.find("copy-open").is_none());
}

#[gpui_kit::test]
fn open_goes_back_to_the_place_of_the_copy(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    ui.press("cmd-2");
    let goto = |ui: &mut Ui, address: &str| {
        ui.press("cmd-k");
        ui.input(address);
        ui.press("enter");
        let address = address.to_string();
        ui.until("the folder", move |w, _| {
            w.try_find("way").is_some_and(|e| e.label() == Some(address.as_str()))
        });
    };
    goto(&mut ui, "gs://northwind-invoices-eu/2026/");
    copy(&mut ui, "Value", "from the folder of the year");
    written(&mut ui);
    goto(&mut ui, "gs://northwind-invoices-eu/");
    ui.click("rail-copies");
    ui.click("source-1");
    ui.until("the folder of the copy", |w, _| {
        w.try_find("way")
            .is_some_and(|e| e.label() == Some("gs://northwind-invoices-eu/2026/"))
    });
}

#[gpui_kit::test]
fn a_card_says_that_it_is_from_production_and_when_open_changes_the_project(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    assert!(ui.find("production-1").is_none());
    ui.with(|_, cx| AppState::edit_settings(cx, |s| s.set_production(PROD, true)));
    ui.settle();
    ui.click("rail-copies");
    assert!(ui.find("production-1").is_some());
    let from = Origin {
        tool: "storage".into(),
        project: "empty-sandbox".into(),
        of: "scratch".into(),
        what: "Path".into(),
        place: String::new(),
    };
    ui.with(|_, cx| AppState::keep_copy("elsewhere", from, cx));
    written(&mut ui);
    assert_eq!(
        ui.find("source-4").unwrap().label(),
        Some("Open Cloud Storage in empty-sandbox")
    );
    assert_eq!(ui.find("source-1").unwrap().label(), Some("Open Cloud Storage"));
}

#[gpui_kit::test]
fn a_pinned_copy_is_deleted_only_after_a_question(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    ui.click("pin-2");
    ui.click("delete-2");
    assert!(ui.shows("Delete the pinned copy?"));
    assert!(ui.has_keyboard("confirm-cancel"));
    ui.press("enter");
    assert_eq!(cards(&mut ui).len(), 3);
    ui.click("delete-2");
    ui.click_role(Role::Button, "Delete");
    assert_eq!(cards(&mut ui).len(), 2);
}

#[gpui_kit::test]
fn selected_text_copied_with_the_keyboard_is_kept_and_an_old_clipboard_is_not(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    ui.cx
        .write_to_clipboard(gpui_kit::ClipboardItem::new_string("from another app".into()));
    ui.press("cmd-k");
    ui.input("orders");
    ui.press("cmd-c");
    ui.settle();
    assert!(texts(&mut ui).is_empty(), "nothing was selected");
    ui.press("cmd-a");
    ui.press("cmd-c");
    ui.settle();
    assert_eq!(texts(&mut ui), ["orders"]);
    let what = ui.cx.update(|cx| AppState::copies(cx).all()[0].from.what.clone());
    assert_eq!(what, "Selected text");
}

#[gpui_kit::test]
fn what_is_offered_to_compare_can_be_told_apart(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    kept(&mut ui, "logging", "billing", "Value", "first answer\nmore");
    kept(&mut ui, "logging", "billing", "Value", "second answer\nmore");
    kept(&mut ui, "logging", "billing", "Value", "third answer\nmore");
    ui.click("rail-copies");
    ui.click("copy-1");
    ui.click("copy-compare");
    let offered = ui.labels_of(Role::MenuItem);
    let has = |part: &str| {
        offered
            .iter()
            .filter(|l| l.contains(part) && l.contains("just now"))
            .count()
    };
    assert_eq!((has("second answer"), has("third answer")), (1, 1), "{offered:?}");
}

#[gpui_kit::test]
fn a_changed_copy_keeps_the_change_until_the_page_is_left(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    ui.click("copy-1");
    ui.click_role(Role::MultilineTextInput, "The copied text");
    ui.press("cmd-a");
    ui.input("changed by hand");
    ui.click("copy-back");
    ui.click("copy-1");
    ui.click("copy-again");
    assert_eq!(clipboard(&mut ui), "changed by hand");
}

#[gpui_kit::test]
fn copies_opens_with_the_keyboard_in_its_search(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    ui.input("a.pdf");
    ui.settle();
    assert_eq!(cards(&mut ui).len(), 1);
    ui.press("escape");
    ui.settle();
    assert!(ui.find("copies").is_none(), "Escape still closes the page");
}

#[gpui_kit::test]
fn the_arrows_choose_a_card_and_enter_opens_it(cx: &mut TestAppContext) {
    let mut ui = three(cx);
    ui.press("down");
    ui.press("down");
    ui.press("up");
    ui.press("down");
    ui.press("enter");
    ui.settle();
    ui.click("copy-again");
    assert_eq!(clipboard(&mut ui), "ci-deployer@example.com");
}

#[gpui_kit::test]
fn a_secret_that_is_copied_is_said_not_to_be_kept(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    copy(&mut ui, "Link", SIGNED);
    ui.settle();
    ui.until_text("Copied, but not kept in Copies: it looks like a secret");
}

#[gpui_kit::test]
fn a_value_of_a_secret_column_is_not_kept(cx: &mut TestAppContext) {
    let mut ui = app(cx);
    // Kept while nothing said what it was.
    copy(&mut ui, "Text", "hunter22");
    ui.with(|_, cx| shared::copy_field("Value", "Password", "hunter22", cx));
    ui.settle();
    // Nor when another place copies it afterwards.
    copy(&mut ui, "Text", "hunter22");
    written(&mut ui);
    assert_eq!(clipboard(&mut ui), "hunter22");
    assert!(texts(&mut ui).is_empty());
}

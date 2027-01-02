//! The Cloud Storage tool as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::format::bytes;
use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind, PROD, STAGING};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, SharedString, TestAppContext};
use serde_json::json;
use support::{Edge, Ui, settings_for};

const MEDIA: &str = "northwind-media-assets";
const INVOICES: &str = "northwind-invoices-eu";
const LOGS: &str = "northwind-web-logs";
/// Lists of files.
const LIST: &str = "/o?";

fn settings(project: &str, spot: serde_json::Value) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("storage".into());
    // Never into the real Downloads folder.
    let downloads = tempfile::tempdir().unwrap().keep();
    // The tests of the table are about the list, not about the columns.
    s.set_tool_state(project, "storage", json!({"spot": spot, "list": true}));
    s.download_folder = Some(downloads.display().to_string());
    s
}

/// The app in Cloud Storage with no bucket open.
fn buckets<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    Ui::start(settings(project, json!({})), None, fake, cx)
}

/// The app in a folder, without waiting for its files.
fn opening<'a>(bucket: &str, folder: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let spot = json!({"place": {"bucket": bucket, "folder": folder}});
    Ui::start(settings(PROD, spot), None, fake, cx)
}

/// The app in a folder, with its files on screen and the keyboard on them.
pub(crate) fn folder<'a>(bucket: &str, folder: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = opening(bucket, folder, FakeCloud::start(), cx);
    loaded(&mut ui);
    ui
}

fn loaded(ui: &mut Ui) {
    ui.until("the files", |w, _| {
        let foot = w.try_find("files-loaded");
        let foot = foot.and_then(|e| e.label().map(str::to_string)).unwrap_or_default();
        w.try_find("refreshing").is_none() && !foot.is_empty() && !foot.starts_with("Searching")
    });
}

/// The names on screen, from top to bottom.
fn names(ui: &mut Ui) -> Vec<String> {
    let rows = ui.labels_of(Role::Row);
    rows.into_iter().filter(|r| !r.is_empty()).collect()
}

fn chosen(ui: &mut Ui) -> Vec<String> {
    ui.with(|w, _| {
        // Rows of the list, or entries of the columns.
        let mut rows = w.find_all_by_role(Role::Row);
        rows.extend(w.find_all_by_role(Role::ListItem));
        let on = rows.iter().filter(|r| r.selected() == Some(true));
        on.filter_map(|r| r.label().map(str::to_string)).collect()
    })
}

fn foot(ui: &mut Ui) -> String {
    ui.find("files-loaded")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

fn at(ui: &mut Ui, address: &str) {
    ui.until(address, |w, _| {
        w.try_find("way").is_some_and(|e| e.label() == Some(address))
    });
    loaded(ui);
}

fn clipboard(ui: &mut Ui) -> String {
    ui.settle();
    ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

/// Types into the search box and waits for the answer.
fn search(ui: &mut Ui, text: &str) {
    ui.press("cmd-f");
    ui.input(text);
    ui.press("enter");
    loaded(ui);
}

pub(crate) fn select(ui: &mut Ui, name: &str) {
    ui.click_role(Role::Row, name);
}

// Buckets

/// The page with every bucket, once they are there.
fn bucket_page<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = buckets(PROD, FakeCloud::start(), cx);
    ui.until("the page", |w, _| w.try_find("bucket-count").is_some());
    ui.until_label("42 buckets");
    ui
}

/// The lines of the open switcher.
fn offered_buckets(ui: &mut Ui) -> Vec<String> {
    ui.labels_of(Role::ListBoxOption)
}

#[gpui_kit::test]
fn every_page_of_buckets_is_listed_and_one_is_found_by_typing(cx: &mut TestAppContext) {
    let mut ui = bucket_page(cx);
    let first = names(&mut ui);
    assert!(first.len() > 10 && first.is_sorted(), "{first:?}");
    // The keyboard is in the search already.
    ui.input("backups");
    ui.until("the one", |w, _| {
        w.find_all_by_role(Role::Row)
            .iter()
            .any(|r| r.label() == Some("northwind-backups-archive"))
    });
    ui.until_label("Archive");
    ui.until_label("europe-west1");
    // Most names have an "e". The shorter ones are the closer match, and come before "backups".
    ui.press("cmd-a");
    ui.input("e");
    ui.until("the best one on top", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        let rows: Vec<_> = rows.iter().filter_map(|r| r.label()).collect();
        rows.len() > 2 && rows[0] == "northwind-data-lake-raw"
    });
    ui.press("cmd-a");
    ui.input("media");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/");
    assert!(ui.find("bucket-count").is_none());
    // The keyboard is in the files.
    ui.press("down");
    assert_eq!(chosen(&mut ui), ["/"]);
}

#[gpui_kit::test]
fn the_buckets_are_sorted_by_every_column(cx: &mut TestAppContext) {
    let mut ui = bucket_page(cx);
    let start = names(&mut ui);
    ui.click("sort-Buckets-Bucket");
    ui.click("sort-Buckets-Bucket");
    let turned = names(&mut ui);
    assert!(turned.windows(2).all(|w| w[0] >= w[1]) && turned != start, "{turned:?}");
    ui.click("sort-Buckets-Bucket");
    assert_eq!(names(&mut ui), start, "a third click brings the first order back");
    // The class that is alone comes first, so the order is that of the class.
    ui.click("sort-Buckets-Class");
    assert_eq!(names(&mut ui)[0], "northwind-backups-archive");
    ui.click("sort-Buckets-Class");
    assert_ne!(names(&mut ui)[0], start[0], "and last the other way round");
    // Only a few rows are on screen, so what differs has to come to the top.
    for (column, top) in [("Location", "us-central1"), ("Made", "4 hours ago")] {
        ui.click(&format!("sort-Buckets-{column}"));
        ui.click(&format!("sort-Buckets-{column}"));
        ui.until_text(top);
        assert_ne!(names(&mut ui)[0], start[0], "{column}");
    }
    // Who can read it is looked up for all of them, also for those that are not on screen.
    ui.click("sort-Buckets-Access");
    ui.click("sort-Buckets-Access");
    ui.until("the public one at the top", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter()
            .find(|r| r.label().is_some_and(|l| !l.is_empty()))
            .and_then(|r| r.label())
            == Some(MEDIA)
    });
}

#[gpui_kit::test]
fn the_buckets_are_walked_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = bucket_page(cx);
    let all = names(&mut ui);
    ui.press("down");
    ui.press("down");
    assert_eq!(chosen(&mut ui), [all[1].clone()]);
    ui.press("up");
    assert_eq!(chosen(&mut ui), [all[0].clone()]);
    ui.input("logs");
    ui.settle();
    assert_eq!(
        chosen(&mut ui),
        [names(&mut ui)[0].clone()],
        "the best match is selected"
    );
    ui.press("escape");
    ui.until("all of them", |w, _| w.find_all_by_role(Role::Row).len() > 10);
}

#[gpui_kit::test]
fn the_way_leads_to_all_buckets_and_to_another_one(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    ui.until_label("42 buckets");
    ui.until_label("Bucket northwind-media-assets, public");
    // From anywhere in the tool: also from the settings.
    ui.press("alt-cmd-2");
    ui.press("cmd-o");
    let open = offered_buckets(&mut ui);
    assert!(
        open.iter()
            .any(|l| l.starts_with(MEDIA) && l.ends_with(", public, open now")),
        "{open:?}"
    );
    ui.input("invoices-eu");
    ui.until("the best match first", |w, _| {
        let all = w.find_all_by_role(Role::ListBoxOption);
        all.first()
            .and_then(|l| l.label())
            .is_some_and(|l| l.starts_with(INVOICES))
    });
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/");
    ui.click("switch-bucket");
    assert!(!offered_buckets(&mut ui).is_empty());
    ui.press("escape");
    assert!(offered_buckets(&mut ui).is_empty());
    assert!(ui.shows("Bucket northwind-invoices-eu"));
    assert!(ui.has_keyboard("switch-bucket"), "the keyboard is back");
    ui.click("path-buckets");
    ui.until("the page", |w, _| w.try_find("bucket-count").is_some());
    assert!(ui.find("path-bucket").is_none() && ui.find("way").is_none());
    // And back to where one was.
    ui.press("cmd-[");
    at(&mut ui, "gs://northwind-invoices-eu/");
    // Above the first folder of a bucket are the buckets.
    ui.press("cmd-up");
    ui.until("the page again", |w, _| w.try_find("bucket-count").is_some());
}

#[gpui_kit::test]
fn an_address_also_works_where_one_switches_buckets(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    ui.press("cmd-o");
    ui.input("gs://northwind-invoices-eu/2026/05/");
    ui.until("the way there", |w, _| {
        w.find_all_by_role(Role::ListBoxOption).len() == 1
    });
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/2026/05/");
}

#[gpui_kit::test]
fn an_empty_project_says_so(cx: &mut TestAppContext) {
    let mut ui = buckets(fakecloud::EMPTY, FakeCloud::start(), cx);
    ui.until_label("This project has no buckets");
    assert!(ui.find("console-buckets").is_some());
}

#[gpui_kit::test]
fn buckets_that_failed_are_never_shown_as_none(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/v1/b?", FaultKind::Forbidden).times(1));
    let mut ui = buckets(PROD, fake, cx);
    ui.until("the error", |w, _| w.try_find("buckets-error").is_some());
    assert!(!ui.shows("no buckets") && !ui.shows("No buckets"));
    ui.click("buckets-error-action");
    ui.until_label("42 buckets");
}

#[gpui_kit::test]
fn a_missing_permission_is_named_with_the_project(cx: &mut TestAppContext) {
    let mut ui = opening("northwind-hr-restricted", "", FakeCloud::start(), cx);
    ui.until("the refusal", |w, _| w.try_find("files-error").is_some());
    // The other buckets stay usable.
    ui.until_label("42 buckets");
}

#[gpui_kit::test]
fn everything_is_found_from_another_tool(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-k");
    ui.input("invoices-eu");
    ui.until_text("northwind-invoices-eu");
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/");
    // An address leads to its file.
    ui.press("cmd-1");
    ui.press("cmd-k");
    ui.input("gs://northwind-media-assets/photos/pier.jpg");
    ui.until_label("Go to gs://northwind-media-assets/photos/pier.jpg Address");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/photos/");
    assert_eq!(chosen(&mut ui), ["pier.jpg"]);
}

#[gpui_kit::test]
fn an_api_that_is_off_is_named(cx: &mut TestAppContext) {
    let mut ui = buckets("fresh-start-731", FakeCloud::start(), cx);
    ui.until("the error", |w, _| w.try_find("buckets-error").is_some());
    let said = ui.labels().join("\n");
    assert!(
        said.contains("The Cloud Storage API is switched off") && said.contains("Enable in the console"),
        "{said}"
    );
}

#[gpui_kit::test]
fn cmd_1_and_cmd_2_switch_tools_and_each_keeps_its_place(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    ui.press("cmd-1");
    ui.until("Spanner", |w, _| w.find("tool-spanner").selected() == Some(true));
    assert!(ui.find("way").is_none());
    ui.press("cmd-2");
    at(&mut ui, "gs://northwind-media-assets/docs/");
}

// Folders

#[gpui_kit::test]
fn a_bucket_shows_folders_first_and_files_with_their_facts(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    let all = names(&mut ui);
    assert_eq!(
        all,
        [
            "/",
            "audio/",
            "docs/",
            "icons/",
            "odd names/",
            "photos/",
            "video/",
            "404.html",
            "index.html",
            "robots.txt"
        ]
    );
    assert_eq!(foot(&mut ui), "7 folders and 3 files, all loaded");
    let cells = ui.labels_of(Role::Cell).join(" | ");
    assert!(cells.contains("text/html") && cells.contains("Standard"), "{cells}");
}

#[gpui_kit::test]
fn one_walks_through_folders_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "", cx);
    ui.press("down");
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/2026/");
    assert!(!names(&mut ui).is_empty());
    select(&mut ui, "05/");
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/2026/05/");
    ui.press("backspace");
    at(&mut ui, "gs://northwind-invoices-eu/2026/");
    assert_eq!(chosen(&mut ui), ["05/"], "the folder one came from");
    ui.press("cmd-up");
    at(&mut ui, "gs://northwind-invoices-eu/");
    assert_eq!(chosen(&mut ui), ["2026/"]);
    ui.press("cmd-[");
    at(&mut ui, "gs://northwind-invoices-eu/2026/");
    assert_eq!(chosen(&mut ui), ["05/"], "back keeps the selection");
    ui.press("cmd-]");
    at(&mut ui, "gs://northwind-invoices-eu/");
}

#[gpui_kit::test]
fn a_part_of_the_way_and_a_double_click_go_there(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/05/", cx);
    ui.click_label("2026");
    at(&mut ui, "gs://northwind-invoices-eu/2026/");
    assert_eq!(names(&mut ui)[2], "03/");
    ui.with(|w, cx| w.double_click(("row", 2usize), cx));
    at(&mut ui, "gs://northwind-invoices-eu/2026/03/");
}

#[gpui_kit::test]
fn further_pages_load_while_one_scrolls(cx: &mut TestAppContext) {
    let mut ui = folder(LOGS, "requests/", cx);
    assert_eq!(foot(&mut ui), "1,000 files so far, more below");
    ui.press("end");
    ui.until_text("2,000 files so far");
    ui.press("end");
    ui.until_text("3,000 files so far");
}

#[gpui_kit::test]
fn a_page_that_failed_keeps_the_rows_and_offers_to_try_again(cx: &mut TestAppContext) {
    let mut ui = folder(LOGS, "requests/", cx);
    ui.fake.fault(Fault::new(LIST, FaultKind::Forbidden).times(1));
    ui.press("end");
    ui.until_text("The next files could not be loaded");
    assert!(names(&mut ui).contains(&"request-000999.log".to_string()));
    ui.click("more-again");
    ui.until_text("2,000 files so far");
}

#[gpui_kit::test]
fn a_slow_answer_of_a_folder_that_was_left_is_dropped(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.fake.fault(Fault::new("prefix=photos", FaultKind::Slow(400)));
    select(&mut ui, "photos/");
    ui.press("enter");
    ui.press("cmd-up");
    at(&mut ui, "gs://northwind-media-assets/");
    std::thread::sleep(std::time::Duration::from_millis(500));
    ui.settle();
    assert!(names(&mut ui).contains(&"docs/".to_string()));
}

#[gpui_kit::test]
fn a_search_that_failed_is_not_still_searching(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.fake.fault(Fault::new(LIST, FaultKind::Forbidden).times(1));
    ui.press("cmd-f");
    ui.input("ph");
    ui.press("enter");
    ui.until_text("You don't have access");
    assert_eq!(foot(&mut ui), "Not searched: these are the files from before");
    assert!(ui.find("stop-loading").is_none(), "there is nothing to stop");
    assert!(names(&mut ui).contains(&"docs/".to_string()), "the rows stay");
    ui.click("files-stale-action");
    ui.until_text("1 folder");
    assert_eq!(names(&mut ui), ["photos/"]);
}

#[gpui_kit::test]
fn an_empty_folder_and_an_empty_search_say_different_things(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-new-and-empty", "", cx);
    ui.until_label("This folder is empty");
    search(&mut ui, "x");
    ui.until_label("Nothing found");
    ui.press("escape");
    ui.until_label("This folder is empty");
}

// Details and preview

/// Opens the details of a file.
pub(crate) fn looking<'a>(bucket: &str, name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let parent = name.rfind('/').map_or("", |i| &name[..=i]);
    let mut ui = folder(bucket, parent, cx);
    select(&mut ui, &name[parent.len()..]);
    ui.press("space");
    ui.until("the details", |w, _| w.try_find("details").is_some());
    ui
}

/// The text in the preview.
fn text(ui: &mut Ui) -> String {
    ui.until("the text", |w, _| {
        w.find_all_by_label("The text of the file")
            .iter()
            .any(|e| e.value().is_some_and(|v| !v.is_empty()))
    });
    ui.with(|w, _| {
        let all = w.find_all_by_label("The text of the file");
        all.iter().find_map(|e| e.value().map(str::to_string)).unwrap()
    })
}

fn label_of(ui: &mut Ui, id: &str) -> String {
    ui.find(id)
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

#[gpui_kit::test]
fn the_details_follow_the_selected_file(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "photos/pier.jpg", cx);
    ui.until_label("Picture, 800 × 500 pixels");
    assert_eq!(label_of(&mut ui, "details-title"), "pier.jpg");
    ui.press("down");
    ui.until_label("Picture, 400 × 250 pixels");
    assert_eq!(label_of(&mut ui, "details-title"), "pier.webp");
    // From the panel itself.
    ui.click("file-before");
    ui.until_label("Picture, 800 × 500 pixels");
    assert_eq!(chosen(&mut ui), ["pier.jpg"]);
    ui.press("space");
    assert!(ui.find("details").is_none());
    assert_eq!(chosen(&mut ui), ["pier.jpg"]);
    ui.press("enter");
    ui.until_label("Picture, 800 × 500 pixels");
}

#[gpui_kit::test]
fn every_fact_about_a_file_is_listed_and_copied(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "photos/harbour-dawn.png", cx);
    ui.click_label("Details");
    ui.until_label("Address: gs://northwind-media-assets/photos/harbour-dawn.png");
    ui.until_label("Caching: public, max-age=3600");
    let all = ui.labels_of(Role::ListItem);
    let size = all.iter().find(|l| l.starts_with("Size: ")).unwrap();
    assert!(size.contains("KB, ") && size.ends_with(" bytes"), "{size}");
    let changed = all.iter().find(|l| l.starts_with("Changed: ")).unwrap();
    assert!(
        changed.contains(", 2026-") && changed.ends_with("ago"),
        "exact as well: {changed}"
    );
    // The file's own metadata is at the end of the panel.
    let down = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-600.)));
    ui.with(|w, cx| w.scroll("facts", down, cx));
    ui.settle();
    ui.until_label("photographer: M. Okafor");
    ui.with(|w, cx| {
        w.scroll(
            "facts",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(600.))),
            cx,
        )
    });
    ui.settle();
    // With the keyboard alone.
    ui.click_label("Address: gs://northwind-media-assets/photos/harbour-dawn.png");
    ui.press("cmd-c");
    assert_eq!(
        clipboard(&mut ui),
        "gs://northwind-media-assets/photos/harbour-dawn.png"
    );
    ui.press("down");
    ui.press("down");
    ui.press("cmd-c");
    let bytes = clipboard(&mut ui);
    assert!(bytes.parse::<u64>().is_ok(), "the exact size: {bytes}");
    ui.press("escape");
    assert!(ui.find("details").is_none());
}

#[gpui_kit::test]
fn text_shows_its_start_and_loads_more(cx: &mut TestAppContext) {
    let mut ui = looking(LOGS, "nginx/access-today.log", cx);
    let first = text(&mut ui);
    assert!(first.starts_with("10.8."), "{}", &first[..60]);
    let note = label_of(&mut ui, "preview-note");
    assert!(note.starts_with("The first 256.0 KB of "), "{note}");
    assert!(first.len() <= 256 * 1024);
    ui.click("read-on");
    ui.until("more of it", |w, _| {
        w.find("preview-note")
            .label()
            .is_some_and(|l| l.starts_with("The first 1.0 MB of "))
    });
    assert!(text(&mut ui).len() > first.len());
}

#[gpui_kit::test]
fn photos_of_a_phone_are_shown(cx: &mut TestAppContext) {
    let mut ui = looking("northwind-data-lake-raw", "inspections/crane.heic", cx);
    ui.until_label("Picture, 480 × 640 pixels");
    select(&mut ui, "half-sent.heic");
    ui.until_text("This is not a picture that can be shown");
    select(&mut ui, "crane.avif");
    ui.until_label("Picture, 480 × 640 pixels");
}

#[gpui_kit::test]
fn code_is_shown_whatever_its_type_says(cx: &mut TestAppContext) {
    let mut ui = looking("northwind-data-lake-raw", "pipeline/load_bookings.py", cx);
    assert!(text(&mut ui).contains("def read(path: str) -> list[Booking]:"));
    for (name, words) in [
        ("main.go", "func main() {"),
        ("berths.ts", "export type Berth"),
        ("deploy.sh", "set -eu"),
    ] {
        select(&mut ui, name);
        ui.until(name, |w, _| {
            w.find_all_by_label("The text of the file")
                .iter()
                .any(|e| e.value().is_some_and(|v| v.contains(words)))
        });
    }
}

#[gpui_kit::test]
fn json_is_indented_and_can_be_seen_as_it_is(cx: &mut TestAppContext) {
    let mut ui = looking(INVOICES, "2026/export.json", cx);
    let nice = text(&mut ui);
    assert!(nice.contains("\n  \"count\": 9007199254740993,\n"), "{nice}");
    ui.click_label("As it is");
    let plain = text(&mut ui);
    assert!(!plain.contains('\n') && plain.contains("9007199254740993"), "{plain}");
    select(&mut ui, "broken.json");
    ui.until_text("This is not valid JSON");
    assert_eq!(text(&mut ui), "{\"half\": [1, 2,");
}

#[gpui_kit::test]
fn csv_is_a_table_and_can_be_seen_as_it_is(cx: &mut TestAppContext) {
    let mut ui = looking(INVOICES, "2026/summary.csv", cx);
    ui.until_text("400 rows");
    ui.until_label("Harbour 0, dock 0");
    ui.click_label("As it is");
    assert!(text(&mut ui).starts_with("invoice,customer,total,status\n12000,"));
}

#[gpui_kit::test]
fn pdf_files_are_shown_page_by_page(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "docs/berth-prices.pdf", cx);
    ui.until_label("Page 1 of 3");
    ui.click("page-after");
    ui.until_label("Page 2 of 3");
    // The arrow keys turn the pages in the whole window.
    ui.press("cmd-y");
    ui.press("right");
    ui.until_label("Page 3 of 3");
    ui.press("right");
    ui.press("left");
    ui.until_label("Page 2 of 3");
    ui.press("escape");
    select(&mut ui, "damaged.pdf");
    ui.until_text("This is not a PDF that can be read");
}

/// Plays without a sound: time passes only when it is moved.
#[cfg(target_os = "macos")]
mod still {
    use gcloud_ui::tools::storage::preview::player::{Frame, Playing, Ready};
    use std::cell::Cell;

    pub struct Still(pub Cell<f64>, pub Cell<bool>);

    impl Playing for Still {
        fn ready(&self) -> Ready {
            Ready::Yes
        }
        fn length(&self) -> f64 {
            90.
        }
        fn position(&self) -> f64 {
            self.0.get()
        }
        fn is_playing(&self) -> bool {
            self.1.get()
        }
        fn play(&self) {
            self.1.set(true)
        }
        fn pause(&self) {
            self.1.set(false)
        }
        fn go_to(&self, position: f64) {
            self.0.set(position)
        }
        fn frame(&self) -> Option<Frame> {
            None
        }
    }
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn sound_and_film_play_with_a_position(cx: &mut TestAppContext) {
    use gcloud_ui::tools::storage::preview::player::Player;
    let mut ui = folder(MEDIA, "video/", cx);
    ui.cx.update(|cx| {
        cx.set_global(Player(|path| {
            assert!(std::fs::metadata(path).unwrap().len() > 0);
            Some(Box::new(still::Still(0.0.into(), false.into())))
        }))
    });
    select(&mut ui, "harbour.mp4");
    ui.press("space");
    ui.until_label("0:00 of 1:30");
    ui.click("play");
    ui.until_label("Pause");
    ui.press("cmd-y");
    ui.press("right");
    ui.press("right");
    ui.until_label("0:10 of 1:30");
    ui.press("left");
    ui.until_label("0:05 of 1:30");
    ui.press("space");
    ui.until_label("Play");
}

#[gpui_kit::test]
fn a_file_without_a_preview_says_what_it_is(cx: &mut TestAppContext) {
    let mut ui = looking("northwind-data-lake-raw", "models/huge-checkpoint.bin", cx);
    ui.until_text("No preview for this kind of file");
    assert!(ui.find("preview-download").is_some() && ui.find("preview-open").is_some());
    select(&mut ui, "poster-too-large.png");
    ui.until_text("Too large for a preview");
    ui.until_text("up to 30.0 MB");
    let read = ui
        .fake
        .requests()
        .into_iter()
        .filter(|r| r.contains("alt=media"))
        .count();
    assert_eq!(read, 0, "nothing of them was loaded");
}

#[gpui_kit::test]
fn bytes_that_are_no_text_or_no_picture_are_told(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "photos/no-type", cx);
    ui.until_text("No preview for this kind of file");
    select(&mut ui, "broken.png");
    ui.until_text("This is not a picture that can be shown");
    // The type says nothing, the name does.
    select(&mut ui, "scan-0001.JPG");
    ui.until_label("Picture, 300 × 420 pixels");
}

#[gpui_kit::test]
fn a_preview_fills_the_window_until_escape(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "photos/pier.jpg", cx);
    ui.until_label("Picture, 800 × 500 pixels");
    let before = ui.find("picture").unwrap().bounds().size.width;
    ui.press("cmd-y");
    assert!(ui.find("files-loaded").is_none() && ui.find("bucket-count").is_none());
    assert!(ui.find("picture").unwrap().bounds().size.width > before * 2.);
    ui.press("alt-down");
    ui.until_label("Picture, 400 × 250 pixels");
    ui.press("escape");
    assert!(ui.find("files-loaded").is_some());
    assert_eq!(chosen(&mut ui), ["pier.webp"]);
}

#[gpui_kit::test]
fn only_the_last_file_is_shown_when_one_goes_through_them_quickly(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "photos/buoy.gif", cx);
    ui.until_label("Picture, 160 × 160 pixels");
    ui.fake.fault(Fault::new("pier.jpg", FaultKind::Slow(600)));
    select(&mut ui, "pier.jpg");
    select(&mut ui, "pier.webp");
    ui.until_label("Picture, 400 × 250 pixels");
    std::thread::sleep(std::time::Duration::from_millis(700));
    ui.settle();
    assert_eq!(label_of(&mut ui, "picture"), "Picture, 400 × 250 pixels");
}

#[gpui_kit::test]
fn a_preview_that_failed_can_be_tried_again(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.fake.fault(Fault::new("alt=media", FaultKind::Forbidden).times(1));
    select(&mut ui, "pier.jpg");
    ui.press("space");
    ui.until("the error", |w, _| w.try_find("preview-error").is_some());
    ui.click_label("Try again");
    ui.until_label("Picture, 800 × 500 pixels");
}

// Searching

#[gpui_kit::test]
fn a_search_finds_names_that_start_with_the_text(cx: &mut TestAppContext) {
    let mut ui = folder(LOGS, "requests/", cx);
    search(&mut ui, "request-0123");
    assert_eq!(foot(&mut ui), "Found 100 files, all loaded");
    assert_eq!(names(&mut ui)[0], "request-012300.log");
    ui.press("escape");
    ui.until_text("files so far");
}

#[gpui_kit::test]
fn typing_searches_when_it_pauses_and_keeps_the_rows_until_then(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.fake.fault(Fault::new("prefix=in", FaultKind::Slow(1500)));
    ui.press("cmd-f");
    ui.input("in");
    ui.until_text("Searching");
    assert!(names(&mut ui).contains(&"robots.txt".to_string()), "no blank screen");
    ui.until("the answer", |w, _| {
        w.try_find("files-loaded")
            .is_some_and(|e| e.label() == Some("Found 1 file, all loaded"))
    });
    assert_eq!(names(&mut ui), ["index.html"]);
}

#[gpui_kit::test]
fn a_search_below_the_folder_finds_text_anywhere_and_shows_the_path(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.press("cmd-shift-f");
    ui.input("pier");
    ui.press("enter");
    loaded(&mut ui);
    ui.until_text("Found 2 files");
    assert!(
        names(&mut ui).iter().all(|n| n.starts_with("photos/")),
        "{:?}",
        names(&mut ui)
    );
}

#[gpui_kit::test]
fn a_running_search_is_stopped_with_escape(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.fake.fault(Fault::new("matchGlob", FaultKind::Slow(3000)));
    ui.press("cmd-shift-f");
    ui.input("pier");
    ui.press("enter");
    ui.until_text("Searching");
    ui.press("escape");
    ui.until_label("Loading was cancelled");
    ui.press("escape");
    at(&mut ui, "gs://northwind-media-assets/");
    assert!(names(&mut ui).contains(&"docs/".to_string()));
}

#[gpui_kit::test]
fn an_address_also_works_where_one_looks_for_a_bucket(cx: &mut TestAppContext) {
    let mut ui = buckets(PROD, FakeCloud::start(), cx);
    ui.until_label("42 buckets");
    ui.press("cmd-o");
    ui.input("gs://northwind-media-assets/photos/pier.jpg");
    ui.until_text("Press Enter to go there");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/photos/");
    assert_eq!(chosen(&mut ui), ["pier.jpg"]);
}

#[gpui_kit::test]
fn a_pasted_address_goes_there_and_selects_the_file(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    search(&mut ui, "gs://northwind-invoices-eu/2026/05/");
    at(&mut ui, "gs://northwind-invoices-eu/2026/05/");
    search(
        &mut ui,
        "https://storage.googleapis.com/northwind-media-assets/photos/pier.jpg",
    );
    at(&mut ui, "gs://northwind-media-assets/photos/");
    assert_eq!(chosen(&mut ui), ["pier.jpg"]);
    // Far below the first page.
    search(&mut ui, "gs://northwind-web-logs/requests/request-077777.log");
    ui.until_text("Found 1 file");
    assert_eq!(chosen(&mut ui), ["request-077777.log"]);
}

// Sorting, copying and choosing

#[gpui_kit::test]
fn a_sort_by_size_reads_every_name_first(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-data-lake-raw", "", cx);
    search(&mut ui, "gs://northwind-data-lake-raw/models/");
    at(&mut ui, "gs://northwind-data-lake-raw/models/");
    ui.click("sort-Size");
    ui.click("sort-Size");
    let sizes = |ui: &mut Ui| -> Vec<String> {
        let cells = ui.labels_of(Role::Cell);
        cells.into_iter().filter(|c| c.contains("bytes")).collect()
    };
    let big = sizes(&mut ui);
    let number = |s: &String| -> u64 {
        let n = s.split(", ").nth(1).unwrap_or_default();
        n.chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap()
    };
    let numbers: Vec<u64> = big.iter().map(number).collect();
    assert!(numbers.len() == 3, "{big:?}");
    assert!(numbers.windows(2).all(|w| w[0] >= w[1]), "{big:?}");
}

#[gpui_kit::test]
fn folders_stay_above_files_in_every_order(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    for sort in ["sort-Name", "sort-Name", "sort-Size", "sort-Size", "sort-Changed"] {
        ui.click(sort);
        loaded(&mut ui);
        let all = names(&mut ui);
        let first_file = all.iter().position(|n| !n.ends_with('/')).unwrap();
        assert_eq!(first_file, 7, "{sort}: {all:?}");
        assert_eq!(all.len(), 10);
    }
}

#[gpui_kit::test]
fn sorting_a_huge_folder_says_how_far_it_is_and_can_be_stopped(cx: &mut TestAppContext) {
    let mut ui = folder(LOGS, "requests/", cx);
    ui.fake.fault(Fault::new("pageToken", FaultKind::Slow(60)));
    ui.click("sort-Size");
    ui.until_text("Loading every name to sort them");
    ui.press("escape");
    ui.until_text("files so far, more below");
    assert_eq!(
        names(&mut ui)[0],
        "request-000000.log",
        "back to the order of the names"
    );
}

#[gpui_kit::test]
fn a_hundred_thousand_files_are_sorted_and_stay_quick(cx: &mut TestAppContext) {
    support::alone();
    let mut ui = folder(LOGS, "requests/", cx);
    ui.click("sort-Size");
    ui.until_text("100,000 files, all loaded");
    // The middle one counts, so that other work on this computer does not decide.
    let mut turns = vec![];
    for _ in 0..5 {
        let started = std::time::Instant::now();
        ui.click("sort-Size");
        ui.press("end");
        ui.press("home");
        turns.push(started.elapsed().as_millis());
    }
    turns.sort();
    assert!(turns[2] < 1500, "{turns:?} ms");
}

#[gpui_kit::test]
fn several_rows_are_chosen_counted_and_copied(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/05/", cx);
    ui.press("down");
    ui.press("shift-down");
    ui.press("shift-down");
    let said = ui.find("selected").and_then(|e| e.label().map(str::to_string)).unwrap();
    assert!(said.starts_with("3 files, ") && said.ends_with(" selected"), "{said}");
    ui.press("cmd-c");
    let text = ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap();
    // A line with the names of the columns, then the rows, for a spreadsheet.
    assert_eq!(text.lines().count(), 4, "{text}");
    assert!(text.starts_with("Name,Size,"), "{text}");
    assert!(text.lines().nth(1).unwrap().starts_with("2026/05/"), "{text}");
    ui.press("cmd-shift-c");
    let text = ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap();
    assert!(
        text.lines()
            .all(|l| l.starts_with("gs://northwind-invoices-eu/2026/05/")),
        "{text}"
    );
    ui.press("cmd-a");
    ui.until_text("24 files, ");
}

#[gpui_kit::test]
fn odd_names_are_listed_and_opened(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "odd names/", cx);
    let all = names(&mut ui);
    // The empty file that stands for the folder itself is not a row.
    assert!(!all.iter().any(|n| n == "odd names/"), "{all:?}");
    assert!(all.len() >= 6, "{all:?}");
    search(&mut ui, "gs://northwind-media-assets//");
    at(&mut ui, "gs://northwind-media-assets//");
    assert_eq!(names(&mut ui).len(), 1);
}

// Refreshing

#[gpui_kit::test]
fn a_refresh_keeps_the_rows_and_the_selection(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    select(&mut ui, "robots.txt");
    ui.fake.put(MEDIA, "about.html", "text/html", "new");
    ui.fake.fault(Fault::new(LIST, FaultKind::Slow(200)).times(1));
    ui.press("cmd-r");
    assert!(names(&mut ui).contains(&"docs/".to_string()));
    ui.until_label("about.html");
    assert_eq!(chosen(&mut ui), ["robots.txt"]);
}

#[gpui_kit::test]
fn a_refresh_that_failed_keeps_the_rows_and_says_so(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.fake.fault(Fault::new(LIST, FaultKind::Forbidden).times(1));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("files-stale").is_some());
    assert!(names(&mut ui).contains(&"docs/".to_string()));
    ui.click("files-stale-action");
    ui.until("the bar to go", |w, _| w.try_find("files-stale").is_none());
}

#[gpui_kit::test]
fn loading_can_be_cancelled(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(LIST, FaultKind::Slow(4000)).times(1));
    let mut ui = opening(MEDIA, "", fake, cx);
    ui.until_label("Loading files");
    ui.press("escape");
    ui.until_label("Loading was cancelled");
    ui.click("load-again");
    loaded(&mut ui);
    assert!(names(&mut ui).contains(&"docs/".to_string()));
}

#[gpui_kit::test]
fn the_place_is_kept_over_tools_projects_and_starts(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    select(&mut ui, "photos/");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/photos/");
    select(&mut ui, "pier.jpg");
    ui.press("cmd-1");
    ui.until_gone("pier.jpg");
    ui.press("cmd-2");
    ui.until_label("pier.jpg");
    assert_eq!(chosen(&mut ui), ["pier.jpg"]);
    let kept = ui.settings().tool_state(PROD, "storage").cloned().unwrap();
    assert_eq!(kept["spot"]["place"]["folder"], "photos/");
    assert_eq!(kept["spot"]["selected"][0], "photos/pier.jpg");
    for project in [STAGING, PROD] {
        ui.press("cmd-p");
        ui.input(project);
        ui.press("enter");
        assert_eq!(ui.project().as_deref(), Some(project));
    }
    ui.until_label("pier.jpg");
    assert_eq!(chosen(&mut ui), ["pier.jpg"]);
}

#[gpui_kit::test]
fn a_restart_opens_the_same_place(cx: &mut TestAppContext) {
    let spot = json!({"place": {"bucket": MEDIA, "folder": "photos/"}, "selected": ["photos/pier.jpg"]});
    let mut ui = Ui::start(settings(PROD, spot), None, FakeCloud::start(), cx);
    at(&mut ui, "gs://northwind-media-assets/photos/");
    assert_eq!(chosen(&mut ui), ["pier.jpg"]);
}

#[gpui_kit::test]
fn a_bucket_that_charges_the_reader_works_and_says_who_pays(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-partner-exchange", "", cx);
    assert_eq!(names(&mut ui), ["inbox/", "outbox/"]);
    ui.until_label("northwind-prod-4481 pays for requests");
}

// Transfers

/// The folder of this test that downloads go to.
fn downloads(ui: &mut Ui) -> std::path::PathBuf {
    let s = ui.settings();
    s.download_folder.unwrap().into()
}

fn on_disk(dir: &std::path::Path) -> Vec<String> {
    let mut out = vec![];
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            match e.path().is_dir() {
                true => todo.push(e.path()),
                false => out.push(e.path().strip_prefix(dir).unwrap().display().to_string()),
            }
        }
    }
    out.sort();
    out
}

/// Cmd and a click: one more row.
fn add(ui: &mut Ui, name: &str) {
    use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput};
    ui.with(|w, cx| {
        let rows = w.find_all_by_role(Role::Row);
        let row = rows.iter().find(|r| r.visible() && r.label() == Some(name)).unwrap();
        let (button, modifiers, click_count) = (MouseButton::Left, Modifiers::command(), 1);
        let position = row.bounds().center();
        let down = MouseDownEvent {
            button,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        };
        w.dispatch_event(PlatformInput::MouseDown(down), cx);
        let up = MouseUpEvent {
            button,
            position,
            modifiers,
            click_count,
        };
        w.dispatch_event(PlatformInput::MouseUp(up), cx);
        // The key is let go as well.
        let none = gpui_kit::ModifiersChangedEvent {
            modifiers: Modifiers::default(),
            capslock: Default::default(),
        };
        w.dispatch_event(PlatformInput::ModifiersChanged(none), cx);
    });
}

/// Without the question, which has its own tests.
fn edit(ui: &mut Ui) {
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, true));
    ui.settle();
}

/// A new folder with these files.
fn made(files: &[(&str, &[u8])]) -> std::path::PathBuf {
    let dir = tempfile::tempdir().unwrap().keep();
    for (name, content) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

/// Chooses these files for an upload and answers the question about them.
fn upload(ui: &mut Ui, paths: Vec<std::path::PathBuf>) {
    ui.press("cmd-u");
    ui.cx.simulate_path_prompt_response(|_| Some(paths));
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    ui.click("confirm-ok");
    // The question takes a moment to go away.
    ui.cx.executor().advance_clock(std::time::Duration::from_millis(300));
}

#[gpui_kit::test]
fn a_file_is_downloaded_whole_and_can_be_shown(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    select(&mut ui, "pier.jpg");
    ui.press("cmd-d");
    ui.until_text("Downloaded pier.jpg to");
    let dir = downloads(&mut ui);
    assert_eq!(on_disk(&dir), ["pier.jpg"]);
    let there = ui.fake.content(MEDIA, "photos/pier.jpg").unwrap();
    assert_eq!(std::fs::read(dir.join("pier.jpg")).unwrap(), there);
    ui.until_label("Show in Finder");
    ui.click("clear-1");
    assert!(ui.find("transfers").is_none(), "nothing is left on screen");
}

#[gpui_kit::test]
fn folders_and_files_are_downloaded_together_into_a_chosen_folder(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    select(&mut ui, "docs/");
    add(&mut ui, "index.html");
    ui.until_text("1 folder and 1 file, ");
    ui.press("cmd-shift-d");
    let dir = tempfile::tempdir().unwrap().keep();
    let to = dir.clone();
    ui.cx.simulate_path_prompt_response(|o| {
        assert!(o.directories && !o.files);
        Some(vec![to])
    });
    ui.until_text("Downloaded 1 folder and 1 file to");
    assert_eq!(
        on_disk(&dir),
        ["docs/berth-prices.pdf", "docs/damaged.pdf", "index.html"]
    );
    assert_eq!(downloads(&mut ui), dir, "the next one goes there too");
}

#[gpui_kit::test]
fn odd_names_are_downloaded_inside_the_folder(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    select(&mut ui, "odd names/");
    ui.press("cmd-d");
    ui.until_text("Downloaded odd names");
    let dir = downloads(&mut ui);
    let all = ui.fake.names(MEDIA, "odd names/");
    assert!(all.len() > 5);
    assert_eq!(on_disk(&dir).len(), all.iter().filter(|n| !n.ends_with('/')).count());
}

#[gpui_kit::test]
fn a_file_on_the_mac_is_not_replaced_without_asking(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    let dir = downloads(&mut ui);
    std::fs::write(dir.join("pier.jpg"), "mine").unwrap();
    select(&mut ui, "pier.jpg");
    ui.press("cmd-d");
    ui.until_text("1 name exists already, and was left alone");
    assert_eq!(std::fs::read(dir.join("pier.jpg")).unwrap(), b"mine");
    ui.click_label("Keep both");
    ui.until_text("Downloaded pier.jpg to ");
    assert_eq!(on_disk(&dir), ["pier 2.jpg", "pier.jpg"]);
    assert_eq!(std::fs::read(dir.join("pier.jpg")).unwrap(), b"mine");
    ui.press("cmd-d");
    ui.click_label("Replace");
    // A file on the Mac has no old versions to go back to.
    ui.until_text("Replace pier.jpg on this Mac?");
    ui.until_text("The file on this Mac goes for good.");
    assert_eq!(std::fs::read(dir.join("pier.jpg")).unwrap(), b"mine");
    ui.click("confirm-ok");
    ui.until_gone("exists already");
    ui.until_text("Downloaded pier.jpg to ");
    assert_ne!(std::fs::read(dir.join("pier.jpg")).unwrap(), b"mine");
}

#[gpui_kit::test]
fn a_local_file_that_changes_during_the_question_is_kept(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    let dir = downloads(&mut ui);
    std::fs::write(dir.join("pier.jpg"), "mine").unwrap();
    select(&mut ui, "pier.jpg");
    ui.press("cmd-d");
    ui.click_label("Replace");
    ui.until_text("Replace pier.jpg on this Mac?");
    std::fs::write(dir.join("pier.jpg"), "written meanwhile").unwrap();
    ui.click("confirm-ok");
    ui.until_text("1 file there changed meanwhile, and was left alone");
    assert_eq!(std::fs::read(dir.join("pier.jpg")).unwrap(), b"written meanwhile");
    // Asked anew, it goes.
    ui.until_gone("Replace pier.jpg on this Mac?");
    ui.click_label("Replace");
    ui.until_text("Replace pier.jpg on this Mac?");
    ui.click("confirm-ok");
    ui.until_text("Downloaded pier.jpg to ");
    assert_ne!(std::fs::read(dir.join("pier.jpg")).unwrap(), b"written meanwhile");
}

#[gpui_kit::test]
fn a_local_folder_is_never_offered_for_replacing(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    let dir = downloads(&mut ui);
    std::fs::create_dir(dir.join("pier.jpg")).unwrap();
    select(&mut ui, "pier.jpg");
    ui.press("cmd-d");
    ui.until_text("A folder on this Mac has this name.");
    assert!(!ui.labels().iter().any(|l| l == "Button Replace"));
    ui.click_label("Keep both");
    ui.until_text("Downloaded pier.jpg to ");
    assert_eq!(on_disk(&dir), ["pier 2.jpg"]);
    assert!(dir.join("pier.jpg").is_dir());
}

#[gpui_kit::test]
fn up_and_down_go_through_the_files_behind_the_whole_window(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "photos/buoy.gif", cx);
    ui.press("cmd-y");
    ui.until_text("buoy.gif");
    ui.settle();
    ui.press("down");
    ui.until_gone("buoy.gif");
    ui.press("up");
    ui.until_text("buoy.gif");
}

#[gpui_kit::test]
fn the_name_of_the_bucket_leads_to_its_top_folder(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.click("path-bucket");
    at(&mut ui, "gs://northwind-invoices-eu/");
    // Its list switches, and leaves the keyboard on the button.
    ui.click("switch-bucket");
    ui.input("media-assets");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/");
    assert!(ui.has_keyboard("switch-bucket"));
}

#[gpui_kit::test]
fn a_public_bucket_keeps_its_name_with_large_text(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.cx
        .simulate_window_resize(ui.window, gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.)));
    ui.cx
        .update(|cx| gcloud_ui::shell::questions::mark_as_production(PROD, cx));
    edit(&mut ui);
    for zoom in 0..6 {
        ui.settle();
        let name = ui.find("path-bucket").expect("the bucket").bounds();
        let last = ui.find("switch-bucket").expect("its list").bounds().right() - name.left();
        let mark = ui.find("editing").expect("the switch").bounds();
        let more = ui.find("more").expect("the menu").bounds();
        let rem = ui.with(|w, _| w.rem_size());
        // An icon, the mark and the arrow alone are 8.
        assert!(last / rem > 10., "zoom {zoom}: only {}", last / rem);
        assert!(
            mark.right() <= more.left() && f32::from(more.right()) <= 1000.,
            "zoom {zoom}"
        );
        ui.press("cmd-=");
    }
}

#[gpui_kit::test]
fn a_download_can_be_stopped_and_leaves_nothing(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-data-lake-raw", "models/", cx);
    ui.fake.fault(Fault::new("alt=media", FaultKind::Drip(60)));
    select(&mut ui, "berth-forecast.bin");
    ui.press("cmd-d");
    // How far it is, in units.
    ui.until("progress", |w, _| {
        let all = w.elements();
        all.iter().any(|e| {
            e.label()
                .is_some_and(|l| l.starts_with("Downloading berth") && l.contains(" of 24.0 MB"))
        })
    });
    ui.click_label("Cancel");
    ui.until_text("Stopped");
    let dir = downloads(&mut ui);
    ui.until("the half file to go", |_, _| on_disk(&dir).is_empty());
}

#[gpui_kit::test]
fn a_download_goes_on_where_it_was_cut_off(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-data-lake-raw", "models/", cx);
    ui.fake.fault(Fault::new("alt=media", FaultKind::Cut).times(2));
    select(&mut ui, "berth-forecast.bin");
    ui.press("cmd-d");
    ui.until_text("Downloaded berth-forecast.bin");
    let dir = downloads(&mut ui);
    assert_eq!(
        std::fs::metadata(dir.join("berth-forecast.bin")).unwrap().len(),
        24 * 1024 * 1024
    );
}

#[gpui_kit::test]
fn what_failed_is_named_and_tried_again(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.fake
        .fault(Fault::new("berth-prices.pdf?alt=media", FaultKind::Forbidden).times(1));
    select(&mut ui, "docs/");
    ui.press("cmd-d");
    ui.until_text("Downloaded 1 file, 16 B. 1 failed");
    ui.until_text("docs/berth-prices.pdf: ");
    ui.click_label("Try again");
    ui.until_text("Downloaded docs to ");
    ui.until_gone("failed");
    assert_eq!(on_disk(&downloads(&mut ui)).len(), 2);
}

#[gpui_kit::test]
fn a_file_is_opened_with_another_app(cx: &mut TestAppContext) {
    let mut ui = looking("northwind-data-lake-raw", "models/berth-forecast.bin", cx);
    ui.click("preview-open");
    ui.until_gone("Opening berth-forecast.bin");
    let opened = ui.cx.opened_path().expect("it was opened");
    assert!(opened.ends_with("berth-forecast.bin"));
    assert_eq!(std::fs::metadata(&opened).unwrap().len(), 24 * 1024 * 1024);
    assert!(on_disk(&downloads(&mut ui)).is_empty(), "not among the downloads");
}

#[gpui_kit::test]
fn uploading_needs_editing_and_says_what_goes_where(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.press("cmd-u");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    assert!(!ui.cx.did_prompt_for_paths());
    let dir = made(&[
        ("new/a.txt", b"one"),
        ("new/deep/b.json", b"{}"),
        ("solo.csv", b"a,b\n"),
    ]);
    // Then it goes on with the upload that was asked for.
    ui.click_label("Switch editing on");
    ui.until_gone("Switch editing on for");
    assert!(ui.cx.did_prompt_for_paths());
    let paths = vec![dir.join("new"), dir.join("solo.csv")];
    ui.cx.simulate_path_prompt_response(|_| Some(paths));
    ui.until_label("To gs://northwind-media-assets/photos/");
    ui.until_label("Size 9 B");
    ui.until_label("new/a.txt 3 B, new/deep/b.json 2 B, solo.csv 4 B");
    assert!(ui.shows("Upload 3 files?"));
    assert!(ui.fake.content(MEDIA, "photos/solo.csv").is_none(), "nothing went yet");
    ui.click("confirm-ok");
    ui.until_text("Uploaded 3 files to gs://");
    // The list shows them by itself.
    ui.until("the new rows", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        let has = |n| rows.iter().any(|r| r.label() == Some(n));
        has("new/") && has("solo.csv")
    });
    assert_eq!(ui.fake.content(MEDIA, "photos/new/deep/b.json").unwrap(), b"{}");
    assert_eq!(
        ui.fake.about(MEDIA, "photos/new/deep/b.json").unwrap()["contentType"],
        "application/json"
    );
    assert_eq!(
        ui.fake.about(MEDIA, "photos/solo.csv").unwrap()["contentType"],
        "text/csv"
    );
}

#[gpui_kit::test]
fn an_upload_never_replaces_a_file_silently(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    edit(&mut ui);
    let before = ui.fake.content(MEDIA, "photos/pier.jpg").unwrap();
    let dir = made(&[("pier.jpg", b"mine"), ("quay.txt", b"new")]);
    upload(&mut ui, vec![dir.join("pier.jpg"), dir.join("quay.txt")]);
    ui.until_text("Uploaded 1 file, 3 B. 1 name exists already");
    ui.until_label("gs://northwind-media-assets/photos/pier.jpg: exists already");
    assert_eq!(ui.fake.content(MEDIA, "photos/pier.jpg").unwrap(), before);
    ui.click_label("Skip");
    ui.until_gone("exists already");
    upload(&mut ui, vec![dir.join("pier.jpg")]);
    ui.click_label("Replace");
    ui.until_text("Replace pier.jpg?");
    ui.click("confirm-ok");
    ui.until_text("Uploaded pier.jpg");
    assert_eq!(ui.fake.content(MEDIA, "photos/pier.jpg").unwrap(), b"mine");
}

#[gpui_kit::test]
fn cmd_a_takes_the_rows_on_screen_and_none_that_come_later(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    ui.press("cmd-a");
    assert_eq!(chosen(&mut ui), ["berth-prices.pdf", "damaged.pdf"]);
    ui.until_text("2 files, 5.5 KB selected");
    ui.fake.put(MEDIA, "docs/arrived later.txt", "text/plain", "new");
    ui.press("cmd-r");
    ui.until("the new file", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter().any(|r| r.label() == Some("arrived later.txt"))
    });
    assert_eq!(chosen(&mut ui), ["berth-prices.pdf", "damaged.pdf"]);
}

#[gpui_kit::test]
fn files_dropped_on_the_folder_are_uploaded_after_the_question(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "icons/", cx);
    edit(&mut ui);
    let dir = made(&[("star.svg", b"<svg/>")]);
    let at = ui.find("drop-here").unwrap().bounds().center();
    ui.with(|w, cx| {
        let paths = gpui_kit::ExternalPaths([dir.join("star.svg")].into_iter().collect());
        for e in [
            gpui_kit::FileDropEvent::Entered { position: at, paths },
            gpui_kit::FileDropEvent::Submit { position: at },
        ] {
            w.dispatch_event(gpui_kit::PlatformInput::FileDrop(e), cx);
        }
    });
    ui.until_text("Upload star.svg?");
    ui.until_label("Size 6 B");
    assert!(ui.fake.content(MEDIA, "icons/star.svg").is_none());
    ui.click("confirm-ok");
    ui.until_text("Uploaded star.svg");
    assert!(ui.fake.content(MEDIA, "icons/star.svg").is_some());
}

#[gpui_kit::test]
fn transfers_go_on_behind_other_tools_and_quitting_asks(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-data-lake-raw", "models/", cx);
    ui.fake.fault(Fault::new("alt=media", FaultKind::Drip(40)));
    select(&mut ui, "berth-forecast.bin");
    ui.press("cmd-d");
    ui.until_text("of 24.0 MB");
    ui.press("cmd-1");
    // Another tool: the status bar tells, and leads back.
    ui.until_text("Go to: Downloading berth-forecast.bin to ");
    ui.press("cmd-q");
    ui.until_text("Stop and quit?");
    ui.until_label("What is done already stays done. The rest is left as it is.");
    ui.press("escape");
    ui.until_gone("Stop and quit?");
    // It is still going, and leads back to where it came from.
    let label = ui.with(|w, _| {
        let all = w.elements();
        let found = all.iter().filter_map(|e| e.label()).find(|l| l.starts_with("Go to: "));
        found.unwrap().to_string()
    });
    ui.click_label(&label);
    at(&mut ui, "gs://northwind-data-lake-raw/models/");
    assert!(!ui.shows("Go to: "), "the strip shows it here");
    ui.press("cmd-1");
    ui.fake.clear_faults();
    ui.until("a message about the end", |w, _| {
        let all = w.find_all_by_role(Role::Alert);
        all.iter().any(|e| {
            e.label()
                .is_some_and(|l| l.starts_with("Downloaded berth-forecast.bin"))
        })
    });
}

// Copy, move, rename, delete and storage class

fn ready(ui: &mut Ui, what: &str) {
    ui.until(what, |w, _| {
        w.try_find("ask-ok").is_some_and(|e| e.disabled() != Some(true))
    });
}

fn submit(ui: &mut Ui) {
    ui.click("ask-ok");
    ui.until("dialog closed", |w, _| w.try_find("ask-ok").is_none());
}

#[gpui_kit::test]
fn files_and_folders_are_copied_and_the_same_place_is_refused(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    select(&mut ui, "berth-prices.pdf");
    ui.press("alt-cmd-c");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    ui.click_label("Switch editing on");
    ui.until("the copy question", |w, _| w.try_find("ask-ok").is_some());
    // Default is the current folder, which is the same place for a single file.
    ui.until_text("same place");
    assert_eq!(ui.find("ask-ok").and_then(|e| e.disabled()), Some(true));

    // Give it a new name in the same folder.
    ui.press("cmd-a");
    ui.input("gs://northwind-media-assets/docs/berth-copy.pdf");
    ready(&mut ui, "ready to copy");
    submit(&mut ui);
    ui.until_text("Copied berth-prices.pdf");
    let before = ui.fake.content(MEDIA, "docs/berth-prices.pdf").unwrap();
    assert_eq!(ui.fake.content(MEDIA, "docs/berth-copy.pdf").unwrap(), before);

    // A folder cannot be copied into itself, only elsewhere.
    ui.press("cmd-up");
    at(&mut ui, "gs://northwind-media-assets/");
    select(&mut ui, "docs/");
    ui.press("alt-cmd-c");
    ui.until("the copy question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("gs://northwind-media-assets/docs/nested/");
    ui.until_text("cannot go into itself");
    assert_eq!(ui.find("ask-ok").and_then(|e| e.disabled()), Some(true));

    ui.press("cmd-a");
    ui.input("gs://northwind-new-and-empty/backup/");
    ready(&mut ui, "ready to copy");
    submit(&mut ui);
    ui.until_text("Copied docs");
    let copied = ui.fake.names("northwind-new-and-empty", "backup/");
    assert_eq!(
        copied,
        [
            "backup/docs/berth-copy.pdf",
            "backup/docs/berth-prices.pdf",
            "backup/docs/damaged.pdf"
        ]
    );
    assert!(!ui.fake.names(MEDIA, "docs/").is_empty(), "originals stay");
}

#[gpui_kit::test]
fn a_large_copy_shows_progress_and_a_move_keeps_a_changed_file(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-data-lake-raw", "models/", cx);
    edit(&mut ui);
    select(&mut ui, "berth-forecast.bin");
    ui.fake.fault(Fault::new("rewriteTo", FaultKind::Slow(700)));
    ui.press("alt-cmd-c");
    ui.until("the copy question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("gs://northwind-new-and-empty/models/");
    ready(&mut ui, "ready to copy");
    submit(&mut ui);
    ui.until("copy progress", |w, _| {
        w.elements().iter().any(|e| {
            e.label()
                .is_some_and(|l| l.starts_with("Copying berth-forecast.bin") && l.contains(" of 24.0 MB"))
        })
    });
    ui.fake.clear_faults();
    ui.until_text("Copied berth-forecast.bin");
    assert!(
        ui.fake
            .content("northwind-new-and-empty", "models/berth-forecast.bin")
            .is_some()
    );

    // Move a file.
    ui.press("cmd-f");
    ui.input("gs://northwind-media-assets/robots.txt");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/");
    select(&mut ui, "robots.txt");
    ui.press("alt-cmd-m");
    ui.until("the move question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("gs://northwind-media-assets/moved-robots.txt");
    ready(&mut ui, "ready to move");
    submit(&mut ui);
    ui.until_text("Moved robots.txt");
    assert!(ui.fake.content(MEDIA, "moved-robots.txt").is_some());
    assert!(ui.fake.content(MEDIA, "robots.txt").is_none());

    // A file that changed after it was counted is kept on move.
    select(&mut ui, "404.html");
    ui.press("alt-cmd-m");
    ui.until("the move question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("gs://northwind-media-assets/moved-404.html");
    ready(&mut ui, "ready to move");
    ui.fake.put(MEDIA, "404.html", "text/html", "edited by a colleague");
    submit(&mut ui);
    ui.until_text("1 file was copied, but the old one is still there");
    ui.until_text("404.html: It was copied, but the original changed meanwhile and was kept.");
    assert!(!ui.shows("Try again"), "the same thing would only fail again");
    assert_eq!(ui.fake.content(MEDIA, "404.html").unwrap(), b"edited by a colleague");
}

#[gpui_kit::test]
fn a_file_and_a_folder_can_be_renamed(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    edit(&mut ui);
    select(&mut ui, "berth-prices.pdf");
    ui.press("f2");
    ui.until("the rename question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("bad/name.pdf");
    ui.until_text("cannot contain");
    assert_eq!(ui.find("ask-ok").and_then(|e| e.disabled()), Some(true));

    ui.press("cmd-a");
    ui.input("prices-2027.pdf");
    ready(&mut ui, "ready to rename");
    submit(&mut ui);
    ui.until_text("Renamed berth-prices.pdf");
    assert!(ui.fake.content(MEDIA, "docs/prices-2027.pdf").is_some());
    assert!(ui.fake.content(MEDIA, "docs/berth-prices.pdf").is_none());

    // Rename a folder.
    ui.press("cmd-up");
    at(&mut ui, "gs://northwind-media-assets/");
    select(&mut ui, "docs/");
    ui.press("f2");
    ui.until("the rename question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("papers");
    ready(&mut ui, "ready to rename");
    submit(&mut ui);
    ui.until_text("Renamed docs");
    assert_eq!(
        ui.fake.names(MEDIA, "papers/"),
        ["papers/damaged.pdf", "papers/prices-2027.pdf"]
    );
    assert!(ui.fake.names(MEDIA, "docs/").is_empty());
}

#[gpui_kit::test]
fn deleting_counts_first_warns_properly_and_deletes_only_what_was_counted(cx: &mut TestAppContext) {
    let mut s = settings(PROD, json!({"place": {"bucket": INVOICES, "folder": "2026/"}}));
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    loaded(&mut ui);
    select(&mut ui, "01/");
    ui.press("cmd-backspace");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    // Then it goes on. A failed count explains why and offers Try again.
    ui.fake
        .fault(Fault::new("prefix=2026%2F01%2F", FaultKind::Forbidden).times(1));
    ui.click_label("Switch editing on");
    ui.until("retry count", |w, _| w.try_find("ask-retry").is_some());
    assert_eq!(ui.find("ask-ok").and_then(|e| e.disabled()), Some(true));
    ui.click("ask-retry");
    ui.until_text("24 files, ");
    assert!(ui.shows("Delete the folder 01?"));
    ui.until_label("Undo Can be restored for 7 days");
    // What goes is named, not only counted.
    let says = ui.find("ask-says").and_then(|e| e.label().map(str::to_string)).unwrap();
    assert!(
        says.starts_with("01/invoice-") && says.ends_with("and 16 more"),
        "{says}"
    );
    // In production, deleting a folder requires typing its name.
    assert_eq!(ui.find("ask-ok").and_then(|e| e.disabled()), Some(true));

    // A file that arrives after the count stays.
    ui.fake
        .put(INVOICES, "2026/01/arrived-later.pdf", "application/pdf", "late");
    ui.input(INVOICES);
    ui.settle();
    assert_eq!(ui.find("ask-ok").and_then(|e| e.disabled()), Some(true));
    ui.press("cmd-a");
    ui.input("01");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("Deleted 01");
    assert_eq!(ui.fake.names(INVOICES, "2026/01/"), ["2026/01/arrived-later.pdf"]);

    // A bucket with versioning says old versions stay, and one file asks for its own name.
    ui.press("cmd-f");
    ui.input("gs://northwind-media-assets/robots.txt");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/");
    select(&mut ui, "robots.txt");
    ui.press("cmd-backspace");
    ui.until_label("Undo Can be restored: this bucket keeps old versions");
    ui.input("robots.txt");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("Deleted robots.txt");
    assert!(ui.fake.content(MEDIA, "robots.txt").is_none());

    // A bucket with no recovery and retention warns about both.
    ui.press("cmd-f");
    ui.input("gs://northwind-backups-archive/spanner/2026-11-30.avro");
    ui.press("enter");
    at(&mut ui, "gs://northwind-backups-archive/spanner/");
    select(&mut ui, "2026-11-30.avro");
    ui.press("cmd-backspace");
    ui.until_text("This cannot be undone: the bucket keeps no old versions.");
    ui.until_text("Protected by the retention policy");
    ui.press("escape");
}

#[gpui_kit::test]
fn storage_class_can_be_changed_with_its_price_explained(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    edit(&mut ui);
    select(&mut ui, "berth-prices.pdf");
    ui.click("more-actions");
    ui.until_label("Change storage class…");
    ui.click_label("Change storage class…");
    ui.until("the class question", |w, _| w.try_find("ask-ok").is_some());
    ui.until_text("For files that are read often.");
    assert_eq!(ui.find("ask-ok").and_then(|e| e.disabled()), Some(true));
    ui.click("ask-class");
    ui.click_label("Nearline");
    ui.until_text("Reading costs extra, and so does removing one within 30 days.");
    ready(&mut ui, "ready to change class");
    submit(&mut ui);
    ui.until_text("Changed class of berth-prices.pdf");
    assert_eq!(
        ui.fake.about(MEDIA, "docs/berth-prices.pdf").unwrap()["storageClass"],
        "NEARLINE"
    );
}

#[gpui_kit::test]
fn staging_delete_does_not_ask_to_type_the_name(cx: &mut TestAppContext) {
    let spot = json!({"place": {"bucket": "northwind-staging-assets", "folder": ""}});
    let mut ui = Ui::start(settings(STAGING, spot), None, FakeCloud::start(), cx);
    loaded(&mut ui);
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, STAGING, true));
    ui.settle();
    select(&mut ui, "readme.txt");
    ui.press("cmd-backspace");
    ready(&mut ui, "ready to delete");
    assert!(ui.find("ask-typed").is_none());
    submit(&mut ui);
    ui.until_text("Deleted readme.txt");
    assert!(ui.fake.content("northwind-staging-assets", "readme.txt").is_none());
}

// Metadata

fn value_of(ui: &mut Ui, label: &str) -> String {
    ui.with(|w, _| {
        let all = w.find_all_by_label(label);
        let found = all.iter().find(|e| e.role() == Some(Role::TextInput));
        found.and_then(|e| e.value().map(str::to_string)).unwrap_or_default()
    })
}

fn fill(ui: &mut Ui, label: &str, text: &str) {
    ui.click_label(label);
    ui.press("cmd-a");
    ui.input(text);
}

#[gpui_kit::test]
fn metadata_is_edited_with_old_and_new_shown_first(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    select(&mut ui, "pier.jpg");
    ui.press("cmd-i");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    ui.click_label("Switch editing on");
    ui.until_text("Nothing is changed yet.");
    assert_eq!(value_of(&mut ui, "Content type"), "image/jpeg");
    assert_eq!(ui.find("edit-save").and_then(|e| e.disabled()), Some(true));

    fill(&mut ui, "Caching", "public, max-age=60");
    ui.click("add-field");
    ui.input("reviewed");
    ui.press("tab");
    ui.input("yes");
    ui.until_label("reviewed: from nothing to yes");
    let changes = ui.labels_of(Role::ListItem);
    assert!(
        changes
            .iter()
            .any(|l| l.starts_with("Caching: from ") && l.ends_with(" to public, max-age=60"))
    );
    // Nothing is sent before Save.
    let about = ui.fake.about(MEDIA, "photos/pier.jpg").unwrap();
    assert_ne!(about["cacheControl"], "public, max-age=60");
    ui.click("edit-save");
    ui.until_text("Saved pier.jpg");
    let about = ui.fake.about(MEDIA, "photos/pier.jpg").unwrap();
    assert_eq!(about["cacheControl"], "public, max-age=60");
    assert_eq!(about["metadata"]["reviewed"], "yes");
    assert_eq!(about["contentType"], "image/jpeg", "the rest stays");
}

#[gpui_kit::test]
fn metadata_changed_by_somebody_else_is_shown_and_not_overwritten(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    edit(&mut ui);
    select(&mut ui, "pier.jpg");
    ui.press("cmd-i");
    ui.until_text("Nothing is changed yet.");
    fill(&mut ui, "Language", "en");
    ui.fake.put(MEDIA, "photos/pier.jpg", "image/avif", "newer");
    ui.click("edit-save");
    ui.until_text("Somebody changed this file meanwhile, so nothing was saved.");
    assert_eq!(value_of(&mut ui, "Content type"), "image/avif", "their value");
    assert_eq!(value_of(&mut ui, "Language"), "en", "and mine");
    assert!(
        ui.fake.about(MEDIA, "photos/pier.jpg").unwrap()["contentLanguage"]
            .as_str()
            .unwrap_or("")
            .is_empty()
    );
    // Looked at again, it can be saved.
    ui.until_label("Language: from nothing to en");
    ui.click("edit-save");
    ui.until_text("Saved pier.jpg");
    let about = ui.fake.about(MEDIA, "photos/pier.jpg").unwrap();
    assert_eq!(
        (&about["contentLanguage"], &about["contentType"]),
        (&json!("en"), &json!("image/avif"))
    );
}

#[gpui_kit::test]
fn metadata_that_could_not_be_saved_stays_in_the_form(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    edit(&mut ui);
    select(&mut ui, "pier.jpg");
    ui.press("cmd-i");
    ui.until_text("Nothing is changed yet.");
    fill(&mut ui, "Language", "sv");
    ui.fake.fault(Fault::new("pier.jpg", FaultKind::Forbidden).times(1));
    ui.click("edit-save");
    ui.until_text("Nothing was saved. ");
    ui.until_text("storage.objects.update");
    assert_eq!(value_of(&mut ui, "Language"), "sv");
    ui.click("edit-save");
    ui.until_text("Saved pier.jpg");
}

// Links

/// Every file that the app wrote on this Mac.
fn written(folder: &std::path::Path) -> String {
    let mut all = String::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        match entry.path().is_dir() {
            true => all += &written(&entry.path()),
            false => all += &String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap_or_default()),
        }
    }
    all
}

#[gpui_kit::test]
fn a_signed_link_is_made_for_a_chosen_time_and_account(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    select(&mut ui, "pier.jpg");
    ui.press("cmd-shift-l");
    ui.until_text("Make a link to pier.jpg");
    ui.until_text("Works for: 1 hour");
    ui.click("link-time");
    ui.click_label("1 day");
    ui.until_text("Works for: 1 day");
    ui.click("link-accounts");
    ui.click_label("web-frontend@northwind-prod-4481.iam.gserviceaccount.com");
    ui.click("link-make");
    ui.until("the link", |w, _| w.try_find("link-made").is_some());
    let url = ui
        .find("link-made")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap();
    assert!(url.starts_with("https://storage.googleapis.com/northwind-media-assets/photos/pier.jpg?"));
    assert!(url.contains("web-frontend%40northwind-prod-4481") && url.contains("X-Goog-Expires=86400&"));
    let until = ui
        .find("link-until")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap();
    let tomorrow = time::OffsetDateTime::now_utc() + time::Duration::days(1);
    let month = &tomorrow.month().to_string()[..3];
    assert!(
        until.contains(month) && until.contains("for anybody who has it"),
        "{until}"
    );
    ui.press("enter");
    ui.until_text("Copied the link");
    assert_eq!(clipboard(&mut ui), url);
    // Another time: the old link would say something else than the screen.
    ui.click("link-time");
    ui.click_label("15 minutes");
    ui.until("no link", |w, _| w.try_find("link-made").is_none());
    ui.press("escape");
    ui.settle();
    let kept = written(ui.dir.path());
    assert!(
        !kept.is_empty() && !kept.contains("X-Goog"),
        "the link was written down"
    );
}

#[gpui_kit::test]
fn an_account_that_may_not_sign_is_named_with_the_permission(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    select(&mut ui, "pier.jpg");
    ui.press("cmd-shift-l");
    ui.until("the accounts", |w, _| w.try_find("link-accounts").is_some());
    ui.click("link-accounts");
    ui.click_label("legacy-export@northwind-prod-4481.iam.gserviceaccount.com");
    ui.click("link-make");
    ui.until_text(
        "needs the permission iam.serviceAccounts.signBlob on legacy-export@northwind-prod-4481.iam.gserviceaccount.com",
    );
    // The list itself can be closed as well: then the name is typed.
    ui.press("escape");
    ui.until_gone("Make a link to");
    ui.fake
        .fault(Fault::new("serviceAccounts?", FaultKind::Forbidden).times(1));
    ui.press("cmd-shift-l");
    ui.until_label("Service account");
    ui.click_label("Service account");
    ui.input("link-signer@northwind-prod-4481.iam.gserviceaccount.com");
    ui.press("enter");
    ui.until("the link", |w, _| w.try_find("link-made").is_some());
}

#[gpui_kit::test]
fn addresses_are_copied_and_a_closed_bucket_is_mentioned(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    select(&mut ui, "pier.jpg");
    ui.press("cmd-shift-c");
    ui.until_text("Copied gs://northwind-media-assets/photos/pier.jpg");
    assert_eq!(clipboard(&mut ui), "gs://northwind-media-assets/photos/pier.jpg");
    ui.click("more-actions");
    ui.click_label("Copy the public address");
    ui.until_text("Copied the public address");
    assert_eq!(
        clipboard(&mut ui),
        "https://storage.googleapis.com/northwind-media-assets/photos/pier.jpg"
    );
    // A bucket that is not public, but may have public files.
    let mut ui = folder("northwind-partner-exchange", "inbox/", ui.cx);
    select(&mut ui, "manifest.txt");
    ui.click("more-actions");
    ui.click_label("Copy the public address");
    ui.until_text("because the bucket is not public");
}

#[gpui_kit::test]
fn a_file_that_is_public_by_itself_is_marked(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-partner-exchange", "outbox/", cx);
    select(&mut ui, "manifest.txt");
    ui.press("space");
    ui.until("the mark", |w, _| w.try_find("file-public").is_some());
    ui.click_label("Details");
    ui.until_label("Public: Yes, everybody on the internet can open it");
    // The bucket is not public, and neither is another file in it.
    let bucket = ui.find("path-bucket").unwrap();
    assert_eq!(bucket.label(), Some("Bucket northwind-partner-exchange"));
    let mut ui = folder("northwind-partner-exchange", "inbox/", ui.cx);
    select(&mut ui, "manifest.txt");
    ui.press("space");
    ui.click_label("Details");
    // This bucket doesn't tell who has access, and lets the reader pay for the answer.
    ui.until_text("Public: Not known. Your account needs the permission storage.buckets.getIamPolicy");
    assert!(ui.with(|w, _| w.try_find("file-public").is_none()));
    let mut ui = looking(INVOICES, "2026/summary.csv", ui.cx);
    ui.click_label("Details");
    ui.until_label("Public: No");
    assert!(ui.with(|w, _| w.try_find("file-public").is_none()));
}

#[gpui_kit::test]
fn access_that_cannot_be_read_is_not_called_private(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/iam", FaultKind::Forbidden));
    let mut ui = opening(INVOICES, "2026/", fake, cx);
    loaded(&mut ui);
    select(&mut ui, "summary.csv");
    ui.press("space");
    ui.click_label("Details");
    ui.until_text("Public: Not known. Your account needs the permission");
}

// Versions and deleted files

const DAWN: &str = "photos/harbour-dawn.png";

fn versions(ui: &mut Ui) -> Vec<String> {
    ui.until("the versions", |w, _| w.try_find("versions-list").is_some());
    let mut all = ui.labels_of(Role::ListItem);
    all.retain(|l| l.ends_with(", Live") || l.contains(", Until ") || l.contains(", Deleted, kept until "));
    all
}

/// The file with its versions on screen.
fn with_versions<'a>(name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = looking(MEDIA, name, cx);
    ui.click_label("Versions");
    versions(&mut ui);
    ui
}

#[gpui_kit::test]
fn versions_are_listed_newest_first_and_can_be_looked_at_and_downloaded(cx: &mut TestAppContext) {
    let mut ui = with_versions(DAWN, cx);
    let all = versions(&mut ui);
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all[0].ends_with(", Live") && all[0].contains(" KB, "), "{all:?}");
    assert!(all[1..].iter().all(|v| v.contains(", Until ")), "{all:?}");
    // The live one can't be restored or removed here.
    let off = |ui: &mut Ui, id: &str| ui.find(id).and_then(|e| e.disabled()) == Some(true);
    assert!(off(&mut ui, "version-restore") && off(&mut ui, "version-delete"));
    // The keyboard went to the list with the click on the tab.
    ui.press("down");
    assert!(!off(&mut ui, "version-restore") && !off(&mut ui, "version-delete"));
    ui.press("enter");
    let when = all[1].split(", ").take(2).collect::<Vec<_>>().join(", ");
    ui.until_label(&format!("The version from {when}"));
    ui.click_label("Details");
    ui.until_text(&format!("Changed: {when}"));
    ui.click("back-to-live");
    ui.until("the live file", |w, _| w.try_find("older-version").is_none());

    ui.click_label("Versions");
    ui.click_label(&all[1]);
    ui.click("version-download");
    ui.until_text("Downloaded harbour-dawn.png");
    let old = std::fs::read(downloads(&mut ui).join("harbour-dawn.png")).unwrap();
    assert!(
        !old.is_empty() && Some(old) != ui.fake.content(MEDIA, DAWN),
        "it is the older one"
    );
}

#[gpui_kit::test]
fn an_older_version_comes_back_and_the_live_one_stays_as_a_version(cx: &mut TestAppContext) {
    let mut ui = with_versions(DAWN, cx);
    let live = ui.fake.content(MEDIA, DAWN);
    let all = versions(&mut ui);
    edit(&mut ui);
    ui.click_label(&all[1]);
    ui.click("version-restore");
    ui.until_text("Restore harbour-dawn.png?");
    let when = all[1].split(", ").take(2).collect::<Vec<_>>().join(", ");
    ui.until_label(&format!("Comes back The version from {when}"));
    ui.until_text("The one that is live now stays as an older version.");
    assert_eq!(ui.fake.content(MEDIA, DAWN), live, "nothing before the answer");
    ui.click("confirm-ok");
    ui.until_text("Restored harbour-dawn.png");
    assert_ne!(ui.fake.content(MEDIA, DAWN), live);
    // Waits for the list to be read again.
    ui.until("the old one as an older version", |w, _| {
        let all = w.find_all_by_role(Role::ListItem);
        let old = all.iter().filter(|e| e.label().is_some_and(|l| l.contains(", Until ")));
        old.count() == 3
    });
}

#[gpui_kit::test]
fn a_newer_live_file_is_not_lost_by_restoring(cx: &mut TestAppContext) {
    let mut ui = with_versions(DAWN, cx);
    let all = versions(&mut ui);
    edit(&mut ui);
    ui.click_label(&all[1]);
    ui.click("version-restore");
    ui.until_text("Restore harbour-dawn.png?");
    ui.fake.put(MEDIA, DAWN, "image/png", "written meanwhile");
    ui.click("confirm-ok");
    ui.until_text("1 file there changed meanwhile, and was left alone");
    ui.until_text("The file there changed meanwhile, so it was kept.");
    assert_eq!(ui.fake.content(MEDIA, DAWN).unwrap(), b"written meanwhile");
}

#[gpui_kit::test]
fn a_version_is_deleted_for_good_after_a_question(cx: &mut TestAppContext) {
    let mut s = settings(PROD, json!({"place": {"bucket": MEDIA, "folder": "photos/"}}));
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    loaded(&mut ui);
    select(&mut ui, "harbour-dawn.png");
    ui.press("space");
    ui.click_label("Versions");
    let all = versions(&mut ui);
    ui.click_label(&all[1]);
    ui.click("version-delete");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    ui.click_label("Switch editing on");
    ui.until_faded();
    ui.until_text("Delete an older version of harbour-dawn.png?");
    ui.until_label("Undo Can be restored for 7 days");
    assert_eq!(ui.find("confirm-ok").and_then(|e| e.disabled()), Some(true));
    ui.input("harbour-dawn.png");
    ui.click("confirm-ok");
    ui.until_text("Deleted the version of harbour-dawn.png");
    ui.until_text(", Deleted, kept until ");
    let now = versions(&mut ui);
    assert!(now[0].ends_with(", Live"), "the live one stays: {now:?}");
    assert_eq!(now.iter().filter(|v| v.contains(", Until ")).count(), all.len() - 2);
}

#[gpui_kit::test]
fn deleted_files_and_folders_are_restored(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    edit(&mut ui);
    let before = ui.fake.names(INVOICES, "2026/01/");
    select(&mut ui, "01/");
    add(&mut ui, "summary.csv");
    ui.press("cmd-backspace");
    ui.until_text("25 files, ");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("Deleted 1 folder and 1 file");
    assert!(ui.fake.names(INVOICES, "2026/01/").is_empty());

    ui.click("deleted");
    ui.until("the deleted folder", |w, _| {
        w.find_all_by_role(Role::Row).iter().any(|r| r.label() == Some("01/"))
    });
    // The other eleven months are still there, and nothing in them was deleted.
    ui.until_text("1 folder and 1 file deleted here, all loaded");
    select(&mut ui, "01/");
    ui.click("more-actions");
    ui.click_label("Restore…");
    ui.until_text("Restore the folder 01?");
    ui.until_label("To gs://northwind-invoices-eu/2026/01/");
    ui.until_text("24 files, ");
    let names = ui
        .find("confirm-files")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap();
    assert!(
        names.starts_with("invoice-") && names.ends_with("and 16 more"),
        "{names}"
    );
    ui.click("confirm-ok");
    ui.until_text("Restored 01");
    ui.until("the question to go", |w, _| w.try_find("confirm-ok").is_none());
    assert_eq!(ui.fake.names(INVOICES, "2026/01/"), before);
    assert!(
        ui.fake.content(INVOICES, "2026/summary.csv").is_none(),
        "only what was chosen"
    );

    select(&mut ui, "summary.csv");
    ui.click("more-actions");
    ui.click_label("Restore…");
    ui.until_label("There now No file with this name");
    ui.click("confirm-ok");
    ui.until_text("Restored summary.csv");
    assert!(ui.fake.content(INVOICES, "2026/summary.csv").is_some());
}

#[gpui_kit::test]
fn a_large_folder_says_when_it_does_not_know_what_was_deleted(cx: &mut TestAppContext) {
    let mut ui = folder(LOGS, "", cx);
    ui.click("deleted");
    ui.until_text("that may hold deleted files");
}

#[gpui_kit::test]
fn versions_that_cannot_be_read_say_why(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, DAWN, cx);
    ui.fake
        .fault(Fault::new("versions=true", FaultKind::Forbidden).times(1));
    ui.click_label("Versions");
    ui.until("the reason", |w, _| w.try_find("versions-error").is_some());
    ui.click_label("Try again");
    assert_eq!(versions(&mut ui).len(), 3);
}

// Settings and access

#[gpui_kit::test]
fn the_settings_of_a_bucket_are_said_in_words(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.press("alt-cmd-2");
    ui.until_label("Location: EU, several regions");
    ui.until_label("Versioning: On. A file that is replaced or deleted stays as an older version.");
    ui.until_label("Soft delete: 7 days. What is deleted for good can still be restored for this long.");
    ui.until_label("Rule 1: Delete old versions with 5 versions newer");
    ui.until_label("Rule 2: Move files to Nearline older than 90 days and whose name starts with \"archive/\"");
    let shown = |ui: &mut Ui, id: &'static str| ui.with(|w, _| w.try_find(id).is_some());
    assert!(
        !shown(&mut ui, "upload") && !shown(&mut ui, "download"),
        "these are for files"
    );
    // The keyboard is in the page, on its first line.
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "gs://northwind-media-assets");
    (0..20).for_each(|_| ui.press("down"));
    ui.until_label("team: platform");
    // Nothing happens to files that are out of sight.
    ui.press("alt-cmd-m");
    ui.until_text("Select what to change first");
    ui.press("cmd-[");
    loaded(&mut ui);
    at(&mut ui, "gs://northwind-media-assets/photos/");
}

#[gpui_kit::test]
fn access_is_grouped_by_role_and_marks_the_public(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.click_label("Access");
    ui.until_label("Public: Everybody on the internet");
    let roles = ui.labels_of(Role::Heading);
    let of = |name: &str| roles.iter().position(|r| r.starts_with(name));
    assert!(of("Object viewer: read files") < of("Storage admin"), "{roles:?}");
    ui.until_label("Service account: web-frontend@northwind-prod-4481.iam.gserviceaccount.com");
    ui.until_label("Group: platform@example.com");
    ui.press("cmd-f");
    ui.until("the files again", |w, _| w.try_find("drop-here").is_some());
}

#[gpui_kit::test]
fn a_missing_permission_is_told_on_its_own_page_only(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-partner-exchange", "inbox/", cx);
    ui.press("alt-cmd-3");
    ui.until("the reason", |w, _| w.try_find("access-error").is_some());
    ui.until_text("You don't have access to this");
    ui.press("alt-cmd-2");
    ui.until_label("Requester pays: On. Whoever reads the files pays for it.");
    assert!(ui.with(|w, _| w.try_find("access-error").is_none()));
    ui.press("alt-cmd-1");
    loaded(&mut ui);
    // What the list of buckets told stays readable when the bucket itself doesn't answer.
    let mut ui = opening("northwind-hr-restricted", "", FakeCloud::start(), ui.cx);
    ui.until_label("42 buckets");
    ui.press("alt-cmd-2");
    ui.until_text("storage.buckets.get");
    ui.until_label("Location: europe-west1, one region");
}

/// The settings of a bucket, with editing on.
fn with_settings<'a>(bucket: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = opening(bucket, "", FakeCloud::start(), cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    ui.press("alt-cmd-2");
    ui.until("the settings", |w, _| w.try_find("facts").is_some());
    ui
}

fn change(ui: &mut Ui, what: &str) {
    ui.click("change-bucket");
    ui.click_label(what);
}

#[gpui_kit::test]
fn versioning_is_switched_after_a_question_that_says_what_follows(cx: &mut TestAppContext) {
    let mut ui = with_settings(INVOICES, cx);
    change(&mut ui, "Turn versioning on…");
    ui.until_text("Turn versioning on for northwind-invoices-eu?");
    ui.until_text("no lifecycle rule of this bucket ever deletes them");
    assert!(
        ui.fake.bucket(INVOICES)["versioning"].is_null(),
        "nothing before the answer"
    );
    ui.click("confirm-ok");
    ui.until_text("Versioning is on for northwind-invoices-eu");
    ui.until_text("Versioning: On.");
    assert_eq!(ui.fake.bucket(INVOICES)["versioning"]["enabled"], true);
    ui.until("the question to go", |w, _| w.try_find("confirm-ok").is_none());
    change(&mut ui, "Turn versioning off…");
    ui.until_text("Such a file can still be restored for 7 days.");
    ui.click("confirm-ok");
    ui.until_text("Versioning: Off.");
    assert_eq!(ui.fake.bucket(INVOICES)["versioning"]["enabled"], false);
}

#[gpui_kit::test]
fn settings_of_a_bucket_are_edited_with_old_and_new_shown(cx: &mut TestAppContext) {
    let mut ui = with_settings(MEDIA, cx);
    change(&mut ui, "Class, soft delete, public access and labels…");
    ui.until_text("Nothing is changed yet.");
    ui.click("edit-choice-0");
    ui.click_label("Nearline");
    ui.click("edit-choice-1");
    ui.click_label("Off");
    ui.click("edit-choice-2");
    ui.click_label("Prevented");
    ui.until_label("Default class: from Standard to Nearline");
    ui.until_label("Soft delete: from 7 days to Off");
    ui.until_label("Public access: from Not prevented here to Prevented");
    ui.click("add-field");
    ui.input("Cost Centre");
    ui.until_text("needs to start with a lowercase letter");
    ui.press("cmd-a");
    ui.input("cost-centre");
    ui.until_label("cost-centre: from nothing to no value");
    assert_eq!(
        ui.fake.bucket(MEDIA)["storageClass"],
        "STANDARD",
        "nothing before saving"
    );
    ui.click("edit-save");
    ui.until_text("Saved the settings of northwind-media-assets");
    let now = ui.fake.bucket(MEDIA);
    assert_eq!(now["storageClass"], "NEARLINE");
    assert_eq!(now["softDeletePolicy"]["retentionDurationSeconds"], "0");
    assert_eq!(now["iamConfiguration"]["publicAccessPrevention"], "enforced");
    assert_eq!(
        now["iamConfiguration"]["uniformBucketLevelAccess"]["enabled"], true,
        "left alone"
    );
    assert_eq!(
        (&now["labels"]["cost-centre"], &now["labels"]["team"]),
        (&json!(""), &json!("platform"))
    );
    ui.until_text("Default class: Nearline");
}

#[gpui_kit::test]
fn settings_that_changed_meanwhile_are_not_overwritten(cx: &mut TestAppContext) {
    let mut ui = with_settings(INVOICES, cx);
    change(&mut ui, "Class, soft delete, public access and labels…");
    ui.click("edit-choice-0");
    ui.click_label("Archive");
    let theirs = json!({"labels": {"team": "ledger"}, "versioning": {"enabled": true}});
    ui.fake.change_bucket(INVOICES, theirs);
    ui.click("edit-save");
    ui.until_text("Somebody changed this bucket meanwhile, so nothing was saved.");
    assert_eq!(ui.fake.bucket(INVOICES)["storageClass"], "STANDARD");
    ui.until_label("Default class: from Standard to Archive");
    ui.click("edit-save");
    ui.until_text("Saved the settings of");
    let now = ui.fake.bucket(INVOICES);
    assert_eq!(
        (&now["storageClass"], &now["labels"]["team"]),
        (&json!("ARCHIVE"), &json!("ledger"))
    );

    // The same for a question.
    ui.until("the form to go", |w, _| w.try_find("edit-save").is_none());
    change(&mut ui, "Turn versioning off…");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    ui.fake.change_bucket(INVOICES, json!({"labels": {"team": "tax"}}));
    ui.click("confirm-ok");
    ui.until_text("Nothing was saved, because somebody changed this bucket meanwhile.");
    assert_eq!(ui.fake.bucket(INVOICES)["versioning"]["enabled"], true);
}

#[gpui_kit::test]
fn a_lifecycle_rule_is_added_after_saying_what_it_deletes(cx: &mut TestAppContext) {
    let mut s = settings(
        PROD,
        json!({"place": {"bucket": INVOICES, "folder": ""}, "sheet": "Settings"}),
    );
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_label("Rule 1: Delete files older than 3,650 days");
    edit(&mut ui);
    change(&mut ui, "Add a lifecycle rule…");
    ui.until_label("Delete files older than 30 days.");
    ui.press("cmd-a");
    ui.input("soon");
    ui.until_text("Type after how many days");
    ui.press("cmd-a");
    ui.input("300");
    ui.press("tab");
    ui.input("2026/");
    ui.click("form-ok");
    // January, February and March are that old, or partly.
    ui.until("the second question", |w, _| w.try_find("fact-deletes").is_some());
    let says = ui
        .find("fact-deletes")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap();
    let old = ui.fake.names(INVOICES, "2026/").into_iter().filter(|n| {
        let made = ui.fake.about(INVOICES, n).unwrap()["timeCreated"]
            .as_str()
            .unwrap()
            .to_string();
        let made = cloud_core::format::parse_time(&made).unwrap();
        (time::OffsetDateTime::now_utc() - made).whole_days() >= 300
    });
    let old = old.count();
    assert!(
        old > 10 && says.contains(&format!("Deletes {old} files, ")),
        "{old}: {says}"
    );
    ui.until_label("Undo Can be restored for 7 days");
    assert_eq!(ui.find("confirm-ok").and_then(|e| e.disabled()), Some(true));
    ui.input(INVOICES);
    ui.click("confirm-ok");
    ui.until_text("Added a rule to northwind-invoices-eu");
    let rules = ui.fake.bucket(INVOICES)["lifecycle"]["rule"].clone();
    assert_eq!(
        rules[0]["condition"],
        json!({"age": 3650}),
        "the first one is as it was"
    );
    assert_eq!(rules[1]["condition"], json!({"age": 300, "matchesPrefix": ["2026/"]}));

    ui.until("the question to go", |w, _| w.try_find("confirm-ok").is_none());
    change(&mut ui, "Remove rule 1…");
    ui.until_text("Remove this rule from northwind-invoices-eu?");
    ui.until_text("Files are no longer deleted by it.");
    ui.click("confirm-ok");
    ui.until_text("Removed a rule from northwind-invoices-eu");
    assert_eq!(ui.fake.bucket(INVOICES)["lifecycle"]["rule"], json!([rules[1]]));
}

#[gpui_kit::test]
fn settings_are_only_changed_when_editing_is_on(cx: &mut TestAppContext) {
    let mut ui = opening(MEDIA, "", FakeCloud::start(), cx);
    ui.until_label("42 buckets");
    ui.press("alt-cmd-2");
    ui.until("the settings", |w, _| w.try_find("facts").is_some());
    for what in ["Turn versioning off…", "Add a lifecycle rule…", "Remove rule 1…"] {
        change(&mut ui, what);
        ui.until_text("Switch editing on for northwind-prod-4481?");
        ui.press("escape");
        ui.until("the question to go", |w, _| w.try_find("confirm-ok").is_none());
    }
}

// The size of a folder

#[gpui_kit::test]
fn the_size_of_a_folder_is_counted_with_progress(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    let size = |ui: &Ui, below: &str| -> (usize, u64) {
        let all = ui.fake.names(INVOICES, below);
        let one = |n: &String| {
            ui.fake.about(INVOICES, n).unwrap()["size"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
        };
        (all.len(), all.iter().map(one).sum())
    };
    let (files, bytes) = size(&ui, "2026/01/");
    select(&mut ui, "01/");
    ui.click("more-actions");
    ui.click_label("Count the size");
    ui.until_label(&cloud_core::storage::words::amount(files, bytes));
    // From Cmd+K for the folder on screen.
    let (files, bytes) = size(&ui, "2026/");
    ui.press("cmd-k");
    ui.input("count the size of this");
    ui.press("enter");
    ui.until_label(&cloud_core::storage::words::amount(files, bytes));

    let mut ui = folder(LOGS, "", ui.cx);
    ui.fake.fault(Fault::new("requests", FaultKind::Slow(120)));
    select(&mut ui, "requests/");
    ui.click("more-actions");
    ui.click_label("Count the size");
    ui.until_text(" files, ");
    ui.until_text(" so far");
    ui.click("stop-counting");
    ui.until("the start", |w, _| w.try_find("count-size").is_some());
    let asked = |ui: &Ui| ui.fake.requests().iter().filter(|r| r.contains("requests")).count();
    let before = asked(&ui);
    ui.cx.executor().allow_parking();
    std::thread::sleep(std::time::Duration::from_millis(400));
    ui.settle();
    assert!(asked(&ui) <= before + 1, "it goes on asking");
    assert!(before < 100, "it was stopped on the way");
}

// Small things that were open

#[gpui_kit::test]
fn a_bucket_can_be_opened_by_its_address_when_the_list_fails(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/v1/b?", FaultKind::Forbidden));
    let mut ui = buckets(PROD, fake, cx);
    ui.until_text("One you know can still be opened");
    ui.click_label("Find a bucket");
    ui.input("gs://northwind-media-assets/photos/");
    ui.press("enter");
    loaded(&mut ui);
    at(&mut ui, "gs://northwind-media-assets/photos/");
}

#[gpui_kit::test]
fn the_console_link_opens_the_same_bucket_folder_or_file(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    let link = |ui: &mut Ui| {
        ui.press("cmd-shift-o");
        ui.settle();
        let url = ui.cx.opened_url().unwrap();
        assert!(url.ends_with("?project=northwind-prod-4481"), "{url}");
        let path = url
            .strip_prefix("https://console.cloud.google.com/storage/browser")
            .unwrap();
        path.split('?').next().unwrap().to_string()
    };
    assert_eq!(link(&mut ui), "/northwind-media-assets/photos");
    select(&mut ui, "pier.jpg");
    assert_eq!(link(&mut ui), "/_details/northwind-media-assets/photos/pier.jpg");
    ui.press("cmd-up");
    at(&mut ui, "gs://northwind-media-assets/");
    ui.press("alt-cmd-3");
    ui.until_label("Public: Everybody on the internet");
    assert_eq!(link(&mut ui), "/northwind-media-assets");
}

#[gpui_kit::test]
fn a_long_name_keeps_its_end_and_is_whole_in_the_details(cx: &mut TestAppContext) {
    let long = "a-very-long-name-that-goes-on-and-on-because-somebody-put-the-whole-title-of-the-booking-into-it-\
                2026-12-24T08-15-00Z-final-version-really-final-7.txt";
    let mut ui = looking(MEDIA, &format!("odd names/{long}"), cx);
    ui.click_label("Details");
    ui.until_label(&format!("Name: odd names/{long}"));
}

#[gpui_kit::test]
fn a_file_without_a_preview_can_be_downloaded_or_opened_elsewhere(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "photos/no-type", cx);
    ui.until("the way out", |w, _| w.try_find("preview-download").is_some());
    ui.until_text("No preview for this kind of file");
    assert!(ui.find("preview-open").is_some());
    ui.click("preview-download");
    ui.until_text("Downloaded no-type");
    let dir = downloads(&mut ui);
    assert_eq!(std::fs::read(dir.join("no-type")).unwrap(), [0u8, 1, 2, 3, 250, 251]);
}

#[gpui_kit::test]
fn an_upload_shows_progress_speed_and_the_time_left(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    edit(&mut ui);
    let dir = tempfile::tempdir().unwrap().keep();
    std::fs::write(dir.join("film.raw"), vec![9u8; 48 * 1024 * 1024]).unwrap();
    ui.fake.fault(Fault::new("upload_id", FaultKind::Slow(700)));
    upload(&mut ui, vec![dir.join("film.raw")]);
    ui.until("progress, speed and time", |w, _| {
        w.elements().iter().filter_map(|e| e.label()).any(|l| {
            l.starts_with("Uploading film.raw")
                && l.contains(" of 48.0 MB")
                && l.contains(" a second, ")
                && l.contains(" left")
        })
    });
    // It goes on in another project.
    ui.fake.clear_faults();
    ui.until_text("Uploaded film.raw");
    assert_eq!(
        ui.fake.content(MEDIA, "photos/film.raw").unwrap().len(),
        48 * 1024 * 1024
    );
    ui.click_label("Clear Uploaded film.raw to gs://northwind-media-assets/photos/");
    ui.until("the strip to go", |w, _| {
        let all = w.elements();
        !all.iter()
            .filter_map(|e| e.label())
            .any(|l| l.starts_with("Clear Uploaded"))
    });
}

#[gpui_kit::test]
fn a_column_of_files_is_made_wider_and_stays_so(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/05/", cx);
    let edge = |ui: &mut Ui| {
        ui.with(|w, _| {
            let heads = w.find_all_by_role(Role::ColumnHeader);
            let b = heads.iter().find(|h| h.label() == Some("Size")).unwrap().bounds();
            (b.size.width, b.right(), b.center().y)
        })
    };
    let (before, right, y) = edge(&mut ui);
    let from = gpui_kit::point(right - gpui_kit::px(2.), y);
    ui.with(|w, cx| w.drag(from, from + gpui_kit::point(gpui_kit::px(60.), gpui_kit::px(0.)), cx));
    ui.settle();
    let wide = edge(&mut ui).0;
    assert!(wide > before + gpui_kit::px(40.), "{before:?} {wide:?}");
    // Also in another folder, and after sorting.
    ui.press("cmd-up");
    at(&mut ui, "gs://northwind-invoices-eu/2026/");
    assert!((edge(&mut ui).0 - wide).abs() < gpui_kit::px(2.));
}

#[gpui_kit::test]
fn the_details_keep_the_width_they_were_given_also_after_a_restart(cx: &mut TestAppContext) {
    let wide = |ui: &mut Ui| {
        ui.until("the details", |w, _| w.try_find("details").is_some());
        ui.in_text_sizes("details").0
    };
    let mut ui = folder(MEDIA, "photos/", cx);
    select(&mut ui, "pier.jpg");
    ui.press("space");
    let before = wide(&mut ui);
    ui.drag_edge("details", Edge::Left, -70.);
    let after = wide(&mut ui);
    assert!(after > before + 3., "{before} {after}");
    ui.press("cmd-=");
    let larger = wide(&mut ui);
    assert!((larger - after).abs() < 0.2, "{after} {larger}");
    ui.press("cmd-0");
    let settings = ui.settings();
    let mut again = Ui::start(settings, None, FakeCloud::start(), ui.cx);
    let restarted = wide(&mut again);
    assert!((restarted - after).abs() < 0.2, "{after} {restarted}");
}

/// The entries of the open menu.
fn entries(ui: &mut Ui) -> Vec<String> {
    ui.until("a menu", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
    ui.labels_of(Role::MenuItem)
}

#[gpui_kit::test]
fn every_action_on_a_file_is_in_its_menu_by_mouse_and_by_key(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    select(&mut ui, "pier.jpg");
    ui.press("shift-f10");
    let by_key = entries(&mut ui);
    for what in [
        "Open",
        "Open with another app",
        "Download",
        "Download to another folder",
        "Copy the gs:// address",
        "Copy the public address",
        "Make a link…",
        "Copy to…",
        "Move to…",
        "Rename",
        "Edit metadata…",
        "Delete",
    ] {
        assert!(by_key.iter().any(|l| l == what), "{what} is missing in {by_key:?}");
    }
    ui.press("escape");
    ui.until("no menu", |w, _| w.find_all_by_role(Role::MenuItem).is_empty());
    let at = ui.with(|w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter()
            .find(|r| r.label() == Some("pier.jpg"))
            .unwrap()
            .bounds()
            .center()
    });
    ui.with(|w, cx| {
        use gpui_kit::test::TestEventExt as _;
        w.pointer_down(at, gpui_kit::MouseButton::Right, cx);
        w.pointer_up(at, gpui_kit::MouseButton::Right, cx);
    });
    assert_eq!(entries(&mut ui), by_key);
    // It does what it says.
    ui.click_label("Copy the gs:// address");
    assert_eq!(clipboard(&mut ui), "gs://northwind-media-assets/photos/pier.jpg");
}

#[gpui_kit::test]
fn every_change_asks_to_switch_editing_on_first(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    let refused = |ui: &mut Ui, what: &str| {
        ui.until_text("Switch editing on for northwind-prod-4481?");
        ui.press("escape");
        ui.until(&format!("the question after {what} to go"), |w, _| {
            w.try_find("confirm-ok").is_none()
        });
        // The dialog takes a moment to go away, and clicks with it.
        ui.cx.executor().advance_clock(std::time::Duration::from_millis(300));
    };
    select(&mut ui, "pier.jpg");
    for key in ["cmd-u", "alt-cmd-c", "alt-cmd-m", "f2", "cmd-i", "cmd-backspace"] {
        ui.press(key);
        refused(&mut ui, key);
    }
    ui.press("shift-f10");
    let class = entries(&mut ui)
        .into_iter()
        .find(|l| l.contains("storage class"))
        .unwrap();
    ui.click_label(&class);
    refused(&mut ui, &class);
    // Older versions.
    select(&mut ui, "harbour-dawn.png");
    assert_eq!(chosen(&mut ui), ["harbour-dawn.png"]);
    ui.press("space");
    ui.click_label("Versions");
    let all = versions(&mut ui);
    ui.click_label(&all[1]);
    for id in ["version-restore", "version-delete"] {
        ui.click(id);
        refused(&mut ui, id);
    }
    // Deleted files.
    ui.press("escape");
    ui.click("deleted");
    ui.until_text("1 file deleted here");
    select(&mut ui, "old-logo.png");
    ui.click("more-actions");
    ui.click_label("Restore…");
    refused(&mut ui, "restore");
    let changing = |r: &String| ["POST", "PUT", "PATCH", "DELETE"].iter().any(|m| r.starts_with(m));
    let sent: Vec<String> = ui.fake.requests().into_iter().filter(changing).collect();
    assert_eq!(sent, Vec::<String>::new());
}

#[gpui_kit::test]
fn transfers_go_on_behind_another_folder_and_another_project(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-data-lake-raw", "models/", cx);
    ui.fake.fault(Fault::new("alt=media", FaultKind::Drip(40)));
    select(&mut ui, "berth-forecast.bin");
    ui.press("cmd-d");
    ui.until_text("of 24.0 MB");
    ui.press("cmd-up");
    at(&mut ui, "gs://northwind-data-lake-raw/");
    ui.until_text("Downloading berth-forecast.bin");
    ui.press("cmd-p");
    ui.input(STAGING);
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(STAGING));
    ui.fake.clear_faults();
    ui.until_text("Downloaded berth-forecast.bin");
    let dir = downloads(&mut ui);
    assert_eq!(on_disk(&dir), ["berth-forecast.bin"]);
    assert_eq!(
        std::fs::metadata(dir.join("berth-forecast.bin")).unwrap().len(),
        24 * 1024 * 1024
    );
}

#[gpui_kit::test]
fn a_page_of_the_palette_lists_every_bucket(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.until_label("42 buckets");
    ui.press("cmd-k");
    ui.input("open another");
    ui.press("enter");
    ui.settle();
    let mut offered = std::collections::BTreeSet::new();
    for _ in 0..42 {
        offered.extend(ui.labels_of(Role::ListBoxOption));
        ui.press("down");
        ui.settle();
    }
    assert!(offered.iter().all(|o| o.ends_with(" Bucket")), "{offered:?}");
    assert_eq!(offered.len(), 42, "{offered:?}");
    ui.input("invoices-eu");
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/");
}

#[gpui_kit::test]
fn cmd_k_finds_buckets_recent_folders_and_every_action(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.until_label("42 buckets");
    select(&mut ui, "pier.jpg");
    let find = |ui: &mut Ui, typed: &str, label: &str| {
        ui.press("cmd-k");
        ui.input(typed);
        ui.until(label, |w, _| {
            w.elements()
                .iter()
                .filter_map(|e| e.label())
                .any(|l| l.starts_with(label))
        });
        // Once for the text, once to close.
        ui.press("escape");
        ui.press("escape");
        ui.until("Cmd+K to close", |w, _| {
            let all = w.find_all_by_role(Role::TextInput);
            !all.iter().any(|e| e.label() == Some("Find anything"))
        });
    };
    for what in [
        "Open another bucket",
        "All buckets",
        "Search this folder",
        "Search in subfolders too",
        "Settings of this bucket",
        "Who has access to this bucket",
        "Count the size of this folder",
        "Show deleted files",
        "Show or hide the details",
        "Go to the folder above",
        "Change the settings of this bucket",
        "Turn versioning on or off",
        "Add a lifecycle rule",
        "Remove lifecycle rule 1",
        "Upload files or folders",
        "Download to another folder",
        "Make a link",
        "Copy to",
        "Move to",
        "Rename",
        "Edit metadata",
        "Delete",
    ] {
        find(&mut ui, what, what);
    }
    find(&mut ui, "invoices-eu", INVOICES);
    // A folder that was left is found again and opened.
    ui.press("cmd-f");
    ui.input("gs://northwind-invoices-eu/2026/05/");
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/2026/05/");
    ui.press("cmd-k");
    ui.input("media-assets/photos");
    ui.until_text("Recent folder");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/photos/");
}

#[gpui_kit::test]
fn tab_reaches_everything_on_the_screen(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.until_label("42 buckets");
    select(&mut ui, "pier.jpg");
    ui.press("space");
    ui.until("the details", |w, _| w.try_find("details").is_some());
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..70 {
        ui.press("tab");
        let now = ui.with(|w, _| {
            let all = w.elements();
            let on = all.iter().filter(|e| e.try_focused() == Ok(Some(true)));
            on.filter_map(|e| e.label().map(str::to_string)).collect::<Vec<_>>()
        });
        seen.extend(now);
    }
    for what in [
        "Download",
        "Upload",
        "More actions",
        "In subfolders too",
        "Deleted",
        "The next file",
        "Fill the window",
    ] {
        assert!(seen.contains(what), "Tab never reaches {what}: {seen:?}");
    }
}

#[gpui_kit::test]
fn keys_go_on_working_when_the_details_cover_the_files(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.until_label("42 buckets");
    let small = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, small);
    for _ in 0..5 {
        ui.press("cmd-=");
    }
    select(&mut ui, "pier.jpg");
    ui.press("space");
    ui.until("only the details", |w, _| {
        w.try_find("details").is_some() && w.try_find("deep").is_none()
    });
    // To another file, to the search box, to the buckets, to the settings.
    ui.press("alt-down");
    ui.until("the next file", |w, _| {
        w.try_find("details-title")
            .is_some_and(|t| t.label() == Some("pier.webp"))
    });
    ui.press("cmd-f");
    ui.input("harb");
    ui.until("what was found", |w, _| w.find_all_by_role(Role::Row).len() == 1);
    ui.press("down");
    ui.press("space");
    ui.until("the details again", |w, _| w.try_find("deep").is_none());
    ui.press("cmd-o");
    ui.input("invoices-eu");
    ui.until("the bucket", |w, _| {
        w.find_all_by_role(Role::ListBoxOption)
            .iter()
            .any(|l| l.label().is_some_and(|l| l.starts_with(INVOICES)))
    });
    // Once for the text, once to close.
    ui.press("escape");
    ui.press("escape");
    ui.press("alt-cmd-2");
    ui.until("the settings", |w, _| w.try_find("facts").is_some());
}

// After the first review

fn set_editing(ui: &mut Ui, on: bool) {
    ui.cx.update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, on));
    ui.settle();
}

/// A folder of a project that is marked as production, with editing on.
fn production<'a>(bucket: &str, folder: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings(PROD, json!({"place": {"bucket": bucket, "folder": folder}}));
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    loaded(&mut ui);
    edit(&mut ui);
    ui
}

#[gpui_kit::test]
fn replace_and_try_again_need_editing_to_be_on(cx: &mut TestAppContext) {
    let mut ui = production(MEDIA, "docs/", cx);
    let before = ui.fake.content(MEDIA, "docs/berth-prices.pdf").unwrap();
    let dir = made(&[("berth-prices.pdf", b"mine")]);
    upload(&mut ui, vec![dir.join("berth-prices.pdf")]);
    ui.until_text("1 name exists already");
    set_editing(&mut ui, false);
    ui.click_label("Replace");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    ui.click_label("Switch editing on");
    ui.until_faded();
    // Then it goes on with what was asked, which has its own question.
    ui.until_text("Replace berth-prices.pdf?");
    assert_eq!(ui.fake.content(MEDIA, "docs/berth-prices.pdf").unwrap(), before);
    ui.click("confirm-cancel");
    ui.cx.executor().advance_clock(std::time::Duration::from_millis(300));
    ui.click_label("Skip");
    ui.until_gone("exists already");

    // A delete that failed for one of the files.
    ui.fake
        .fault(Fault::new("docs%2Fberth-prices.pdf", FaultKind::Forbidden).times(1));
    ui.press("cmd-a");
    ui.press("cmd-backspace");
    ui.until("the delete question", |w, _| w.try_find("ask-ok").is_some());
    ui.input("docs");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("1 failed");
    set_editing(&mut ui, false);
    ui.click_label("Try again");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    assert_eq!(ui.fake.content(MEDIA, "docs/berth-prices.pdf").unwrap(), before);
    ui.click_label("Switch editing on");
    ui.until_faded();
    // Switching on is no answer to a delete.
    ui.until_text("Delete berth-prices.pdf?");
    ui.until_label("From gs://northwind-media-assets/docs/");
    // It tells as much as the first question.
    ui.until_label("Size 5.5 KB");
    ui.until_label("Undo Can be restored: this bucket keeps old versions");
    assert_eq!(ui.fake.content(MEDIA, "docs/berth-prices.pdf").unwrap(), before);
    ui.input("berth-prices.pdf");
    ui.click("confirm-ok");
    ui.until_gone("failed");
    assert!(ui.fake.content(MEDIA, "docs/berth-prices.pdf").is_none());
}

#[gpui_kit::test]
fn replacing_a_file_says_first_what_is_lost(cx: &mut TestAppContext) {
    const RAW: &str = "northwind-data-lake-raw";
    let mut ui = production(RAW, "models/", cx);
    ui.fake.put(RAW, "models/notes.txt", "text/plain", "theirs");
    let dir = made(&[("notes.txt", b"mine")]);
    upload(&mut ui, vec![dir.join("notes.txt")]);
    ui.until_text("1 name exists already");
    ui.click_label("Replace");
    ui.until_text("Replace notes.txt?");
    ui.until_label("In gs://northwind-data-lake-raw/models/");
    ui.until_text("This cannot be undone: the bucket keeps no old versions.");
    let warning = ui.find("confirm-warning").unwrap().bounds();
    let field = ui.find("fact-in").unwrap().bounds();
    assert!(warning.right() <= field.right(), "all of the warning can be read");
    // For good, and in production: the name has to be typed.
    assert_eq!(ui.find("confirm-ok").and_then(|e| e.disabled()), Some(true));
    ui.press("enter");
    ui.settle();
    assert_eq!(ui.fake.content(RAW, "models/notes.txt").unwrap(), b"theirs");
    ui.input("notes.txt");
    ui.until("ready", |w, _| {
        w.try_find("confirm-ok").is_some_and(|e| e.disabled() != Some(true))
    });
    ui.click("confirm-ok");
    ui.until_text("Uploaded notes.txt");
    assert_eq!(ui.fake.content(RAW, "models/notes.txt").unwrap(), b"mine");

    ui.cx.executor().advance_clock(std::time::Duration::from_millis(300));

    // A copy says where it goes, and a bucket that keeps old versions asks for no name.
    ui.fake.put(MEDIA, "x/notes.txt", "text/plain", "theirs");
    select(&mut ui, "notes.txt");
    ui.press("alt-cmd-c");
    ui.until("the copy question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("gs://northwind-media-assets/x/");
    ready(&mut ui, "ready to copy");
    submit(&mut ui);
    ui.until_text("Copy notes.txt to gs://northwind-media-assets/x/: 1 name exists already");
    ui.until_label("gs://northwind-media-assets/x/notes.txt: exists already");
    ui.click_label("Replace");
    ui.until_text("The file that is there now stays as an older version.");
    assert_ne!(ui.find("confirm-ok").and_then(|e| e.disabled()), Some(true));
    ui.click("confirm-ok");
    ui.until_text("Copied notes.txt to gs://northwind-media-assets/x/");
    assert_eq!(ui.fake.content(MEDIA, "x/notes.txt").unwrap(), b"mine");
}

#[gpui_kit::test]
fn a_public_bucket_is_marked_in_the_list_before_it_is_opened(cx: &mut TestAppContext) {
    let mut ui = buckets(PROD, FakeCloud::start(), cx);
    ui.until_label("42 buckets");
    ui.input("media-assets");
    ui.until_label("Public");
    // One that can never be public is not asked about.
    ui.press("cmd-a");
    ui.input("invoices-eu");
    ui.until_text(INVOICES);
    ui.settle();
    let asked = |name: &str| ui.fake.requests().iter().any(|r| r.contains(&format!("/{name}/iam")));
    assert!(asked(MEDIA) && !asked(INVOICES));
    // Another one in the same place on screen.
    ui.press("cmd-a");
    ui.input("partner-exchange");
    let request = "/northwind-partner-exchange/iam";
    ui.until_label("Open northwind-partner-exchange");
    ui.until_asked(request);
}

#[gpui_kit::test]
fn a_search_that_finds_nothing_offers_what_to_do(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    search(&mut ui, "berth-prices");
    ui.until_text("Nothing found");
    ui.click("search-deeper");
    ui.until("the file below", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter().any(|r| r.label() == Some("docs/berth-prices.pdf"))
    });
    search(&mut ui, "no such thing");
    ui.until_text("Nothing found");
    assert!(ui.find("search-deeper").is_none(), "it looks there already");
    ui.click("clear-search");
    ui.until_gone("Nothing found");
    ui.until("the folder", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter().any(|r| r.label() == Some("docs/"))
    });
}

#[gpui_kit::test]
fn the_selection_follows_a_rename_and_stays_near_a_delete(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    edit(&mut ui);
    select(&mut ui, "berth-prices.pdf");
    ui.press("f2");
    ui.until("the rename question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("prices-2027.pdf");
    ready(&mut ui, "ready to rename");
    submit(&mut ui);
    ui.until_text("Renamed berth-prices.pdf");
    ui.until("the renamed file", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter()
            .any(|r| r.label() == Some("prices-2027.pdf") && r.selected() == Some(true))
    });
    ui.press("cmd-backspace");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("Deleted prices-2027.pdf");
    ui.until("the file beside it", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter()
            .any(|r| r.label() == Some("damaged.pdf") && r.selected() == Some(true))
    });
}

/// The open bucket is selected in the switcher, and one sees it without scrolling.
fn in_sight(ui: &mut Ui, bucket: &str) {
    ui.until("the open bucket", |w, _| {
        let all = w.find_all_by_role(Role::ListBoxOption);
        let open = all.iter().find(|l| l.label().is_some_and(|l| l.starts_with(bucket)));
        open.is_some_and(|l| l.visible() && l.selected() == Some(true))
    });
}

#[gpui_kit::test]
fn the_open_bucket_is_in_view_after_a_restart(cx: &mut TestAppContext) {
    let mut ui = folder("northwind-web-logs", "", cx);
    ui.until_label("42 buckets");
    ui.press("cmd-o");
    in_sight(&mut ui, LOGS);
}

#[gpui_kit::test]
fn a_new_order_shows_the_selected_row_or_the_start(cx: &mut TestAppContext) {
    let mut ui = folder(LOGS, "requests/", cx);
    let first = names(&mut ui)[3].clone();
    select(&mut ui, &first);
    ui.click("sort-Size");
    ui.until_text("all loaded");
    ui.until("the selected row", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter().any(|r| r.visible() && r.selected() == Some(true))
    });
    assert_eq!(chosen(&mut ui), [first]);
}

#[gpui_kit::test]
fn the_public_address_is_offered_only_where_it_can_work(cx: &mut TestAppContext) {
    let offered = |ui: &mut Ui| {
        ui.press("shift-f10");
        let all = entries(ui);
        ui.press("escape");
        assert!(all.iter().any(|l| l.contains("gs:// address")), "{all:?}");
        all.iter().any(|l| l.contains("public address"))
    };
    let mut ui = folder(MEDIA, "docs/", cx);
    ui.until_label("42 buckets");
    select(&mut ui, "berth-prices.pdf");
    assert!(offered(&mut ui));
    let mut ui = folder(INVOICES, "2026/01/", ui.cx);
    ui.until_label("42 buckets");
    let first = names(&mut ui)[0].clone();
    select(&mut ui, &first);
    assert!(!offered(&mut ui));
}

#[gpui_kit::test]
fn the_shortcut_list_starts_with_the_tool_in_use(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.press("cmd-/");
    ui.until("the list", |w, _| w.try_find("shortcuts").is_some());
    let top = |ui: &mut Ui, id: &str| ui.find(id).unwrap().bounds().top();
    let here = top(&mut ui, "shortcuts-Cloud Storage");
    assert!(here < top(&mut ui, "shortcuts-Spanner"));
}

#[gpui_kit::test]
fn messages_stay_clear_of_the_buttons_of_the_strip(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    edit(&mut ui);
    let dir = made(&[("pier.jpg", b"mine")]);
    upload(&mut ui, vec![dir.join("pier.jpg")]);
    ui.until_label("Replace");
    // A second one makes the strip higher than the place where messages stand by themselves.
    upload(&mut ui, vec![dir.join("pier.jpg")]);
    ui.until("both of them", |w, _| w.find_all_by_label("Replace").len() == 2);
    // Nothing is selected, so this only gives a message.
    ui.press("f2");
    ui.until_text("Select what to change first");
    ui.until("the message above the strip", |w, _| {
        let strip: Vec<_> = ["transfer-1", "transfer-2"]
            .into_iter()
            .filter_map(|t| w.try_find(t))
            .collect();
        let note = w.try_find("notice");
        strip.len() == 2 && note.is_some_and(|n| strip.iter().all(|t| n.bounds().bottom() <= t.bounds().top()))
    });
}

// After the second review

const RAW: &str = "northwind-data-lake-raw";

fn over(ui: &mut Ui) {
    ui.cx.executor().advance_clock(std::time::Duration::from_millis(300));
    ui.settle();
}

/// Asks for a move of what is selected.
fn move_to(ui: &mut Ui, address: &str) {
    ui.press("alt-cmd-m");
    ui.until("the move question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input(address);
    ready(ui, "ready to move");
}

#[gpui_kit::test]
fn switching_to_read_only_asks_about_work_that_goes_on(cx: &mut TestAppContext) {
    let mut ui = production(INVOICES, "2026/", cx);
    ui.fake.fault(Fault::new("DELETE", FaultKind::Slow(400)));
    select(&mut ui, "01/");
    ui.press("cmd-backspace");
    ui.until("the delete question", |w, _| w.try_find("ask-ok").is_some());
    ui.input("01");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("Deleting 01");
    over(&mut ui);
    ui.press("shift-cmd-e");
    // It is off at once, whatever the answer is.
    ui.until_text("Stop what is still running?");
    assert!(!ui.can_edit(PROD));
    ui.until_text("Deleting 01: 24 files");
    // It waits for the answer. Only what was on its way goes through.
    ui.until_text("Waits for your answer");
    std::thread::sleep(std::time::Duration::from_millis(900));
    let held = ui.fake.names(INVOICES, "2026/01/").len();
    assert!(held > 0);
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(ui.fake.names(INVOICES, "2026/01/").len(), held);
    ui.click_label("Let it finish");
    ui.until_gone("Stop what is still running?");
    ui.until("the work to go on", |_, _| true);
    assert!(ui.shows("Deleting 01"));
    over(&mut ui);
    set_editing(&mut ui, true);
    ui.press("shift-cmd-e");
    ui.until_text("Stop what is still running?");
    // The safer answer has the keyboard, and closing the question means the same.
    ui.press("escape");
    ui.until_text("Delete 01: Stopped");
    let left = ui.fake.names(INVOICES, "2026/01/").len();
    assert!(left > 0, "it did not go to its end");
    over(&mut ui);
    // Nothing runs: nothing to ask.
    set_editing(&mut ui, true);
    ui.press("shift-cmd-e");
    ui.settle();
    assert!(!ui.can_edit(PROD) && !ui.shows("Stop what is still running?"));
}

#[gpui_kit::test]
fn replacing_takes_only_the_file_that_the_question_showed(cx: &mut TestAppContext) {
    let mut ui = production(RAW, "models/", cx);
    ui.fake.put(RAW, "models/notes.txt", "text/plain", "ten bytes!");
    let dir = made(&[("notes.txt", b"mine")]);
    upload(&mut ui, vec![dir.join("notes.txt")]);
    ui.until_text("1 name exists already");
    ui.click_label("Replace");
    ui.until_text("There now 10 B, changed ");
    ui.fake
        .put(RAW, "models/notes.txt", "text/plain", "written by a colleague");
    ui.input("notes.txt");
    ui.press("enter");
    ui.until_text("1 file there changed meanwhile, and was left alone");
    assert_eq!(
        ui.fake.content(RAW, "models/notes.txt").unwrap(),
        b"written by a colleague"
    );
    // A new question shows the new one, and then it goes.
    over(&mut ui);
    ui.click_label("Replace");
    ui.until_text("There now 22 B, changed ");
    ui.input("notes.txt");
    ui.press("enter");
    ui.until_text("Uploaded notes.txt");
    assert_eq!(ui.fake.content(RAW, "models/notes.txt").unwrap(), b"mine");
}

#[gpui_kit::test]
fn restoring_over_a_file_that_is_lost_for_good_asks_for_its_name(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.change_bucket(
        MEDIA,
        json!({"versioning": {"enabled": false}, "softDeletePolicy": {"retentionDurationSeconds": "0"}}),
    );
    let mut s = settings(PROD, json!({"place": {"bucket": MEDIA, "folder": "photos/"}}));
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, fake, cx);
    ui.until_label("42 buckets");
    loaded(&mut ui);
    edit(&mut ui);
    select(&mut ui, "harbour-dawn.png");
    ui.press("space");
    ui.click_label("Versions");
    let all = versions(&mut ui);
    let live = ui.fake.content(MEDIA, DAWN).unwrap();
    ui.click_label(&all[1]);
    ui.click("version-restore");
    ui.until_text("Restore harbour-dawn.png?");
    ui.until("the warning", |w, _| w.try_find("confirm-warning").is_some());
    ui.until_text("goes for good. This cannot be undone");
    ui.until_text("There now ");
    assert_eq!(ui.find("confirm-ok").and_then(|e| e.disabled()), Some(true));
    ui.press("enter");
    ui.settle();
    assert_eq!(ui.fake.content(MEDIA, DAWN).unwrap(), live);
    ui.input("harbour-dawn.png");
    ui.press("enter");
    ui.until_text("Restored harbour-dawn.png");
    assert_ne!(ui.fake.content(MEDIA, DAWN).unwrap(), live);
}

#[gpui_kit::test]
fn what_cannot_be_undone_is_marked_in_every_question_that_deletes(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    // What can come back is told, without the mark.
    select(&mut ui, "buoy.gif");
    ui.press("cmd-backspace");
    ui.until("the consequence", |w, _| w.try_find("fact-undo").is_some());
    assert!(ui.find("ask-warning").is_none());
    ui.press("escape");
    over(&mut ui);
    ui.fake.change_bucket(
        MEDIA,
        json!({"versioning": {"enabled": false}, "softDeletePolicy": {"retentionDurationSeconds": "0"}}),
    );
    ui.press("cmd-r");
    ui.settle();
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden).times(1));
    ui.press("cmd-backspace");
    ui.until("the mark", |w, _| w.try_find("ask-warning").is_some());
    ui.click("ask-ok");
    ui.until_text("1 failed");
    // Trying again after a while in read-only is a new question, with the same mark.
    set_editing(&mut ui, false);
    ui.click_label("Try again");
    ui.click_label("Switch editing on");
    ui.until_text("Delete buoy.gif?");
    ui.until("the mark", |w, _| w.try_find("confirm-warning").is_some());
    ui.press("escape");
    over(&mut ui);
    // A single older version.
    select(&mut ui, "harbour-dawn.png");
    ui.press("space");
    ui.click_label("Versions");
    let all = versions(&mut ui);
    ui.click_label(&all[1]);
    ui.click("version-delete");
    ui.until_text("Delete an older version of harbour-dawn.png?");
    ui.until("the mark", |w, _| w.try_find("confirm-warning").is_some());
}

#[gpui_kit::test]
fn a_bucket_that_does_not_exist_is_told_before_anything_starts(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    select(&mut ui, "02/");
    move_to(&mut ui, "gs://northwind-does-not-exist/x/");
    ui.click("ask-ok");
    ui.until_text("There is no bucket named northwind-does-not-exist.");
    assert_eq!(ui.find("ask-ok").and_then(|e| e.disabled()), Some(true));
    assert_eq!(ui.fake.count("rewriteTo"), 0);
    // Another address, and it goes on.
    ui.press("cmd-a");
    ui.input("gs://northwind-new-and-empty/x/");
    ready(&mut ui, "ready to move");
    submit(&mut ui);
    ui.until_text("Moved 02 to gs://northwind-new-and-empty/x/");
}

#[gpui_kit::test]
fn a_move_that_left_the_old_file_says_so_and_only_removes_that(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden).times(1));
    select(&mut ui, "summary.csv");
    move_to(&mut ui, "gs://northwind-data-lake-raw/models/");
    submit(&mut ui);
    ui.until_text("1 file was copied, but the old one is still there");
    ui.until_text("2026/summary.csv: Copied, but the old file could not be removed. You don't have access");
    let copies = ui.fake.count("rewriteTo");
    ui.click_label("Try again");
    ui.until_text("Moved summary.csv to gs://northwind-data-lake-raw/models/");
    // With its size, although that was copied by the first try.
    ui.until_text(&bytes(ui.fake.content(RAW, "models/summary.csv").unwrap().len() as u64));
    assert_eq!(ui.fake.count("rewriteTo"), copies, "the copy is not made again");
    assert!(ui.fake.content(INVOICES, "2026/summary.csv").is_none());
    assert!(ui.fake.content(RAW, "models/summary.csv").is_some());
}

#[gpui_kit::test]
fn an_address_of_a_file_that_is_not_there_says_so(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.press("cmd-f");
    ui.input("gs://northwind-invoices-eu/2026/nope.txt");
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/2026/");
    ui.until_text("There is no nope.txt in 2026");
    // A folder may be written without its last /.
    ui.press("cmd-f");
    ui.input("gs://northwind-invoices-eu/2026");
    ui.press("enter");
    at(&mut ui, "gs://northwind-invoices-eu/");
    ui.until("the folder", |w, _| {
        let rows = w.find_all_by_role(Role::Row);
        rows.iter()
            .any(|r| r.label() == Some("2026/") && r.selected() == Some(true))
    });
    assert!(!ui.shows("There is no 2026 in"));
}

#[gpui_kit::test]
fn a_replaced_file_is_not_called_lost_where_deleted_files_are_listed(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.fake.put(INVOICES, "2026/summary.csv", "text/csv", "new");
    ui.click("deleted");
    ui.until_text("Nothing deleted here");
    ui.until_text("A file that was replaced is not: select the new one and open its Versions.");
}

#[gpui_kit::test]
fn a_reason_that_many_files_share_is_said_once(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden));
    select(&mut ui, "02/");
    ui.press("cmd-backspace");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("24 failed");
    ui.until_text("24 files: You don't have access to this.");
    ui.until_label("2026/02/invoice-002000.pdf");
    let says = |l: &String| l.contains("You don't have access");
    assert_eq!(ui.labels().iter().filter(|l| says(l)).count(), 1);
}

#[gpui_kit::test]
fn a_failure_in_another_project_names_the_work_and_the_project(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    // Long enough to be in the other project before it ends, also on a busy machine.
    ui.fake.fault(Fault::new("rewriteTo", FaultKind::Slow(4000)));
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden));
    select(&mut ui, "summary.csv");
    move_to(&mut ui, "gs://northwind-new-and-empty/x/");
    submit(&mut ui);
    ui.until_text("Moving summary.csv");
    over(&mut ui);
    ui.press("cmd-p");
    ui.input(STAGING);
    ui.press("enter");
    ui.until_text("Move summary.csv to gs://northwind-new-and-empty/x/: 1 file was copied");
    ui.until_text(". In northwind-prod-4481");
}

#[gpui_kit::test]
fn the_open_bucket_stays_in_view_when_the_strip_appears(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "docs/", cx);
    ui.until_label("42 buckets");
    select(&mut ui, "berth-prices.pdf");
    ui.fake.fault(Fault::new("alt=media", FaultKind::Forbidden));
    for _ in 0..3 {
        ui.press("cmd-d");
        ui.until_text("1 failed");
        over(&mut ui);
    }
    ui.press("cmd-o");
    in_sight(&mut ui, MEDIA);
    ui.press("escape");
    // Larger text makes the rows higher.
    for _ in 0..5 {
        ui.press("cmd-=");
        ui.settle();
    }
    ui.press("cmd-o");
    in_sight(&mut ui, MEDIA);
}

// After the third review

#[gpui_kit::test]
fn what_ended_behind_the_question_is_not_called_stopped(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    ui.fake.fault(Fault::new("DELETE", FaultKind::Slow(600)));
    select(&mut ui, "buoy.gif");
    ui.press("cmd-backspace");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("Deleting buoy.gif");
    over(&mut ui);
    ui.press("shift-cmd-e");
    ui.until_text("Stop what is still running?");
    ui.until_text("Deleted buoy.gif");
    ui.press("enter");
    ui.until_text("It was done already, so nothing was stopped");
}

#[gpui_kit::test]
fn files_go_into_a_folder_that_exists_only_after_a_word_about_it(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    select(&mut ui, "02/");
    ui.press("f2");
    ui.until("the rename question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("03");
    ready(&mut ui, "ready to rename");
    ui.press("enter");
    ui.until_text("There is already a folder 03, with 24 files.");
    assert_eq!(ui.fake.count("rewriteTo"), 0, "nothing has begun");
    // Another name has nothing to say, and that is seen without a second press.
    ui.press("cmd-a");
    ui.input("02b");
    ui.until_gone("There is already a folder");
    ui.press("cmd-a");
    ui.input("03");
    ui.until_text("There is already a folder 03, with 24 files.");
    ready(&mut ui, "ready to rename");
    ui.press("enter");
    ui.until_text("Renamed 02");
    assert_eq!(ui.fake.names(INVOICES, "2026/03/").len(), 48);
}

#[gpui_kit::test]
fn a_file_with_the_name_of_a_folder_is_told_before_it_is_made(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    select(&mut ui, "summary.csv");
    move_to(&mut ui, "gs://northwind-invoices-eu/2026/03");
    ready(&mut ui, "ready to move");
    ui.click("ask-ok");
    ui.until_text("There is a folder named 03. This makes a file of that name beside it.");
    ui.until_text("end the address with a /");
    assert_eq!(ui.fake.count("rewriteTo"), 0);
    ui.press("cmd-a");
    ui.input("gs://northwind-invoices-eu/2026/03/");
    ready(&mut ui, "ready to move");
    ui.click("ask-ok");
    ui.until_text("Moved summary.csv");
    assert!(ui.fake.content(INVOICES, "2026/03/summary.csv").is_some());
}

#[gpui_kit::test]
fn half_a_move_is_asked_about_as_what_is_left_of_it(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden).times(1));
    select(&mut ui, "summary.csv");
    move_to(&mut ui, "gs://northwind-data-lake-raw/models/");
    submit(&mut ui);
    ui.until_text("1 file was copied, but the old one is still there");
    set_editing(&mut ui, false);
    ui.click_label("Try again");
    ui.click_label("Switch editing on");
    ui.until_faded();
    ui.until_text("Remove the old summary.csv?");
    ui.until_text("The copy is made already. Only the old file is removed.");
    ui.click("confirm-ok");
    ui.until_text("Moved summary.csv");
}

#[gpui_kit::test]
fn a_message_about_a_failure_goes_when_it_is_tried_again(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    ui.fake.fault(Fault::new("rewriteTo", FaultKind::Slow(2000)));
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden));
    select(&mut ui, "summary.csv");
    move_to(&mut ui, "gs://northwind-new-and-empty/x/");
    submit(&mut ui);
    ui.until_text("Moving summary.csv");
    over(&mut ui);
    ui.press("cmd-p");
    ui.input(STAGING);
    ui.press("enter");
    ui.until("the message", |w, _| w.try_find("notice").is_some());
    ui.fake.clear_faults();
    ui.press("cmd-p");
    ui.input(PROD);
    ui.press("enter");
    ui.until_label("Try again");
    // The message moves up, off the buttons.
    over(&mut ui);
    ui.click_label("Try again");
    ui.until_text("Moved summary.csv");
    over(&mut ui);
    ui.until("no message", |w, _| w.try_find("notice").is_none());
}

#[gpui_kit::test]
fn a_delete_that_could_not_be_counted_asks_for_nothing(cx: &mut TestAppContext) {
    let mut ui = production(INVOICES, "2026/", cx);
    ui.fake.fault(Fault::new(LIST, FaultKind::Forbidden).times(1));
    select(&mut ui, "07/");
    ui.press("cmd-backspace");
    ui.until_text("You don't have access to this");
    assert!(ui.find("fact-undo").is_none());
    ui.with(|w, _| assert!(w.try_find("ask-typed").is_none()));
    // The keyboard is still in the question.
    ui.press("escape");
    ui.until_gone("Delete the folder 07?");
    over(&mut ui);
    ui.fake.fault(Fault::new(LIST, FaultKind::Forbidden).times(1));
    ui.press("cmd-backspace");
    ui.until_text("You don't have access to this");
    ui.click("ask-retry");
    ui.until("the name to type", |w, _| w.try_find("ask-typed").is_some());
    ui.until_label("Undo Can be restored for 7 days");
}

#[gpui_kit::test]
fn a_deleted_folder_comes_back_by_its_button_and_by_its_key(cx: &mut TestAppContext) {
    let mut ui = production(INVOICES, "2026/", cx);
    select(&mut ui, "02/");
    ui.press("cmd-backspace");
    ui.until("the delete question", |w, _| w.try_find("ask-ok").is_some());
    ui.input("02");
    ready(&mut ui, "ready to delete");
    submit(&mut ui);
    ui.until_text("Deleted 02");
    ui.click("deleted");
    ui.until_text("1 folder deleted here");
    select(&mut ui, "02/");
    ui.with(|w, _| assert!(w.try_find("download").is_none(), "nothing to download here"));
    ui.press("cmd-shift-r");
    ui.until_text("Restore the folder 02?");
    ui.press("escape");
    over(&mut ui);
    ui.click("restore");
    ui.until_text("Restore the folder 02?");
    ui.click("confirm-ok");
    ui.until_text("Restored 02");
    assert_eq!(ui.fake.names(INVOICES, "2026/02/").len(), 24);
}

// The toolbar, the tick boxes and the fields of the new look

fn selected(ui: &mut Ui) -> Option<String> {
    ui.settle();
    ui.find("selected").and_then(|e| e.label().map(str::to_string))
}

#[gpui_kit::test]
fn selected_files_turn_the_toolbar_into_their_count(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/05/", cx);
    edit(&mut ui);
    ui.press("down");
    assert_eq!(selected(&mut ui), None, "one row is where the keyboard is");
    ui.press("shift-down");
    ui.press("shift-down");
    assert!(selected(&mut ui).unwrap().starts_with("3 files, "));
    assert!(ui.find("selected-download").is_some() && ui.find("selected-restore").is_none());
    ui.press("escape");
    assert_eq!(selected(&mut ui), None, "Escape brings the toolbar back");
    // Looking for something needs the search box, which the count had covered.
    ui.press("down");
    ui.press("shift-down");
    assert!(selected(&mut ui).unwrap().starts_with("2 files, "));
    ui.press("cmd-f");
    assert_eq!(selected(&mut ui), None);
    ui.input("invoice-00500");
    ui.until("what was found", |w, _| w.find_all_by_role(Role::Row).len() < 12);
    // What is done there is done with all of them.
    ui.press("down");
    assert_eq!(chosen(&mut ui).len(), 1, "the first one, not where one was before");
    ui.press("shift-down");
    ui.click("selected-delete");
    ui.until_text("Delete 2 files");
    ui.press("escape");
    ui.click("clear-selection");
    assert_eq!(selected(&mut ui), None);
}

#[gpui_kit::test]
fn a_row_is_selected_with_its_tick_box(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/05/", cx);
    // The boxes come up under the pointer.
    let tick = |ui: &mut Ui, row: usize| {
        let id = |what: &str| SharedString::from(format!("{what}-{row}"));
        ui.with(|w, cx| w.hover(id("mark"), cx));
        ui.settle();
        ui.with(|w, cx| w.click(id("tick"), cx));
        selected(ui).unwrap()
    };
    assert!(tick(&mut ui, 1).starts_with("1 file, "), "also a single one");
    assert!(tick(&mut ui, 3).starts_with("2 files, "));
    assert!(tick(&mut ui, 1).starts_with("1 file, "), "a second time takes it out");
    let third = ui.find("tick-3").unwrap().label().map(str::to_string);
    assert_eq!(chosen(&mut ui).len(), 1);
    assert_eq!(third, Some(format!("Select {}", chosen(&mut ui)[0])));
    ui.press("down");
    assert_eq!(selected(&mut ui), None, "the arrow keys go on without the boxes");
}

#[gpui_kit::test]
fn files_settings_and_access_show_their_fields_in_one_way(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    let lines = |ui: &mut Ui, of: &str| {
        ui.until(of, |w, _| w.try_find("fact-1").is_some());
        let list = ui.find("facts").unwrap().bounds();
        let (a, b) = (ui.find("fact-0").unwrap(), ui.find("fact-1").unwrap());
        assert_eq!(
            (a.role(), b.role()),
            (Some(Role::ListItem), Some(Role::ListItem)),
            "{of}"
        );
        assert_eq!(
            a.bounds().size.width,
            list.size.width,
            "{of}: a line over the full width"
        );
        assert_eq!(a.bounds().left(), b.bounds().left(), "{of}");
    };
    select(&mut ui, "pier.jpg");
    ui.press("space");
    ui.click_label("Details");
    lines(&mut ui, "the file");
    ui.press("alt-cmd-2");
    ui.until_label("Settings of this bucket");
    lines(&mut ui, "the settings");
    ui.press("alt-cmd-3");
    ui.until_label("Who has access to this bucket");
    lines(&mut ui, "the access");
}

// After the fourth review

#[gpui_kit::test]
fn a_move_never_removes_the_only_copy_when_it_is_tried_again(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    let whole = ui.fake.content(INVOICES, "2026/summary.csv").unwrap();
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden).times(1));
    select(&mut ui, "summary.csv");
    move_to(&mut ui, "gs://northwind-data-lake-raw/models/");
    submit(&mut ui);
    ui.until_text("1 file was copied, but the old one is still there");
    // Somebody writes something else in the place of the copy.
    ui.fake.put(RAW, "models/summary.csv", "text/csv", "not the copy");
    ui.click_label("Try again");
    ui.until_text("The copy is no longer there, so this file was kept.");
    assert_eq!(ui.fake.content(INVOICES, "2026/summary.csv").unwrap(), whole);
    assert_eq!(ui.fake.content(RAW, "models/summary.csv").unwrap(), b"not the copy");
}

#[gpui_kit::test]
fn in_production_trying_a_move_again_asks_before_the_old_file_goes(cx: &mut TestAppContext) {
    let mut ui = production(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden).times(1));
    select(&mut ui, "summary.csv");
    move_to(&mut ui, "gs://northwind-data-lake-raw/models/");
    submit(&mut ui);
    ui.until_text("1 file was copied, but the old one is still there");
    ui.click_label("Try again");
    ui.until_text("Remove the old summary.csv?");
    assert!(ui.fake.content(INVOICES, "2026/summary.csv").is_some());
}

#[gpui_kit::test]
fn a_refused_rename_leaves_its_file_selected(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    edit(&mut ui);
    ui.fake.put(INVOICES, "2026/export.json", "application/json", "{}");
    ui.press("cmd-r");
    ui.until("both files", |w, _| {
        w.find_all_by_role(Role::Row)
            .iter()
            .any(|r| r.label() == Some("export.json"))
    });
    select(&mut ui, "summary.csv");
    ui.press("f2");
    ui.until("the rename question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("export.json");
    ready(&mut ui, "ready to rename");
    submit(&mut ui);
    ui.until_text("1 name exists already");
    loaded(&mut ui);
    ui.settle();
    // The next key would else be meant for one file and hit another.
    assert_eq!(chosen(&mut ui), ["summary.csv"]);
}

#[gpui_kit::test]
fn a_new_name_that_is_a_folder_is_told_first(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    edit(&mut ui);
    select(&mut ui, "summary.csv");
    ui.press("f2");
    ui.until("the rename question", |w, _| w.try_find("ask-ok").is_some());
    ui.press("cmd-a");
    ui.input("03");
    ready(&mut ui, "ready to rename");
    ui.click("ask-ok");
    ui.until_text("There is a folder named 03.");
    assert!(ui.fake.content(INVOICES, "2026/03").is_none());
}

#[gpui_kit::test]
fn the_keys_for_a_file_work_from_its_details_when_they_cover_the_list(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    edit(&mut ui);
    let small = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, small);
    for _ in 0..5 {
        ui.press("cmd-=");
    }
    select(&mut ui, "pier.jpg");
    ui.press("space");
    ui.until("only the details", |w, _| {
        w.try_find("details").is_some() && w.try_find("deep").is_none()
    });
    ui.press("f2");
    ui.until_text("Rename pier.jpg");
    ui.press("escape");
    ui.settle();
    ui.press("cmd-backspace");
    ui.until_text("Delete pier.jpg?");
    // Without the path behind it, the question says where the file is.
    ui.until_text("In gs://northwind-media-assets/photos/");
}

#[gpui_kit::test]
fn taking_away_the_last_protection_in_production_asks_for_the_bucket(cx: &mut TestAppContext) {
    let settings_of = |ui: &mut Ui| {
        ui.press("alt-cmd-2");
        ui.until("the settings", |w, _| w.try_find("facts").is_some());
    };
    // Soft delete, in a bucket without versions.
    let mut ui = production(INVOICES, "", cx);
    settings_of(&mut ui);
    change(&mut ui, "Class, soft delete, public access and labels…");
    ui.click("edit-choice-1");
    ui.click_label("Off");
    ui.until_text("nothing that is deleted from now on can come back");
    assert_eq!(ui.find("edit-save").and_then(|e| e.disabled()), Some(true));
    // All of it fits in a small window too, with the buttons in sight.
    let small = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, small);
    ui.settle();
    let save = ui.find("edit-save").expect("Save").bounds();
    assert!(save.bottom() < gpui_kit::px(690.), "out of sight: {save:?}");
    fill(&mut ui, "Type northwind-invoices-eu to go on", INVOICES);
    ui.settle();
    assert_ne!(ui.find("edit-save").and_then(|e| e.disabled()), Some(true));
}

#[gpui_kit::test]
fn versioning_goes_off_in_production_only_with_the_name_when_nothing_else_protects(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.change_bucket(MEDIA, json!({"softDeletePolicy": {"retentionDurationSeconds": "0"}}));
    let mut s = settings(PROD, json!({"place": {"bucket": MEDIA, "folder": ""}}));
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, fake, cx);
    loaded(&mut ui);
    edit(&mut ui);
    ui.press("alt-cmd-2");
    ui.until("the settings", |w, _| w.try_find("facts").is_some());
    change(&mut ui, "Turn versioning off…");
    ui.until_text("Soft delete is off too, so such a file is gone at once, for good.");
    assert_eq!(ui.find("confirm-ok").and_then(|e| e.disabled()), Some(true));
    ui.press("enter");
    ui.settle();
    assert_eq!(ui.fake.bucket(MEDIA)["versioning"]["enabled"], true);
    ui.input(MEDIA);
    ui.click("confirm-ok");
    ui.until_text("Versioning: Off.");
}

#[gpui_kit::test]
fn a_folder_has_its_pages_left_its_search_in_the_middle_and_upload_right(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    let header = ui.find("files-header").expect("the header").bounds();
    let tabs = ui.find("bucket-pages").unwrap().bounds();
    let search = ui.find("folder-search").expect("the search").bounds();
    let upload = ui.find("upload").unwrap().bounds();
    for (name, part) in [("tabs", tabs), ("search", search), ("upload", upload)] {
        assert!(header.contains(&part.center()), "{name} stands in the header");
    }
    assert!(tabs.right() < search.left() && search.right() < upload.left());
    let off = search.center().x - header.center().x;
    assert!(off.abs() < gpui_kit::px(2.), "the search is {off:?} from the middle");
    let path = ui.find("way").expect("the path").bounds();
    assert!(path.top() >= header.bottom(), "the path has its own line below");
}

#[gpui_kit::test]
fn the_upload_button_and_the_columns_stay_where_they_are(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    edit(&mut ui);
    let place = |ui: &mut Ui| ui.find("deleted").unwrap().bounds();
    let before = place(&mut ui);
    ui.click("deleted");
    ui.settle();
    assert_eq!(place(&mut ui), before, "a second click on the same place switches back");
    assert_eq!(ui.find("upload").and_then(|e| e.disabled()), Some(true));
}

#[gpui_kit::test]
fn the_columns_stay_while_one_looks_for_a_bucket(cx: &mut TestAppContext) {
    let mut ui = bucket_page(cx);
    let place = |ui: &mut Ui| {
        ui.with(|w, _| {
            let heads = w.find_all_by_role(Role::ColumnHeader);
            let left = |h: &gpui_kit::test::ElementSnapshot| f32::from(h.bounds().left());
            heads.iter().map(left).collect::<Vec<_>>()
        })
    };
    let before = place(&mut ui);
    // What is left has only short names.
    ui.input("backups");
    ui.until("fewer", |w, _| w.find_all_by_role(Role::Row).len() < 6);
    ui.settle();
    assert_eq!(place(&mut ui), before);
}

// Restore after a delete

/// What the line in the strip says about the newest job.
fn strip(ui: &mut Ui, id: &str) -> String {
    ui.find(id)
        .and_then(|e| e.label().map(str::to_string))
        .unwrap_or_default()
}

fn delete(ui: &mut Ui, name: &str) {
    select(ui, name);
    ui.press("cmd-backspace");
    ready(ui, "ready to delete");
    submit(ui);
    over(ui);
}

#[gpui_kit::test]
fn deleted_files_come_back_from_the_strip_with_one_click(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    let before = ui.fake.names(INVOICES, "2026/01/");
    delete(&mut ui, "summary.csv");
    ui.until_text("Deleted summary.csv");
    delete(&mut ui, "01/");
    ui.until_text("Deleted 01");
    ui.until_label("Restore");
    let says = strip(&mut ui, "transfer-2");
    assert!(says.contains("Can be restored until "), "{says}");
    assert!(ui.fake.names(INVOICES, "2026/01/").is_empty());

    ui.click_label("Restore");
    ui.until_text("Restored 01");
    assert!(ui.find("confirm-ok").is_none(), "nothing is asked");
    assert_eq!(ui.fake.names(INVOICES, "2026/01/"), before);
    assert!(
        ui.fake.content(INVOICES, "2026/summary.csv").is_none(),
        "only what this delete took"
    );
    ui.settle();
    assert!(!ui.labels().iter().any(|l| l == "Restore"), "a restore offers none");
}

#[gpui_kit::test]
fn an_older_version_comes_back_from_the_strip(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    let before = ui.fake.content(MEDIA, "robots.txt");
    delete(&mut ui, "robots.txt");
    ui.until_label("Restore");
    let says = strip(&mut ui, "transfer-1");
    assert!(says.contains("Kept as an older version"), "{says}");
    ui.click_label("Restore");
    ui.until_text("Restored robots.txt");
    assert_eq!(ui.fake.content(MEDIA, "robots.txt"), before);
}

#[gpui_kit::test]
fn nothing_is_offered_for_a_file_that_is_gone_for_good(cx: &mut TestAppContext) {
    let mut ui = folder(RAW, "", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    ui.fake.put(RAW, "a-note.txt", "text/plain", "hello");
    ui.press("cmd-r");
    ui.until_label("a-note.txt");
    delete(&mut ui, "a-note.txt");
    ui.until_text("Deleted a-note.txt");
    let says = strip(&mut ui, "transfer-1");
    assert!(!says.contains("restored") && !says.contains("Kept"), "{says}");
    assert!(!ui.labels().iter().any(|l| l == "Restore"));
}

#[gpui_kit::test]
fn a_delete_that_partly_worked_brings_back_what_it_took(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    let before = ui.fake.names(INVOICES, "2026/01/");
    ui.fake.fault(Fault::new("DELETE", FaultKind::Forbidden).times(1));
    delete(&mut ui, "01/");
    ui.until_text("Deleted 23 files");
    ui.until_text("1 failed");
    assert_eq!(ui.fake.names(INVOICES, "2026/01/").len(), 1);
    ui.click_label("Restore");
    ui.until_text("Restored 23 files");
    assert_eq!(ui.fake.names(INVOICES, "2026/01/"), before);
    // It has been used, and what failed can still be tried.
    ui.settle();
    assert!(!ui.labels().iter().any(|l| l == "Restore"));
    ui.click_label("Try again");
    ui.until_label("Restore");
    ui.click_label("Restore");
    ui.until_text("Restored 1 file");
    assert_eq!(ui.fake.names(INVOICES, "2026/01/"), before);
    let again = ui.labels().into_iter().find(|l| l.contains("already"));
    assert_eq!(again, None, "what came back before is not tried again");
}

#[gpui_kit::test]
fn restoring_never_replaces_a_newer_file_without_a_question(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    delete(&mut ui, "summary.csv");
    ui.until_label("Restore");
    ui.fake.put(INVOICES, "2026/summary.csv", "text/csv", "newer");
    ui.click_label("Restore");
    ui.until_text("1 name exists already, and was left alone");
    assert_eq!(
        ui.fake.content(INVOICES, "2026/summary.csv").as_deref(),
        Some(&b"newer"[..])
    );
    ui.click_label("Replace");
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
}

#[gpui_kit::test]
fn deleted_files_come_back_from_the_message_in_another_project(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    let before = ui.fake.names(INVOICES, "2026/01/");
    // Long enough to be in the other project before it ends, also on a busy machine.
    ui.fake.fault(Fault::new("DELETE", FaultKind::Slow(4000)).times(1));
    delete(&mut ui, "01/");
    ui.until_text("Deleting 01");
    ui.press("cmd-p");
    ui.input(STAGING);
    ui.press("enter");
    ui.until_text("Deleted 01. Can be restored until ");
    ui.until_text("In northwind-prod-4481");
    assert!(ui.fake.names(INVOICES, "2026/01/").is_empty());
    ui.click("notice-action");
    ui.until_text("Restored 01");
    assert_eq!(ui.fake.names(INVOICES, "2026/01/"), before);
    assert!(ui.find("confirm-ok").is_none(), "nothing is asked");
}

#[gpui_kit::test]
fn restoring_asks_first_when_editing_was_switched_off(cx: &mut TestAppContext) {
    let mut ui = folder(INVOICES, "2026/", cx);
    ui.until_label("42 buckets");
    edit(&mut ui);
    delete(&mut ui, "summary.csv");
    ui.until_label("Restore");
    ui.cx
        .update(|cx| gcloud_ui::state::AppState::set_editing(cx, PROD, false));
    ui.settle();
    ui.click_label("Restore");
    ui.until_text("Switch editing on for northwind-prod-4481?");
    assert!(ui.fake.content(INVOICES, "2026/summary.csv").is_none());
    ui.click_label("Switch editing on");
    ui.until_text("Restored summary.csv");
    assert!(ui.fake.content(INVOICES, "2026/summary.csv").is_some());
}

#[gpui_kit::test]
fn an_upload_shows_what_goes_up(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    edit(&mut ui);
    let picture = ui.fake.content(MEDIA, DAWN).unwrap();
    let film = ui.fake.content(MEDIA, "video/harbour.mp4").unwrap();
    let dir = made(&[
        ("dawn-2.png", &picture),
        ("harbour-2.mp4", &film),
        ("notes.txt", b"words"),
        ("broken.png", b"no picture"),
    ]);
    let ask = |ui: &mut Ui, names: &[&str]| {
        ui.press("cmd-u");
        let paths = names.iter().map(|n| dir.join(n)).collect();
        ui.cx.simulate_path_prompt_response(|_| Some(paths));
        ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    };
    let picture = |ui: &mut Ui| ui.find("confirm-picture").and_then(|e| e.label().map(str::to_string));
    let close = |ui: &mut Ui| {
        ui.press("escape");
        ui.until_faded();
    };
    ask(&mut ui, &["dawn-2.png"]);
    ui.until_text("Upload dawn-2.png?");
    ui.until("the picture", |w, _| w.try_find("confirm-picture").is_some());
    assert_eq!(picture(&mut ui).as_deref(), Some("dawn-2.png"));
    close(&mut ui);
    // A film shows a moment of it, and how long it is.
    ask(&mut ui, &["harbour-2.mp4"]);
    ui.until_text("harbour-2.mp4, 0:0");
    close(&mut ui);
    // What has no picture, or can't be read as one, leaves no empty space.
    for none in ["notes.txt", "broken.png"] {
        ask(&mut ui, &[none]);
        ui.until("no picture", |w, _| w.try_find("confirm-picture").is_none());
        assert!(ui.find("confirm-files").is_none(), "the title names it");
        close(&mut ui);
    }
    ask(&mut ui, &["dawn-2.png", "notes.txt"]);
    ui.until_text("Upload 2 files?");
    ui.until_text("dawn-2.png ");
    assert!(ui.fake.content(MEDIA, "photos/dawn-2.png").is_none());
}

#[gpui_kit::test]
fn a_delete_shows_the_picture_that_is_on_the_screen_already(cx: &mut TestAppContext) {
    let mut ui = folder(MEDIA, "photos/", cx);
    edit(&mut ui);
    select(&mut ui, "harbour-dawn.png");
    ui.press("cmd-backspace");
    ready(&mut ui, "the question");
    assert!(ui.find("ask-picture").is_none(), "nothing is loaded for it");
    assert!(ui.find("ask-says").is_none(), "the title names it");
    ui.press("escape");
    ui.until_faded();
    ui.press("space");
    ui.until("the preview", |w, _| w.try_find("picture").is_some());
    ui.press("cmd-backspace");
    ui.until("the picture", |w, _| w.try_find("ask-picture").is_some());
    ui.press("escape");
    ui.until_faded();
    // Another question about the same file is not about how it looks.
    ui.press("alt-cmd-c");
    ui.until("the copy question", |w, _| w.try_find("ask-ok").is_some());
    assert!(ui.find("ask-picture").is_none());
}

#[gpui_kit::test]
fn the_name_of_a_fact_says_what_it_means_and_your_own_fields_say_they_are_yours(cx: &mut TestAppContext) {
    let mut ui = looking(MEDIA, "photos/harbour-dawn.png", cx);
    ui.click_label("Details");
    ui.until_label("Address: gs://northwind-media-assets/photos/harbour-dawn.png");
    let down = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-600.)));
    let said = |ui: &mut Ui| {
        (0..40)
            .filter_map(|i| ui.find(&format!("fact-{i}-name")))
            .map(|f| {
                (
                    f.label().unwrap_or_default().to_string(),
                    f.description().map(str::to_string),
                )
            })
            .collect::<Vec<_>>()
    };
    let top = said(&mut ui);
    let of = |all: &[(String, Option<String>)], name: &str| {
        all.iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, d)| d.clone())
            .unwrap_or_default()
    };
    assert!(of(&top, "Name").starts_with("The full name"), "{top:#?}");
    ui.with(|w, cx| w.scroll("facts", down, cx));
    ui.settle();
    let below = said(&mut ui);
    assert_eq!(
        of(&below, "photographer"),
        "A field of your own on this file.",
        "{below:#?}"
    );
}

/// The app in a folder, shown as columns: what a new user sees.
fn columns<'a>(bucket: &str, folder: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
    let spot = json!({"place": {"bucket": bucket, "folder": folder}});
    let mut s = settings(PROD, spot.clone());
    s.set_tool_state(PROD, "storage", json!({"spot": spot}));
    Ui::start(s, None, FakeCloud::start(), cx)
}

/// What stands in the column of this level, from the top of the bucket.
fn column(ui: &mut Ui, level: usize) -> Vec<String> {
    ui.with(|w, _| {
        let Some(within) = w.try_find(format!("column-{level}")) else {
            return vec![];
        };
        let within = within.bounds();
        let mut all = w.find_all_by_role(Role::ListItem);
        all.retain(|e| within.contains(&e.bounds().center()));
        all.sort_by(|a, b| a.bounds().top().partial_cmp(&b.bounds().top()).unwrap());
        all.iter().filter_map(|e| e.label().map(str::to_string)).collect()
    })
}

#[gpui_kit::test]
fn folders_stand_side_by_side(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.until_label("2026");
    assert_eq!(column(&mut ui, 0), ["2026"]);
    let inside = column(&mut ui, 1);
    assert_eq!(&inside[..2], ["01", "02"]);
    assert!(inside.contains(&"summary.csv".to_string()), "{inside:?}");

    // A folder opens in the next column, and the ones before stay.
    ui.click("col-1-02");
    ui.until_label("invoice-002000.pdf");
    assert_eq!(column(&mut ui, 0), ["2026"]);
    assert_eq!(column(&mut ui, 1)[1], "02");
    assert_eq!(column(&mut ui, 2).len(), 24);
}

#[gpui_kit::test]
fn a_switch_changes_to_the_list_and_is_remembered(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    assert!(ui.labels_of(Role::Row).iter().all(|r| r.is_empty()));
    ui.click_label("List");
    ui.until("the table", |w, _| {
        w.try_find("files-loaded").is_some() && !w.find_all_by_role(Role::Row).is_empty()
    });
    assert!(column(&mut ui, 0).is_empty());
    let kept = ui.settings().tool_state(PROD, "storage").cloned().unwrap();
    assert_eq!(kept["list"], json!(true));
}

#[gpui_kit::test]
fn the_arrows_move_between_and_inside_columns(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.press("down");
    assert_eq!(chosen(&mut ui), ["01"]);
    // The folder under the cursor shows what is in it.
    ui.until_label("invoice-001000.pdf");
    ui.press("down");
    ui.until_label("invoice-002000.pdf");
    ui.press("right");
    ui.until("the month", |w, _| {
        w.try_find("way")
            .is_some_and(|e| e.label() == Some("gs://northwind-invoices-eu/2026/02/"))
    });
    ui.until("its first file", |w, _| {
        w.find_all_by_role(Role::ListItem)
            .iter()
            .any(|e| e.selected() == Some(true))
    });
    assert_eq!(chosen(&mut ui), ["invoice-002000.pdf"]);
    ui.press("shift-down");
    assert_eq!(chosen(&mut ui), ["invoice-002000.pdf", "invoice-002001.pdf"]);
    ui.press("left");
    ui.until("back", |w, _| {
        w.try_find("way")
            .is_some_and(|e| e.label() == Some("gs://northwind-invoices-eu/2026/"))
    });
    ui.until("the month is marked", |w, _| {
        w.find_all_by_role(Role::ListItem)
            .iter()
            .any(|e| e.selected() == Some(true) && e.label() == Some("02"))
    });
}

#[gpui_kit::test]
fn a_file_in_a_column_opens_on_the_right(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.click_label("export.json");
    ui.until("the details", |w, _| w.try_find("details").is_some());
    assert_eq!(chosen(&mut ui), ["export.json"]);
    // Space puts them away and brings them back.
    ui.press("space");
    ui.until("no details", |w, _| w.try_find("details").is_none());
    ui.press("space");
    ui.until("the details", |w, _| w.try_find("details").is_some());
}

#[gpui_kit::test]
fn the_details_are_the_last_column_and_fill_what_is_left(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.click_label("export.json");
    ui.until("the details", |w, _| w.try_find("details").is_some());
    ui.settle();
    let grip = ui.find("column-grip-1").unwrap().bounds();
    let details = ui.find("details").unwrap().bounds();
    let window = ui.with(|w, _| w.viewport_size());
    let gap = details.left() - grip.right();
    assert!(
        gap >= gpui_kit::px(0.) && gap < gpui_kit::px(2.),
        "{gap:?} between the columns and the details"
    );
    let rest = window.width - details.right();
    assert!(rest < gpui_kit::px(2.), "{rest:?} left empty");
}

#[gpui_kit::test]
fn cmd_and_shift_select_within_a_column(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/01/", cx);
    ui.until_label("invoice-001000.pdf");
    let click = |ui: &mut Ui, name: &str, held: gpui_kit::Modifiers| {
        let id = SharedString::from(format!("col-2-{name}"));
        ui.with(|w, cx| w.click_with_modifiers(id, held, cx));
        ui.settle();
    };
    click(&mut ui, "invoice-001001.pdf", Default::default());
    click(&mut ui, "invoice-001003.pdf", gpui_kit::Modifiers::shift());
    assert_eq!(
        chosen(&mut ui),
        ["invoice-001001.pdf", "invoice-001002.pdf", "invoice-001003.pdf"]
    );
    click(&mut ui, "invoice-001002.pdf", gpui_kit::Modifiers::command());
    assert_eq!(chosen(&mut ui), ["invoice-001001.pdf", "invoice-001003.pdf"]);
}

#[gpui_kit::test]
fn long_names_are_cut_in_the_middle_and_columns_can_be_widened(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    let names = [
        "settlement-report-northwind-marketplace-EUR-2026-12-28-final.csv",
        "settlement-report-northwind-marketplace-USD-2026-12-28-final.csv",
    ];
    for name in names {
        fake.put(INVOICES, &format!("reports/{name}"), "text/csv", "a,b\n");
    }
    let spot = json!({"place": {"bucket": INVOICES, "folder": "reports/"}});
    let mut s = settings(PROD, spot.clone());
    s.set_tool_state(PROD, "storage", json!({"spot": spot}));
    let mut ui = Ui::start(s, None, fake, cx);
    // The whole name is what is read out, however it is cut.
    ui.until_label(names[0]);
    let shown: Vec<String> = ui.labels_of(Role::Label);
    let cut: Vec<&String> = shown
        .iter()
        .filter(|t| t.starts_with("settl") && t.contains('…'))
        .collect();
    assert_eq!(cut.len(), 2, "{shown:?}");
    assert_ne!(cut[0], cut[1], "two files must not look the same");

    let width = |ui: &mut Ui| f32::from(ui.find("column-1").unwrap().bounds().size.width);
    let before = width(&mut ui);
    let from = ui.find("column-grip-1").unwrap().bounds().center();
    ui.with(|w, cx| w.drag(from, from + gpui_kit::point(gpui_kit::px(120.), gpui_kit::px(0.)), cx));
    ui.settle();
    let after = width(&mut ui);
    assert!(after > before + 80., "{before} {after}");
}

#[gpui_kit::test]
fn a_folder_without_a_name_is_still_shown_in_a_column(cx: &mut TestAppContext) {
    let mut ui = columns("northwind-media-assets", "", cx);
    ui.until_label("photos");
    assert_eq!(column(&mut ui, 0)[0], "/");
    ui.click_label("/");
    ui.until_label("leading slash.txt");
}

#[gpui_kit::test]
fn refreshing_reads_every_column_again(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.fake.put(INVOICES, "2027/new.txt", "text/plain", "x");
    ui.press("cmd-r");
    ui.until_label("2027");
}

#[gpui_kit::test]
fn a_search_and_a_sort_are_shown_in_the_list(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.press("cmd-f");
    ui.input("summ");
    ui.until("a table", |w, _| !w.find_all_by_role(Role::Row).is_empty());
    assert!(column(&mut ui, 0).is_empty());
    ui.press("escape");
    ui.until_label("export.json");
    assert_eq!(column(&mut ui, 0), ["2026"]);
    // A sort belongs to the list; the columns are by name.
    ui.click_label("List");
    ui.until("the size column", |w, _| w.try_find("sort-Size").is_some());
    ui.click("sort-Size");
    ui.click("sort-Size");
    ui.click_label("Columns");
    ui.until_label("export.json");
    let names = column(&mut ui, 1);
    assert_eq!(names[12..], ["broken.json", "export.json", "summary.csv"]);
}

#[gpui_kit::test]
fn the_switch_is_also_a_command(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.press("cmd-k");
    ui.input("files as a list");
    ui.until_text("Show files as a list");
    ui.press("enter");
    ui.until("a table", |w, _| !w.find_all_by_role(Role::Row).is_empty());
    ui.press("cmd-k");
    ui.input("in columns");
    ui.until_text("Show files in columns");
    ui.press("enter");
    ui.until("columns", |w, _| w.try_find("column-0").is_some());
}

/// The row of this name is inside the area of the columns, not off to a side of it.
fn in_view(ui: &mut Ui, level: usize, name: &str) -> bool {
    let id = format!("col-{level}-{name}");
    ui.with(|w, _| {
        let (Some(area), Some(row)) = (w.try_find("columns"), w.try_find(id)) else {
            return false;
        };
        let (area, row) = (area.bounds(), row.bounds());
        row.left() >= area.left() && row.right() <= area.right() && row.bottom() <= area.bottom()
    })
}

#[gpui_kit::test]
fn the_details_and_a_small_window_leave_the_chosen_file_in_view(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.put(INVOICES, "a/b/c/d/deep.csv", "text/csv", "a,b\n");
    let spot = json!({"place": {"bucket": INVOICES, "folder": "a/b/c/d/"}});
    let mut s = settings(PROD, spot.clone());
    s.set_tool_state(PROD, "storage", json!({"spot": spot}));
    let mut ui = Ui::start(s, None, fake, cx);
    ui.until_label("deep.csv");
    ui.press("down");
    ui.press("space");
    ui.settle();
    assert!(in_view(&mut ui, 4, "deep.csv"), "beside the details");
    let small = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, small);
    ui.settle();
    assert!(in_view(&mut ui, 4, "deep.csv"), "in a small window");
}

#[gpui_kit::test]
fn left_in_the_first_column_stays_in_the_bucket(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "", cx);
    ui.until_label("2026");
    ui.press("left");
    ui.settle();
    assert_eq!(column(&mut ui, 0), ["2026"]);
}

#[gpui_kit::test]
fn the_view_buttons_say_what_is_shown(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.press("cmd-f");
    ui.input("summ");
    ui.until("a table", |w, _| !w.find_all_by_role(Role::Row).is_empty());
    let pressed = |ui: &mut Ui, name: &str| {
        ui.with(|w, _| {
            let tabs = w.find_all_by_role(Role::Tab);
            tabs.iter()
                .any(|t| t.label() == Some(name) && t.selected() == Some(true))
        })
    };
    assert!(pressed(&mut ui, "List"), "a table is on screen");
    assert!(!pressed(&mut ui, "Columns"));
    ui.click_label("Columns");
    ui.until("the columns", |w, _| w.try_find("column-0").is_some());
    assert!(pressed(&mut ui, "Columns"));
}

#[gpui_kit::test]
fn an_address_pasted_into_move_takes_the_place_of_the_old_one(cx: &mut TestAppContext) {
    let mut ui = columns(INVOICES, "2026/", cx);
    ui.until_label("export.json");
    ui.press("down");
    ui.press("cmd-alt-m");
    let refused = "There are two addresses in one: keep only one gs://";
    ui.until("the question", |w, _| w.try_find("confirm-ok").is_some());
    ui.click("confirm-ok");
    ui.until("the box", |w, _| w.try_find("ask-bucket").is_some());
    ui.settle();
    ui.input("gs://northwind-exports/keep/");
    ui.settle();
    assert!(!ui.shows("invoices-eu/2026/gs:"), "the old address is gone");
    ui.press("right");
    ui.input("gs://northwind-exports/");
    ui.settle();
    assert!(ui.shows(refused), "{:?}", ui.labels());
}

#[gpui_kit::test]
fn the_buckets_start_with_their_search_and_count_below(cx: &mut TestAppContext) {
    let mut ui = buckets(PROD, FakeCloud::start(), cx);
    ui.until("the page", |w, _| w.try_find("bucket-count").is_some());
    let search = ui.find("buckets-toolbar").unwrap().bounds();
    let count = ui.find("bucket-count").unwrap().bounds();
    assert!(
        count.top() > search.bottom() + gpui_kit::px(100.),
        "{count:?} {search:?}"
    );
}

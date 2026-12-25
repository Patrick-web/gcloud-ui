//! The Cloud Storage tool as a user meets it: a real window, real key presses, a fake cloud over HTTP.

mod support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind, PROD, STAGING};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use serde_json::json;
use support::{Ui, settings_for};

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
    s.set_tool_state(project, "storage", json!({"spot": spot}));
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
fn folder<'a>(bucket: &str, folder: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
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
        let rows = w.find_all_by_role(Role::Row);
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

fn select(ui: &mut Ui, name: &str) {
    ui.click_role(Role::Row, name);
}

// Buckets

#[gpui_kit::test]
fn every_page_of_buckets_is_listed_and_one_is_found_by_typing(cx: &mut TestAppContext) {
    let mut ui = buckets(PROD, FakeCloud::start(), cx);
    ui.until_label("42 buckets");
    ui.until_label("northwind-backups-archive, europe-west1, Archive");
    ui.press("cmd-o");
    ui.input("media");
    ui.press("enter");
    at(&mut ui, "gs://northwind-media-assets/");
    // The list shows the others again, around this one.
    ui.until("the other buckets", |w, _| w.find_all_by_role(Role::ListItem).len() > 5);
    let marked = ui.with(|w, _| w.find("bucket-northwind-media-assets").selected());
    assert_eq!(marked, Some(true));
    // The keyboard is in the files.
    ui.press("down");
    assert_eq!(chosen(&mut ui), ["/"]);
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
    let first = names(&mut ui);
    at(&mut ui, "gs://northwind-invoices-eu/2026/");
    assert!(!first.is_empty());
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
fn looking<'a>(bucket: &str, name: &str, cx: &'a mut TestAppContext) -> Ui<'a> {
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
    ui.until_label("photographer: M. Okafor");
    let all = ui.labels_of(Role::ListItem);
    let size = all.iter().find(|l| l.starts_with("Size: ")).unwrap();
    assert!(size.contains("KB, ") && size.ends_with(" bytes"), "{size}");
    let changed = all.iter().find(|l| l.starts_with("Changed: ")).unwrap();
    assert!(
        changed.contains(", 2026-") && changed.ends_with("ago"),
        "exact as well: {changed}"
    );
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
    let said = ui
        .find("files-chosen")
        .and_then(|e| e.label().map(str::to_string))
        .unwrap();
    assert!(said.starts_with("3 files, ") && said.ends_with(" selected"), "{said}");
    ui.press("cmd-c");
    let text = ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap();
    assert_eq!(text.lines().count(), 3);
    assert!(text.starts_with("2026/05/") && text.contains('\t'), "{text}");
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
    ui.until_text("Downloaded 1 file");
    assert_eq!(on_disk(&dir), ["pier 2.jpg", "pier.jpg"]);
    assert_eq!(std::fs::read(dir.join("pier.jpg")).unwrap(), b"mine");
    ui.press("cmd-d");
    ui.click_label("Replace");
    ui.until_gone("exists already");
    ui.until_text("Downloaded 1 file");
    assert_ne!(std::fs::read(dir.join("pier.jpg")).unwrap(), b"mine");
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
    ui.until_text("Downloaded 2 files");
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
    ui.click_label("Switch editing on");
    let dir = made(&[
        ("new/a.txt", b"one"),
        ("new/deep/b.json", b"{}"),
        ("solo.csv", b"a,b\n"),
    ]);
    ui.press("cmd-u");
    let paths = vec![dir.join("new"), dir.join("solo.csv")];
    ui.cx.simulate_path_prompt_response(|_| Some(paths));
    ui.until_label("To gs://northwind-media-assets/photos/");
    ui.until_label("new/a.txt\nnew/deep/b.json\nsolo.csv");
    assert!(ui.shows("Upload 3 files, 9 B?"));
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
    ui.until_label("photos/pier.jpg: exists already");
    assert_eq!(ui.fake.content(MEDIA, "photos/pier.jpg").unwrap(), before);
    ui.click_label("Skip");
    ui.until_gone("exists already");
    upload(&mut ui, vec![dir.join("pier.jpg")]);
    ui.click_label("Replace");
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
    ui.until_text("Upload 1 file, 6 B?");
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

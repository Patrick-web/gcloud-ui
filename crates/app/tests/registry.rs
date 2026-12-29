//! Artifact Registry as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::registry::LONG_IMAGE;
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, PROD};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Role, TestAppContext};
use serde_json::json;
use support::{Ui, settings_for};

const CENTRAL: &str = "locations/us-central1/repositories";

fn settings(project: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("registry".into());
    // Never into the real Downloads folder.
    s.download_folder = Some(tempfile::tempdir().unwrap().keep().display().to_string());
    s
}

fn start<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    Ui::start(settings(project), None, fake, cx)
}

/// The repositories of a project, read.
fn open<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = start(project, fake, cx);
    ui.until("the repositories", |w, _| {
        w.try_find("repository-count").is_some() && w.try_find("refreshing").is_none()
    });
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

fn clipboard(ui: &mut Ui) -> String {
    ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

/// Waits until this part of the path bar, or this count, is there.
fn until_id(ui: &mut Ui, id: &'static str) {
    ui.until(id, |w, _| {
        w.try_find(id).is_some() && w.try_find("refreshing").is_none()
    });
}

/// Opens a row by its name, with the keyboard.
fn enter(ui: &mut Ui, name: &str) {
    ui.click_role(Role::Row, name);
    ui.press("enter");
}

#[gpui_kit::test]
fn the_repositories_of_every_location_are_listed(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    assert_eq!(rows(&mut ui), ["libs-go", "libs-npm", "services", "tooling", "web"]);
    assert_eq!(says(&mut ui, "repository-count"), "5 repositories");
    for part in [
        "Images of the backend services",
        "Docker",
        "Python",
        "europe-west1",
        "us-central1",
        "48.2 GB",
        "Updated",
    ] {
        assert!(ui.shows(part), "{part}");
    }
    assert!(ui.shows("Read just now"));
    assert!(ui.shows("This tool only reads"));
}

#[gpui_kit::test]
fn the_keyboard_opens_the_tool_and_it_comes_back_where_it_was(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-5");
    until_id(&mut ui, "repository-count");
    enter(&mut ui, "services");
    until_id(&mut ui, "package-count");
    let settings = ui.settings();
    assert_eq!(settings.last_tool.as_deref(), Some("registry"));
    let kept = settings.tool_state(PROD, "registry").cloned().unwrap_or_default();
    assert_eq!(kept["place"]["repository"], json!("europe-west1/services"));
}

#[gpui_kit::test]
fn one_location_that_fails_is_named_and_the_others_are_shown(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(CENTRAL, FaultKind::Forbidden));
    let mut ui = open(PROD, fake, cx);
    assert_eq!(rows(&mut ui), ["libs-go", "libs-npm", "services", "web"]);
    assert_eq!(says(&mut ui, "repository-count"), "At least 4 repositories");
    let bar = says(&mut ui, "registry-missed");
    assert!(bar.contains("us-central1"), "{bar}");
    ui.fake.clear_faults();
    ui.click_label("Try again");
    ui.until_gone("us-central1 could not");
    until_id(&mut ui, "repository-count");
    assert_eq!(says(&mut ui, "repository-count"), "5 repositories");
}

#[gpui_kit::test]
fn a_repository_is_found_by_any_part_of_its_name(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    // The keyboard is in the search at the start.
    ui.input("IBS");
    assert_eq!(rows(&mut ui), ["libs-go", "libs-npm"]);
    assert_eq!(says(&mut ui, "repository-count"), "2 of 5 repositories");
    ui.press("cmd-a");
    ui.input("zzz");
    assert!(ui.shows("No repository matches"));
    ui.press("escape");
    assert_eq!(rows(&mut ui).len(), 5);
}

#[gpui_kit::test]
fn a_project_without_repositories_says_what_the_service_is_for(cx: &mut TestAppContext) {
    let mut ui = start(EMPTY, FakeCloud::start(), cx);
    ui.until_text("No repositories");
    assert!(ui.shows("keeps the images and packages you build"));
    ui.click("copy-create");
    assert_eq!(
        clipboard(&mut ui),
        format!(
            "gcloud artifacts repositories create NAME --repository-format=docker --location=europe-west1 --project={EMPTY}"
        )
    );
}

#[gpui_kit::test]
fn without_permission_the_role_to_ask_for_is_named(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/locations", FaultKind::Forbidden));
    let mut ui = start(PROD, fake, cx);
    ui.until_text("You can't list repositories");
    assert!(says(&mut ui, "explanation").contains("Artifact Registry Reader"));
    assert!(says(&mut ui, "needed").contains("artifactregistry.repositories.list"));
    ui.click("barred-copy");
    let message = clipboard(&mut ui);
    assert!(message.contains("roles/artifactregistry.reader"), "{message}");
    assert!(message.contains(PROD), "{message}");
}

#[gpui_kit::test]
fn a_failed_read_says_what_went_wrong_and_never_looks_empty(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/locations", FaultKind::Unavailable));
    let mut ui = start(PROD, fake, cx);
    ui.until("the failure", |w, _| w.try_find("registry-error").is_some());
    assert!(!ui.shows("No repositories"));
    ui.fake.clear_faults();
    ui.click_label("Try again");
    until_id(&mut ui, "repository-count");
}

#[gpui_kit::test]
fn a_repository_opens_to_its_packages_and_the_path_leads_back(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "services");
    until_id(&mut ui, "package-count");
    assert_eq!(
        rows(&mut ui),
        ["checkout-api", "invoice-render", "notify", "orders-worker"]
    );
    ui.until_text("18.4 GB");
    for part in ["Image", "Versions", "214", "Last push"] {
        assert!(ui.shows(part), "{part}");
    }
    assert_eq!(says(&mut ui, "package-count"), "4 packages");
    assert!(ui.find("path-repository").is_some());
    // Escape goes up, as the path does.
    ui.press("escape");
    until_id(&mut ui, "repository-count");
    assert!(ui.find("path-repository").is_none());
}

#[gpui_kit::test]
fn a_repository_of_very_many_images_says_at_least(cx: &mut TestAppContext) {
    let mut ui = open(fakecloud::FLOOD, FakeCloud::start(), cx);
    enter(&mut ui, "builds");
    until_id(&mut ui, "package-count");
    ui.until_text("At least");
}

#[gpui_kit::test]
fn sizes_that_can_not_be_read_are_said_to_be_missing(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/dockerImages", FaultKind::Unavailable));
    let mut ui = open(PROD, fake, cx);
    enter(&mut ui, "services");
    until_id(&mut ui, "package-count");
    ui.until("the bar", |w, _| w.try_find("sizes-missing").is_some());
    assert_eq!(rows(&mut ui).len(), 4);
    assert!(!ui.shows("18.4 GB"));
    ui.fake.clear_faults();
    ui.click_label("Try again");
    ui.until_text("18.4 GB");
}

#[gpui_kit::test]
fn packages_of_other_formats_show_a_name_and_a_time(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "libs-npm");
    until_id(&mut ui, "package-count");
    assert_eq!(rows(&mut ui), ["@northwind/money", "@northwind/ui"]);
    assert!(ui.shows("Package") && !ui.shows("Versions"));
}

#[gpui_kit::test]
fn the_settings_of_a_repository_are_written_out(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "services");
    until_id(&mut ui, "package-count");
    ui.click_role(Role::Tab, "Settings");
    for part in [
        "Docker",
        "europe-west1",
        "48.2 GB",
        "europe-west1-docker.pkg.dev/northwind-prod-4481/services",
        "Images of the backend services",
        "Keeps the newest 20 of each package",
        "older than 30 days",
    ] {
        assert!(ui.shows(part), "{part}");
    }
}

#[gpui_kit::test]
fn a_long_name_is_listed_whole(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "web");
    until_id(&mut ui, "package-count");
    assert!(rows(&mut ui).contains(&LONG_IMAGE.to_string()));
    assert!(rows(&mut ui).contains(&"team/tools/migrator".to_string()));
}

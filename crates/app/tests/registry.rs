//! Artifact Registry as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::registry::LONG_IMAGE;
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, PROD, STAGING};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Role, TestAppContext};
use serde_json::json;
use support::{Ui, settings_for};

const CENTRAL: &str = "locations/us-central1/repositories";

fn settings(project: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("registry".into());
    // What a table shows is tested in the list. The columns have tests of their own.
    s.set_tool_state(project, "registry", json!({ "list": true }));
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

/// Goes to a package of a repository, both by the keyboard.
fn open_package<'a>(
    project: &str,
    repository: &str,
    package: &str,
    fake: FakeCloud,
    cx: &'a mut TestAppContext,
) -> Ui<'a> {
    let mut ui = open(project, fake, cx);
    enter(&mut ui, repository);
    until_id(&mut ui, "package-count");
    enter(&mut ui, package);
    until_id(&mut ui, "version-count");
    ui
}

fn checkout<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    open_package(PROD, "services", "checkout-api", FakeCloud::start(), cx)
}

#[gpui_kit::test]
fn a_package_opens_to_its_versions_newest_first_with_tags_or_untagged(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    assert_eq!(says(&mut ui, "version-count"), "214 versions, newest first");
    let rows = rows(&mut ui);
    assert_eq!(rows[..4], ["latest, v2.41.0", "v2.40.3", "v2.40.2", "untagged"]);
    for part in ["9f2c41aa7b0e", "88.4 MB", "Pushed"] {
        assert!(ui.shows(part), "{part}");
    }
    assert!(ui.find("path-package").is_some());
    ui.press("escape");
    until_id(&mut ui, "package-count");
}

#[gpui_kit::test]
fn a_version_is_found_by_part_of_a_tag_or_digest(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.input("hotfix");
    assert_eq!(rows(&mut ui), ["hotfix-timeout"]);
    assert_eq!(says(&mut ui, "version-count"), "1 of 214 versions");
    ui.press("escape");
    ui.input("1b7de0");
    assert_eq!(rows(&mut ui), ["v2.40.3"]);
    ui.press("escape");
    ui.input("nothing-like-this");
    assert!(ui.shows("No version matches"));
}

#[gpui_kit::test]
fn a_version_opens_a_panel_with_its_facts_and_a_pull_command(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    enter(&mut ui, "latest, v2.41.0");
    let image = "europe-west1-docker.pkg.dev/northwind-prod-4481/services/checkout-api";
    assert_eq!(says(&mut ui, "version-command"), format!("docker pull {image}:v2.41.0"));
    for part in ["latest, v2.41.0", "sha256:9f2c41aa7b0e", "88.4 MB", "Pushed"] {
        assert!(ui.shows(part), "{part}");
    }
    ui.click_label("Copy pull command");
    assert_eq!(clipboard(&mut ui), format!("docker pull {image}:v2.41.0"));
    ui.click_role(Role::Tab, "By digest");
    assert!(says(&mut ui, "version-command").starts_with(&format!("docker pull {image}@sha256:9f2c41")));
    ui.click_label("Copy pull command");
    assert!(clipboard(&mut ui).contains("@sha256:9f2c41"));
}

#[gpui_kit::test]
fn arrows_move_through_versions_with_the_panel_open_and_escape_closes_then_goes_up(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("down");
    ui.press("enter");
    let first = says(&mut ui, "version-command");
    ui.press("down");
    let second = says(&mut ui, "version-command");
    assert_ne!(first, second);
    assert!(second.ends_with(":v2.40.3"), "{second}");
    ui.press("escape");
    assert!(ui.find("version-command").is_none());
    assert!(ui.find("version-count").is_some());
    ui.press("escape");
    until_id(&mut ui, "package-count");
}

#[gpui_kit::test]
fn a_package_of_another_language_gives_its_install_command(cx: &mut TestAppContext) {
    let mut ui = open_package(PROD, "libs-npm", "@northwind/ui", FakeCloud::start(), cx);
    ui.press("down");
    ui.press("enter");
    let command = says(&mut ui, "version-command");
    assert!(command.starts_with("npm install @northwind/ui@"), "{command}");
    assert!(command.contains("europe-west1-npm.pkg.dev"), "{command}");
    assert!(ui.find("version-by").is_none(), "there is no digest to pull by");
    ui.click_label("Copy install command");
    assert_eq!(clipboard(&mut ui), command);
}

#[gpui_kit::test]
fn another_format_copies_the_name_of_the_version_and_guesses_no_command(cx: &mut TestAppContext) {
    let mut ui = open_package(STAGING, "libs-java", "northwind:ledger", FakeCloud::start(), cx);
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "close-panel");
    assert!(ui.find("version-command").is_none());
    ui.click_label("Copy version name");
    let name = clipboard(&mut ui);
    assert!(name.ends_with("/packages/northwind:ledger/versions/1.4.0"), "{name}");
}

#[gpui_kit::test]
fn refreshing_keeps_the_versions_on_screen_and_says_when_it_fails(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.fake.fault(Fault::new("/versions", FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("registry-stale").is_some());
    assert_eq!(says(&mut ui, "version-count"), "214 versions, newest first");
    assert_eq!(rows(&mut ui)[0], "latest, v2.41.0");
}

#[gpui_kit::test]
fn a_slow_read_can_be_stopped(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/versions", FaultKind::Slow(60_000)));
    let mut ui = open(PROD, fake, cx);
    enter(&mut ui, "services");
    until_id(&mut ui, "package-count");
    enter(&mut ui, "checkout-api");
    ui.until("grey rows", |w, _| w.try_find("Loading versions").is_some());
    ui.press("escape");
    assert!(ui.shows("Loading was cancelled"));
}

#[gpui_kit::test]
fn versions_sort_by_size_and_go_into_a_file(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.click_role(Role::ColumnHeader, "Size");
    ui.settle();
    let biggest = rows(&mut ui)[0].clone();
    ui.click_role(Role::ColumnHeader, "Size");
    ui.settle();
    assert_ne!(rows(&mut ui)[0], biggest);
    ui.press("cmd-shift-s");
    ui.until_text("Exported");
    let folder = ui.settings().download_folder.clone().unwrap();
    let file = std::fs::read_dir(folder).unwrap().next().unwrap().unwrap().path();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().next(), Some("Tags,Digest,Size in bytes,Pushed"));
    assert_eq!(text.lines().count(), 215);
}

#[gpui_kit::test]
fn nothing_in_the_tool_changes_anything(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("down");
    ui.press("enter");
    ui.press("cmd-r");
    ui.settle();
    let requests = ui.fake.requests();
    let registry: Vec<_> = requests.iter().filter(|r| r.contains("artifactregistry")).collect();
    assert!(!registry.is_empty());
    assert!(registry.iter().all(|r| r.starts_with("GET ")), "{registry:?}");
}

#[gpui_kit::test]
fn a_search_that_hides_the_open_version_closes_its_panel(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    enter(&mut ui, "latest, v2.41.0");
    ui.click_role(Role::TextInput, "Find a tag or digest");
    ui.input("hotfix");
    assert!(
        ui.find("version-command").is_none(),
        "it would be about another version"
    );
}

#[gpui_kit::test]
fn old_rows_stay_on_screen_while_a_refresh_reads(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.fake.fault(Fault::new("/versions", FaultKind::Slow(60_000)));
    ui.press("cmd-r");
    ui.settle();
    assert!(rows(&mut ui).contains(&"v2.40.3".to_string()));
    assert!(ui.find("Loading versions").is_none(), "grey rows would hide them");
}

#[gpui_kit::test]
fn refresh_reads_again_and_says_when_it_last_read(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    let asked = |ui: &Ui| {
        let requests = ui.fake.requests();
        requests.iter().filter(|r| r.contains("/versions?")).count()
    };
    let before = asked(&ui);
    ui.press("cmd-r");
    ui.until("a second read", |w, _| w.try_find("refreshing").is_none());
    ui.settle();
    assert!(asked(&ui) > before);
    assert!(ui.shows("Read just now"));
}

#[gpui_kit::test]
fn repositories_sort_by_size_and_go_into_a_file(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.click_role(Role::ColumnHeader, "Size");
    ui.click_role(Role::ColumnHeader, "Size");
    ui.settle();
    assert_eq!(rows(&mut ui)[0], "services");
    ui.click_role(Role::ColumnHeader, "Repository");
    ui.settle();
    assert_eq!(rows(&mut ui)[0], "libs-go");
}

#[gpui_kit::test]
fn a_version_with_many_tags_lists_them_all(cx: &mut TestAppContext) {
    let ui = &mut open_package(PROD, "web", LONG_IMAGE, FakeCloud::start(), cx);
    assert!(rows(ui)[0].contains("customer-preview"), "{:?}", rows(ui));
}

#[gpui_kit::test]
fn slow_repositories_and_packages_can_be_stopped_too(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/dockerImages", FaultKind::Slow(60_000)));
    fake.fault(Fault::new("/packages", FaultKind::Slow(60_000)));
    let mut ui = open(PROD, fake, cx);
    enter(&mut ui, "services");
    ui.until("grey rows", |w, _| w.try_find("Loading packages").is_some());
    ui.press("escape");
    assert!(ui.shows("Loading was cancelled"));

    ui.fake.fault(Fault::new("/locations", FaultKind::Slow(60_000)));
    ui.press("escape");
    ui.press("cmd-r");
    ui.settle();
    assert!(rows(&mut ui).contains(&"tooling".to_string()), "old rows stay");
}

#[gpui_kit::test]
fn command_e_exports_the_list(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("cmd-e");
    ui.until_text("Exported 214 versions");
}

#[gpui_kit::test]
fn the_search_everywhere_offers_the_export_of_this_page(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("cmd-k");
    ui.input("export");
    ui.settle();
    ui.press("enter");
    ui.until_text("Exported 214 versions");
}

#[gpui_kit::test]
fn the_search_everywhere_finds_images_and_tags_that_were_read(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("escape");
    until_id(&mut ui, "package-count");
    ui.press("escape");
    until_id(&mut ui, "repository-count");
    ui.press("cmd-k");
    ui.input("invoice-render");
    ui.settle();
    ui.press("enter");
    until_id(&mut ui, "version-count");
    assert!(ui.find("path-package").is_some());

    // The tags of the package on screen.
    ui.press("cmd-k");
    ui.input("v1.");
    ui.settle();
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("version-command").is_some());
}

#[gpui_kit::test]
fn the_search_everywhere_copies_the_pull_command_of_the_open_version(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("down");
    ui.press("enter");
    ui.press("cmd-k");
    ui.input("copy pull");
    ui.settle();
    ui.press("enter");
    assert!(clipboard(&mut ui).starts_with("docker pull "), "{}", clipboard(&mut ui));
}

#[gpui_kit::test]
fn copying_a_command_says_so(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("down");
    ui.press("enter");
    ui.click_label("Copy pull command");
    ui.until_text("Copied the pull command");
}

#[gpui_kit::test]
fn arrows_still_move_after_the_panel_was_used(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("down");
    ui.press("enter");
    ui.click_role(Role::Tab, "By digest");
    let first = says(&mut ui, "version-command");
    ui.press("down");
    let second = says(&mut ui, "version-command");
    assert_ne!(first, second);
    ui.click_label("Copy pull command");
    ui.press("down");
    assert_ne!(says(&mut ui, "version-command"), second);
}

#[gpui_kit::test]
fn the_menu_of_a_version_copies_its_command_and_its_digest(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("down");
    ui.press("shift-f10");
    ui.click_label("Copy pull command");
    assert!(clipboard(&mut ui).starts_with("docker pull "), "{}", clipboard(&mut ui));
    ui.press("shift-f10");
    ui.click_label("Copy digest");
    assert!(clipboard(&mut ui).starts_with("sha256:"), "{}", clipboard(&mut ui));
}

#[gpui_kit::test]
fn newest_first_is_only_said_while_it_is_true(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.click_role(Role::ColumnHeader, "Size");
    ui.settle();
    assert_eq!(says(&mut ui, "version-count"), "214 versions");
}

#[gpui_kit::test]
fn leaving_a_slow_page_stops_its_read(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.fake.fault(Fault::new("/versions", FaultKind::Slow(60_000)));
    ui.press("cmd-r");
    ui.settle();
    ui.click("path-repository");
    ui.until("no more reading", |w, _| w.try_find("refreshing").is_none());
}

#[gpui_kit::test]
fn a_go_module_is_installed_by_its_version_with_a_v(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "libs-go");
    until_id(&mut ui, "package-count");
    ui.press("down");
    ui.press("enter");
    until_id(&mut ui, "version-count");
    ui.press("down");
    ui.press("enter");
    let command = says(&mut ui, "version-command");
    assert!(command.contains("@v1."), "{command}");
}

/// The app as it opens again on the versions of an image, while a request fails.
fn reopened_while<'a>(path: &str, kind: FaultKind, cx: &'a mut TestAppContext) -> Ui<'a> {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(path, kind));
    let mut settings = settings_for(PROD);
    settings.last_tool = Some("registry".into());
    let place = json!({"repository": "europe-west1/services", "package": "checkout-api"});
    settings.set_tool_state(PROD, "registry", json!({ "place": place }));
    Ui::start(settings, None, fake, cx)
}

#[gpui_kit::test]
fn a_remembered_repository_that_cant_be_read_says_why(cx: &mut TestAppContext) {
    let mut ui = reopened_while("/locations", FaultKind::Unavailable, cx);
    ui.until("the failure", |w, _| w.try_find("registry-error").is_some());
    assert!(!ui.shows("This repository could not be found"));
    ui.fake.clear_faults();
    ui.click("registry-error-action");
    until_id(&mut ui, "version-count");
}

#[gpui_kit::test]
fn the_search_everywhere_finds_a_digest_and_keeps_what_was_read(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("escape");
    until_id(&mut ui, "package-count");
    ui.press("cmd-k");
    ui.input("v2.41");
    ui.press("enter");
    until_id(&mut ui, "version-command");
    ui.press("escape");
    ui.press("escape");
    until_id(&mut ui, "package-count");
    ui.press("cmd-k");
    ui.input("sha256:9f2c41aa");
    ui.press("enter");
    until_id(&mut ui, "version-command");
}

#[gpui_kit::test]
fn the_search_everywhere_copies_the_command_of_the_selected_row(cx: &mut TestAppContext) {
    let mut ui = checkout(cx);
    ui.press("down");
    ui.press("cmd-k");
    ui.input("copy pull");
    ui.press("enter");
    ui.until_text("Copied the pull command");
}

/// How often a button with these words is on screen.
fn buttons(ui: &mut Ui<'_>, label: &str) -> usize {
    let wanted = format!("Button {label}");
    ui.labels().into_iter().filter(|l| *l == wanted).count()
}

#[gpui_kit::test]
fn a_first_read_without_a_connection_is_told_once(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new("artifactregistry", FaultKind::DropAfter));
    enter(&mut ui, "web");
    ui.until("the failure", |w, _| w.try_find("registry-error").is_some());
    assert_eq!(buttons(&mut ui, "Try again"), 1, "{:#?}", ui.labels());
    assert!(!ui.shows("Version counts and sizes could not be read"));
}

#[gpui_kit::test]
fn a_failed_refresh_of_packages_is_told_once(cx: &mut TestAppContext) {
    let mut ui = open(PROD, FakeCloud::start(), cx);
    enter(&mut ui, "services");
    until_id(&mut ui, "package-count");
    ui.fake.fault(Fault::new("artifactregistry", FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the failure", |w, _| w.try_find("registry-stale").is_some());
    ui.settle();
    assert_eq!(buttons(&mut ui, "Try again"), 1, "{:#?}", ui.labels());
}

#[gpui_kit::test]
fn a_first_read_is_not_called_a_refresh(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/versions", FaultKind::Slow(60_000)));
    let mut ui = open(PROD, fake, cx);
    enter(&mut ui, "services");
    until_id(&mut ui, "package-count");
    enter(&mut ui, "checkout-api");
    ui.until_text("checkout-api");
    assert!(!ui.shows("Refreshing"), "{:#?}", ui.labels());
}

fn in_columns<'a>(cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut s = settings(PROD);
    s.set_tool_state(PROD, "registry", json!({}));
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    until_id(&mut ui, "repository-count");
    ui
}

/// `last` stands after `column` and fills the page to its right edge.
fn fills(ui: &mut Ui, column: &'static str, last: &'static str) {
    let column = ui.find(column).unwrap_or_else(|| panic!("no {column}")).bounds();
    let last = ui.find(last).unwrap_or_else(|| panic!("no {last}")).bounds();
    let page = ui.find("registry-bar").unwrap().bounds();
    let gap = last.left() - column.right();
    assert!(
        gap >= gpui_kit::px(0.) && gap < gpui_kit::px(12.),
        "{gap:?} between them"
    );
    let left_over = page.right() - last.right();
    assert!(left_over < gpui_kit::px(2.), "{left_over:?} left over at the right");
}

#[gpui_kit::test]
fn each_level_is_a_column_beside_the_one_before_and_a_version_fills_the_rest(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    assert!(ui.find("column-0").is_some(), "columns are the default");
    assert!(ui.labels_of(Role::ColumnHeader).is_empty(), "there is no table");
    ui.click_role(Role::Row, "services");
    until_id(&mut ui, "package-count");
    assert!(ui.find("column-1").is_some(), "the packages beside the repositories");
    ui.click_role(Role::Row, "checkout-api");
    until_id(&mut ui, "version-count");
    assert!(ui.find("column-2").is_some(), "the versions beside the packages");
    ui.click_role(Role::Row, "latest, v2.41.0");
    ui.until("the panel", |w, _| w.try_find("version-command").is_some());
    fills(&mut ui, "column-2", "version-panel");
    // Another repository, straight from the first column.
    ui.click_role(Role::Row, "web");
    until_id(&mut ui, "package-count");
    assert!(ui.find("version-panel").is_none() && ui.find("column-2").is_none());
}

#[gpui_kit::test]
fn the_list_is_one_click_away_and_stays(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    ui.click_label("List");
    ui.until("the table", |w, _| w.try_find("column-0").is_none());
    assert!(!ui.labels_of(Role::ColumnHeader).is_empty());
    ui.click_role(Role::Row, "services");
    ui.press("enter");
    until_id(&mut ui, "package-count");
    assert!(ui.find("column-0").is_none(), "kept on the next page");
    ui.click_label("Columns");
    ui.until("columns again", |w, _| w.try_find("column-1").is_some());
}

#[gpui_kit::test]
fn the_page_of_a_package_has_the_shared_header_with_the_count_below(cx: &mut TestAppContext) {
    let mut ui = open_package(PROD, "services", "checkout-api", FakeCloud::start(), cx);
    let at = |ui: &mut Ui, id: &str| ui.find(id).unwrap_or_else(|| panic!("no {id}")).bounds();
    let (bar, name) = (at(&mut ui, "registry-bar"), at(&mut ui, "registry-bar-name"));
    let count = at(&mut ui, "version-count");
    assert!(count.top() >= name.bottom(), "below the name");
    assert!(count.bottom() <= bar.bottom(), "inside the header");
    assert_eq!(says(&mut ui, "registry-bar-name"), "checkout-api");
}

#[gpui_kit::test]
fn in_a_small_window_the_columns_scroll_and_nothing_covers_them(cx: &mut TestAppContext) {
    let mut ui = in_columns(cx);
    let small = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, small);
    ui.click_role(Role::Row, "services");
    until_id(&mut ui, "package-count");
    ui.click_role(Role::Row, "checkout-api");
    until_id(&mut ui, "version-count");
    ui.click_role(Role::Row, "latest, v2.41.0");
    until_id(&mut ui, "version-command");
    ui.settle();
    // The last column of the lists ends where the details begin.
    fills(&mut ui, "column-2", "version-panel");
}

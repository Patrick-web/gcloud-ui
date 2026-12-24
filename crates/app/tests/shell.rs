//! The shell as a user meets it: a real window, real key presses, a fake cloud over HTTP.

mod support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind};
use gpui_kit::{Role, TestAppContext};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use support::{Ui, settings_for};

const PROD: &str = fakecloud::PROD;
const STAGING: &str = fakecloud::STAGING;

/// A made-up gcloud whose login state is the content of a file.
fn gcloud(dir: &Path, state: &str) -> PathBuf {
    let file = dir.join("login");
    std::fs::write(&file, state).unwrap();
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fake-gcloud/gcloud");
    let path = dir.join("gcloud");
    let script = format!(
        "#!/bin/sh\nFAKE_GCLOUD_LOGIN_SECONDS=0 FAKE_GCLOUD_STATE='{}' exec '{}' \"$@\"\n",
        file.display(),
        real.display()
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[gpui_kit::test]
fn the_app_lists_spanner_instances_of_the_last_project(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    assert!(ui.shows("ada@example.com"));
}

#[gpui_kit::test]
fn a_missing_gcloud_leads_to_a_setup_page(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = tools.path().join("gcloud");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_label("Check again");
    ui.click("copy-command");
    let copied = ui.cx.read_from_clipboard().unwrap().text().unwrap();
    assert_eq!(copied, "brew install --cask gcloud-cli");
    // After installing, the same page opens the app.
    gcloud(tools.path(), "in");
    ui.click("check-again");
    ui.until_label("Commerce main");
}

#[gpui_kit::test]
fn signing_in_opens_the_app_without_a_restart(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_label("Sign in with your browser");
    ui.click("copy-command");
    assert_eq!(
        ui.cx.read_from_clipboard().unwrap().text().unwrap(),
        "gcloud auth login"
    );
    ui.click("sign-in");
    ui.until_label("Commerce main");
}

#[gpui_kit::test]
fn checking_again_notices_a_login_made_in_the_terminal(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_label("Check again");
    std::fs::write(tools.path().join("login"), "in").unwrap();
    ui.click("check-again");
    ui.until_label("Commerce main");
}

#[gpui_kit::test]
fn an_expired_session_keeps_the_data_and_offers_the_way_back(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    ui.fake.fault(Fault::new("spanner", FaultKind::Expired));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| {
        use gpui_kit::test::TestWindowExt;
        w.try_find("trouble").is_some()
    });
    assert!(ui.shows("Commerce main"), "loaded data must stay");
    ui.fake.clear_faults();
    ui.click("trouble-action");
    ui.until("the bar to go", |w, _| {
        use gpui_kit::test::TestWindowExt;
        w.try_find("trouble").is_none()
    });
    assert!(ui.shows("Commerce main"));
}

#[gpui_kit::test]
fn cmd_p_finds_a_project_by_part_of_its_name_or_id(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    ui.press("cmd-p");
    ui.input("staging-22");
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(STAGING));
    assert!(ui.shows(&format!("Project {STAGING}")));
}

#[gpui_kit::test]
fn a_favourite_is_set_from_the_switcher_and_comes_first(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    ui.press("cmd-p");
    ui.input("staging-22");
    ui.press("cmd-d");
    assert_eq!(ui.settings().favourites, [STAGING]);
    ui.press("escape");
    ui.press("cmd-p");
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(STAGING), "the favourite is the first row");
}

#[gpui_kit::test]
fn a_failed_project_list_still_takes_a_typed_id(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("projects:search", FaultKind::Forbidden));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_label("Commerce main");
    ui.press("cmd-p");
    ui.until("the retry button", |w, _| {
        use gpui_kit::test::TestWindowExt;
        w.try_find("projects-retry").is_some()
    });
    ui.input("some-other-project");
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some("some-other-project"));
}

#[gpui_kit::test]
fn no_projects_and_no_match_read_differently(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("projects:search", FaultKind::Empty));
    let mut ui = Ui::start(Settings::default(), None, fake, cx);
    ui.until_label("No projects");
    ui.input("Zebra Crossing");
    ui.until_label("No projects");
    ui.fake.clear_faults();
    ui.press("cmd-r");
    ui.until_label("No project matches");
}

#[gpui_kit::test]
fn without_a_project_the_work_area_offers_the_list(cx: &mut TestAppContext) {
    let mut ui = Ui::start(Settings::default(), None, FakeCloud::start(), cx);
    ui.until_text("atlas-services-prod");
    ui.input("prod-4481");
    ui.press("enter");
    ui.until_label("Commerce main");
}

#[gpui_kit::test]
fn a_production_project_is_marked_with_a_word(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    assert!(!ui.shows("Production project"));
    ui.press("cmd-k");
    ui.input("mark as production");
    ui.press("enter");
    assert!(ui.shows("Production project"));
    assert!(ui.settings().is_production(PROD));
    ui.press("cmd-p");
    ui.input("staging-22");
    ui.press("enter");
    assert!(!ui.shows("Production project"), "the mark belongs to one project");
}

#[gpui_kit::test]
fn editing_is_off_until_it_is_confirmed_for_this_project(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    assert!(!ui.can_edit(PROD));
    ui.press("cmd-shift-e");
    assert!(!ui.can_edit(PROD), "opening the question changes nothing");
    ui.press("escape");
    assert!(!ui.can_edit(PROD));
    ui.press("cmd-shift-e");
    ui.until_label("Switch editing on");
    // Enter alone lands on Cancel; saying yes takes a deliberate second key.
    ui.press("tab");
    ui.press("enter");
    assert!(ui.can_edit(PROD));
    assert!(!ui.can_edit(STAGING));
    ui.press("cmd-shift-e");
    assert!(!ui.can_edit(PROD), "switching off needs no question");
}

#[gpui_kit::test]
fn going_back_to_a_project_does_not_load_it_again(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    let path = format!("projects/{PROD}/instances");
    assert_eq!(ui.fake.count(&path), 1);
    for (typed, expect) in [("staging-22", STAGING), ("prod-4481", PROD)] {
        ui.press("cmd-p");
        ui.input(typed);
        ui.press("enter");
        assert_eq!(ui.project().as_deref(), Some(expect));
    }
    assert!(ui.shows("Commerce main"));
    assert_eq!(ui.fake.count(&path), 1);
}

#[gpui_kit::test]
fn the_palette_finds_tools_projects_and_actions(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    ui.press("cmd-k");
    ui.input("shortcuts");
    ui.press("enter");
    assert!(ui.find("shortcuts").is_some());
    ui.press("escape");
    assert!(ui.find("shortcuts").is_none());
    ui.press("cmd-k");
    ui.input("northwind stag");
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(STAGING));
}

#[gpui_kit::test]
fn escape_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    let before = ui.with(|w, cx| w.focused(cx));
    for keys in ["cmd-k", "cmd-p", "cmd-,", "cmd-/"] {
        ui.press(keys);
        assert!(ui.with(|w, cx| w.focused(cx)) != before, "{keys} takes the keyboard");
        ui.press("escape");
        assert!(ui.with(|w, cx| w.focused(cx)) == before, "{keys} gives it back");
    }
}

#[gpui_kit::test]
fn zoom_changes_everything_and_is_remembered(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    let rem = |ui: &mut Ui| ui.with(|w, _| f32::from(w.rem_size()));
    let normal = rem(&mut ui);
    ui.press("cmd-=");
    ui.press("cmd-=");
    assert!(rem(&mut ui) > normal);
    assert!(ui.settings().font_size > normal);
    ui.press("cmd--");
    ui.press("cmd-0");
    assert_eq!(rem(&mut ui), normal);
}

#[gpui_kit::test]
fn appearance_is_chosen_in_settings(cx: &mut TestAppContext) {
    use gpui_kit::component::ActiveTheme;
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-,");
    ui.click("appearance-dark");
    assert!(ui.with(|_, cx| cx.theme().mode.is_dark()));
    ui.click("appearance-light");
    assert!(!ui.with(|_, cx| cx.theme().mode.is_dark()));
    ui.click("appearance-system");
    assert_eq!(ui.settings().appearance, cloud_core::settings::Appearance::System);
}

#[gpui_kit::test]
fn changes_reach_the_disk_and_hold_no_token(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    ui.press("cmd-k");
    ui.input("mark as production");
    ui.press("enter");
    let file = ui.dir.path().join("settings.json");
    ui.until("the settings file", |_, _| {
        std::fs::read_to_string(&file).unwrap().contains("\"production\": true")
    });
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("token") && !text.contains("commerce-main"), "{text}");
}

#[gpui_kit::test]
fn a_damaged_settings_file_is_told_and_kept(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.json"), "{ broken").unwrap();
    let mut ui = Ui::start_in(dir, None, FakeCloud::start(), cx);
    ui.until_text("could not be read");
    assert_eq!(
        std::fs::read_to_string(ui.dir.path().join("settings.damaged.json")).unwrap(),
        "{ broken"
    );
}

#[gpui_kit::test]
fn the_console_link_opens_the_same_thing(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("Commerce main");
    ui.press("cmd-shift-o");
    let url = ui.cx.opened_url().unwrap();
    assert!(
        url.starts_with("https://console.cloud.google.com/spanner") && url.ends_with(PROD),
        "{url}"
    );
}

#[gpui_kit::test]
fn an_empty_project_and_a_forbidden_one_read_differently(cx: &mut TestAppContext) {
    let mut ui = Ui::open(fakecloud::EMPTY, cx);
    ui.until_label("No Spanner instances");
    ui.with(|w, cx| {
        use gpui_kit::test::TestWindowExt;
        w.press("cmd-p", cx);
    });
    ui.input(fakecloud::LOCKED);
    ui.press("enter");
    ui.until("the error", |w, _| {
        use gpui_kit::test::TestWindowExt;
        w.try_find("instances-error").is_some()
    });
    let label = ui.find("instances-error").unwrap().label().unwrap().to_string();
    assert!(!label.contains("No Spanner"), "{label}");
}

#[gpui_kit::test]
fn every_shortcut_is_listed(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-/");
    assert_eq!(
        ui.labels_of(Role::Group).iter().filter(|l| *l == "Shortcuts").count(),
        1
    );
}

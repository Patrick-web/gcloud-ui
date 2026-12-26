//! The shell as a user meets it: a real window, real key presses, a fake cloud over HTTP.

mod support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind};
use gcloud_ui::state::AppState;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use support::{Ui, gcloud, settings_for};

const PROD: &str = fakecloud::PROD;
const STAGING: &str = fakecloud::STAGING;

#[gpui_kit::test]
fn the_app_lists_spanner_instances_of_the_last_project(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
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
    ui.until_text("Commerce main, instance");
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
    ui.until_text("Commerce main, instance");
}

#[gpui_kit::test]
fn checking_again_notices_a_login_made_in_the_terminal(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_label("Check again");
    std::fs::write(tools.path().join("login"), "in").unwrap();
    ui.click("check-again");
    ui.until_text("Commerce main, instance");
}

#[gpui_kit::test]
fn an_expired_session_keeps_the_data_and_offers_the_way_back(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.until_text("Northwind Production");
    ui.fake.fault(Fault::new("spanner", FaultKind::Expired));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("trouble").is_some());
    assert!(ui.shows("Commerce main"), "loaded data must stay");
    ui.fake.clear_faults();
    ui.click("trouble-action");
    ui.until("the bar to go", |w, _| w.try_find("trouble").is_none());
    assert!(ui.shows("Commerce main"));
}

#[gpui_kit::test]
fn cmd_p_finds_a_project_by_part_of_its_name_or_id(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-p");
    ui.input("staging-22");
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(STAGING));
    assert!(ui.shows(&format!("Project Northwind Staging, {STAGING}")));
}

#[gpui_kit::test]
fn a_favourite_is_set_from_the_switcher_and_comes_first(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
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
    ui.until_text("Commerce main, instance");
    ui.press("cmd-p");
    ui.until("the retry button", |w, _| w.try_find("projects-retry").is_some());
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
    ui.press("cmd-a");
    ui.input("atlas");
    ui.until_text("atlas-services-prod");
    ui.press("cmd-a");
    ui.input("Zebra Crossing");
    assert!(ui.shows("No project matches"));
}

#[gpui_kit::test]
fn without_a_project_the_work_area_offers_the_list(cx: &mut TestAppContext) {
    let mut ui = Ui::start(Settings::default(), None, FakeCloud::start(), cx);
    ui.until_text("atlas-services-prod");
    ui.input("prod-4481");
    ui.press("enter");
    ui.until_text("Commerce main, instance");
}

#[gpui_kit::test]
fn a_production_project_is_marked_with_a_word(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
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
    let mut ui = Ui::open(STAGING, cx);
    ui.until_text("Commerce main, instance");
    assert!(!ui.can_edit(STAGING));
    ui.press("cmd-shift-e");
    assert!(!ui.can_edit(STAGING), "opening the question changes nothing");
    ui.press("escape");
    assert!(!ui.can_edit(STAGING));
    ui.press("cmd-shift-e");
    ui.until_label("Switch editing on");
    // Enter alone lands on Cancel; saying yes takes a deliberate second key.
    ui.press("tab");
    ui.press("enter");
    assert!(ui.can_edit(STAGING));
    assert!(!ui.can_edit(PROD));
    ui.press("cmd-shift-e");
    assert!(!ui.can_edit(STAGING), "switching off needs no question");
}

#[gpui_kit::test]
fn going_back_to_a_project_does_not_load_it_again(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    let path = format!("projects/{PROD}/instances");
    let lists = |ui: &Ui, path: &str| {
        ui.fake
            .requests()
            .iter()
            .filter(|r| r.contains(path) && !r.contains("/instances/"))
            .count()
    };
    assert_eq!(lists(&ui, &path), 1);
    for (typed, expect) in [("staging-22", STAGING), ("prod-4481", PROD)] {
        ui.press("cmd-p");
        ui.input(typed);
        ui.press("enter");
        assert_eq!(ui.project().as_deref(), Some(expect));
    }
    assert!(ui.shows("Commerce main"));
    assert_eq!(lists(&ui, &path), 1);
}

#[gpui_kit::test]
fn the_palette_finds_tools_projects_and_actions(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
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
    ui.until_text("Commerce main, instance");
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
fn a_theme_is_chosen_works_in_both_modes_and_comes_back(cx: &mut TestAppContext) {
    use cloud_core::settings::{Accent, Appearance};
    use gpui_kit::component::ActiveTheme;
    let mut ui = Ui::open(PROD, cx);
    let green = ui.with(|_, cx| cx.theme().primary);
    ui.press("cmd-,");
    ui.click("accent-violet");
    assert_eq!(ui.settings().accent, Accent::Violet);
    let light = ui.with(|_, cx| cx.theme().primary);
    assert_ne!(light, green);
    ui.click("appearance-dark");
    let dark = ui.with(|_, cx| cx.theme().primary);
    assert_ne!(dark, light);
    ui.with(|_, cx| AppState::save_now(cx));
    let kept = gcloud_ui::store::load(ui.dir.path()).0;
    assert_eq!((kept.accent, kept.appearance), (Accent::Violet, Appearance::Dark));
    let mut ui = Ui::start(kept, None, FakeCloud::start(), ui.cx);
    assert_eq!(ui.with(|_, cx| cx.theme().primary), dark);
}

#[gpui_kit::test]
fn changes_reach_the_disk_and_hold_no_token(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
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
    ui.until_text("Commerce main, instance");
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
        w.press("cmd-p", cx);
    });
    ui.input(fakecloud::LOCKED);
    ui.press("enter");
    ui.until("the error", |w, _| w.try_find("instances-error").is_some());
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

#[gpui_kit::test]
fn one_layer_takes_the_place_of_another_but_never_of_a_question(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("half a word");
    ui.press("cmd-,");
    assert!(ui.find("appearance-dark").is_some());
    ui.press("escape");
    ui.press("cmd-shift-e");
    ui.until_label("Switch editing on");
    ui.press("cmd-k");
    assert!(ui.shows("Switch editing on for"), "the question stays");
    assert!(!ui.shows("Find anything") || ui.find("ok").is_some());
}

#[gpui_kit::test]
fn the_window_comes_back_where_it_was(cx: &mut TestAppContext) {
    let mut s = settings_for(PROD);
    let place = cloud_core::settings::WindowPlace {
        x: 40.,
        y: 60.,
        width: 1100.,
        height: 720.,
    };
    s.window = Some(place);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    let size = ui.with(|w, _| w.window_bounds().get_bounds().size);
    assert_eq!((f32::from(size.width), f32::from(size.height)), (1100., 720.));
}

#[gpui_kit::test]
fn cmd_1_and_the_rail_select_a_tool(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-1");
    ui.click("tool-spanner");
    assert_eq!(ui.settings().last_tool.as_deref(), Some("spanner"));
    ui.press("cmd-9");
    assert!(ui.shows("Commerce main"), "a number without a tool does nothing");
}

#[gpui_kit::test]
fn the_shell_works_without_a_mouse(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    let mut seen = vec![];
    for _ in 0..12 {
        ui.press("tab");
        let focused = ui.with(|w, _| {
            use gpui_kit::test::TestQueryExt;
            let all = w.elements();
            all.iter()
                .find(|e| e.role() == Some(Role::Button) && e.try_focused() == Ok(Some(true)))
                .and_then(|e| e.label().map(str::to_string))
        });
        seen.extend(focused);
    }
    for label in [
        "Project Northwind Production, northwind-prod-4481",
        "Read-only",
        "Find anything",
        "Project and app menu",
        "Spanner",
    ] {
        assert!(
            seen.iter().any(|s| s == label),
            "{label} is reached with Tab; got {seen:?}"
        );
    }
}

#[gpui_kit::test]
fn searching_a_project_in_the_palette_offers_the_project_first(cx: &mut TestAppContext) {
    let mut ui = Ui::open(STAGING, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("staging-22");
    let offered = ui.labels_of(Role::ListBoxOption);
    assert!(
        !offered.iter().any(|l| l.contains("editing")),
        "an action about it is not what was searched: {offered:?}"
    );
    ui.press("enter");
    assert!(!ui.shows("Switch editing on for"));
    assert_eq!(ui.project().as_deref(), Some(STAGING));
}

/// The driver gives full control of the app, so it must never reach a release.
#[test]
fn the_driver_is_off_by_default_and_never_in_a_release() {
    let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let features = manifest
        .split("[features]")
        .nth(1)
        .unwrap()
        .split("\n[")
        .next()
        .unwrap();
    assert!(!features.contains("default"), "{features}");
    assert!(!features.contains("driver-in-release"), "{features}");
    assert!(features.contains("driver = [\"gpui-kit/driver\"]"));
}

// Findings of the first review.

#[gpui_kit::test]
fn taking_the_production_mark_away_asks_first_and_ends_editing(cx: &mut TestAppContext) {
    let mut s = settings_for(PROD);
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-shift-e");
    ui.press("tab");
    ui.press("enter");
    assert!(ui.can_edit(PROD));
    ui.press("cmd-k");
    ui.input("remove the production mark");
    ui.press("enter");
    assert!(ui.settings().is_production(PROD), "nothing happens before the answer");
    assert!(ui.shows(&format!("Remove the production mark from {PROD}?")));
    ui.press("tab");
    ui.press("enter");
    assert!(!ui.settings().is_production(PROD));
    assert!(!ui.can_edit(PROD), "editing has to be switched on again");
}

#[gpui_kit::test]
fn a_search_that_fits_projects_selects_a_project_and_not_an_action(cx: &mut TestAppContext) {
    let mut s = settings_for(STAGING);
    s.set_production(STAGING, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("production");
    ui.press("enter");
    assert!(ui.settings().is_production(STAGING));
    assert!(ui.project().unwrap().contains("prod"), "a project was opened");
}

#[gpui_kit::test]
fn a_failed_refresh_says_so_beside_the_old_data(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    for fault in [FaultKind::Forbidden, FaultKind::Unavailable, FaultKind::BadGateway] {
        ui.fake.fault(Fault::new("spanner", fault));
        ui.press("cmd-r");
        ui.until_text("Showing what was loaded");
        assert!(ui.shows("Commerce main"));
        ui.fake.clear_faults();
        ui.click("instances-stale-action");
        ui.until_gone("Showing what was loaded");
    }
}

#[gpui_kit::test]
fn the_palette_tells_a_loading_and_a_failed_project_list_from_no_match(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("projects:search", FaultKind::Slow(700)));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("ember");
    assert!(ui.shows("Projects are still loading"));
    // They appear by themselves, without typing again.
    ui.until_text("ember-services-prod");
}

#[gpui_kit::test]
fn the_palette_says_that_the_project_list_failed(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("projects:search", FaultKind::Forbidden));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("atlas");
    ui.until_text("The project list did not load");
    ui.fake.clear_faults();
    ui.click("projects-retry");
    ui.until_text("atlas-services-prod");
}

#[gpui_kit::test]
fn the_safety_signs_stay_visible_when_space_is_short(cx: &mut TestAppContext) {
    let long = "harbour-booking-widget-integration-eu-w1";
    let mut s = settings_for(long);
    s.set_production(long, true);
    s.window = Some(cloud_core::settings::WindowPlace {
        x: 0.,
        y: 0.,
        width: 1000.,
        height: 700.,
    });
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("Commerce main, instance");
    for zoom in 0..9 {
        for id in ["production-mark", "editing", "palette", "more"] {
            let e = ui.find(id).unwrap_or_else(|| panic!("{id} at zoom {zoom}"));
            let (left, right) = (f32::from(e.bounds().left()), f32::from(e.bounds().right()));
            assert!(left >= 0. && right <= 1000., "{id} at zoom {zoom}: {left} to {right}");
        }
        let mark = ui.find("production-mark").unwrap().bounds();
        let project = ui.find("project").unwrap().bounds();
        let editing = ui.find("editing").unwrap().bounds();
        let letters = f32::from(project.size.width) / ui.settings().font_size;
        assert!(
            letters >= 12.,
            "zoom {zoom}: the project is no longer readable, {letters} wide"
        );
        assert!(
            project.right() <= mark.left() && mark.right() <= editing.left(),
            "zoom {zoom}: they overlap"
        );
        ui.press("cmd-=");
    }
}

#[gpui_kit::test]
fn a_question_keeps_the_keyboard_whatever_is_pressed(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    for keys in ["cmd-p", "cmd-k", "cmd-,", "cmd-/", "cmd-r"] {
        ui.press("cmd-shift-e");
        ui.press(keys);
        assert!(ui.shows("Switch editing on for"), "{keys}");
        ui.press("escape");
        assert!(!ui.shows("Switch editing on for"), "Escape still works after {keys}");
    }
}

#[gpui_kit::test]
fn the_palette_marks_production_projects(cx: &mut TestAppContext) {
    let mut s = settings_for(STAGING);
    s.set_production(PROD, true);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("northwind");
    ui.until_text("Northwind Production northwind-prod-4481, production");
}

#[gpui_kit::test]
fn a_running_refresh_is_visible_and_can_be_cancelled(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.fake.fault(Fault::new("spanner", FaultKind::Slow(60_000)));
    ui.press("cmd-r");
    assert!(ui.shows("Refreshing"));
    ui.click("cancel-refresh");
    assert!(!ui.shows("Refreshing"));
    assert!(ui.shows("Commerce main"));
}

#[gpui_kit::test]
fn a_slow_first_load_says_so_and_can_be_cancelled(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("spanner", FaultKind::Slow(60_000)));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_label("Loading instances");
    assert!(ui.find("cancel-loading").is_none());
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(5));
    ui.until_text("taking longer than usual");
    ui.click("cancel-loading");
    ui.until_text("Loading was cancelled");
    ui.fake.clear_faults();
    ui.click("load-again");
    ui.until_text("Commerce main, instance");
}

#[gpui_kit::test]
fn waiting_for_the_browser_is_explained_and_can_be_cancelled(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = tools.path().join("gcloud");
    std::fs::write(
        &path,
        "#!/bin/sh\ncase \"$*\" in *login*) exec sleep 60;; esac\necho 'You do not currently have an active account selected.' >&2; exit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_label("Sign in with your browser");
    ui.click("sign-in");
    assert!(ui.shows("Waiting for your browser"));
    assert!(ui.find("sign-in-again").is_some());
    assert!(!ui.shows("Checking your login"), "the status bar tells the same story");
    ui.click("cancel-sign-in");
    assert!(ui.shows("Sign in with your browser"));
}

#[gpui_kit::test]
fn signed_out_the_palette_offers_only_what_works(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_label("Sign in with your browser");
    ui.press("cmd-k");
    let offered = ui.labels_of(Role::ListBoxOption);
    assert!(offered.iter().any(|l| l.starts_with("Sign in")), "{offered:?}");
    assert!(
        !offered.iter().any(|l| l.contains("project") || l.contains("Spanner")),
        "{offered:?}"
    );
    ui.input("sign in");
    ui.press("enter");
    ui.until_text("Commerce main, instance");
}

#[gpui_kit::test]
fn a_project_that_looks_like_production_offers_the_mark_before_editing(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-shift-e");
    assert!(ui.shows("looks like a production project"));
    ui.click("mark-first");
    assert!(ui.settings().is_production(PROD));
    assert!(!ui.can_edit(PROD));
    assert!(!ui.shows("looks like a production project"));
    ui.press("escape");
    ui.press("cmd-p");
    ui.input("staging-22");
    ui.press("enter");
    ui.press("cmd-shift-e");
    assert!(!ui.shows("looks like a production project"));
}

#[gpui_kit::test]
fn cmd_p_and_enter_go_back_to_the_previous_project(cx: &mut TestAppContext) {
    let mut s = settings_for(STAGING);
    s.visit(PROD);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("Commerce main, instance");
    for expect in [STAGING, PROD, STAGING] {
        ui.press("cmd-p");
        ui.press("enter");
        assert_eq!(ui.project().as_deref(), Some(expect));
    }
}

#[gpui_kit::test]
fn a_star_sets_a_favourite_with_the_mouse(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-p");
    ui.input("staging-22");
    let star = format!("star-{STAGING}");
    ui.click(&star);
    assert_eq!(ui.settings().favourites, [STAGING]);
    assert_eq!(ui.project().as_deref(), Some(PROD), "a star does not open the project");
}

#[gpui_kit::test]
fn a_wrong_project_id_is_explained(cx: &mut TestAppContext) {
    let mut ui = Ui::start(Settings::default(), None, FakeCloud::start(), cx);
    ui.until_text("atlas-services-prod");
    ui.input("this-project-id-is-far-too-long-for-it");
    ui.until_text("30 characters");
}

#[gpui_kit::test]
fn names_are_remembered_for_when_the_list_is_missing(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Northwind Production");
    ui.press("cmd-0");
    let settings = ui.settings();
    let fake = FakeCloud::start();
    fake.fault(Fault::new("projects:search", FaultKind::Forbidden));
    let mut ui = Ui::start(settings, None, fake, ui.cx);
    ui.until_text("Commerce main, instance");
    assert!(ui.shows("Project Northwind Production, northwind-prod-4481"));
}

#[gpui_kit::test]
fn one_problem_is_told_once(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("spanner", FaultKind::DropAfter));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until("the error", |w, _| w.try_find("instances-error").is_some());
    assert!(ui.find("trouble").is_none(), "the page says it already");
}

#[gpui_kit::test]
fn the_interface_uses_its_own_font_in_light_and_dark(cx: &mut TestAppContext) {
    use cloud_core::settings::Appearance;
    use gpui_kit::component::Theme;
    let mut ui = Ui::open(PROD, cx);
    for appearance in [Appearance::Light, Appearance::Dark] {
        ui.with(|_, cx| gcloud_ui::theme::apply(appearance, Default::default(), 16., cx));
        let font = ui.with(|_, cx| Theme::global(cx).font_family.clone());
        assert_eq!(font, "Google Sans Flex");
    }
}

// Findings of review round 2.

/// A gcloud whose login state is a file, and whose browser login never finishes.
fn gcloud_with_slow_login(dir: &Path, state: &str) -> PathBuf {
    let path = gcloud(dir, state);
    let script = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, script.replace("LOGIN_SECONDS=0", "LOGIN_SECONDS=60")).unwrap();
    path
}

/// The login is checked at every start, and one types faster than that.
#[gpui_kit::test]
fn what_opens_after_the_login_check_leaves_the_keyboard_to_the_palette(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "in");
    let script = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, script.replacen('\n', "\nsleep 0.5\n", 1)).unwrap();
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.press("cmd-k");
    assert!(!ui.shows("Commerce main"), "the palette was open first");
    ui.until_text("Commerce main, instance");
    ui.input("switch project");
    assert!(ui.shows("Switch project"));
    assert!(!ui.shows("No database matches"), "the words went into the page behind"); // Without the palette, the keys go to the page that came meanwhile. The first Escape takes the words away.
    ui.press("escape");
    ui.press("escape");
    ui.input("zzzz");
    ui.until_text("No database matches");
}

#[gpui_kit::test]
fn enter_twice_never_switches_editing_on(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-shift-e");
    ui.press("enter");
    assert!(ui.settings().is_production(PROD));
    ui.press("enter");
    assert!(!ui.can_edit(PROD));
    ui.cx
        .update(|cx| AppState::edit_settings(cx, |s| s.set_production(PROD, false)));
    ui.press("cmd-shift-e");
    ui.click("mark-first");
    assert!(ui.shows("Switch editing on"), "the question is asked again");
    ui.press("enter");
    assert!(!ui.can_edit(PROD));
    assert!(!ui.shows("Switch editing on"), "Enter pressed Cancel");
}

#[gpui_kit::test]
fn editing_cannot_be_switched_on_while_signed_out(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_label("Sign in with your browser");
    ui.press("cmd-shift-e");
    assert!(!ui.shows("Switch editing on"));
}

#[gpui_kit::test]
fn marking_as_production_switches_editing_off(cx: &mut TestAppContext) {
    let mut ui = Ui::open(STAGING, cx);
    ui.until_text("Commerce main, instance");
    ui.cx.update(|cx| AppState::set_editing(cx, STAGING, true));
    ui.press("cmd-k");
    ui.input("mark as prod");
    ui.press("enter");
    assert!(ui.settings().is_production(STAGING));
    assert!(!ui.can_edit(STAGING));
}

#[gpui_kit::test]
fn there_is_one_login_for_every_project(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud_with_slow_login(tools.path(), "in");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_text("Commerce main, instance");
    std::fs::write(tools.path().join("login"), "expired").unwrap();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    ui.press("cmd-r");
    ui.until_text("session has expired");

    ui.press("cmd-p");
    ui.input("staging-22");
    ui.press("enter");
    ui.until("the sign-in page", |w, _| w.try_find("sign-in").is_some());
    assert!(!ui.shows("already loaded"), "nothing is loaded here");
    ui.click("sign-in");
    assert!(ui.shows("Waiting for your browser"));
    assert!(ui.find("cancel-sign-in").is_some());

    // The first project tells the same, and the way back stays open.
    ui.press("cmd-p");
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(PROD));
    ui.click("trouble-cancel");
    assert!(ui.find("trouble-action").is_some());
}

#[gpui_kit::test]
fn a_login_check_that_hangs_offers_to_check_again(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = tools.path().join("gcloud");
    std::fs::write(&path, "#!/bin/sh\nexec sleep 60\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    assert!(ui.shows("Checking your Google Cloud login"));
    assert!(ui.find("check-again").is_none());
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(5));
    ui.until_text("gcloud is slow to answer");
    ui.click("check-again");
    assert!(!ui.shows("gcloud is slow to answer"), "it counts from the start again");
}

#[gpui_kit::test]
fn the_palette_offers_sign_in_when_the_session_expired(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "in");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_text("Commerce main, instance");
    std::fs::write(tools.path().join("login"), "expired").unwrap();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    ui.press("cmd-r");
    ui.until_text("session has expired");
    ui.press("cmd-k");
    // The tool can hear of it a moment before the check of the login does.
    ui.until("signing in to be offered first", |w, _| {
        let all = w.find_all_by_role(Role::ListBoxOption);
        all.iter().find(|e| e.visible()).and_then(|e| e.label()) == Some("Sign in with your browser")
    });
}

#[gpui_kit::test]
fn without_gcloud_the_palette_offers_help_and_no_sign_in(cx: &mut TestAppContext) {
    let missing = PathBuf::from("/nowhere/gcloud");
    let mut ui = Ui::start(settings_for(PROD), Some(missing), FakeCloud::start(), cx);
    ui.until_text("gcloud is not installed");
    ui.press("cmd-k");
    let offered = ui.labels_of(Role::ListBoxOption);
    assert!(!offered.iter().any(|l| l.starts_with("Sign in")), "{offered:?}");
    assert!(
        offered.iter().any(|l| l.starts_with("How to install gcloud")),
        "{offered:?}"
    );
}

#[gpui_kit::test]
fn the_palette_reaches_every_small_action(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    let mut run = |text: &str| {
        ui.press("cmd-k");
        ui.input(text);
        ui.press("enter");
        ui.settings()
    };
    assert_eq!(run("dark").appearance, cloud_core::settings::Appearance::Dark);
    let before = run("light").font_size;
    assert!(run("larger").font_size > before);
    assert_eq!(run("normal size").font_size, before);
    assert_eq!(run("add to favourites").favourites, [PROD]);
    assert!(run("remove from favourites").favourites.is_empty());
    run("copy the project id");
    let copied = ui.cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some(PROD));

    ui.fake.fault(Fault::new("instances", FaultKind::Slow(30_000)));
    ui.press("cmd-r");
    assert!(ui.shows("Refreshing"));
    ui.press("cmd-k");
    ui.input("cancel loading");
    ui.press("enter");
    assert!(!ui.shows("Refreshing"));
}

#[gpui_kit::test]
fn a_favourite_does_not_take_the_way_back(cx: &mut TestAppContext) {
    let mut s = settings_for(STAGING);
    s.visit(PROD);
    s.toggle_favourite("atlas-services-dev");
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-p");
    let listed = ui.labels_of(Role::ListBoxOption);
    assert!(
        listed[0].contains("atlas-services-dev"),
        "favourites stay first: {listed:?}"
    );
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(STAGING));
    ui.press("cmd-p");
    ui.press("up");
    ui.press("enter");
    assert_eq!(
        ui.project().as_deref(),
        Some("atlas-services-dev"),
        "the keys still move from there"
    );
}

#[gpui_kit::test]
fn the_status_bar_tells_the_state_of_the_connection(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    let state = |ui: &mut Ui| ui.find("account").unwrap().label().unwrap().to_string();
    assert_eq!(state(&mut ui), "ada@example.com");
    ui.fake.fault(Fault::new("", FaultKind::DropAfter));
    ui.press("cmd-r");
    ui.until_text("Can't reach Google Cloud");
    assert_eq!(state(&mut ui), "ada@example.com, no connection");
    ui.fake.clear_faults();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    ui.press("cmd-r");
    ui.until_text("session has expired");
    assert_eq!(state(&mut ui), "ada@example.com, session expired");
}

#[gpui_kit::test]
fn old_data_says_how_old_it_is_and_why(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.fake.fault(Fault::new("instances", FaultKind::Forbidden));
    ui.press("cmd-r");
    ui.until_text("Showing what was loaded");
    assert!(
        ui.shows("loaded just now") || ui.shows("loaded a moment ago"),
        "{:?}",
        ui.labels()
    );
    assert!(ui.shows("spanner.databases.select"));
}

#[gpui_kit::test]
fn a_mistyped_project_is_not_remembered(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Northwind Production");
    ui.press("cmd-p");
    ui.input("northwind");
    assert!(!ui.shows("Open northwind"), "the matches are enough");
    ui.press("escape");
    ui.press("escape");
    ui.fake.fault(Fault::new("nortwind-prod-4481", FaultKind::Forbidden));
    ui.press("cmd-p");
    ui.input("nortwind-prod-4481");
    ui.press("enter");
    ui.until_text("access to this");
    assert!(!ui.settings().recents.contains(&"nortwind-prod-4481".to_string()));
    ui.fake.clear_faults();
    ui.press("cmd-r");
    ui.until_text("Commerce main, instance");
    assert_eq!(ui.settings().recents[0], "nortwind-prod-4481", "it exists after all");
}

#[gpui_kit::test]
fn every_star_and_switch_has_its_own_name(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Northwind Production");
    ui.press("cmd-p");
    let star = ui.find(&format!("star-{PROD}")).unwrap();
    assert_eq!(star.label().unwrap(), "Add Northwind Production to favourites");
    ui.press("cmd-,");
    assert_eq!(ui.labels_of(Role::Switch), ["Keep query history"]);
}

#[gpui_kit::test]
fn enter_in_the_same_instant_answers_no_question(cx: &mut TestAppContext) {
    let mut ui = Ui::open(STAGING, cx);
    ui.until_text("Commerce main, instance");
    ui.with(|w, cx| {
        for key in ["cmd-shift-e", "enter"] {
            w.dispatch_keystroke(gpui_kit::Keystroke::parse(key).unwrap(), cx);
        }
    });
    assert!(!ui.can_edit(STAGING), "nobody had read the question yet");
    assert!(ui.shows("Switch editing on for"), "it still waits for an answer");
    // An answer that was given on purpose counts, also after a click beside the buttons.
    ui.with(|w, cx| {
        use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, point, px};
        let position = w.find("surface").bounds().origin + point(px(12.), px(12.));
        let (button, modifiers, click_count) = (MouseButton::Left, Modifiers::default(), 1);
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
    ui.click("ok");
    assert!(ui.can_edit(STAGING));
}

#[gpui_kit::test]
fn no_shortcut_walks_past_the_login(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_label("Sign in with your browser");
    ui.press("cmd-1");
    assert!(ui.find("sign-in").is_some());
    assert!(ui.find("editing").is_none(), "the project is not open yet");
}

#[gpui_kit::test]
fn a_selected_line_is_always_in_sight(cx: &mut TestAppContext) {
    let mut s = settings_for(PROD);
    s.window = Some(cloud_core::settings::WindowPlace {
        x: 0.,
        y: 0.,
        width: 1000.,
        height: 700.,
    });
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("Northwind Production");
    for _ in 0..9 {
        ui.press("cmd-=");
    }
    for keys in ["cmd-k", "cmd-p"] {
        ui.press(keys);
        if keys == "cmd-k" {
            ui.input("e");
            ui.settle();
        }
        // More than fit, so that the list has to scroll.
        for step in 0..30 {
            ui.press("down");
            let (line, surface) = ui.with(|w, _| {
                // The list behind the layer has a selected line too, but a narrower one.
                let wide = w.find("surface").bounds().size.width * 0.9;
                let line = w
                    .find_all_by_role(Role::ListBoxOption)
                    .into_iter()
                    .find(|e| e.selected() == Some(true) && e.bounds().size.width > wide);
                (line.map(|l| (l.bounds(), l.visible())), w.find("surface").bounds())
            });
            let (line, visible) = line.unwrap_or_else(|| panic!("{keys} {step}: no selected line is drawn"));
            assert!(
                visible && line.bottom() <= surface.bottom() && f32::from(line.bottom()) <= 700.,
                "{keys} {step}: {line:?} in {surface:?}"
            );
        }
        if keys == "cmd-p" {
            let help = ui.find("switcher-help").expect("the help line").bounds();
            let surface = ui.find("surface").unwrap().bounds();
            assert!(help.bottom() <= surface.bottom() && f32::from(help.bottom()) <= 700.);
        }
        ui.press("escape");
    }
}

#[gpui_kit::test]
fn page_and_status_bar_agree_about_the_login(cx: &mut TestAppContext) {
    let state = |ui: &mut Ui| ui.find("account").unwrap().label().unwrap().to_string();
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud_with_slow_login(tools.path(), "expired");
    let mut ui = Ui::start(settings_for(PROD), Some(path), FakeCloud::start(), cx);
    ui.until_text("session has expired");
    assert_eq!(state(&mut ui), "Session expired");
    std::fs::write(tools.path().join("login"), "in").unwrap();
    ui.click("check-again");
    ui.until_text("Commerce main, instance");

    std::fs::write(tools.path().join("login"), "out").unwrap();
    ui.fake.fault(Fault::new("", FaultKind::Expired));
    ui.press("cmd-r");
    ui.until_text("not signed in to Google Cloud");
    assert_eq!(state(&mut ui), "ada@example.com, not signed in");
    ui.click("trouble-action");
    assert_eq!(state(&mut ui), "Waiting for your browser");
}

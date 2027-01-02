//! The shell as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::{FakeCloud, Fault, FaultKind};
use gcloud_ui::state::AppState;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{InputEvent as _, Role, TestAppContext};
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

/// The palette, on its page of projects, opened from the words "switch".
fn projects_page(cx: &mut TestAppContext) -> Ui<'_> {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("switch");
    ui.press("down");
    ui.press("up");
    ui.press("enter");
    ui.settle();
    assert!(ui.find("page-back").is_some(), "the page is open");
    ui
}

#[gpui_kit::test]
fn escape_leaves_a_page_of_the_palette_one_step_at_a_time(cx: &mut TestAppContext) {
    let mut ui = projects_page(cx);
    let everything = |ui: &mut Ui| ui.labels_of(Role::ListBoxOption).iter().any(|o| o == "Switch project…");
    // The page behind the palette has lines of its own.
    let projects = |ui: &mut Ui| {
        let all = ui.labels_of(Role::ListBoxOption);
        all.iter().filter(|o| o.contains("atlas-services-")).count()
    };
    assert!(!everything(&mut ui), "only projects");
    assert!(projects(&mut ui) > 1);
    ui.input("zeppelin");
    ui.until_text("No project matches");
    assert_eq!(projects(&mut ui), 0);
    ui.press("escape");
    ui.settle();
    assert!(ui.find("page-back").is_some(), "the text went, the page stays");
    assert!(projects(&mut ui) > 1);
    ui.press("escape");
    ui.settle();
    assert!(ui.find("page-back").is_none(), "the page went");
    assert!(everything(&mut ui), "what was typed before is back");
    assert!(
        ui.with(|w, _| w
            .find_all_by_role(Role::TextInput)
            .iter()
            .any(|e| e.value() == Some("switch"))),
        "and stands in the field"
    );
    ui.press("escape");
    ui.settle();
    assert!(everything(&mut ui), "the text went");
    ui.press("escape");
    ui.settle();
    assert!(!everything(&mut ui), "the palette went");
}

#[gpui_kit::test]
fn backspace_on_an_empty_search_leaves_the_page(cx: &mut TestAppContext) {
    let mut ui = projects_page(cx);
    ui.input("s");
    ui.press("backspace");
    ui.settle();
    assert!(ui.find("page-back").is_some(), "it took the letter");
    ui.press("backspace");
    ui.settle();
    assert!(ui.find("page-back").is_none());
    // On the line it came from, also when that isn't the first one, so Enter goes there again.
    ui.press("backspace");
    for _ in 0..6 {
        ui.press("backspace");
    }
    ui.settle();
    ui.press("down");
    ui.press("enter");
    ui.settle();
    let page = ui.find("page-name").expect("a page").label().map(str::to_string);
    assert_ne!(page.as_deref(), Some("Projects"), "another line than the first");
    ui.click("page-back");
    ui.settle();
    assert!(ui.find("page-back").is_none());
    ui.press("enter");
    ui.settle();
    let again = ui.find("page-name").expect("a page").label().map(str::to_string);
    assert_eq!(again, page);
}

#[gpui_kit::test]
fn a_page_says_only_what_is_missing_on_it(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("storage/v1/b", FaultKind::Slow(20_000)));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.until_text("Buckets are still loading.");
    ui.input("switch");
    ui.press("enter");
    ui.settle();
    assert!(!ui.shows("Buckets are still loading."), "not among the projects");
    ui.press("backspace");
    ui.settle();
    assert!(ui.shows("Buckets are still loading."));
    ui.press("escape");
    ui.input("open another");
    ui.press("enter");
    ui.settle();
    assert!(ui.shows("Buckets are still loading."), "here it matters");
}

#[gpui_kit::test]
fn a_project_is_opened_from_its_page_in_the_palette(cx: &mut TestAppContext) {
    let mut ui = projects_page(cx);
    ui.input("zeppelin");
    ui.until_text("No project matches");
    ui.press("escape");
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
    ui.click_role(Role::Tab, "Dark");
    assert!(ui.with(|_, cx| cx.theme().mode.is_dark()));
    ui.click_role(Role::Tab, "Light");
    assert!(!ui.with(|_, cx| cx.theme().mode.is_dark()));
    ui.click_role(Role::Tab, "System");
    assert_eq!(ui.settings().appearance, cloud_core::settings::Appearance::System);
}

#[gpui_kit::test]
fn a_theme_is_chosen_works_in_both_modes_and_comes_back(cx: &mut TestAppContext) {
    use cloud_core::settings::{Accent, Appearance};
    use gpui_kit::component::ActiveTheme;
    let mut ui = Ui::open(PROD, cx);
    let green = ui.with(|_, cx| cx.theme().primary);
    ui.press("cmd-,");
    ui.click_role(Role::Tab, "Violet");
    assert_eq!(ui.settings().accent, Accent::Violet);
    let light = ui.with(|_, cx| cx.theme().primary);
    assert_ne!(light, green);
    ui.click_role(Role::Tab, "Dark");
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
fn saved_copies_that_cannot_all_be_read_are_told_and_kept(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = r#"{"items":[{"id":1,"text":"good one","at":9999999999,"pinned":true},{"id":2}],"last":2}"#;
    std::fs::write(dir.path().join("copies.json"), file).unwrap();
    let mut ui = Ui::start_in(dir, None, FakeCloud::start(), cx);
    ui.until_text("saved copies could not be read");
    let kept = std::fs::read_to_string(ui.dir.path().join("copies.damaged.json")).unwrap();
    assert_eq!(kept, file);
    let now = std::fs::read_to_string(ui.dir.path().join("copies.json")).unwrap();
    assert!(now.contains("good one"), "{now}");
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
fn the_shortcut_list_starts_with_what_works_everywhere_and_scrolls_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-/");
    ui.settle();
    let top = |ui: &mut Ui, id: &str| f32::from(ui.find(id).unwrap().bounds().top());
    let first = "shortcuts-Everywhere";
    let list = ui.find("shortcuts").unwrap().bounds();
    let start = top(&mut ui, first);
    assert!(start >= f32::from(list.top()) && start < f32::from(list.center().y));
    ui.press("down");
    let line = start - top(&mut ui, first);
    assert!(line > 0., "an arrow scrolls a line");
    ui.press("pagedown");
    assert!(start - top(&mut ui, first) > line * 3., "and a page key more");
    ui.press("home");
    assert_eq!(top(&mut ui, first), start);
    ui.press("end");
    let end = top(&mut ui, first);
    ui.press("down");
    assert_eq!(top(&mut ui, first), end, "it stops at the end");
    assert!(end < start);
    // Typing finds one, from the top again.
    ui.input("switch project");
    assert_eq!(top(&mut ui, first), start);
    assert!(ui.find("shortcuts-Cloud Storage").is_none());
    // Escape clears the search first, as the list itself says.
    ui.press("escape");
    assert!(
        ui.find("shortcuts-Cloud Storage").is_some(),
        "still open, with everything"
    );
    ui.press("cmd-a");
    ui.input("nothing like it");
    assert!(ui.find(first).is_none());
    ui.press("escape");
    ui.press("escape");
    assert!(ui.find("shortcuts").is_none());
}

#[gpui_kit::test]
fn one_layer_takes_the_place_of_another_but_never_of_a_question(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("half a word");
    ui.press("cmd-,");
    assert!(ui.labels_of(Role::Tab).contains(&"Dark".to_string()));
    ui.press("escape");
    ui.press("cmd-shift-e");
    ui.until_label("Switch editing on");
    ui.press("cmd-k");
    assert!(ui.shows("Switch editing on for"), "the question stays");
    assert!(!ui.shows("Find anything") || ui.find("confirm-ok").is_some());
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
    assert_eq!(ui.settings().last_tool.as_deref(), Some("pubsub"));
}

#[gpui_kit::test]
fn the_shell_works_without_a_mouse(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    let mut seen = vec![];
    for _ in 0..17 {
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
        // It has corners of its own, so it stands apart from the card below it.
        let note = ui.find("instances-stale").expect("the note").bounds();
        let card = ui
            .with(|w, _| w.find_all_by_label("Search databases").first().map(|e| e.bounds()))
            .expect("the search");
        assert!(card.top() > note.bottom() + gpui_kit::px(8.), "{note:?} {card:?}");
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
        let palette = ui.find("palette").unwrap().bounds();
        let letters = f32::from(project.size.width) / ui.settings().font_size;
        assert!(
            letters >= 12.,
            "zoom {zoom}: the project is no longer readable, {letters} wide"
        );
        assert!(
            project.right() <= palette.left() && palette.right() <= mark.left() && mark.right() <= editing.left(),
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
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(29));
    ui.cx.run_until_parked();
    assert!(!ui.shows("taking longer than usual"), "thirty seconds are not up");
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(2));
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
    // It starts on Cancel, so Enter changes nothing. Tab reaches the offer after the answers.
    for id in ["confirm-cancel", "confirm-ok", "close", "confirm-offer"] {
        assert!(ui.has_keyboard(id), "{id}");
        ui.press("tab");
    }
    ui.press("escape");
    ui.press("cmd-shift-e");
    ui.settle();
    ui.press("enter");
    ui.settle();
    assert!(!ui.settings().is_production(PROD) && !ui.can_edit(PROD));
    ui.press("escape");
    ui.press("cmd-shift-e");
    ui.click("confirm-offer");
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
    // The question starts on Cancel, also with the offer of a mark above it.
    assert!(!ui.settings().is_production(PROD) && !ui.can_edit(PROD));
    ui.press("enter");
    assert!(!ui.settings().is_production(PROD) && !ui.can_edit(PROD));
    ui.press("cmd-shift-e");
    ui.click("confirm-offer");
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
    assert!(ui.shows("Waiting for your browser"), "what happens is text");
    assert_eq!(ui.find("trouble-cancel").unwrap().label(), Some("Cancel"));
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
    // All the time it is given, at once: a wait moves the clock of the test only 20 ms for each time it
    // draws, which on a slow computer does not reach it.
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(30));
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
        // The page behind has lines as well, so only those as wide as the palette count.
        let Some(palette) = w.try_find("palette-gap-0").map(|e| e.bounds()) else {
            return false;
        };
        let all = w.find_all_by_role(Role::ListBoxOption);
        let inside = |e: &&gpui_kit::test::ElementSnapshot| {
            let b = e.bounds();
            e.visible() && b.left() >= palette.left() && b.right() <= palette.right()
        };
        all.iter().find(inside).and_then(|e| e.label()) == Some("Sign in with your browser")
    });
}

#[gpui_kit::test]
fn without_gcloud_the_palette_offers_help_and_no_sign_in(cx: &mut TestAppContext) {
    let missing = PathBuf::from("/nowhere/gcloud");
    let mut ui = Ui::start(settings_for(PROD), Some(missing), FakeCloud::start(), cx);
    ui.until_text("gcloud is not installed");
    assert!(!ui.shows("Gcloud"), "a command keeps its small letter everywhere");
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
    ui.click("confirm-ok");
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

/// Opens the database of the made-up orders.
fn in_orders(ui: &mut Ui) {
    ui.until_label("orders in Commerce main");
    ui.click_label("orders in Commerce main");
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
}

#[gpui_kit::test]
fn the_path_shows_what_is_open_and_every_part_leads_on(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_label("orders in Commerce main");
    assert!(ui.find("path-database").is_none(), "nothing is open yet");
    in_orders(&mut ui);
    let label = |ui: &mut Ui, id: &str| ui.find(id).unwrap().label().unwrap().to_string();
    assert_eq!(label(&mut ui, "path-instance"), "Instance Commerce main");
    assert_eq!(label(&mut ui, "path-database"), "Database orders in Commerce main");
    let left = |ui: &mut Ui, id: &str| ui.find(id).unwrap().bounds().left();
    let order = ["project", "path-instance", "path-database"].map(|id| left(&mut ui, id));
    assert!(order.is_sorted(), "{order:?}");

    ui.click("switch-database");
    ui.until_label("warehouse in Commerce main");
    ui.press("escape");
    assert!(!ui.shows("warehouse in Commerce main"));
    ui.click("path-instance");
    ui.until("the page of the instance", |w, _| w.try_find("parts").is_some());
    // It belongs to what is on screen.
    ui.press("cmd-2");
    ui.until_gone("Database orders in Commerce main");
    ui.press("cmd-1");
    ui.until_label("Database orders in Commerce main");
}

#[gpui_kit::test]
fn every_part_has_a_name_that_leads_there_and_a_button_that_switches(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    in_orders(&mut ui);
    for (name, switch, spoken) in [
        ("path-instance", "switch-instance", "Switch instance"),
        ("path-database", "switch-database", "Switch database"),
    ] {
        let (n, s) = (ui.find(name).unwrap(), ui.find(switch).unwrap());
        assert_eq!(s.label(), Some(spoken));
        assert_ne!(n.label(), s.label());
        assert!(n.bounds().right() <= s.bounds().left() && s.bounds().size.width >= gpui_kit::px(24.));
        // Escape gives the keyboard back to the button that opened the list.
        ui.click(switch);
        ui.until("the list", gpui_kit::component::WindowExt::has_active_dialog);
        ui.press("escape");
        ui.settle();
        assert!(ui.has_keyboard(switch), "{switch} after Escape");
    }
}

#[gpui_kit::test]
fn the_name_of_the_tool_leads_to_where_the_tool_starts(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    in_orders(&mut ui);
    ui.click("path-tool");
    ui.until_label("orders in Commerce main, open now");
    // The open database is chosen, so that Enter leads back to it.
    ui.press("enter");
    ui.until("the tables", |w, _| w.try_find("table-Orders").is_some());
    assert!(ui.shows("Database orders in Commerce main"));
}

#[gpui_kit::test]
fn the_project_is_the_first_step_of_the_path_and_opens_the_list(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    in_orders(&mut ui);
    assert!(ui.find("switch-project").is_none(), "no arrows beside the project");
    let place = |ui: &mut Ui, id: &str| ui.find(id).unwrap().bounds();
    let steps = ["project", "path-tool", "path-instance", "path-database"].map(|id| place(&mut ui, id));
    assert!(steps.windows(2).all(|p| p[0].right() <= p[1].left()), "{steps:?}");
    assert!(
        steps
            .iter()
            .all(|b| (b.center().y - steps[0].center().y).abs() < gpui_kit::px(2.)),
        "one line: {steps:?}"
    );
    assert_eq!(ui.find("path-tool").unwrap().label(), Some("Spanner"));
    ui.click("project");
    ui.until("the list", gpui_kit::component::WindowExt::has_active_dialog);
    ui.press("escape");
    ui.settle();
    assert!(ui.has_keyboard("project"), "after Escape");
    // From a page of the shell too.
    ui.press("cmd-,");
    ui.until("the settings", |w, _| w.try_find("settings").is_some());
    ui.click("project");
    ui.until("the list", gpui_kit::component::WindowExt::has_active_dialog);
}

#[gpui_kit::test]
fn search_and_the_safety_signs_are_at_the_right(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.press("cmd-k");
    ui.input("mark as production");
    ui.press("enter");
    in_orders(&mut ui);
    let place = |ui: &mut Ui, id: &str| ui.find(id).unwrap().bounds();
    let row = [
        "path-database",
        "palette",
        "production-mark",
        "editing",
        "account",
        "more",
    ]
    .map(|id| place(&mut ui, id));
    assert!(row.windows(2).all(|p| p[0].right() <= p[1].left()), "{row:?}");
    let window = ui.with(|w, _| w.viewport_size().width);
    assert!(
        place(&mut ui, "palette").left() > window / 2.,
        "the search is at the right"
    );
    let lock = place(&mut ui, "editing");
    assert!(lock.size.width <= lock.size.height * 1.5, "only the lock: {lock:?}");
    assert_eq!(ui.find("editing").unwrap().label(), Some("Read-only"));
}

#[gpui_kit::test]
fn a_path_too_long_for_the_bar_folds_its_middle_into_a_menu(cx: &mut TestAppContext) {
    let mut s = settings_for(PROD);
    s.set_production(PROD, true);
    s.window = Some(cloud_core::settings::WindowPlace {
        x: 0.,
        y: 0.,
        width: 1000.,
        height: 700.,
    });
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    ui.until_text("Northwind Production");
    in_orders(&mut ui);
    for _ in 0..8 {
        if ui.find("path-more").is_some() {
            break;
        }
        ui.press("cmd-=");
    }
    assert!(ui.find("path-more").is_some(), "the middle never folded");
    // The project and where one is stay.
    assert!(ui.find("project").is_some() && ui.find("path-database").is_some());
    assert!(ui.find("path-tool").is_none());
    ui.click("path-more");
    ui.until_label("Spanner");
    ui.click_label("Spanner");
    ui.until_label("orders in Commerce main, open now");
}

#[gpui_kit::test]
fn after_switching_the_project_the_keyboard_is_on_its_button(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    in_orders(&mut ui);
    ui.click("project");
    ui.input("staging");
    ui.press("enter");
    ui.settle();
    assert_ne!(ui.project().as_deref(), Some(PROD));
    assert!(ui.has_keyboard("project"));
}

#[gpui_kit::test]
fn with_little_room_the_path_is_cut_and_the_safety_signs_stay(cx: &mut TestAppContext) {
    for wide in [1000., 1440.] {
        let mut s = settings_for(PROD);
        s.set_production(PROD, true);
        s.window = Some(cloud_core::settings::WindowPlace {
            x: 0.,
            y: 0.,
            width: wide,
            height: 700.,
        });
        let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
        ui.until_text("Northwind Production");
        in_orders(&mut ui);
        if wide > 1400. {
            // Nothing is cut while there is room.
            assert!(ui.shows("Commerce main") && ui.shows("northwind-prod-4481"));
        }
        ui.press("cmd-shift-e");
        ui.press("tab");
        ui.press("enter");
        assert!(ui.can_edit(PROD), "the longer words count");
        ui.fake.fault(Fault::new("spanner", FaultKind::Slow(60_000)));
        ui.press("cmd-r");
        for zoom in 0..9 {
            let ids = [
                "refreshing",
                "project",
                "path-tool",
                "path-more",
                "production-mark",
                "path-instance",
                "switch-instance",
                "path-database",
                "switch-database",
                "account",
                "editing",
                "palette",
                "more",
            ];
            let there: Vec<_> = ids.iter().filter_map(|id| Some((*id, ui.find(id)?.bounds()))).collect();
            for must in [
                "project",
                "production-mark",
                "path-database",
                "switch-database",
                "editing",
                "palette",
                "more",
            ] {
                assert!(there.iter().any(|(id, _)| *id == must), "{wide}, zoom {zoom}: {must}");
            }
            let mut sorted = there.clone();
            sorted.sort_by(|a, b| a.1.left().partial_cmp(&b.1.left()).unwrap());
            for pair in sorted.windows(2) {
                assert!(
                    pair[0].1.right() <= pair[1].1.left() + gpui_kit::px(0.5),
                    "{wide}, zoom {zoom}: {} lies over {}",
                    pair[0].0,
                    pair[1].0
                );
            }
            let last = sorted.last().unwrap().1.right();
            assert!(f32::from(last) <= wide, "{wide}, zoom {zoom}: {last}");
            if wide == 1000. && zoom == 5 {
                // At 150% the name of the database is still there.
                let path = ui.find("path-database").unwrap().bounds().size.width;
                let rem = ui.with(|w, _| w.rem_size());
                assert!(path / rem > 5., "only its icon: {path:?}");
            }
            ui.press("cmd-=");
        }
    }
}

#[gpui_kit::test]
fn the_rail_widens_over_the_page_and_moves_nothing(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    in_orders(&mut ui);
    let place = |ui: &mut Ui, id: &str| ui.find(id).unwrap().bounds();
    let (rail, work) = (place(&mut ui, "rail"), place(&mut ui, "table-Orders"));
    assert!(rail.right() <= work.left(), "the page starts beside the narrow rail");
    assert!(ui.find("tool-spanner-name").is_none(), "only icons");
    assert_eq!(ui.find("tool-storage").unwrap().label(), Some("Cloud Storage"));

    ui.with(|w, cx| w.hover("tool-storage", cx));
    assert!(ui.find("tool-spanner-name").is_some() && ui.find("tool-storage-name").is_some());
    assert!(place(&mut ui, "rail").size.width > rail.size.width * 2.);
    assert_eq!(place(&mut ui, "table-Orders"), work, "the page stays where it is");
    ui.with(|w, cx| w.hover("palette", cx));
    assert!(ui.find("tool-spanner-name").is_none());
    assert_eq!(place(&mut ui, "rail"), rail);

    // The keyboard opens it as well.
    let mut there = false;
    for _ in 0..80 {
        ui.press("tab");
        there = ui.find("tool-spanner-name").is_some();
        if there {
            break;
        }
    }
    assert!(there, "Tab never reached the rail");
}

#[gpui_kit::test]
fn settings_are_a_page_and_escape_leads_back(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    in_orders(&mut ui);
    let before = ui.with(|w, cx| w.focused(cx));
    let there = |ui: &mut Ui| ui.find("settings").is_some() && ui.find("table-Orders").is_none();
    ui.press("cmd-,");
    assert!(there(&mut ui));
    assert_eq!(ui.find("rail-settings").unwrap().selected(), Some(true));
    assert!(ui.find("path-database").is_none(), "that is not what is on screen");
    assert_eq!(ui.find("tool-spanner").unwrap().selected(), Some(false));
    ui.press("escape");
    assert!(ui.find("settings").is_none() && ui.find("table-Orders").is_some());
    assert!(ui.with(|w, cx| w.focused(cx)) == before, "the keyboard is back");
    ui.click("rail-settings");
    assert!(there(&mut ui));
    // The tool leads back to the work, too.
    ui.click("tool-spanner");
    assert!(ui.find("settings").is_none() && ui.find("table-Orders").is_some());
    ui.press("cmd-k");
    ui.input("settings");
    ui.press("enter");
    assert!(there(&mut ui));
    let choices = ui.labels_of(Role::Tab);
    for theme in ["Green", "Blue", "Violet", "Grey"] {
        assert!(choices.iter().any(|c| c == theme), "{theme} in {choices:?}");
    }
    // A way out that can be seen.
    ui.click("close-page");
    assert!(ui.find("settings").is_none() && ui.find("table-Orders").is_some());
}

#[gpui_kit::test]
fn account_and_running_work_stand_at_the_top_right(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    let bar = ui.find("more").unwrap().bounds();
    let at_the_top = |ui: &mut Ui, id: &str| {
        let b = ui.find(id).unwrap_or_else(|| panic!("no {id}")).bounds();
        assert!(b.top() < bar.bottom() && b.left() > gpui_kit::px(400.), "{id}: {b:?}");
    };
    at_the_top(&mut ui, "account");
    ui.fake.fault(Fault::new("spanner", FaultKind::Slow(60_000)));
    ui.press("cmd-r");
    at_the_top(&mut ui, "refreshing");
    at_the_top(&mut ui, "cancel-refresh");
    ui.click("cancel-refresh");
    assert!(ui.find("refreshing").is_none());
    ui.with(|_, cx| {
        let home = Some((STAGING.to_string(), "storage"));
        let id = AppState::start_activity(cx, "Uploading 3 files", home);
        AppState::set_activity_progress(cx, id, 0.4);
    });
    ui.until_text("Uploading 3 files");
    let chip = ui.with(|w, _| {
        let all = w.find_all_by_role(Role::Status);
        all.iter()
            .find(|e| e.label() == Some("Uploading 3 files, 40%"))
            .map(|e| e.bounds())
    });
    assert!(
        chip.is_some_and(|c| c.top() < bar.bottom()),
        "it stands in the bar: {chip:?}"
    );
}

/// The line of the layer that Enter would act on, when it can be seen.
fn chosen(ui: &mut Ui) -> Option<String> {
    ui.settle();
    ui.with(|w, _| {
        let area = w.try_find("surface").map(|s| s.bounds());
        let all = w.find_all_by_role(Role::ListBoxOption);
        let in_sight = |e: &&gpui_kit::test::ElementSnapshot| {
            let within = |a: gpui_kit::Bounds<gpui_kit::Pixels>| {
                e.bounds().top() >= a.top() && e.bounds().bottom() <= a.bottom()
            };
            e.selected() == Some(true) && e.visible() && area.is_none_or(within)
        };
        all.iter().find(in_sight).and_then(|e| e.label().map(str::to_string))
    })
}

#[gpui_kit::test]
fn the_selected_line_stays_the_same_and_in_sight_when_more_lines_arrive(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("storage/v1/b", FaultKind::Slow(700)));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    let before = ui.labels_of(Role::ListBoxOption).len();
    for _ in 0..11 {
        ui.press("down");
    }
    let line = chosen(&mut ui).expect("a selected line");
    ui.until("the buckets", |w, _| w.try_find("palette-gap-0").is_none());
    assert_eq!(chosen(&mut ui), Some(line), "{before} lines were there before");
}

#[gpui_kit::test]
fn a_resting_pointer_chooses_nothing(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    // Without the list of databases behind it.
    ui.press("cmd-2");
    ui.until_gone("Commerce main, instance");
    let move_to = |ui: &mut Ui, position| {
        let moved = gpui_kit::MouseMoveEvent {
            position,
            ..Default::default()
        };
        ui.with(|w, cx| w.dispatch_event(moved.to_platform_input(), cx));
        ui.settle();
    };
    ui.press("cmd-p");
    let first = chosen(&mut ui).expect("a selected line");
    let [(third, at), (fourth, below)] = [3, 4].map(|i| {
        ui.with(|w, _| {
            let line = &w.find_all_by_role(Role::ListBoxOption)[i];
            (line.label().unwrap().to_string(), line.bounds().center())
        })
    });
    assert_ne!(first, third);
    move_to(&mut ui, at);
    assert_eq!(chosen(&mut ui).as_ref(), Some(&third), "a pointer that moves chooses");
    ui.press("escape");
    ui.settle();
    // The list appears under the pointer, which lies still.
    ui.press("cmd-p");
    assert_eq!(chosen(&mut ui).as_ref(), Some(&first));
    move_to(&mut ui, at);
    assert_eq!(chosen(&mut ui).as_ref(), Some(&first), "it did not move");
    move_to(&mut ui, below);
    assert_eq!(chosen(&mut ui), Some(fourth));
}

#[gpui_kit::test]
fn a_star_leaves_every_line_in_its_place_until_the_list_is_opened_again(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-p");
    ui.settle();
    let star = "star-atlas-services-prod";
    let place = ui.find(star).unwrap().bounds();
    ui.click(star);
    ui.settle();
    assert_eq!(ui.settings().favourites, ["atlas-services-prod"]);
    assert_eq!(ui.find(star).unwrap().bounds(), place);
    ui.press("escape");
    ui.press("cmd-p");
    ui.settle();
    assert!(
        ui.find(star).unwrap().bounds().top() < place.top(),
        "now it comes first"
    );
}

#[gpui_kit::test]
fn copying_the_project_id_says_so(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    ui.until_text("Commerce main, instance");
    ui.press("cmd-k");
    ui.input("copy the project id");
    ui.press("enter");
    ui.until_text(&format!("Copied {PROD}"));
    let copied = ui.cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some(PROD));
}

#[gpui_kit::test]
fn a_roomier_density_makes_rows_and_controls_higher_and_leaves_the_text(cx: &mut TestAppContext) {
    use cloud_core::settings::Density;
    use gpui_kit::px;
    let mut ui = Ui::open(PROD, cx);
    let heights = |ui: &mut Ui| {
        ui.press("cmd-,");
        let button = ui.find("smaller").unwrap().bounds().size.height;
        let choice = ui.find("density").unwrap().bounds().size.height;
        ui.press("cmd-2");
        ui.until_label("42 buckets");
        let row = ui.with(|w, _| {
            let rows = w.find_all_by_role(Role::Row);
            rows.iter().rfind(|r| r.visible()).unwrap().bounds().size.height
        });
        (button, row, ui.with(|w, _| w.rem_size()), choice)
    };
    let standard = heights(&mut ui);
    ui.press("cmd-,");
    ui.click_role(Role::Tab, "Spacious");
    assert_eq!(ui.settings().density, Density::Spacious);
    let spacious = heights(&mut ui);
    assert_eq!(spacious.0 - standard.0, px(8.));
    assert_eq!(spacious.1 - standard.1, px(8.));
    assert_eq!(spacious.2, standard.2);
    assert_eq!(standard.3, px(32.), "a choice has room above and below its word");
    assert_eq!(spacious.3 - standard.3, px(4.), "a choice of a few values grows too");
    ui.with(|_, cx| AppState::save_now(cx));
    assert_eq!(gcloud_ui::store::load(ui.dir.path()).0.density, Density::Spacious);
}

#[gpui_kit::test]
fn a_first_load_turns_in_the_middle_of_the_page(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("spanner", FaultKind::Slow(60_000)));
    let mut ui = Ui::start(settings_for(PROD), None, fake, cx);
    ui.until_label("Loading instances");
    let region = ui.find("Loading instances").unwrap().bounds();
    let turning = ui.find("state-spinner").expect("a spinner").bounds().center();
    let off = (turning.x - region.center().x, turning.y - region.center().y);
    assert!(
        off.0.abs() < gpui_kit::px(40.) && off.1.abs() < gpui_kit::px(40.),
        "{off:?} in {region:?}"
    );
    // The region is the page, not a strip at its top.
    assert!(region.size.height > gpui_kit::px(400.), "{region:?}");
}

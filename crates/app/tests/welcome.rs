//! The welcome that a new person sees once, and the sample data it offers.

use crate::support::{Ui, gcloud, settings_for};
use cloud_core::settings::{Accent, Appearance, Settings};
use fakecloud::{FakeCloud, PROD};
use gcloud_ui::shell::welcome;
use gcloud_ui::tools::TOOLS;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// The app as `main` starts it.
fn open<'a>(settings: Settings, tool: Option<PathBuf>, cx: &'a mut TestAppContext) -> Ui<'a> {
    open_after(settings, tool, |_| {}, cx)
}

fn open_after<'a>(
    settings: Settings,
    tool: Option<PathBuf>,
    before: impl FnOnce(&mut App),
    cx: &'a mut TestAppContext,
) -> Ui<'a> {
    let dir = tempfile::tempdir().unwrap();
    gcloud_ui::store::save(dir.path(), &settings).unwrap();
    let before = |cx: &mut App| {
        welcome::on_first_launch(cx);
        before(cx);
    };
    Ui::start_after(dir, tool, FakeCloud::start(), before, cx)
}

fn step(ui: &mut Ui) -> String {
    let step = ui.find("welcome-step").expect("the welcome is on screen");
    step.label().unwrap_or_default().to_string()
}

fn on(ui: &mut Ui, times: usize) {
    for _ in 0..times {
        ui.click("welcome-next");
    }
}

#[gpui_kit::test]
fn a_new_person_is_welcomed_step_by_step_and_then_uses_the_app(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    assert_eq!(step(&mut ui), "Step 1 of 5");
    assert!(ui.shows("GCloud UI"));
    assert!(ui.shows("The everyday parts of Google Cloud, made simple."));
    assert!(ui.find("welcome-back").is_none(), "there is nothing before the first");
    on(&mut ui, 4);
    assert_eq!(step(&mut ui), "Step 5 of 5");
    ui.click("welcome-back");
    assert_eq!(step(&mut ui), "Step 4 of 5");
    on(&mut ui, 2);
    assert!(ui.find("welcome-step").is_none());
    assert!(ui.settings().onboarded);
}

#[gpui_kit::test]
fn every_step_has_its_mark_at_the_top(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    for n in 1..=5 {
        let mark = ui
            .find("welcome-mark")
            .unwrap_or_else(|| panic!("step {n} has no mark"));
        let body = ui.find("welcome-body").expect("the body");
        assert!(
            mark.bounds().size.height > gpui_kit::px(40.),
            "step {n}: the mark is empty"
        );
        let off = mark.bounds().center().x - body.bounds().center().x;
        assert!(off.abs() < gpui_kit::px(2.), "step {n}: the mark is not in the middle");
        if n < 5 {
            on(&mut ui, 1);
        }
    }
}

#[gpui_kit::test]
fn the_button_that_opens_the_app_is_in_the_middle(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    on(&mut ui, 4);
    assert!(!ui.shows("No tracking"), "nothing is left to read, only to press");
    assert!(!ui.shows("one key away"));
    let button = ui.find("welcome-next").expect("the button").bounds().center();
    let body = ui.find("welcome-body").expect("the body").bounds();
    assert!(
        (button.x - body.center().x).abs() < gpui_kit::px(2.),
        "not in the middle across"
    );
    assert!(button.y < body.bottom(), "still in the bar at the bottom");
}

#[gpui_kit::test]
fn the_welcome_can_be_skipped(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    ui.click("welcome-skip");
    assert!(ui.find("welcome-step").is_none());
    assert!(ui.settings().onboarded);
}

#[gpui_kit::test]
fn who_has_seen_it_is_not_welcomed_again(cx: &mut TestAppContext) {
    let seen = Settings {
        onboarded: true,
        ..Settings::default()
    };
    let mut ui = open(seen, None, cx);
    assert!(ui.find("welcome-step").is_none());
}

#[gpui_kit::test]
fn who_used_the_app_before_there_was_a_welcome_is_not_welcomed(cx: &mut TestAppContext) {
    let mut ui = open(settings_for(PROD), None, cx);
    assert!(ui.find("welcome-step").is_none());
}

#[gpui_kit::test]
fn the_keys_of_the_app_do_nothing_behind_the_welcome(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    ui.press("cmd-k");
    ui.settle();
    assert!(!ui.with(|w, cx| w.has_active_dialog(cx)), "the search stays shut");
    ui.press("cmd-,");
    ui.click("welcome-skip");
    assert!(!ui.shows("Keep query history"), "Settings did not open behind it");
}

#[gpui_kit::test]
fn the_keyboard_walks_through_it(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    ui.press("enter");
    ui.press("right");
    assert_eq!(step(&mut ui), "Step 3 of 5");
    ui.press("left");
    assert_eq!(step(&mut ui), "Step 2 of 5");
}

#[gpui_kit::test]
fn the_look_is_picked_on_the_way(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    on(&mut ui, 1);
    ui.click_label("Dark");
    ui.click_label("Blue");
    assert_eq!(ui.settings().appearance, Appearance::Dark);
    assert_eq!(ui.settings().accent, Accent::Blue);
}

#[gpui_kit::test]
fn whoever_is_signed_in_is_told_as_whom(cx: &mut TestAppContext) {
    let (_, install) = switching(false);
    let mut ui = open_after(Settings::default(), None, install, cx);
    on(&mut ui, 2);
    ui.until_text("Signed in as ada@example.com");
    assert!(ui.find("sample-data").is_some());
}

#[gpui_kit::test]
fn without_gcloud_it_says_how_to_get_it(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = tools.path().join("gcloud");
    let (_, install) = switching(false);
    let mut ui = open_after(Settings::default(), Some(path), install, cx);
    on(&mut ui, 2);
    ui.until_text("gcloud is not installed");
    ui.click("copy-command");
    assert!(ui.find("check-again").is_some());
    assert!(ui.find("sample-data").is_some());
}

#[gpui_kit::test]
fn signing_in_from_the_welcome_stays_in_the_welcome(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let mut ui = open(Settings::default(), Some(path), cx);
    on(&mut ui, 2);
    ui.until_label("Sign in with your browser");
    ui.click("sign-in");
    ui.until_text("Signed in as ada@example.com");
    assert_eq!(step(&mut ui), "Step 3 of 5");
}

/// What the app was asked to start again with.
pub(crate) type Asked = Rc<RefCell<Vec<bool>>>;

pub(crate) fn switching(sample: bool) -> (Asked, impl FnOnce(&mut App)) {
    let asked = Asked::default();
    let heard = asked.clone();
    (asked, move |cx| {
        gcloud_ui::demo::install(sample, Rc::new(move |sample, _| heard.borrow_mut().push(sample)), cx)
    })
}

#[gpui_kit::test]
fn the_sample_data_can_be_tried_from_the_welcome(cx: &mut TestAppContext) {
    let (asked, install) = switching(false);
    let mut ui = open_after(Settings::default(), None, install, cx);
    on(&mut ui, 2);
    ui.click("sample-data");
    assert_eq!(*asked.borrow(), [true]);
    let saved = gcloud_ui::store::load(ui.dir.path());
    assert!(saved.0.onboarded, "saved at once: the app is about to close");
}

#[gpui_kit::test]
fn sample_data_says_so_all_the_time_and_can_be_left(cx: &mut TestAppContext) {
    let (asked, install) = switching(true);
    let mut ui = open_after(settings_for(PROD), None, install, cx);
    assert!(ui.shows("Sample data: nothing here is real"));
    ui.click("leave-sample-data");
    assert_eq!(*asked.borrow(), [false]);
}

#[gpui_kit::test]
fn real_data_says_nothing_about_samples(cx: &mut TestAppContext) {
    let (_, install) = switching(false);
    let mut ui = open_after(settings_for(PROD), None, install, cx);
    assert!(ui.find("leave-sample-data").is_none());
}

#[gpui_kit::test]
fn sample_data_can_be_left_from_the_search(cx: &mut TestAppContext) {
    let (asked, install) = switching(true);
    let mut ui = open_after(settings_for(PROD), None, install, cx);
    ui.press("cmd-k");
    ui.input("use your own account");
    ui.press("enter");
    assert_eq!(*asked.borrow(), [false]);
}

#[gpui_kit::test]
fn the_last_step_has_nothing_left_to_skip(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    on(&mut ui, 3);
    assert!(ui.find("welcome-skip").is_some());
    on(&mut ui, 1);
    assert!(ui.find("welcome-skip").is_none());
}

#[gpui_kit::test]
fn enter_presses_the_button_that_has_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    on(&mut ui, 2);
    ui.tab_to("tab", "Back");
    ui.press("enter");
    assert_eq!(step(&mut ui), "Step 2 of 5");
    ui.tab_to("tab", "Skip");
    ui.press("enter");
    assert!(ui.find("welcome-step").is_none());
}

#[gpui_kit::test]
fn the_keyboard_is_not_lost_when_the_button_it_was_on_goes_away(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    on(&mut ui, 1);
    ui.tab_to("tab", "Back");
    ui.press("enter");
    assert_eq!(step(&mut ui), "Step 1 of 5");
    ui.press("enter");
    assert_eq!(step(&mut ui), "Step 2 of 5");
}

#[gpui_kit::test]
fn an_arrow_does_not_end_the_welcome(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    for _ in 0..8 {
        ui.press("right");
    }
    assert_eq!(step(&mut ui), "Step 5 of 5");
    ui.press("enter");
    assert!(ui.find("welcome-step").is_none());
}

#[gpui_kit::test]
fn the_text_can_be_made_larger_during_the_welcome(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    let before = ui.settings().font_size;
    ui.press("cmd-=");
    assert!(ui.settings().font_size > before);
}

/// The sample data stays within reach of who has left the welcome.
#[gpui_kit::test]
fn the_sample_data_can_be_tried_from_the_settings(cx: &mut TestAppContext) {
    let (asked, install) = switching(false);
    let mut ui = open_after(settings_for(PROD), None, install, cx);
    ui.press("cmd-,");
    ui.press("end");
    ui.click("sample-data");
    assert_eq!(*asked.borrow(), [true]);
}

#[gpui_kit::test]
fn the_sample_data_can_be_tried_from_the_search(cx: &mut TestAppContext) {
    let (asked, install) = switching(false);
    let mut ui = open_after(settings_for(PROD), None, install, cx);
    ui.press("cmd-k");
    ui.input("sample data");
    ui.press("enter");
    ui.settle();
    assert_eq!(*asked.borrow(), [true]);
}

#[gpui_kit::test]
fn the_sample_data_can_be_tried_where_there_is_no_login(cx: &mut TestAppContext) {
    let tools = tempfile::tempdir().unwrap();
    let path = gcloud(tools.path(), "out");
    let (asked, install) = switching(false);
    let seen = Settings {
        onboarded: true,
        ..Settings::default()
    };
    let mut ui = open_after(seen, Some(path), install, cx);
    ui.until_label("Sign in with your browser");
    ui.click("sample-data");
    assert_eq!(*asked.borrow(), [true]);
}

/// Switching the data starts the app again, so it asks as a restart does.
#[gpui_kit::test]
fn switching_to_sample_data_asks_first_while_work_is_running(cx: &mut TestAppContext) {
    let mut ui = crate::storage::folder("northwind-data-lake-raw", "models/", cx);
    let (asked, install) = switching(false);
    ui.cx.update(install);
    ui.fake
        .fault(fakecloud::Fault::new("alt=media", fakecloud::FaultKind::Drip(40)));
    crate::storage::select(&mut ui, "berth-forecast.bin");
    ui.press("cmd-d");
    ui.until_text("of 24.0 MB");
    ui.press("cmd-k");
    ui.input("try with sample data");
    ui.press("enter");
    ui.until_text("Stop and restart?");
    assert!(asked.borrow().is_empty(), "not before the answer");
    ui.press("escape");
    ui.until_gone("Stop and restart?");
    assert!(asked.borrow().is_empty());
}

#[gpui_kit::test]
fn leaving_sample_data_asks_first_while_work_is_running(cx: &mut TestAppContext) {
    let mut ui = crate::storage::folder("northwind-data-lake-raw", "models/", cx);
    let (asked, install) = switching(true);
    ui.cx.update(install);
    ui.fake
        .fault(fakecloud::Fault::new("alt=media", fakecloud::FaultKind::Drip(40)));
    crate::storage::select(&mut ui, "berth-forecast.bin");
    ui.press("cmd-d");
    ui.until_text("of 24.0 MB");
    ui.click("leave-sample-data");
    ui.until_text("Stop and restart?");
    assert!(asked.borrow().is_empty(), "not before the answer");
    ui.click("confirm-ok");
    ui.until("the switch", move |_, _| *asked.borrow() == [false]);
}

#[gpui_kit::test]
fn words_from_the_middle_of_a_command_find_it_before_what_a_tool_holds(cx: &mut TestAppContext) {
    let project = "northwind-prod-4481";
    let mut ui = crate::iam::access(project, fakecloud::FakeCloud::start(), cx);
    let (asked, install) = switching(true);
    ui.cx.update(install);
    ui.press("cmd-k");
    ui.input("own account");
    ui.until_text("legacy-export");
    ui.press("enter");
    ui.until("the switch", move |_, _| *asked.borrow() == [false]);
}

/// The sample data has settings of its own, but the choices about the app itself go along.
#[test]
fn sample_data_keeps_the_look_and_how_updates_come() {
    let dir = tempfile::tempdir().unwrap();
    let (real, sample) = (dir.path().join("real"), dir.path().join("real/sample-data"));
    let mut mine = Settings {
        manual_updates: true,
        appearance: Appearance::Dark,
        font_size: 17.,
        favourites: vec!["ithaca-prod-1".into()],
        ..Settings::default()
    };
    gcloud_ui::store::save(&real, &mine).unwrap();
    gcloud_ui::demo::seed(&real, &sample, PROD);
    let (mut there, _) = gcloud_ui::store::load(&sample);
    assert!(there.manual_updates && there.onboarded);
    assert_eq!((there.appearance, there.font_size), (Appearance::Dark, 17.));
    assert_eq!(there.last_project.as_deref(), Some(PROD));
    assert!(there.favourites.is_empty(), "nothing of the own projects");

    // What was done in the sample data stays, and a newer choice of the look still arrives.
    there.favourites = vec![PROD.into()];
    gcloud_ui::store::save(&sample, &there).unwrap();
    mine.appearance = Appearance::Light;
    gcloud_ui::store::save(&real, &mine).unwrap();
    gcloud_ui::demo::seed(&real, &sample, PROD);
    let (there, _) = gcloud_ui::store::load(&sample);
    assert_eq!(there.appearance, Appearance::Light);
    assert_eq!(there.favourites, [PROD]);
}

#[gpui_kit::test]
fn the_first_step_shows_every_tool_in_even_rows(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    let places: Vec<_> = TOOLS
        .iter()
        .map(|tool| {
            let tile = ui.find(&format!("welcome-tool-{}", tool.id));
            tile.unwrap_or_else(|| panic!("{} is not shown", tool.name)).bounds()
        })
        .collect();
    for row in places.chunks(2) {
        assert_eq!(row.len(), 2, "no tile is left alone");
        assert_eq!(row[0].origin.y, row[1].origin.y);
        assert!(row[0].right() < row[1].left());
    }
}

#[gpui_kit::test]
fn the_keys_step_names_the_numbers_that_go_to_tools(cx: &mut TestAppContext) {
    let mut ui = open(Settings::default(), None, cx);
    on(&mut ui, 3);
    assert!(ui.shows("Go to Spanner. 2 to 9 go to the next tools"));
}

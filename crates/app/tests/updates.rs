//! A newer version: found, downloaded, and started when the user says so.

use crate::support::Ui;
use gcloud_ui::updates::{self, Found, Problem, Updater};
use gpui_kit::{App, TestAppContext};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PROD: &str = "northwind-prod-4481";
const NEXT: &str = "0.0.2";

/// Answers as told, and writes down what it was asked.
struct Feed {
    check: Mutex<Result<Option<Found>, Problem>>,
    install: Mutex<Result<(), Problem>>,
    /// The download waits here at 40%, until the test lets it go.
    hold: Mutex<Option<Receiver<()>>>,
    checks: AtomicUsize,
    installs: AtomicUsize,
    restarts: AtomicUsize,
}

impl Feed {
    fn new(check: Result<Option<Found>, Problem>) -> Arc<Self> {
        Arc::new(Self {
            check: Mutex::new(check),
            install: Mutex::new(Ok(())),
            hold: Mutex::new(None),
            checks: AtomicUsize::new(0),
            installs: AtomicUsize::new(0),
            restarts: AtomicUsize::new(0),
        })
    }

    fn with_news() -> Arc<Self> {
        Self::new(Ok(Some(Found {
            version: NEXT.into(),
            notes: "Faster tables.".into(),
        })))
    }

    fn held(self: &Arc<Self>) -> Sender<()> {
        let (go, wait) = channel();
        *self.hold.lock().unwrap() = Some(wait);
        go
    }
}

impl Updater for Feed {
    fn check(&self) -> Result<Option<Found>, Problem> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        self.check.lock().unwrap().clone()
    }

    fn install(&self, progress: &mut dyn FnMut(u8)) -> Result<(), Problem> {
        self.installs.fetch_add(1, Ordering::SeqCst);
        progress(40);
        if let Some(wait) = self.hold.lock().unwrap().take() {
            wait.recv().ok();
        }
        self.install.lock().unwrap().clone()
    }

    fn restart(&self, _: &mut App) {
        self.restarts.fetch_add(1, Ordering::SeqCst);
    }
}

fn app<'a>(feed: &Arc<Feed>, automatic: bool, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut settings = crate::support::settings_for(PROD);
    settings.manual_updates = !automatic;
    let ui = Ui::start(settings, None, fakecloud::FakeCloud::start(), cx);
    let feed = feed.clone();
    ui.cx.update(|cx| updates::install(Some(feed), cx));
    ui
}

/// Settings, at the part about new versions: the last one on the page.
fn settings(ui: &mut Ui) {
    ui.press("cmd-,");
    ui.press("end");
}

/// The first look for a new version comes a little after the start.
fn wait_for_the_first_look(ui: &mut Ui) {
    ui.cx
        .executor()
        .advance_clock(updates::FIRST_CHECK + Duration::from_secs(1));
    ui.settle();
}

#[gpui_kit::test]
fn a_new_version_downloads_by_itself_and_waits_for_the_restart(cx: &mut TestAppContext) {
    let feed = Feed::with_news();
    let mut ui = app(&feed, true, cx);
    wait_for_the_first_look(&mut ui);
    ui.until_label("Update ready: version 0.0.2");
    assert_eq!(feed.restarts.load(Ordering::SeqCst), 0, "never by itself");

    ui.click("update-ready");
    ui.until_text("Restart to use 0.0.2?");
    ui.until_text("Faster tables.");
    ui.press("escape");
    ui.until_faded();
    assert_eq!(feed.restarts.load(Ordering::SeqCst), 0);

    ui.click("update-ready");
    ui.click("confirm-ok");
    ui.until("the restart", |_, _| feed.restarts.load(Ordering::SeqCst) == 1);
}

#[gpui_kit::test]
fn it_looks_again_every_few_hours(cx: &mut TestAppContext) {
    let feed = Feed::new(Ok(None));
    let mut ui = app(&feed, true, cx);
    wait_for_the_first_look(&mut ui);
    ui.until("the first look", |_, _| feed.checks.load(Ordering::SeqCst) == 1);
    ui.cx.executor().advance_clock(updates::EVERY + Duration::from_secs(1));
    ui.until("the second look", |_, _| feed.checks.load(Ordering::SeqCst) == 2);
}

#[gpui_kit::test]
fn settings_say_when_this_is_the_newest(cx: &mut TestAppContext) {
    let feed = Feed::new(Ok(None));
    let mut ui = app(&feed, true, cx);
    settings(&mut ui);
    ui.until_label("Not checked yet");
    ui.click("check-updates");
    ui.until_text("You have the newest version");
    assert!(ui.settings().last_update_check.is_some(), "remembered");
}

#[gpui_kit::test]
fn the_download_shows_how_far_it_is(cx: &mut TestAppContext) {
    let feed = Feed::with_news();
    let go = feed.held();
    let mut ui = app(&feed, true, cx);
    settings(&mut ui);
    ui.click("check-updates");
    ui.until_label("Downloading 0.0.2: 40%");
    go.send(()).unwrap();
    ui.until_label("0.0.2 is installed. It starts when the app restarts.");
}

#[gpui_kit::test]
fn with_automatic_updates_off_the_user_starts_the_download(cx: &mut TestAppContext) {
    let feed = Feed::with_news();
    let mut ui = app(&feed, false, cx);
    wait_for_the_first_look(&mut ui);
    assert_eq!(feed.checks.load(Ordering::SeqCst), 0, "off means no looking either");

    settings(&mut ui);
    ui.click("check-updates");
    ui.until_label("Version 0.0.2 is available");
    assert_eq!(feed.installs.load(Ordering::SeqCst), 0);
    ui.click("download-update");
    ui.until_label("0.0.2 is installed. It starts when the app restarts.");
}

#[gpui_kit::test]
fn the_automatic_switch_is_remembered(cx: &mut TestAppContext) {
    let feed = Feed::new(Ok(None));
    let mut ui = app(&feed, true, cx);
    settings(&mut ui);
    ui.click("auto-update");
    assert!(ui.settings().manual_updates);
    ui.click("auto-update");
    assert!(!ui.settings().manual_updates);
}

#[gpui_kit::test]
fn a_failed_check_says_why_and_can_be_tried_again(cx: &mut TestAppContext) {
    let feed = Feed::new(Err(Problem::Failed("The server did not answer.".into())));
    let mut ui = app(&feed, true, cx);
    settings(&mut ui);
    ui.click("check-updates");
    ui.until_label("The update didn't work. The server did not answer.");
    *feed.check.lock().unwrap() = Ok(None);
    ui.click("check-updates");
    ui.until_text("You have the newest version");
}

#[gpui_kit::test]
fn an_update_that_cannot_be_installed_here_offers_the_download_page(cx: &mut TestAppContext) {
    let feed = Feed::with_news();
    *feed.install.lock().unwrap() = Err(Problem::Blocked("The app can't be replaced where it is.".into()));
    let mut ui = app(&feed, true, cx);
    settings(&mut ui);
    ui.click("check-updates");
    ui.until_label("Version 0.0.2 can't be installed here. The app can't be replaced where it is.");
    ui.until_label("Open the download page");
}

#[gpui_kit::test]
fn a_build_that_cannot_update_says_so(cx: &mut TestAppContext) {
    let mut ui = Ui::open(PROD, cx);
    settings(&mut ui);
    ui.until_label("This build doesn't update itself");
    assert!(!ui.shows("Update automatically"));
}

#[gpui_kit::test]
fn restarting_asks_first_while_work_is_running(cx: &mut TestAppContext) {
    let feed = Feed::with_news();
    let mut ui = crate::storage::folder("northwind-data-lake-raw", "models/", cx);
    let same = feed.clone();
    ui.cx.update(|cx| updates::install(Some(same), cx));
    ui.fake
        .fault(fakecloud::Fault::new("alt=media", fakecloud::FaultKind::Drip(40)));
    crate::storage::select(&mut ui, "berth-forecast.bin");
    ui.press("cmd-d");
    ui.until_text("of 24.0 MB");
    wait_for_the_first_look(&mut ui);
    ui.click("update-ready");
    ui.click("confirm-ok");
    ui.until_text("Stop and restart?");
    assert_eq!(feed.restarts.load(Ordering::SeqCst), 0);
    ui.press("escape");
    ui.until_gone("Stop and restart?");
    assert_eq!(feed.restarts.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn the_search_looks_for_a_new_version_and_restarts_into_it(cx: &mut TestAppContext) {
    let feed = Feed::with_news();
    let mut ui = app(&feed, false, cx);
    ui.press("cmd-k");
    assert!(!ui.shows("Restart to update"), "nothing is waiting yet");
    ui.input("check for updates");
    ui.press("enter");
    ui.until_label("Version 0.0.2 is available");
    ui.click("download-update");
    ui.until_label("0.0.2 is installed. It starts when the app restarts.");
    ui.press("cmd-k");
    ui.input("restart to update");
    ui.press("enter");
    ui.until("the restart", |_, _| feed.restarts.load(Ordering::SeqCst) == 1);
}

/// The fullest top bar there is, in the smallest window: nothing may be cut off.
#[gpui_kit::test]
fn in_a_small_window_the_menu_stays_whole_when_an_update_waits(cx: &mut TestAppContext) {
    let mut ui = crate::spanner::orders(cx);
    ui.cx.update(|cx| {
        gcloud_ui::state::AppState::edit_settings(cx, |s| s.set_production(PROD, true));
        gcloud_ui::state::AppState::set_editing(cx, PROD, true);
        updates::install(Some(Feed::with_news()), cx);
    });
    ui.cx
        .simulate_window_resize(ui.window, gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.)));
    wait_for_the_first_look(&mut ui);
    ui.until_label("Update ready: version 0.0.2");
    let menu = ui.find("more").unwrap().bounds();
    assert!(menu.right() <= gpui_kit::px(1000.), "the menu is at {menu:?}");
}

#[gpui_kit::test]
fn sample_data_asks_first_while_a_new_version_downloads(cx: &mut TestAppContext) {
    let feed = Feed::with_news();
    let _go = feed.held();
    let mut ui = app(&feed, true, cx);
    let (asked, install) = crate::welcome::switching(false);
    ui.cx.update(install);
    wait_for_the_first_look(&mut ui);
    ui.press("cmd-k");
    ui.input("try with sample data");
    ui.press("enter");
    ui.until_text("Stop and restart?");
    ui.until_text("Download of version 0.0.2");
    assert!(asked.borrow().is_empty(), "not before the answer");
}

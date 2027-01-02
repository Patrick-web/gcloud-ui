//! The Logs tool as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::logging::live::EVERY;
use cloud_core::logging::query;
use cloud_core::settings::Settings;
use cloud_core::when;
use fakecloud::logging::{CHECKOUT, DEADLINE, ERRORS, FRONT};
use fakecloud::{EMPTY, FLOOD, FakeCloud, Fault, FaultKind, PROD, STAGING};
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{ClipboardItem, Role, TestAppContext};
use support::{Ui, settings_for};

/// Every request for lines.
const LOG: &str = "entries:list";
/// The request for the second thousand.
const SECOND: &str = " page entry-1000";
const FIRST: &str = "At least 1,000 lines · read back to ";
/// The stretches of the chart.
const BARS: usize = 60;
const ONLY_ERRORS: &str = "severity>=ERROR";

fn settings(project: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("logging".into());
    // Never into the real Downloads folder.
    let downloads = tempfile::tempdir().unwrap().keep();
    s.download_folder = Some(downloads.display().to_string());
    s
}

fn opening<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    Ui::start(settings(project), None, fake, cx)
}

fn said(ui: &mut Ui, id: &str) -> Option<String> {
    ui.find(id).and_then(|e| e.label().map(str::to_string))
}

fn says(ui: &mut Ui, id: &str) -> String {
    said(ui, id).unwrap_or_else(|| panic!("{id} is not on screen"))
}

/// Waits until the line below the list has these words.
pub(crate) fn until_foot(ui: &mut Ui, part: &str) {
    ui.until(&format!("the foot to say {part}"), |w, _| {
        let foot = w.try_find("logs-read");
        foot.is_some_and(|e| e.label().is_some_and(|l| l.contains(part)))
    });
}

/// The first thousand lines of the last hour.
pub(crate) fn logs<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = opening(project, fake, cx);
    until_foot(&mut ui, FIRST);
    ui
}

/// The severity of every row on the screen: a row is named by its first cell.
fn rows(ui: &mut Ui) -> Vec<String> {
    let rows = ui.labels_of(Role::Row);
    rows.into_iter().filter(|r| !r.is_empty()).collect()
}

/// Whether a line of the list holds this. The panel of filters names the sources too.
fn in_list(ui: &mut Ui, part: &str) -> bool {
    ui.labels_of(Role::Cell).iter().any(|c| c.contains(part))
}

/// The top of the list. A bar above the list takes the place of its last row, so the end can differ.
fn top(ui: &mut Ui) -> Vec<String> {
    rows(ui).into_iter().take(15).collect()
}

/// "0 lines" as a count, and not as the end of "1,000 lines".
fn says_zero(ui: &mut Ui) -> bool {
    let labels = ui.labels();
    labels
        .iter()
        .any(|l| l.starts_with("0 lines") || l.contains(" 0 lines"))
}

/// The lines of a file that begin an entry: a message can go over several lines.
fn entries(lines: &[String]) -> usize {
    lines.iter().filter(|l| l.starts_with("20") && l.contains("T")).count()
}

/// The field of the search.
fn field(ui: &mut Ui) -> Option<gpui_kit::test::ElementSnapshot> {
    ui.with(|w, _| {
        w.find_all_by_label("Search the log")
            .into_iter()
            .find(|e| e.role() == Some(Role::MultilineTextInput))
    })
}

/// Puts the keyboard into the search, behind what stands there: a click in its middle can hit a chip.
fn into_search(ui: &mut Ui) {
    let place = field(ui).expect("the search field").bounds();
    let at = gpui_kit::point(place.right() - gpui_kit::px(12.), place.center().y);
    ui.with(|w, cx| {
        w.pointer_down(at, gpui_kit::MouseButton::Left, cx);
        w.pointer_up(at, gpui_kit::MouseButton::Left, cx);
    });
}

/// Writes a search and runs it.
pub(crate) fn search(ui: &mut Ui, text: &str) {
    into_search(ui);
    ui.press("cmd-a");
    match text.is_empty() {
        true => ui.press("backspace"),
        false => ui.input(text),
    }
    ui.press("enter");
    ui.settle();
}

fn files(ui: &mut Ui) -> Vec<std::path::PathBuf> {
    let folder = ui.settings().download_folder.clone().unwrap();
    std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect()
}

/// Exports, and gives the name of the newest file with its lines. The file is taken away again.
fn exported(ui: &mut Ui) -> (String, Vec<String>) {
    ui.press("cmd-shift-s");
    ui.until_text("Exported");
    let files = files(ui);
    assert_eq!(files.len(), 1, "{files:?}");
    let text = std::fs::read_to_string(&files[0]).unwrap();
    let name = files[0].file_name().unwrap().to_string_lossy().to_string();
    std::fs::remove_file(&files[0]).unwrap();
    (name, text.lines().map(str::to_string).collect())
}

fn switch(ui: &mut Ui, project: &str) {
    ui.press("cmd-p");
    ui.input(project);
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(project));
    ui.settle();
}

#[gpui_kit::test]
fn the_newest_lines_come_first_and_older_ones_when_asked(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    for head in ["Severity", "Time", "Source", "Message"] {
        assert!(ui.shows(head), "{head}");
    }
    assert_eq!(ui.fake.count(LOG), 1, "a thousand lines, and then the user decides");
    let first = rows(&mut ui);
    assert!(first.len() > 5, "{first:?}");
    assert_eq!(says(&mut ui, "read-older"), "Read older lines");
    ui.click("read-older");
    until_foot(&mut ui, "At least 2,000 lines · read back to ");
    assert_eq!(rows(&mut ui)[..3], first[..3], "the list stays where it was");
    ui.click("read-older");
    until_foot(&mut ui, " lines in the last hour");
    let foot = says(&mut ui, "logs-read");
    assert!(!foot.contains("At least") && !foot.contains("read back"), "{foot}");
    assert!(ui.find("read-older").is_none(), "there is nothing older");
    assert_eq!(ui.fake.count(LOG), 3);
}

#[gpui_kit::test]
fn a_search_in_the_language_of_google_runs_on_enter(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    into_search(&mut ui);
    ui.input(ONLY_ERRORS);
    ui.settle();
    assert_eq!(ui.fake.count(LOG), 1, "nothing is asked while writing");
    ui.press("enter");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let found = rows(&mut ui);
    assert!(!found.is_empty() && found.iter().all(|r| r == "Error"), "{found:?}");
    assert!(in_list(&mut ui, CHECKOUT) && ui.shows(DEADLINE));
    assert!(!in_list(&mut ui, FRONT), "only lines of the service with the errors");
    assert!(ui.find("read-older").is_none());
}

#[gpui_kit::test]
fn a_search_that_cant_be_read_keeps_the_lines_and_asks_nothing(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = top(&mut ui);
    search(&mut ui, "severity>=");
    let mistake = says(&mut ui, "query-mistake");
    let said = "The search can't be read after \"severity>=\": A value must follow severity>=. The lines are";
    assert!(mistake.starts_with(said), "{mistake}");
    assert_eq!(top(&mut ui), before);
    assert_eq!(ui.fake.count(LOG), 1);
    assert!(!ui.shows("No lines"));
    // The place is marked: what is written next stands where the search stopped being readable.
    ui.input("ERROR");
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    search(&mut ui, "deadline ) timeout");
    let mistake = says(&mut ui, "query-mistake");
    assert!(
        mistake.starts_with("The search can't be read at \")\": This bracket"),
        "{mistake}"
    );
    assert_eq!(top(&mut ui), before);
    ui.input("OR");
    assert_eq!(written(&mut ui), "deadline OR timeout");
    // The same in a project without lines: a mistake is not an empty log.
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert!(ui.find("query-mistake").is_none());
}

#[gpui_kit::test]
fn no_lines_is_said_with_the_time_and_the_filters_and_offers_a_longer_time(cx: &mut TestAppContext) {
    let mut ui = opening(EMPTY, FakeCloud::start(), cx);
    ui.until_text("No lines in the last hour");
    assert!(!ui.shows("with these filters"));
    assert!(ui.find("clear-search").is_none(), "there is no filter to remove");
    assert_eq!(says(&mut ui, "look-longer"), "Last 6 hours");
    ui.click("look-longer");
    ui.until_text("No lines in the last 6 hours");
    search(&mut ui, ONLY_ERRORS);
    ui.until_text("No lines in the last 6 hours with these filters");
    assert_eq!(says(&mut ui, "clear-search"), "Remove the filters");
    ui.click("clear-search");
    ui.until_gone("with these filters");
    assert!(ui.shows("No lines in the last 6 hours"));
}

#[gpui_kit::test]
fn no_lines_is_not_said_while_google_is_still_searching(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    // Google answers with nothing and "go on", and the rest takes long.
    fake.fault(Fault::new(LOG, FaultKind::NotYet).times(1));
    fake.fault(Fault::new(" page entry-0", FaultKind::Slow(60_000)));
    let mut ui = opening(EMPTY, fake, cx);
    ui.until_asked(" page entry-0");
    ui.settle();
    assert!(ui.shows("Reading the log"));
    assert!(!ui.shows("No lines"));
    ui.fake.clear_faults();
    ui.press("cmd-r");
    ui.until_text("No lines in the last hour");
}

#[gpui_kit::test]
fn a_line_opens_in_the_panel_and_stays_there_when_the_list_loses_it(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    ui.press("down");
    assert!(ui.find("logs-panel").is_none(), "the arrows alone don't open it");
    ui.press("enter");
    let panel = says(&mut ui, "logs-panel");
    assert!(panel.starts_with("Error at "), "{panel}");
    for part in [CHECKOUT, DEADLINE, "severity", "resource.type", "cloud_run_revision"] {
        assert!(in_panel(&mut ui, part), "{part}");
    }
    // Only the other lines of its request are asked for, to say how many they are.
    let asked = ui.fake.count(LOG);
    assert!(asked <= 3, "enter in the list reads nothing of the list again: {asked}");
    assert_eq!(ui.fake.count("page "), 0);
    search(&mut ui, "severity=DEBUG");
    until_foot(&mut ui, " in the last hour");
    assert_eq!(says(&mut ui, "logs-panel"), panel);
    assert_eq!(
        says(&mut ui, "line-gone"),
        "Not in the list any more. The search or the time leaves it out."
    );
    ui.click("close-panel");
    assert!(ui.find("logs-panel").is_none());
}

#[gpui_kit::test]
fn a_list_that_was_read_to_its_end_is_exported_whole(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let (name, lines) = exported(&mut ui);
    assert!(name.starts_with("Logs of northwind-prod-4481, last hour"), "{name}");
    assert!(!name.contains("not complete"), "{name}");
    assert_eq!(lines[0], "Time,Severity,Source,Message");
    assert_eq!(entries(&lines), ERRORS);
    assert!(
        lines[1].contains(",ERROR,checkout-api,") && lines[1].contains(DEADLINE),
        "{}",
        lines[1]
    );
}

/// One way in which reading fails, and the words that name it.
struct Case {
    kind: FaultKind,
    reason: &'static str,
    /// The window says it, for every tool. The page does not say it again.
    told: bool,
}

const fn case(kind: FaultKind, reason: &'static str, told: bool) -> Case {
    Case { kind, reason, told }
}

const REFUSED: Case = case(FaultKind::Forbidden, "You need logging.logEntries.list.", false);
const EXPIRED: Case = case(FaultKind::Expired, "session has expired", true);
const LIMITED: Case = case(FaultKind::Quota, "Google Cloud is limiting requests.", false);
const BROKEN: Case = case(FaultKind::Unavailable, "Google Cloud had a problem.", false);
const OFFLINE: Case = case(FaultKind::DropAfter, "Can't reach Google Cloud", true);

/// What must hold beside every failure, whatever the user did before: `after` names that.
fn holds(ui: &mut Ui, case: &Case, after: &str) {
    // Google is asked again first, and the client tries more than once.
    ui.until(&format!("the bar after {after}"), |w, _| {
        w.try_find("logs-missing").is_some()
    });
    for wrong in ["No lines", "No entries"] {
        assert!(!ui.shows(wrong), "{wrong} after {after}");
    }
    assert!(!says_zero(ui), "0 lines after {after}");
    let bar = says(ui, "logs-missing");
    assert!(bar.contains("could not be read"), "{bar} after {after}");
    let labels = ui.labels();
    let bars = labels.iter().filter(|l| l.contains("could not be read")).count();
    assert_eq!(bars, 1, "one bar after {after}: {labels:?}");
    match case.told {
        true => assert!(!bar.contains(case.reason), "{bar} after {after}"),
        false => {
            assert_eq!(bar.matches(case.reason).count(), 1, "{bar} after {after}");
            let times = labels.iter().filter(|l| l.contains(case.reason)).count();
            assert_eq!(times, 1, "the reason once after {after}: {labels:?}");
        }
    }
    // One button that asks again: the warning of the window has it, or the bar of the page.
    let both = [ui.find("trouble-action").is_some(), ui.find("logs-again").is_some()];
    assert_eq!(both, [case.told, !case.told], "after {after}");
    assert!(ui.find("logs-error").is_none(), "after {after}");
    if let Some(foot) = said(ui, "logs-read") {
        assert!(foot.starts_with("At least "), "{foot} after {after}");
    }
}

/// Everything was read, then Google can't be asked any more.
fn fails_after_reading(case: &Case, cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = top(&mut ui);
    ui.fake.fault(Fault::new(LOG, case.kind.clone()));

    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("logs-missing").is_some());
    holds(&mut ui, case, "a refresh");
    assert_eq!(top(&mut ui), before, "what was read stays");
    let bar = says(&mut ui, "logs-missing");
    assert!(bar.starts_with("The log could not be read again."), "{bar}");
    assert!(bar.contains("These lines are from "), "{bar}");

    search(&mut ui, ONLY_ERRORS);
    holds(&mut ui, case, "another search");
    let found = rows(&mut ui);
    assert!(!found.is_empty() && found.iter().all(|r| r == "Error"), "{found:?}");
    assert_eq!(says(&mut ui, "logs-read"), format!("At least {ERRORS} lines"));

    search(&mut ui, "\"nothing-like-this\"");
    holds(&mut ui, case, "a search without a match");
    assert!(ui.shows("No match in what was read"));
    assert!(rows(&mut ui).is_empty());

    search(&mut ui, "");
    holds(&mut ui, case, "the search was removed");
    assert_eq!(top(&mut ui), before);

    span(&mut ui, "6 hours");
    ui.settle();
    holds(&mut ui, case, "a longer time");
    assert_eq!(top(&mut ui), before);
    span(&mut ui, "1 hour");
    ui.settle();

    // A click into the empty field offers what to write. Escape puts that away, and Down goes to the lines.
    into_search(&mut ui);
    ui.press("escape");
    ui.press("down");
    ui.press("enter");
    assert!(ui.find("logs-panel").is_some());
    holds(&mut ui, case, "a line was opened");
    ui.press("escape");
    assert!(ui.find("logs-panel").is_none());
    holds(&mut ui, case, "the line was closed");

    switch(&mut ui, STAGING);
    switch(&mut ui, PROD);
    holds(&mut ui, case, "another project and back");
    assert_eq!(top(&mut ui), before);
    assert_eq!(bars(&mut ui).len(), BARS, "the chart of what was read stays");

    search(&mut ui, "retrying");
    holds(&mut ui, case, "a search to keep");
    ui.click("save-search");
    ui.settle();
    ui.input("Kept");
    ui.click("prompt-ok");
    ui.settle();
    holds(&mut ui, case, "the search was saved");
    search(&mut ui, "");
    holds(&mut ui, case, "the search was taken away");
    into_search(&mut ui);
    ui.settle();
    assert!(offered(&mut ui).iter().any(|o| o.starts_with("Saved search: Kept")));
    ui.press("escape");

    let (name, lines) = exported(&mut ui);
    assert!(name.contains("not complete"), "{name}");
    let last = lines.last().unwrap();
    assert!(
        last.contains("Not complete: The log could not be read again."),
        "{last}"
    );

    ui.fake.clear_faults();
    ui.click("logs-again");
    ui.until_gone("could not be read");
    until_foot(&mut ui, FIRST);
}

/// Google can't be asked from the first moment on.
fn fails_from_the_start(case: &Case, cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(LOG, case.kind.clone()));
    let mut ui = opening(PROD, fake, cx);
    let alone = |ui: &mut Ui, after: &str| {
        ui.until("the failure", |w, _| w.try_find("logs-error").is_some());
        for wrong in ["No lines", "No entries", "No match"] {
            assert!(!ui.shows(wrong), "{wrong} after {after}");
        }
        assert!(!says_zero(ui), "0 lines after {after}");
        assert!(ui.find("logs-missing").is_none(), "said once, after {after}");
        assert!(ui.find("logs-read").is_none(), "after {after}");
        assert!(rows(ui).is_empty(), "after {after}");
    };
    alone(&mut ui, "opening");
    if !case.told {
        let all = ui.labels().join(" | ");
        let reason = case.reason.trim_start_matches("You need ").trim_end_matches('.');
        assert!(all.contains(reason), "{all}");
    }
    ui.press("cmd-r");
    alone(&mut ui, "a refresh");
    search(&mut ui, ONLY_ERRORS);
    alone(&mut ui, "another search");
    search(&mut ui, "");
    span(&mut ui, "6 hours");
    ui.settle();
    alone(&mut ui, "a longer time");
    span(&mut ui, "1 hour");
    switch(&mut ui, STAGING);
    switch(&mut ui, PROD);
    alone(&mut ui, "another project and back");
    ui.press("cmd-shift-s");
    ui.settle();
    assert!(files(&mut ui).is_empty(), "there is nothing to export");
    ui.fake.clear_faults();
    ui.press("cmd-r");
    until_foot(&mut ui, FIRST);
    assert!(ui.find("logs-error").is_none());
}

#[gpui_kit::test]
fn without_permission_what_was_read_stays_and_the_permission_is_named(cx: &mut TestAppContext) {
    fails_after_reading(&REFUSED, cx);
}

#[gpui_kit::test]
fn without_permission_from_the_start_the_page_says_so_and_not_that_there_is_nothing(cx: &mut TestAppContext) {
    fails_from_the_start(&REFUSED, cx);
}

#[gpui_kit::test]
fn when_the_login_runs_out_what_was_read_stays(cx: &mut TestAppContext) {
    fails_after_reading(&EXPIRED, cx);
}

/// Nothing was read yet, so the window asks for the login in the place of the page.
/// A login that ran out refuses every request, not only those of the log.
#[gpui_kit::test]
fn with_a_login_that_ran_out_the_window_asks_for_it_and_nothing_is_called_empty(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("", FaultKind::Expired));
    let mut ui = opening(PROD, fake, cx);
    ui.until_text("Your Google Cloud session has expired");
    for wrong in ["No lines", "No entries", "No match"] {
        assert!(!ui.shows(wrong), "{wrong}");
    }
    assert!(!says_zero(&mut ui) && rows(&mut ui).is_empty());
    let labels = ui.labels();
    let said = labels.iter().filter(|l| l.contains("session has expired")).count();
    assert_eq!(said, 1, "{labels:?}");
    ui.press("cmd-shift-s");
    ui.settle();
    assert!(files(&mut ui).is_empty(), "there is nothing to export");
    ui.fake.clear_faults();
    ui.until_label("Check again");
    ui.click("check-again");
    until_foot(&mut ui, FIRST);
}

#[gpui_kit::test]
fn when_google_limits_requests_what_was_read_stays(cx: &mut TestAppContext) {
    fails_after_reading(&LIMITED, cx);
}

#[gpui_kit::test]
fn when_google_limits_requests_from_the_start_the_page_says_so(cx: &mut TestAppContext) {
    fails_from_the_start(&LIMITED, cx);
}

#[gpui_kit::test]
fn when_google_has_a_problem_what_was_read_stays(cx: &mut TestAppContext) {
    fails_after_reading(&BROKEN, cx);
}

#[gpui_kit::test]
fn when_google_has_a_problem_from_the_start_the_page_says_so(cx: &mut TestAppContext) {
    fails_from_the_start(&BROKEN, cx);
}

#[gpui_kit::test]
fn without_a_connection_what_was_read_stays(cx: &mut TestAppContext) {
    fails_after_reading(&OFFLINE, cx);
}

#[gpui_kit::test]
fn without_a_connection_from_the_start_the_page_does_not_say_that_there_is_nothing(cx: &mut TestAppContext) {
    fails_from_the_start(&OFFLINE, cx);
}

/// Live while Google can't be asked: neither the stream nor the list gives an answer.
fn live_fails(case: &Case, cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = top(&mut ui);
    ui.fake.fault(Fault::new("entries:", case.kind.clone()));
    ui.press("cmd-r");
    holds(&mut ui, case, "a refresh");
    ui.click("live");
    ui.settle();
    holds(&mut ui, case, "Live was started");
    assert_eq!(top(&mut ui), before);
    ui.click("live");
    ui.settle();
    holds(&mut ui, case, "Live was stopped");
    assert_eq!(top(&mut ui), before);
}

/// Live from a start at which nothing could be read.
fn live_fails_from_the_start(case: &Case, cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("entries:", case.kind.clone()));
    let mut ui = opening(PROD, fake, cx);
    ui.until("the failure", |w, _| w.try_find("logs-error").is_some());
    ui.click("live");
    ui.settle();
    for wrong in ["No lines", "No entries", "No match"] {
        assert!(!ui.shows(wrong), "{wrong}");
    }
    assert!(!says_zero(&mut ui) && rows(&mut ui).is_empty());
}

#[gpui_kit::test]
fn live_without_permission_keeps_what_was_read(cx: &mut TestAppContext) {
    live_fails(&REFUSED, cx);
}

#[gpui_kit::test]
fn live_while_google_has_a_problem_keeps_what_was_read(cx: &mut TestAppContext) {
    live_fails(&BROKEN, cx);
}

#[gpui_kit::test]
fn live_without_permission_from_the_start_calls_nothing_empty(cx: &mut TestAppContext) {
    live_fails_from_the_start(&REFUSED, cx);
}

#[gpui_kit::test]
fn live_while_google_has_a_problem_from_the_start_calls_nothing_empty(cx: &mut TestAppContext) {
    live_fails_from_the_start(&BROKEN, cx);
}

#[gpui_kit::test]
fn at_the_limit_on_reads_the_bar_says_when_reading_goes_on_and_it_does(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = top(&mut ui);
    ui.fake.fault(Fault::new(LOG, FaultKind::Quota));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("logs-missing").is_some());
    let bar = says(&mut ui, "logs-missing");
    assert!(bar.contains("Reading goes on at "), "{bar}");
    assert_eq!(top(&mut ui), before);
    ui.fake.clear_faults();
    // Nobody presses anything.
    let minute = std::time::Duration::from_secs(61);
    ui.cx.executor().advance_clock(minute);
    ui.until_gone("could not be read");
    until_foot(&mut ui, FIRST);
}

#[gpui_kit::test]
fn lines_that_this_account_may_not_read_are_named_with_the_permission(cx: &mut TestAppContext) {
    const HIDDEN: &str = "Data Access lines are not shown. You need logging.privateLogEntries.list.";
    let fake = FakeCloud::start();
    fake.fault(Fault::new("testIamPermissions", FaultKind::Empty));
    let mut ui = logs(PROD, fake, cx);
    ui.until("the bar", |w, _| w.try_find("logs-missing").is_some());
    assert_eq!(says(&mut ui, "logs-missing"), HIDDEN);
    // With a failure it is one bar still.
    ui.fake.fault(Fault::new(LOG, FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("both", |w, _| {
        let bar = w.try_find("logs-missing").and_then(|e| e.label().map(str::to_string));
        bar.is_some_and(|b| b.contains("could not be read") && b.ends_with(HIDDEN))
    });
    let labels = ui.labels();
    let said = labels.iter().filter(|l| l.contains("Data Access")).count();
    assert_eq!(said, 1, "{labels:?}");
    ui.fake.clear_faults();
    ui.click("logs-again");
    ui.until_gone("Data Access lines");
    assert!(ui.find("logs-missing").is_none());
}

/// Whatever is done with the lines, Google is only asked to read.
#[gpui_kit::test]
fn the_tool_only_reads(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    ui.press("cmd-r");
    ui.click_role(Role::Cell, CHECKOUT);
    ui.settle();
    ui.press("escape");
    ui.press("l");
    ui.settle();
    ui.press("l");
    ui.settle();
    exported(&mut ui);
    let reads = ["entries:list", "entries:tail", ":testIamPermissions"];
    let asked = ui.fake.requests();
    for line in &asked {
        let gets = line.starts_with("GET ");
        assert!(gets || reads.iter().any(|r| line.contains(r)), "{line}");
    }
}

#[gpui_kit::test]
fn a_slow_answer_keeps_what_was_read_and_can_be_stopped(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = top(&mut ui);
    ui.fake.fault(Fault::new(LOG, FaultKind::Slow(60_000)));
    ui.press("cmd-r");
    until_foot(&mut ui, "At least 1,000 lines · reading again…");
    assert_eq!(top(&mut ui), before);
    assert!(ui.find("logs-missing").is_none(), "nothing failed");
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("At least {ERRORS} lines · reading again…"));
    search(&mut ui, "\"nothing-like-this\"");
    ui.until_text("Reading the log");
    assert!(!ui.shows("No lines") && !ui.shows("No match"));
    search(&mut ui, "");
    until_foot(&mut ui, "At least 1,000 lines · reading again…");
    assert!(ui.find("stop-reading").is_none(), "not slow yet");
    let waited = std::time::Duration::from_secs(2);
    ui.cx.executor().advance_clock(waited);
    until_foot(&mut ui, "At least 1,000 lines · still reading…");
    assert_eq!(says(&mut ui, "stop-reading"), "Stop");
    ui.click("stop-reading");
    let bar = says(&mut ui, "logs-missing");
    assert!(bar.starts_with("Reading was stopped. These lines are from "), "{bar}");
    assert!(bar.ends_with("Nothing can be said about the rest."), "{bar}");
    assert_eq!(says(&mut ui, "logs-read"), "At least 1,000 lines");
    assert_eq!(top(&mut ui), before);
    let (name, lines) = exported(&mut ui);
    assert!(name.contains("not complete"), "{name}");
    assert!(lines.last().unwrap().contains("Not complete: Reading was stopped."));
    ui.fake.clear_faults();
    ui.click("logs-again");
    until_foot(&mut ui, FIRST);
    assert!(ui.find("logs-missing").is_none());
}

#[gpui_kit::test]
fn a_slow_first_answer_shows_that_it_reads_and_can_be_stopped(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(LOG, FaultKind::Slow(60_000)));
    let mut ui = opening(PROD, fake, cx);
    ui.until_text("Reading the log");
    assert!(!ui.shows("No lines"));
    ui.press("escape");
    ui.until_text("Loading was cancelled");
    assert!(!ui.shows("No lines") && ui.find("logs-missing").is_none());
    ui.fake.clear_faults();
    ui.click("load-again");
    until_foot(&mut ui, FIRST);
}

#[gpui_kit::test]
fn when_only_a_part_arrives_the_list_says_from_where_on_lines_are_missing(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = top(&mut ui);
    let back = says(&mut ui, "logs-read").replace(FIRST, "");
    ui.fake.fault(Fault::new(SECOND, FaultKind::Unavailable));
    ui.click("read-older");
    ui.until("the bar", |w, _| w.try_find("logs-missing").is_some());
    let bar = says(&mut ui, "logs-missing");
    let whole = format!("Complete from {back} to ");
    let why = ". Older lines could not be read. Google Cloud had a problem.";
    assert!(bar.starts_with(&whole) && bar.ends_with(why), "{bar}");
    assert_eq!(says(&mut ui, "logs-read"), "At least 1,000 lines");
    assert_eq!(top(&mut ui), before);
    assert!(
        !ui.shows("No lines") && ui.find("read-older").is_none(),
        "one button: Try again"
    );
    let (name, lines) = exported(&mut ui);
    assert!(name.contains("not complete"), "{name}");
    assert_eq!(entries(&lines), 1000);
    assert!(lines.last().unwrap().contains(&format!("Not complete: {whole}")));
    ui.fake.clear_faults();
    let (all, second) = (ui.fake.count(LOG), ui.fake.count(SECOND));
    ui.click("logs-again");
    until_foot(&mut ui, "At least 2,000 lines · read back to ");
    assert!(ui.find("logs-missing").is_none());
    assert_eq!(ui.fake.count(SECOND), second + 1, "it went on where it failed");
    assert_eq!(ui.fake.count(LOG), all + 1, "and did not start again");
}

// ---- severity and source ---------------------------------------------------------------------------

/// What stands in the search field.
fn written(ui: &mut Ui) -> String {
    let value = field(ui).and_then(|e| e.value().map(|v| v.to_string()));
    // Behind the last chip stands a space, so that writing goes on as a new condition.
    value.unwrap_or_default().trim_end().to_string()
}

/// What the chips in the search say, from the left.
fn chips(ui: &mut Ui) -> Vec<String> {
    let chip = |ui: &mut Ui, i: usize| {
        ui.find(&format!("chip-{i}"))
            .and_then(|c| c.label().map(|l| l.to_string()))
    };
    (0..).map_while(|i| chip(ui, i)).collect()
}

fn as_text(ui: &mut Ui) -> bool {
    ui.find("search-as-text").unwrap().checked() == Some(true)
}

/// The whole name of a severity box. It ends with a count, which changes.
fn level(ui: &mut Ui, word: &str) -> String {
    ui.settle();
    // A box has no count when the search leaves its lines out.
    let name = format!("Severity {word}");
    let all = ui.labels_of(Role::CheckBox);
    let found = all.iter().find(|l| **l == name || l.starts_with(&format!("{name}:")));
    found.unwrap_or_else(|| panic!("no box {word} in {all:?}")).clone()
}

fn press_level(ui: &mut Ui, word: &str) {
    let name = level(ui, word);
    ui.click_label(&name);
    ui.settle();
}

/// The severity boxes that are ticked.
fn chosen_level(ui: &mut Ui) -> String {
    ui.settle();
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::CheckBox);
        let on = all.iter().filter(|t| t.selected() == Some(true));
        on.filter_map(|t| t.label()?.strip_prefix("Severity "))
            .map(|l| l.split(':').next().unwrap().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    })
}

#[gpui_kit::test]
fn the_severity_boxes_write_the_search_and_count_the_lines_read(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(chosen_level(&mut ui), "", "nothing is ticked: every level is listed");
    // The first thousand lines go back past the six minutes in which payments failed.
    assert_eq!(
        level(&mut ui, "Error and worse"),
        format!("Severity Error and worse: {ERRORS} lines read")
    );
    assert!(level(&mut ui, "Warning").ends_with(" lines read"));

    press_level(&mut ui, "Error and worse");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), ONLY_ERRORS, "the box writes what it means");
    assert_eq!(ui.fake.count(LOG), 2, "one question to Google");
    assert!(rows(&mut ui).iter().all(|r| r == "Error"));
    assert_eq!(chosen_level(&mut ui), "Error and worse");

    // Boxes from the worst down are "this level and worse", and never stand twice.
    press_level(&mut ui, "Warning");
    until_foot(&mut ui, "108 lines in the last hour");
    assert_eq!(written(&mut ui), "severity>=WARNING");
    assert_eq!(chosen_level(&mut ui), "Error and worse, Warning");
    let found = rows(&mut ui);
    assert!(found.iter().all(|r| r == "Error" || r == "Warning") && found.contains(&"Warning".to_string()));

    // A box alone is that level alone.
    press_level(&mut ui, "Error and worse");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), "severity=WARNING");
    assert!(rows(&mut ui).iter().all(|r| r == "Warning"));

    // What the user wrote stays, in any letter case, and the boxes show a level that was typed.
    search(&mut ui, "deadlineexceeded severity>=INFO");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(chosen_level(&mut ui), "Error and worse, Warning, Info");
    press_level(&mut ui, "Info");
    press_level(&mut ui, "Warning");
    press_level(&mut ui, "Error and worse");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), "deadlineexceeded");
    assert_eq!(chosen_level(&mut ui), "");
    assert!(in_list(&mut ui, DEADLINE));
}

const ONLY_CHECKOUT: &str = "resource.labels.service_name=\"checkout-api\"";
const NO_FRONT: &str = "-resource.labels.url_map_name=\"shop-front\"";
const ONLY_REPORTS: &str = "resource.labels.container_name=\"report-builder\"";

#[gpui_kit::test]
fn the_panel_counts_the_sources_and_ticks_or_hides_them(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let front = source_row(&mut ui, FRONT);
    let lines: usize = front.split(' ').nth(2).unwrap().parse().expect(&front);
    assert!(lines > 500 && front.ends_with(" lines read"), "{front}");
    let boxes = ui.labels_of(Role::CheckBox);
    let first = boxes.iter().find(|l| l.starts_with("Source "));
    assert_eq!(first, Some(&front), "the busiest source comes first");
    assert_eq!(says(&mut ui, "hide-checkout-api"), "Hide checkout-api");

    ui.click(&format!("filter-Source-{CHECKOUT}"));
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), ONLY_CHECKOUT, "the box writes what it means");
    assert_eq!(ui.fake.count(LOG), 2);
    assert_eq!(
        source_row(&mut ui, FRONT),
        format!("Source {FRONT}"),
        "it stays in the panel, to get back to it, with no count of lines that were not asked for"
    );

    // A second box is added to the first.
    ui.click("filter-Source-report-builder");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), format!("({ONLY_CHECKOUT} OR {ONLY_REPORTS})"));
    ui.click(&format!("filter-Source-{CHECKOUT}"));
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), ONLY_REPORTS);

    // The button of a row shows under the pointer.
    ui.with(|w, cx| w.hover("filter-Source-shop-front", cx));
    ui.settle();
    ui.click("hide-shop-front");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), format!("{ONLY_REPORTS} {NO_FRONT}"));
    assert_eq!(says(&mut ui, "hide-shop-front"), "Show shop-front again");
    ui.click("filter-Source-report-builder");
    until_foot(&mut ui, " lines ");
    assert_eq!(written(&mut ui), NO_FRONT);
    let asked = ui.fake.count(LOG);

    // The group has a search of its own, which asks Google nothing.
    ui.click("find-source");
    ui.input("CHECK");
    ui.settle();
    assert!(ui.find(&format!("filter-Source-{CHECKOUT}")).is_some() && ui.find("filter-Source-shop-front").is_none());
    ui.input("xx");
    ui.settle();
    assert!(ui.find(&format!("filter-Source-{CHECKOUT}")).is_none());
    assert_eq!(says(&mut ui, "no-source"), "No source has this in its name.");
    assert_eq!(written(&mut ui), NO_FRONT, "the search of the log is not written over");
    assert_eq!(ui.fake.count(LOG), asked);
}

#[gpui_kit::test]
fn a_search_stands_as_chips_in_plain_words_and_a_chip_is_taken_away_with_its_cross(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(chips(&mut ui), [""; 0], "an empty search has no chip");
    search(&mut ui, "severity>=ERROR   deadline AND textPayload:provider");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let all = ["Errors and worse", "\"deadline\"", "textPayload:provider"];
    assert_eq!(chips(&mut ui), all);
    assert_eq!(written(&mut ui), "severity>=ERROR deadline textPayload:provider");
    assert_eq!(says(&mut ui, "remove-chip-1"), "Remove \"deadline\"");
    assert_eq!(chosen_level(&mut ui), "Error and worse");

    // The cross takes one condition away, and Google is asked again.
    ui.click("remove-chip-0");
    ui.settle();
    assert_eq!(written(&mut ui), "deadline textPayload:provider");
    assert_eq!(chips(&mut ui), all[1..]);
    assert_eq!(chosen_level(&mut ui), "");

    // A button of the toolbar writes a chip too.
    press_level(&mut ui, "Warning");
    ui.settle();
    assert_eq!(chips(&mut ui), ["\"deadline\"", "textPayload:provider", "Warning"]);

    // What is written behind the chips is one more condition after Enter.
    into_search(&mut ui);
    ui.input("checkout");
    assert_eq!(chips(&mut ui).len(), 3, "writing asks nothing and makes no chip");
    ui.press("enter");
    ui.settle();
    assert_eq!(chips(&mut ui).last().unwrap(), "\"checkout\"");
    assert_eq!(
        written(&mut ui),
        "deadline textPayload:provider severity=WARNING checkout"
    );
}

#[gpui_kit::test]
fn a_click_on_a_chip_makes_it_text_that_is_written_over(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, "severity>=ERROR deadline");
    assert_eq!(chips(&mut ui), ["Errors and worse", "\"deadline\""]);

    ui.click("chip-1");
    ui.settle();
    assert_eq!(
        chips(&mut ui),
        ["Errors and worse"],
        "the chip that was clicked is text now"
    );
    assert_eq!(
        written(&mut ui),
        "severity>=ERROR deadline",
        "and nothing of the search is gone"
    );
    ui.settle();
    assert_eq!(field(&mut ui).unwrap().try_focused(), Ok(Some(true)));
    // It is selected, so what is written takes its place.
    ui.input("timeout");
    ui.press("enter");
    ui.settle();
    assert_eq!(written(&mut ui), "severity>=ERROR timeout");
    assert_eq!(chips(&mut ui), ["Errors and worse", "\"timeout\""]);

    // Backspace takes a whole chip, not a letter of it.
    into_search(&mut ui);
    ui.press("backspace");
    ui.press("backspace");
    assert_eq!(written(&mut ui), "severity>=ERROR");
}

#[gpui_kit::test]
fn the_search_is_shown_as_text_over_several_lines_and_as_chips_again_with_nothing_lost(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, "severity>=ERROR deadline");
    assert!(!as_text(&mut ui));
    assert_eq!(says(&mut ui, "search-as-text"), "Show the search as text");

    ui.click("search-as-text");
    ui.settle();
    assert!(as_text(&mut ui));
    assert_eq!(chips(&mut ui), [""; 0]);
    assert_eq!(written(&mut ui), "severity>=ERROR deadline");

    // Shift+Enter starts a line and asks nothing. Enter asks.
    into_search(&mut ui);
    ui.press("shift-enter");
    ui.input("timeout");
    assert_eq!(written(&mut ui), "severity>=ERROR deadline\ntimeout");
    // The arrows move through the lines of the search, not into the list.
    ui.press("up");
    ui.press("down");
    ui.settle();
    assert_eq!(field(&mut ui).unwrap().try_focused(), Ok(Some(true)));
    ui.press("enter");
    ui.settle();
    assert_eq!(
        written(&mut ui),
        "severity>=ERROR deadline\ntimeout",
        "text stays as it was written"
    );
    assert_eq!(chips(&mut ui), [""; 0]);

    ui.click("search-as-text");
    ui.settle();
    assert!(!as_text(&mut ui));
    assert_eq!(chips(&mut ui), ["Errors and worse", "\"deadline\"", "\"timeout\""]);

    // A search that chips can't show stays text, whole, and the button says why.
    search(&mut ui, "deadline OR (timeout AND -checkout) -- both");
    assert_eq!(chips(&mut ui), [""; 0]);
    assert_eq!(written(&mut ui), "deadline OR (timeout AND -checkout) -- both");
    assert!(as_text(&mut ui));
    assert_eq!(says(&mut ui, "search-as-text"), "This search can only be shown as text");
    ui.click("search-as-text");
    ui.settle();
    assert!(as_text(&mut ui));
    assert_eq!(written(&mut ui), "deadline OR (timeout AND -checkout) -- both");
    // That click chose nothing: the next search that chips can show is chips again.
    search(&mut ui, "deadline");
    assert_eq!(chips(&mut ui), ["\"deadline\""]);
    assert!(!as_text(&mut ui));
}

#[gpui_kit::test]
fn a_bare_word_finds_the_lines_that_hold_it_in_any_case(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, "deadline");
    until_foot(&mut ui, " lines in the last hour");
    let (small, foot) = (rows(&mut ui), says(&mut ui, "logs-read"));
    assert!(!small.is_empty() && ui.shows(DEADLINE));
    assert!(!in_list(&mut ui, FRONT), "a line without the word is not listed");
    search(&mut ui, "DEADline");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!((rows(&mut ui), says(&mut ui, "logs-read")), (small, foot));
    assert!(ui.shows(DEADLINE));
}

#[gpui_kit::test]
fn a_query_pasted_into_the_search_runs_unchanged(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let pasted = "resource.type=\"cloud_run_revision\"\nresource.labels.service_name=\"checkout-api\"\nseverity>=ERROR";
    ui.with(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(pasted.into())));
    into_search(&mut ui);
    ui.press("cmd-v");
    ui.settle();
    ui.press("enter");
    ui.settle();
    until_foot(&mut ui, " lines in the last hour");
    assert!(ui.shows(DEADLINE) && !in_list(&mut ui, FRONT));
    // What Google was asked holds the pasted text, byte for byte.
    // Conditions that chips can show stand on one line, where a space means AND as a new line did.
    assert_eq!(written(&mut ui), pasted.replace('\n', " "));
    assert_eq!(chips(&mut ui).len(), 3);
    // Google is asked for the same conditions, with the time added and nothing else.
    assert_eq!(sent(&mut ui), meaning(pasted));
}

/// The same search without its brackets as nodes: what is inside what already says the grouping.
fn bare(tree: query::Tree) -> query::Tree {
    use query::Tree;
    let each = |parts: Vec<Tree>| parts.into_iter().map(bare).collect();
    match tree {
        Tree::Group(inside) => bare(*inside),
        Tree::Not(inside) => Tree::Not(Box::new(bare(*inside))),
        Tree::And(parts) => Tree::And(each(parts)),
        Tree::Or(parts) => Tree::Or(each(parts)),
        other => other,
    }
}

fn meaning(text: &str) -> query::Tree {
    bare(query::parse(text).unwrap())
}

/// The conditions that Google was asked for last: the filter without the line of the time.
fn sent(ui: &mut Ui) -> query::Tree {
    let asked = ui.fake.asked_filter().unwrap();
    let (search, _) = asked.rsplit_once("timestamp>=").expect("a time");
    meaning(search.trim())
}

#[gpui_kit::test]
fn not_binds_before_or_and_or_before_and_and_a_comment_is_left_out(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let asks = |ui: &mut Ui, text: &str| {
        search(ui, text);
        ui.settle();
        sent(ui)
    };
    for (written, means, not) in [
        // OR before AND, and a space is AND.
        (
            "severity>=ERROR deadline OR Waiting",
            "severity>=ERROR AND (deadline OR Waiting)",
            "(severity>=ERROR AND deadline) OR Waiting",
        ),
        // NOT before OR.
        (
            "NOT severity<ERROR OR Waiting",
            "(NOT severity<ERROR) OR Waiting",
            "NOT (severity<ERROR OR Waiting)",
        ),
        // A minus is NOT.
        (
            "-severity<ERROR OR Waiting",
            "(NOT severity<ERROR) OR Waiting",
            "NOT (severity<ERROR OR Waiting)",
        ),
        // Text after two dashes is a comment.
        (
            "severity>=ERROR -- deadline",
            "severity>=ERROR",
            "severity>=ERROR deadline",
        ),
    ] {
        let got = asks(&mut ui, written);
        assert_eq!(got, meaning(means), "{written}");
        assert_ne!(got, meaning(not), "{written}");
    }
}

#[gpui_kit::test]
fn cmd_enter_runs_a_search_of_several_lines_too(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    into_search(&mut ui);
    ui.input("severity>=ERROR");
    ui.press("shift-enter");
    ui.input("deadline");
    ui.settle();
    assert_eq!(ui.fake.count(LOG), 1, "a new line asks nothing");
    ui.press("cmd-enter");
    ui.settle();
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(ui.fake.count(LOG), 2);
    assert_eq!(written(&mut ui), "severity>=ERROR deadline", "no line is added");
    assert_eq!(chips(&mut ui), ["Errors and worse", "\"deadline\""]);
    assert!(ui.shows(DEADLINE) && !in_list(&mut ui, FRONT));
}

/// What the search field offers to write, row by row.
fn offered(ui: &mut Ui) -> Vec<String> {
    ui.settle();
    (0..).map_while(|i| said(ui, &format!("search-offers-{i}"))).collect()
}

/// The names of the groups that the offers stand under.
fn offer_groups(ui: &mut Ui) -> Vec<String> {
    let all = ui.labels_of(Role::Heading);
    let ours = ["Recent", "Saved", "Examples", "Filters", "Fields", "Values seen"];
    all.into_iter().filter(|h| ours.contains(&h.as_str())).collect()
}

/// The offer that the arrow keys are on.
fn offer_under_keys(ui: &mut Ui) -> Option<String> {
    ui.settle();
    let row = |ui: &mut Ui, i: usize| ui.find(&format!("search-offers-{i}"));
    let all: Vec<_> = (0..).map_while(|i| row(ui, i)).collect();
    let on = all.iter().find(|r| r.selected() == Some(true));
    on.and_then(|r| r.label().map(str::to_string))
}

const AN_EXAMPLE: &str = "Example: Errors and worse, severity>=ERROR";

#[gpui_kit::test]
fn a_click_into_the_empty_search_offers_examples_filters_and_the_fields_seen(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(
        offered(&mut ui),
        [""; 0],
        "nothing is offered before the field is clicked"
    );
    into_search(&mut ui);
    ui.settle();
    assert_eq!(offer_groups(&mut ui), ["Examples", "Filters", "Fields"]);
    let all = offered(&mut ui);
    assert!(all.contains(&AN_EXAMPLE.to_string()), "{all:?}");
    let errors = format!("Errors and worse: {ERRORS} of the lines read");
    assert!(all.contains(&errors), "{all:?}");
    let source = format!("Source: {CHECKOUT}: ");
    assert!(all.iter().any(|o| o.starts_with(&source)), "{all:?}");
    assert!(all.iter().any(|o| o.starts_with("Field resource.type: ")), "{all:?}");
    assert_eq!(ui.fake.count(LOG), 1, "looking at the offers asks nothing");

    // Escape puts the offers away, and the lines stay.
    ui.press("escape");
    ui.settle();
    assert_eq!(offered(&mut ui), [""; 0]);
    assert!(!rows(&mut ui).is_empty());

    // A click on an offer writes it and asks Google.
    into_search(&mut ui);
    ui.click_label(AN_EXAMPLE);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    assert_eq!(chips(&mut ui), ["Errors and worse"]);
    assert_eq!(offered(&mut ui), [""; 0], "the offers go when one was taken");
    assert_eq!(ui.fake.count(LOG), 2);

    // A filter is taken the same way.
    search(&mut ui, "");
    until_foot(&mut ui, FIRST);
    into_search(&mut ui);
    ui.click_label(&errors);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), ONLY_ERRORS);
}

#[gpui_kit::test]
fn the_offers_are_taken_with_the_keyboard_and_a_field_offers_its_values(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    into_search(&mut ui);
    // The start of a field's name offers the fields that have it.
    ui.input("service_n");
    let all = offered(&mut ui);
    assert_eq!(all.len(), 1, "{all:?}");
    assert!(all[0].starts_with("Field resource.labels.service_name: "), "{all:?}");
    assert_eq!(offer_under_keys(&mut ui), None, "Enter still runs what is written");

    // Down goes into the offers, Enter takes the one under the keys. A field asks nothing yet.
    ui.press("down");
    assert_eq!(offer_under_keys(&mut ui), Some(all[0].clone()));
    ui.press("enter");
    ui.settle();
    assert_eq!(written(&mut ui), "resource.labels.service_name=");
    assert_eq!(ui.fake.count(LOG), 1, "a field without a value is no question");
    assert_eq!(offer_groups(&mut ui), ["Values seen"]);
    let values = offered(&mut ui);
    let checkout = format!("resource.labels.service_name={CHECKOUT}: ");
    assert!(values.iter().any(|v| v.starts_with(&checkout)), "{values:?}");

    // Writing on narrows the values down, and Up from the first one is the field again.
    ui.input("check");
    let values = offered(&mut ui);
    assert_eq!(values.len(), 1, "{values:?}");
    ui.press("down");
    ui.press("up");
    assert_eq!(offer_under_keys(&mut ui), None);
    ui.press("down");
    ui.press("enter");
    ui.settle();
    assert_eq!(written(&mut ui), format!("resource.labels.service_name={CHECKOUT}"));
    assert_eq!(ui.fake.count(LOG), 2, "a value is a question");
    assert_eq!(offered(&mut ui), [""; 0]);
    assert_eq!(chips(&mut ui), [format!("Source: {CHECKOUT}")]);
}

const SAVED_ERRORS: &str = "Saved search: Payment errors, severity>=ERROR deadline";

#[gpui_kit::test]
fn a_search_is_saved_under_a_name_used_again_and_removed_for_each_project(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "save-search"), "Save this search");
    search(&mut ui, "severity>=ERROR deadline");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));

    // The star asks for a name, and offers the search in plain words as one.
    ui.click("save-search");
    ui.settle();
    assert!(ui.shows("Save this search"));
    ui.input("Payment errors");
    ui.click("prompt-ok");
    ui.settle();
    assert_eq!(says(&mut ui, "save-search"), "Saved as Payment errors. Remove it");

    // The empty field offers it, and the searches that ran, the newest first.
    search(&mut ui, "retrying");
    ui.settle();
    assert_eq!(says(&mut ui, "save-search"), "Save this search");
    search(&mut ui, "");
    until_foot(&mut ui, FIRST);
    into_search(&mut ui);
    assert_eq!(offer_groups(&mut ui)[..2], ["Recent", "Saved"]);
    let all = offered(&mut ui);
    let before = [
        "Recent search: retrying",
        "Recent search: severity>=ERROR deadline",
        SAVED_ERRORS,
    ];
    assert_eq!(all[..3], before);
    ui.click_label(SAVED_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), "severity>=ERROR deadline");
    assert_eq!(chips(&mut ui), ["Errors and worse", "\"deadline\""]);
    assert_eq!(says(&mut ui, "save-search"), "Saved as Payment errors. Remove it");

    // Another project has its own.
    switch(&mut ui, STAGING);
    into_search(&mut ui);
    ui.settle();
    let there = offered(&mut ui);
    assert!(
        !there.is_empty() && !there.iter().any(|o| o.contains("search:")),
        "{there:?}"
    );
    switch(&mut ui, PROD);
    search(&mut ui, "");
    until_foot(&mut ui, FIRST);
    into_search(&mut ui);
    assert!(offered(&mut ui).contains(&SAVED_ERRORS.to_string()));

    // The row has a button that removes it. It shows when the keys are on the row.
    let at = offered(&mut ui).iter().position(|o| o == SAVED_ERRORS).unwrap();
    for _ in 0..=at {
        ui.press("down");
    }
    assert_eq!(offer_under_keys(&mut ui).as_deref(), Some(SAVED_ERRORS));
    let remove = format!("search-offers-remove-{at}");
    assert_eq!(says(&mut ui, &remove), "Remove the saved search Payment errors");
    ui.click(&remove);
    ui.settle();
    let left = offered(&mut ui);
    assert!(
        !left.is_empty() && !left.contains(&SAVED_ERRORS.to_string()),
        "{left:?}"
    );

    // The star takes back what it saved.
    ui.press("escape");
    search(&mut ui, "severity>=ERROR");
    ui.click("save-search");
    ui.settle();
    ui.input("Errors");
    ui.press("enter");
    ui.settle();
    assert_eq!(says(&mut ui, "save-search"), "Saved as Errors. Remove it");
    ui.click("save-search");
    ui.settle();
    assert_eq!(says(&mut ui, "save-search"), "Save this search");
    search(&mut ui, "");
    into_search(&mut ui);
    ui.settle();
    assert!(!offered(&mut ui).iter().any(|o| o.starts_with("Saved search")));
}

/// The names of the groups in the panel of filters, from the top.
fn filter_groups(ui: &mut Ui) -> Vec<String> {
    let all = ui.labels_of(Role::Button);
    let ours = [
        "Saved queries",
        "Time range",
        "Severity",
        "Source",
        "Resource type",
        "Log name",
        "Status",
        "Method",
        "Path",
    ];
    all.into_iter().filter(|h| ours.contains(&h.as_str())).collect()
}

/// What the boxes of one group say.
fn filter_rows(ui: &mut Ui, group: &str) -> Vec<String> {
    ui.settle();
    let all = ui.labels_of(Role::CheckBox);
    all.into_iter()
        .filter(|r| r.starts_with(&format!("{group} ")))
        .collect()
}

/// Whether this box is ticked.
fn filter_on(ui: &mut Ui, said: &str) -> bool {
    ui.settle();
    ui.with(|w, _| w.find_all_by_label(said).iter().any(|r| r.selected() == Some(true)))
}

fn source_row(ui: &mut Ui, name: &str) -> String {
    ui.settle();
    says(ui, &format!("filter-Source-{name}"))
}

fn fold(ui: &mut Ui, group: &str) {
    ui.click(&format!("fold-{group}"));
    ui.settle();
}

#[gpui_kit::test]
fn the_panel_of_filters_stands_open_and_its_boxes_write_the_search(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "logs-filters"), "Filters");
    let groups = filter_groups(&mut ui);
    assert_eq!(
        groups,
        [
            "Saved queries",
            "Time range",
            "Severity",
            "Source",
            "Resource type",
            "Log name",
            "Status",
            "Method",
            "Path"
        ]
    );
    assert!(filter_rows(&mut ui, "Resource type").is_empty(), "folded at first");
    fold(&mut ui, "Severity");
    fold(&mut ui, "Source");
    assert!(filter_rows(&mut ui, "Severity").is_empty(), "a group folds");
    fold(&mut ui, "Resource type");
    let kinds = filter_rows(&mut ui, "Resource type");
    let most_first = [
        "Resource type http_load_balancer: 725 lines read",
        "Resource type cloud_run_revision: 181 lines read",
        "Resource type k8s_container: 91 lines read",
        "Resource type cloud_run_job: 3 lines read",
    ];
    assert_eq!(kinds, most_first);
    fold(&mut ui, "Log name");
    let logs_of = [
        "Log name requests: 725 lines read",
        "Log name stdout: 274 lines read",
        "Log name run.googleapis.com/stderr: 1 line read",
    ];
    assert_eq!(
        filter_rows(&mut ui, "Log name"),
        logs_of,
        "only the end of the long name"
    );
    fold(&mut ui, "Log name");
    assert_eq!(
        ui.fake.count(LOG),
        1,
        "the counts are of the lines read: nothing is asked"
    );

    // A box asks for only that. A second box of the group is added to it.
    ui.click_label(&kinds[2]);
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), "resource.type=\"k8s_container\"");
    let pods = filter_rows(&mut ui, "Resource type");
    assert_eq!(pods.len(), 4, "the others stay, to be ticked too: {pods:?}");
    let on = pods.iter().find(|p| p.contains("k8s_container")).unwrap().clone();
    assert!(filter_on(&mut ui, &on));
    ui.click_label(&on);
    until_foot(&mut ui, FIRST);
    assert_eq!(written(&mut ui), "");

    // The status, the method and the path of requests.
    fold(&mut ui, "Resource type");
    fold(&mut ui, "Status");
    let status = filter_rows(&mut ui, "Status");
    assert!(status.iter().any(|s| s.starts_with("Status 2xx: ")), "{status:?}");
    // More than a thousand lines are these, so the foot does not say that they are all of the hour.
    ui.click("filter-Status-2xx");
    until_foot(&mut ui, " lines ");
    assert_eq!(written(&mut ui), "(httpRequest.status>=200 AND httpRequest.status<300)");
    ui.settle();
    assert_eq!(ui.find("filter-Status-2xx").unwrap().selected(), Some(true));
    ui.click("filter-Status-2xx");
    until_foot(&mut ui, FIRST);
    fold(&mut ui, "Status");
    fold(&mut ui, "Method");
    ui.click("filter-Method-POST");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), "httpRequest.requestMethod=POST");
    ui.click("filter-Method-POST");
    until_foot(&mut ui, FIRST);
    fold(&mut ui, "Method");
    fold(&mut ui, "Path");
    let paths = filter_rows(&mut ui, "Path");
    assert!(!paths.is_empty() && paths.len() <= 10, "{paths:?}");

    // The button beside the search hides it, and it stays so for this project.
    ui.click("logs-filters-button");
    ui.settle();
    assert!(ui.find("logs-filters").is_none());
    switch(&mut ui, STAGING);
    assert!(ui.find("logs-filters").is_some());
    switch(&mut ui, PROD);
    assert!(ui.find("logs-filters").is_none());
    ui.click("logs-filters-button");
    ui.settle();
    assert!(ui.find("logs-filters").is_some());
}

#[gpui_kit::test]
fn a_box_of_the_panel_is_reached_and_ticked_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let mut tabs = 0;
    while !ui.has_keyboard("filter-Severity-Error") {
        tabs += 1;
        assert!(tabs < 40, "Tab never came to the box: {:?}", ui.keyboard_on());
        ui.press("tab");
        ui.settle();
    }
    ui.press("space");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), ONLY_ERRORS);
}

#[gpui_kit::test]
fn tab_goes_past_the_sources_and_their_hidden_buttons_to_the_groups_below(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let mut tabs = 0;
    while !ui.has_keyboard("filter-Source-nightly-export") {
        tabs += 1;
        assert!(tabs < 80, "Tab never came to the box: {:?}", ui.keyboard_on());
        ui.press("tab");
        ui.settle();
    }
}

#[gpui_kit::test]
fn escape_in_the_filters_gives_the_keyboard_back_to_the_lines(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ui.click("find-source");
    ui.settle();
    ui.press("escape");
    ui.settle();
    // A letter of the list: it narrows to errors only when the lines have the keyboard.
    ui.press("e");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
}

#[gpui_kit::test]
fn the_search_is_reached_from_a_box_of_the_filters(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let mut tabs = 0;
    while !ui.has_keyboard("filter-Severity-Error") {
        tabs += 1;
        assert!(tabs < 40, "Tab never came to the box: {:?}", ui.keyboard_on());
        ui.press("tab");
        ui.settle();
    }
    ui.press("cmd-f");
    ui.settle();
    ui.input("checkout");
    assert_eq!(written(&mut ui), "checkout");
}

/// Whether the panel holds this. The chart leaves it less room, so its fields are scrolled to.
fn in_panel(ui: &mut Ui, part: &str) -> bool {
    let by = |y| gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(y)));
    for moved in 0..40 {
        if ui.shows(part) {
            // A little further, so that all of its row is on the screen and not only its first pixels.
            if moved > 0 {
                ui.with(|w, cx| w.scroll("facts", by(-60.), cx));
                ui.settle();
            }
            return true;
        }
        ui.with(|w, cx| w.scroll("facts", by(-60.), cx));
        ui.settle();
    }
    false
}

/// Opens the View menu and clicks an entry. Says whether it was ticked before.
fn view_entry(ui: &mut Ui, name: &str) -> bool {
    // A column is offered by its plain name and then the field.
    ui.click("logs-view");
    ui.settle();
    let ending = format!(" · {name}");
    let labelled = ui.labels_of(Role::MenuItem).into_iter().find(|l| l.ends_with(&ending));
    let name = &labelled.unwrap_or_else(|| name.to_string());
    let entry = ui.with(|w, _| {
        let all = w.find_all_by_label(name);
        let not = [Some(Role::Group), Some(Role::ColumnHeader)];
        let entry = all.iter().find(|e| !not.contains(&e.role()) && e.visible());
        let entry = entry.unwrap_or_else(|| panic!("no entry {name}"));
        (entry.bounds().center(), entry.checked())
    });
    ui.with(|w, cx| {
        w.pointer_down(entry.0, gpui_kit::MouseButton::Left, cx);
        w.pointer_up(entry.0, gpui_kit::MouseButton::Left, cx);
    });
    ui.settle();
    // An entry without a tick says nothing about it.
    entry.1 == Some(true)
}

/// Writes into a field of the menu with the typed times, in place of what stands there.
/// The one button of an open line, at the end of its tabs.
fn entry_menu(ui: &mut Ui, item: &str) {
    ui.click("entry-menu");
    ui.settle();
    ui.click_role(Role::MenuItem, item);
    ui.settle();
}

fn entry_menu_offers(ui: &mut Ui) -> Vec<String> {
    ui.click("entry-menu");
    ui.settle();
    let offered = ui.labels_of(Role::MenuItem);
    ui.press("escape");
    ui.settle();
    offered
}

fn type_time(ui: &mut Ui, text: &str) {
    if ui.find("time-type").is_none() {
        ui.click("logs-other-time");
        ui.settle();
    }
    ui.click("time-type");
    ui.press("cmd-a");
    ui.input(text);
    ui.settle();
}

/// What every stretch of the chart says, from the oldest on.
fn bars(ui: &mut Ui) -> Vec<String> {
    let bars = (0..).map_while(|i| said(ui, &format!("chart-bar-{i}")));
    bars.collect()
}

/// The lines that the stretches of the chart count, and how many of them are errors.
fn counted(bars: &[String]) -> (usize, usize) {
    let number = |text: &str, before: &str| -> usize {
        let Some(at) = text.find(before) else { return 0 };
        let digits = text[..at].rsplit([' ', ',']).next().unwrap_or_default();
        digits
            .parse()
            .unwrap_or_else(|_| panic!("no number before {before:?} in {text:?}"))
    };
    let said = bars
        .iter()
        .map(|b| b.rsplit_once(": ").unwrap().1.split(", ").collect::<Vec<_>>());
    let said: Vec<_> = said.collect();
    let lines = said.iter().map(|s| number(s[0], " line")).sum();
    let errors = said
        .iter()
        .flat_map(|s| s.iter().skip(1))
        .map(|s| number(s, " error"))
        .sum();
    (lines, errors)
}

#[gpui_kit::test]
fn another_time_is_a_typed_span_or_a_from_and_a_to_and_one_step_goes_back(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "logs-other-time"), "Last hour");
    assert!(ui.find("time-back").is_none(), "there is no time before the first");
    let pressed = |ui: &mut Ui| {
        let spans = ["5 min", "15 min", "1 hour", "6 hours", "1 day", "7 days"];
        ui.with(|w, _| {
            let all = w.find_all_by_role(Role::Tab);
            let on = all
                .iter()
                .filter(|t| t.selected() == Some(true))
                .filter_map(|t| t.label());
            on.filter(|l| spans.contains(l)).map(str::to_string).collect::<Vec<_>>()
        })
    };
    ui.click("logs-other-time");
    ui.settle();
    assert_eq!(pressed(&mut ui), ["1 hour"], "the start is the last hour");
    assert!(
        ui.has_keyboard("time-type"),
        "one can write at once: {:?}",
        ui.keyboard_on()
    );

    // Escape closes the card and changes nothing.
    ui.press("escape");
    ui.settle();
    assert!(ui.find("time-type").is_none());
    assert_eq!(says(&mut ui, "logs-other-time"), "Last hour");
    ui.click("logs-other-time");
    ui.settle();

    // What can't be read is said, and nothing is asked.
    let asked = ui.fake.count(LOG);
    ui.input("soon");
    ui.press("enter");
    ui.settle();
    assert_eq!(says(&mut ui, "time-wrong"), when::NOT_UNDERSTOOD);
    assert_eq!(ui.fake.count(LOG), asked);
    assert_eq!(says(&mut ui, "logs-other-time"), "Last hour");

    // What is understood is shown before it is taken.
    type_time(&mut ui, "90 min");
    assert_eq!(says(&mut ui, "time-says"), "Last 90 minutes");
    assert_eq!(says(&mut ui, "time-length"), "1.5 hours");
    ui.press("enter");
    ui.settle();
    ui.until_label("Last 90 minutes");
    until_foot(&mut ui, FIRST);
    assert_eq!(says(&mut ui, "logs-other-time"), "Last 90 minutes");
    assert_eq!(says(&mut ui, "chart-said"), "Lines read for each 1 min 30 s");
    assert!(
        ui.find("time-type").is_none(),
        "the card closes when the time is chosen"
    );
    ui.click("logs-other-time");
    ui.settle();
    assert!(pressed(&mut ui).is_empty(), "none of the six is pressed in");
    ui.press("escape");
    ui.settle();

    // A from and a to, written in UTC so that the zone of this machine doesn't matter.
    assert!(!view_entry(&mut ui, "UTC"));
    let now = gcloud_ui::clock::now();
    let clock = (now, time::UtcOffset::UTC);
    let text = |minutes: i64| {
        let at = now - time::Duration::minutes(minutes);
        format!("{} {:02}:{:02}", at.date(), at.hour(), at.minute())
    };
    let (from, to) = (text(30), text(10));
    let asked = ui.fake.count(LOG);
    type_time(&mut ui, &format!("{to} to {from}"));
    assert_eq!(says(&mut ui, "time-wrong"), when::WRONG_ORDER);
    ui.click("show-time");
    ui.press("enter");
    ui.settle();
    assert_eq!(ui.fake.count(LOG), asked, "a time that can't be read asks nothing");

    // The same in the two fields.
    type_time(&mut ui, "yesterday 14:00 to 16:00");
    ui.click("time-end");
    ui.press("cmd-a");
    ui.input("13:00");
    ui.press("enter");
    ui.settle();
    assert_eq!(says(&mut ui, "time-wrong"), when::WRONG_ORDER);

    let said = format!("{from} to {to}");
    type_time(&mut ui, &said);
    ui.press("enter");
    until_foot(&mut ui, " in the chosen time");
    let between = when::read(&said, clock).unwrap();
    assert_eq!(says(&mut ui, "logs-other-time"), between.label(clock));
    let bars = bars(&mut ui);
    // The chart is of that time, from its first second to its last.
    assert!(says(&mut ui, "chart-from").starts_with(&from[11..16]));
    assert!(bars[0].starts_with(&from[11..]), "{}", bars[0]);
    assert!(
        bars[BARS - 1].contains(&format!(" to {}", &to[11..])),
        "{}",
        bars[BARS - 1]
    );
    let (lines, _) = counted(&bars);
    assert!(
        lines > 100 && lines < 1000,
        "only the lines of those 20 minutes: {lines}"
    );

    // One step back, and one more. Then there is no time before.
    assert_eq!(says(&mut ui, "time-back"), "Back to the time before: Last 90 minutes");
    ui.click("time-back");
    ui.until_label("Last 90 minutes");
    until_foot(&mut ui, FIRST);
    assert_eq!(says(&mut ui, "time-back"), "Back to the time before: Last hour");
    ui.click("time-back");
    ui.until_label("Last hour");
    until_foot(&mut ui, FIRST);
    assert_eq!(says(&mut ui, "chart-said"), "Lines read for each 1 min");
    ui.click("logs-other-time");
    ui.settle();
    assert_eq!(pressed(&mut ui), ["1 hour"]);
    ui.press("escape");
    ui.settle();
    assert!(ui.find("time-back").is_none());
    assert_eq!(says(&mut ui, "logs-other-time"), "Last hour");
}

#[gpui_kit::test]
fn the_chart_counts_the_lines_read_by_severity_and_hatches_what_was_not_read(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let all = bars(&mut ui);
    assert_eq!(all.len(), BARS);
    assert_eq!(says(&mut ui, "chart-said"), "Lines read for each 1 min");
    let (lines, errors) = counted(&all);
    assert_eq!(lines, 1000, "every line that was read is in one stretch");
    assert!(errors > 0 && errors <= ERRORS, "{errors} of {ERRORS}");

    // The first thousand lines don't reach the start of the hour. The rest is named with its limit.
    let unread = all.iter().filter(|b| b.ends_with(": not read yet")).count();
    assert!(unread > 0 && unread < BARS, "{all:#?}");
    assert!(all[0].ends_with(": not read yet") && !all[BARS - 1].ends_with(": not read yet"));
    let limit = says(&mut ui, "chart-unread");
    let back_to = says(&mut ui, "logs-read");
    let back_to = back_to.split(" read back to ").nth(1).expect(&back_to);
    assert!(limit.starts_with("Not read yet before "), "{limit}");
    assert!(
        back_to.starts_with(&limit["Not read yet before ".len()..]),
        "{limit} and {back_to}"
    );
    // The first stretch that was read is the one of the limit: it starts or ends in that minute.
    let first = all[unread].rsplit_once(": ").unwrap().0;
    assert!(
        first.split(" to ").any(|end| limit.ends_with(end)),
        "{limit} and {first}"
    );

    // A search that was read to its end has nothing hatched, and counts its errors.
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, " lines in the last hour");
    let all = bars(&mut ui);
    assert_eq!(counted(&all), (ERRORS, ERRORS));
    assert!(all.iter().all(|b| !b.ends_with(": not read yet")));
    assert!(ui.find("chart-unread").is_none());
}

#[gpui_kit::test]
fn dragging_over_the_chart_chooses_that_time(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = bars(&mut ui);
    let middle = |ui: &mut Ui, i: usize| ui.find(&format!("chart-bar-{i}")).unwrap().bounds().center();
    let (from, to) = (middle(&mut ui, 50), middle(&mut ui, 55));

    // Let go beside the chart: nothing is chosen.
    let foot = ui.find("logs-read").unwrap().bounds().center();
    let asked = ui.fake.count(LOG);
    ui.with(|w, cx| w.drag(from, foot, cx));
    ui.settle();
    assert!(ui.find("time-back").is_none());
    assert_eq!(ui.fake.count(LOG), asked);

    // From right to left chooses the same as from left to right.
    ui.with(|w, cx| w.drag(to, from, cx));
    until_foot(&mut ui, " in the chosen time");
    let start = before[50].split(" to ").next().unwrap();
    let end = before[55].split(": ").next().unwrap().split(" to ").nth(1).unwrap();
    assert_eq!(says(&mut ui, "logs-other-time"), format!("{start} to {end}"));
    let chosen = bars(&mut ui);
    assert_eq!(says(&mut ui, "chart-said"), "Lines read for each 6 s");
    assert!(chosen[0].starts_with(start) && says(&mut ui, "chart-from").contains(start));
    let count = |bars: &[String]| counted(bars).0;
    assert_eq!(
        count(&chosen),
        count(&before[50..=55]),
        "the same lines, in shorter stretches"
    );

    ui.click("time-back");
    until_foot(&mut ui, FIRST);
    assert_eq!(says(&mut ui, "logs-other-time"), "Last hour");
}

#[gpui_kit::test]
fn times_are_local_with_thousandths_and_utc_can_be_chosen_for_all_of_them(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let local = gcloud_ui::ui::local_offset();
    let times = |ui: &mut Ui| {
        let cells = ui.labels_of(Role::Cell);
        let times = cells.into_iter().filter(|c| c.contains("As Google sent it: "));
        times.take(5).collect::<Vec<_>>()
    };
    // Pointing at a time shows it in both zones, how long ago it was, and what Google sent.
    let shown = times(&mut ui);
    assert_eq!(shown.len(), 5, "{:?}", ui.labels_of(Role::Cell));
    for cell in &shown {
        let (time, more) = cell.split_once(", ").unwrap();
        let parts: Vec<_> = more.split('\n').collect();
        assert_eq!(parts.len(), 4, "{cell}");
        assert!(
            parts[0].starts_with("Local: ") && parts[1].starts_with("UTC: "),
            "{cell}"
        );
        assert!(parts[1].ends_with("UTC+00:00"), "{cell}");
        assert!(parts[2].ends_with(" ago") || parts[2] == "just now", "{cell}");
        let sent = parts[3].strip_prefix("As Google sent it: ").unwrap();
        let sent = time::OffsetDateTime::parse(sent, &time::format_description::well_known::Rfc3339);
        let sent = sent.expect(cell).to_offset(local);
        let (h, m, s, ms) = (sent.hour(), sent.minute(), sent.second(), sent.millisecond());
        assert_eq!(time, format!("{h:02}:{m:02}:{s:02}.{ms:03}"), "local, with thousandths");
    }
    // Without UTC chosen the ends of the chart name a zone only when the computer itself is set to UTC.
    let unchosen = local == time::UtcOffset::UTC;
    assert_eq!(says(&mut ui, "chart-to").ends_with(" UTC"), unchosen);

    assert!(!view_entry(&mut ui, "UTC"));
    let in_utc = times(&mut ui);
    for (cell, before) in in_utc.iter().zip(&shown) {
        let sent = cell.rsplit("As Google sent it: ").next().unwrap();
        assert!(before.ends_with(sent), "the same lines");
        assert_eq!(cell.split_once(", ").unwrap().0, &sent[11..23], "the time of UTC");
    }
    assert!(says(&mut ui, "chart-to").ends_with(" UTC") && says(&mut ui, "chart-from").ends_with(" UTC"));
    assert!(bars(&mut ui).len() == BARS);

    // It is kept for this project, and the menu says so.
    switch(&mut ui, STAGING);
    assert_eq!(says(&mut ui, "chart-to").ends_with(" UTC"), unchosen);
    switch(&mut ui, PROD);
    until_foot(&mut ui, " read back to ");
    assert!(says(&mut ui, "chart-to").ends_with(" UTC"));
    assert!(view_entry(&mut ui, "UTC"), "the menu says that it is chosen");
    assert_eq!(says(&mut ui, "chart-to").ends_with(" UTC"), unchosen);
}

/// What was copied last.
fn copied(ui: &mut Ui) -> Option<String> {
    ui.with(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
}

/// Opens the first line that the search finds.
fn open_first(ui: &mut Ui, wanted: &str) -> String {
    search(ui, wanted);
    until_foot(ui, " in the last hour");
    ui.press("down");
    ui.press("enter");
    ui.settle();
    says(ui, "logs-panel")
}

#[gpui_kit::test]
fn the_12_hour_clock_is_chosen_in_settings_and_shown_at_once(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, " in the last hour");
    // A cell says what it shows, and then what pointing at it shows.
    let times = |ui: &mut Ui| {
        let shown = |c: &String| c.split(", ").next().unwrap_or_default().to_string();
        let cells = ui.labels_of(Role::Cell);
        let of_day = |t: &String| t.starts_with(|c: char| c.is_ascii_digit()) && t.matches(':').count() == 2;
        cells.iter().map(shown).filter(of_day).collect::<Vec<_>>()
    };
    let of_day = times(&mut ui);
    assert!(!of_day.is_empty() && !of_day[0].ends_with('m'), "{of_day:?}");
    ui.press("cmd-,");
    ui.click_role(Role::Tab, "12 hour");
    assert!(ui.settings().twelve_hours);
    ui.press("cmd-4");
    ui.settle();
    let of_day = times(&mut ui);
    assert!(
        !of_day.is_empty() && of_day.iter().all(|t| t.ends_with(" am") || t.ends_with(" pm")),
        "{of_day:?}"
    );
}

/// Takes an entry from the menu of a field of the open line.
fn field_entry(ui: &mut Ui, field: &str, entry: &str) {
    let menu = format!("More for: {field}");
    assert!(in_panel(ui, field), "no field {field}");
    // The menu of a field shows when the field is pointed at or chosen.
    // The notice of the entry before may lie over the lower part of the panel: close it and let it fade.
    while ui.labels_of(Role::Button).iter().any(|l| l == "Close the message") {
        ui.click_label("Close the message");
        ui.settle();
    }
    for _ in 0..10 {
        ui.cx.executor().advance_clock(std::time::Duration::from_millis(50));
        ui.settle();
    }
    ui.click_role(Role::Label, field);
    ui.settle();
    ui.click_label(&menu);
    ui.settle();
    ui.click_label(entry);
    ui.settle();
}

/// The lines of the JSON on the screen, and of the lines that belong to the open one.
fn listed(ui: &mut Ui, list: &str) -> Vec<String> {
    ui.with(|w, _| {
        let Some(list) = w.try_find(list.to_string()) else {
            return vec![];
        };
        let within = list.bounds();
        let all = w.find_all_by_role(Role::ListItem);
        let inside = all
            .iter()
            .filter(|e| e.visible() && within.contains(&e.bounds().center()));
        inside.filter_map(|e| e.label().map(str::to_string)).collect()
    })
}

fn tab(ui: &mut Ui, spoken: &str) {
    ui.until_label(spoken);
    ui.click_role(Role::Tab, spoken);
    ui.settle();
}

#[gpui_kit::test]
fn a_click_opens_a_line_esc_closes_it_and_the_list_goes_on(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let first = rows(&mut ui)[0].clone();
    ui.click_role(Role::Row, &first);
    ui.settle();
    let panel = says(&mut ui, "logs-panel");
    // The list is used on: the next line takes the place in the panel.
    ui.press("down");
    ui.settle();
    let next = says(&mut ui, "logs-panel");
    assert_ne!(next, panel);
    ui.click("row-before");
    ui.settle();
    assert_eq!(says(&mut ui, "logs-panel"), panel);
    ui.press("escape");
    ui.settle();
    assert!(ui.find("logs-panel").is_none());
    // And on every tab of it.
    ui.press("enter");
    ui.settle();
    for name in ["JSON", "Same time", "Fields"] {
        tab(&mut ui, name);
        assert!(ui.find("logs-panel").is_some(), "{name}");
        ui.press("escape");
        ui.settle();
        assert!(ui.find("logs-panel").is_none(), "esc on {name}");
        ui.press("enter");
        ui.settle();
    }
    assert_eq!(ui.fake.count("page "), 0, "nothing more of the list was read for it");
}

#[gpui_kit::test]
fn the_fields_have_the_whole_message_and_groups_with_a_plain_name_and_the_path(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, ONLY_ERRORS);
    ui.settle();
    // Every line of the message, each in its own line and below the name.
    let message = ui.find("fact-0-value").unwrap();
    let text = says(&mut ui, "fact-0");
    assert!(text.contains(DEADLINE) && text.contains("\n"), "{text}");
    let lines = text.lines().count();
    assert!(lines >= 3, "{text}");
    let name = ui.find("fact-0-name").unwrap().bounds();
    assert!(name.bottom() <= message.bounds().top());
    assert!(
        message.bounds().size.height > name.size.height * (lines as f32 - 0.5),
        "{lines} lines"
    );
    for part in [
        "The line",
        "Severity",
        "severity",
        "Where it came from",
        "Kind of resource",
        "resource.type",
        "cloud_run_revision",
        "Service name",
        "resource.labels.service_name",
        "The request",
        "trace",
    ] {
        assert!(in_panel(&mut ui, part), "{part}");
    }
    // A line with a payload has it as a group of its own.
    open_first(&mut ui, "jsonPayload.order_id:*");
    for part in ["The payload", "Order id", "jsonPayload.order_id", "User id"] {
        assert!(in_panel(&mut ui, part), "{part}");
    }
}

#[gpui_kit::test]
fn a_field_is_shown_alone_hidden_made_a_column_or_copied_and_the_line_stays_open(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let panel = open_first(&mut ui, ONLY_ERRORS);
    field_entry(&mut ui, "Service name", "Copy");
    assert_eq!(copied(&mut ui).as_deref(), Some(CHECKOUT));
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    field_entry(&mut ui, "Service name", "Add as column");
    let heads = ui.labels_of(Role::ColumnHeader);
    assert!(
        heads.iter().any(|h| h.contains("resource.labels.service_name")),
        "{heads:?}"
    );
    assert!(ui.labels_of(Role::Cell).iter().any(|c| c == CHECKOUT));
    assert_eq!(says(&mut ui, "logs-panel"), panel);
    // The column is there the next time too, and is not added twice.
    field_entry(&mut ui, "Service name", "Add as column");
    let again = ui.labels_of(Role::ColumnHeader);
    assert_eq!(again.len(), heads.len());
    field_entry(&mut ui, "Service name", "Show only");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let search = written(&mut ui);
    assert_eq!(
        search,
        format!("{ONLY_ERRORS} resource.labels.service_name=\"checkout-api\"")
    );
    assert_eq!(says(&mut ui, "logs-panel"), panel);
    assert!(ui.find("line-gone").is_none());
    // Hiding what the line has takes it out of the list, and it stays open all the same.
    field_entry(&mut ui, "Kind of resource", "Hide");
    ui.until("no line to be left", |w, _| w.try_find("logs-read").is_none());
    ui.settle();
    let search = written(&mut ui);
    assert!(search.ends_with(" -resource.type=\"cloud_run_revision\""), "{search}");
    ui.until_text("No lines in the last hour");
    assert!(rows(&mut ui).is_empty());
    assert_eq!(says(&mut ui, "logs-panel"), panel);
    assert!(ui.find("line-gone").is_some());
}

#[gpui_kit::test]
fn the_json_folds_starts_with_a_very_large_part_folded_and_draws_only_what_is_seen(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, "resource.type=cloud_run_job");
    let offered = entry_menu_offers(&mut ui);
    assert!(offered.iter().any(|o| o == "Copy message"), "{offered:?}");
    assert!(
        !offered.iter().any(|o| o.starts_with("This request")),
        "a line of a job has no request"
    );
    assert!(!ui.labels_of(Role::Tab).iter().any(|t| t.starts_with("This request")));
    // The entry is whole, as it was sent, with the large part folded.
    tab(&mut ui, "JSON");
    let lines = listed(&mut ui, "json-lines");
    assert_eq!(lines[0], "{");
    for line in [
        "severity: \"NOTICE\"",
        "resource: {",
        "type: \"cloud_run_job\"",
        "rows: 18204",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line} in {lines:?}");
    }
    let orders = lines.iter().find(|l| l.starts_with("orders: ")).unwrap();
    assert!(orders.starts_with("orders: [ … ]  600 values · "), "{orders}");
    assert!(orders.ends_with(" KB"), "{orders}");
    assert_eq!(lines.last().map(String::as_str), Some("}"));
    // A part folds and opens again.
    ui.click_label("Fold resource");
    ui.settle();
    let folded = listed(&mut ui, "json-lines");
    assert!(
        folded.iter().any(|l| l.starts_with("resource: { … }  2 fields · ")),
        "{folded:?}"
    );
    assert!(!folded.iter().any(|l| l.starts_with("type: ")));
    ui.click_label("Open resource");
    ui.settle();
    assert_eq!(listed(&mut ui, "json-lines"), lines);
    // Among the fields the large part is one line, which leads to its place in the JSON.
    tab(&mut ui, "Fields");
    assert!(in_panel(&mut ui, "Show it in the JSON"));
    assert!(ui.shows("600 values"));
    ui.click_label("Show it in the JSON");
    ui.settle();
    let lines = listed(&mut ui, "json-lines");
    let has = lines.iter().any(|l| l == "orders: [");
    assert_eq!(lines.first().map(String::as_str), Some("orders: ["), "open: {has}");
    assert!(lines.iter().any(|l| l.starts_with("order_id: \"4f2a-100")), "{lines:?}");
    // 600 orders are 3,000 lines. Only those in sight are drawn.
    assert!(lines.len() < 80, "{} lines are drawn", lines.len());
}

#[gpui_kit::test]
fn a_value_in_the_json_has_the_actions_of_a_field(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let panel = open_first(&mut ui, ONLY_ERRORS);
    tab(&mut ui, "JSON");
    let value = "More for: service_name: \"checkout-api\"";
    ui.click_label(value);
    ui.settle();
    let entries = ["Show only", "Hide", "Add as column", "Copy"].map(|name| ui.shows(name));
    assert_eq!(entries, [true; 4]);
    ui.click_label("Copy");
    ui.settle();
    assert_eq!(copied(&mut ui).as_deref(), Some(CHECKOUT));
    ui.click_label(value);
    ui.settle();
    ui.click_label("Show only");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let search = written(&mut ui);
    assert_eq!(
        search,
        format!("{ONLY_ERRORS} resource.labels.service_name=\"checkout-api\"")
    );
    // The line stays open, on the JSON.
    assert_eq!(says(&mut ui, "logs-panel"), panel);
    assert!(ui.find("json-lines").is_some());
}

#[gpui_kit::test]
fn the_request_of_a_line_is_found_by_both_forms_of_its_id_and_listed_in_order(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    // Of two errors next to each other one carries the id alone and the other with the project
    // before it. The request that failed always has the project. So each form finds the other:
    // the error with the bare id its request, and that request its error.
    let mut forms = vec![];
    for (wanted, own) in [(ONLY_ERRORS, 1), ("httpRequest.status=502", 0)] {
        search(&mut ui, wanted);
        until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
        // Two lines that follow each other.
        for _ in 0..2 {
            ui.press("down");
            ui.press("enter");
            ui.settle();
            // The tab has the number before it is opened, and so has the link.
            tab(&mut ui, "This request, 2 lines");
            let offered = entry_menu_offers(&mut ui);
            assert!(offered.iter().any(|o| o == "This request: 2 lines"), "{offered:?}");
            tab(&mut ui, "JSON");
            let lines = listed(&mut ui, "json-lines");
            let trace = lines.iter().find(|l| l.starts_with("trace: ")).unwrap();
            forms.push((own, trace.contains("projects/")));
            tab(&mut ui, "This request, 2 lines");
            let lines = listed(&mut ui, "near");
            assert_eq!(lines.len(), 2, "{lines:?}");
            // The request came first, the error ten seconds after it.
            assert!(lines[0].contains(FRONT) && lines[0].contains("Warning"), "{lines:?}");
            assert!(lines[1].contains(CHECKOUT) && lines[1].contains(DEADLINE), "{lines:?}");
            assert!(lines[1].contains(", +10.0 s"), "{lines:?}");
            assert!(!lines[0].contains('+'), "{lines:?}");
            let open: Vec<_> = lines.iter().map(|l| l.ends_with(", the open line")).collect();
            assert_eq!(open, [own == 0, own == 1], "{lines:?}");
            // Esc closes the line and gives the keys back to the list.
            ui.press("escape");
            ui.settle();
        }
    }
    forms.sort();
    assert_eq!(
        forms,
        [(0, true), (0, true), (1, false), (1, true)],
        "both forms were tried"
    );
}

#[gpui_kit::test]
fn a_line_alone_in_its_request_says_so_and_leads_to_what_is_around_it(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, "httpRequest.requestUrl:\"/products\" httpRequest.status=200");
    tab(&mut ui, "This request, 1 line");
    assert_eq!(
        says(&mut ui, "request-alone"),
        "Only this line carries the request id. Programs often write their lines without it."
    );
    assert!(listed(&mut ui, "near").is_empty());
    ui.click("to-around");
    ui.until("the lines around it", |w, _| w.try_find("near").is_some());
    let lines = listed(&mut ui, "near");
    assert!(lines.len() > 5 && lines.iter().all(|l| l.contains(FRONT)), "{lines:?}");
}

#[gpui_kit::test]
fn around_a_line_is_what_its_source_wrote_before_and_after_or_all_sources(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    // A line in the middle of the errors has some before it and some after it.
    (0..10).for_each(|_| ui.press("down"));
    ui.press("enter");
    ui.settle();
    let asked = ui.fake.count(LOG);
    tab(&mut ui, "Same time");
    ui.until("the lines around it", |w, _| w.try_find("near").is_some());
    assert_eq!(ui.fake.count(LOG), asked + 2, "one search before and one after");
    let own = |lines: &[String]| lines.iter().position(|l| l.ends_with(", the open line"));
    let lines = listed(&mut ui, "near");
    let at = own(&lines).unwrap_or_else(|| panic!("the line itself is not in sight: {lines:?}"));
    assert!(at > 0 && at + 1 < lines.len(), "{at} of {lines:?}");
    assert!(lines.iter().all(|l| l.contains(CHECKOUT)), "{lines:?}");
    // The oldest first, as one reads what happened.
    let times: Vec<_> = lines.iter().map(|l| l.split(',').next().unwrap().to_string()).collect();
    let mut sorted = times.clone();
    sorted.sort();
    assert_eq!(times, sorted);
    // All that the source wrote, whatever was searched for: the search has only errors.
    assert!(lines.iter().any(|l| l.contains("Warning")), "{lines:?}");
    ui.click_label("All sources");
    ui.until("the lines of all sources", |w, _| {
        let all = w.find_all_by_role(Role::ListItem);
        all.iter().any(|e| e.label().is_some_and(|l| l.contains(FRONT)))
    });
    let lines = listed(&mut ui, "near");
    assert!(own(&lines).is_some(), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains(CHECKOUT)));
    ui.click_label("The same source");
    ui.until("the lines of the source", |w, _| {
        let all = w.find_all_by_role(Role::ListItem);
        !all.iter().any(|e| e.label().is_some_and(|l| l.contains(FRONT)))
    });
}

// Live

#[gpui_kit::test]
fn the_time_card_is_used_by_keyboard_and_escape_closes_it(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ui.click("logs-other-time");
    ui.settle();
    // Round the card twice: Tab stays in it.
    for round in 0..2 {
        let mut went = vec![];
        for _ in 0..25 {
            ui.press("tab");
            ui.settle();
            went.push(ui.keyboard_on());
            if ui.has_keyboard("time-days") {
                break;
            }
        }
        assert!(ui.has_keyboard("time-days"), "round {round}, Tab went: {went:?}");
    }
    ui.press("escape");
    ui.settle();
    assert!(ui.find("time-days").is_none(), "Escape closes the card");
}

const TAIL: &str = "entries:tail";

#[gpui_kit::test]
fn reading_again_after_live_was_stopped_looks_up_to_now_once_more(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    live(&mut ui);
    ui.click("live");
    ui.settle();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    ui.fake
        .write_log(PROD, "ERROR", CHECKOUT, "Written after Live was stopped");
    ui.press("cmd-r");
    ui.until_text("Written after Live was stopped");
}
const FIRE: &str = "The card reader is on fire";

/// Presses Live and waits until Google listens.
fn live(ui: &mut Ui) {
    let before = ui.fake.count(TAIL);
    ui.click("live");
    ui.until("the stream to be asked for", |_, _| true);
    while ui.fake.count(TAIL) == before {
        ui.settle();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    // The stand-in listens a moment after it has counted the request.
    std::thread::sleep(std::time::Duration::from_millis(60));
    ui.settle();
}

fn scroll_list(ui: &mut Ui, y: f32) {
    let by = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(y)));
    ui.with(|w, cx| w.scroll("Lines of the log", by, cx));
    ui.settle();
}

#[gpui_kit::test]
fn live_adds_new_lines_at_the_top_and_the_search_the_chart_and_the_page_stay(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let (before, foot) = (top(&mut ui), says(&mut ui, "logs-read"));
    let last_bar = bars(&mut ui).pop().unwrap();
    assert_eq!(says(&mut ui, "live"), "Live");
    live(&mut ui);
    assert_eq!(says(&mut ui, "live"), "Stop live");
    // Google is asked for what is searched for, without a time.
    assert_eq!(
        ui.fake
            .count(&format!("{TAIL} of projects/{PROD} for (severity>=ERROR)")),
        1
    );
    ui.fake
        .write_log(PROD, "INFO", FRONT, "GET 200 /cart 12 ms and no error");
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, FIRE);
    ui.until_text(FIRE);
    assert!(!ui.shows("and no error"), "Live brings only what is searched for");
    let after = top(&mut ui);
    assert_eq!(after[0], "Error");
    assert_eq!(
        after[1..],
        before[..14],
        "the lines from before stand below the new one"
    );
    // The search, the chart and the place in the log are as they were, with one line more.
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    let now = says(&mut ui, "logs-read");
    assert_ne!(now, foot);
    assert_eq!(now.split(" · ").nth(1), foot.split(" · ").nth(1));
    let bars = bars(&mut ui);
    assert_eq!(bars.len(), BARS);
    assert_ne!(bars[BARS - 1], last_bar, "the newest bar counts the new line");
    assert!(
        bars[BARS - 1].contains("1 error") || bars[BARS - 1].contains("errors"),
        "{}",
        bars[BARS - 1]
    );
    // Another search goes on live, with the new search.
    search(&mut ui, "");
    until_foot(&mut ui, FIRST);
    assert_eq!(says(&mut ui, "live"), "Stop live");
    assert!(
        ui.fake.count(TAIL) >= 2,
        "the stream is asked for anew, with the new search"
    );
    std::thread::sleep(std::time::Duration::from_millis(60));
    ui.fake
        .write_log(PROD, "INFO", FRONT, "GET 200 /cart 12 ms and no error");
    ui.until_text("and no error");
    // A search that can't be read has no lines to listen for.
    search(&mut ui, "severity>=(");
    ui.until("the mistake", |w, _| w.try_find("query-mistake").is_some());
    assert_eq!(says(&mut ui, "live"), "Live");
    let asked = ui.fake.count(TAIL);
    ui.click("live");
    ui.settle();
    assert_eq!((says(&mut ui, "live").as_str(), ui.fake.count(TAIL)), ("Live", asked));
}

#[gpui_kit::test]
fn while_the_list_is_scrolled_down_new_lines_wait_behind_a_button_with_their_number(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    live(&mut ui);
    scroll_list(&mut ui, -900.);
    let (rows_before, foot) = (rows(&mut ui), says(&mut ui, "logs-read"));
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, FIRE);
    ui.until_label("1 new line");
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, "And the till too");
    ui.until_label("2 new lines");
    // The button floats over the list: nothing moves to make room for it.
    let button = ui.find("new-lines").unwrap().bounds();
    let list = ui.find("Lines of the log").unwrap().bounds();
    assert!(list.contains(&button.center()), "{button:?} outside {list:?}");
    // The list did not move, and it counts what it shows.
    assert_eq!(rows(&mut ui), rows_before);
    assert_eq!(says(&mut ui, "logs-read"), foot);
    assert!(!ui.shows(FIRE));
    ui.click("new-lines");
    ui.until_text(FIRE);
    assert!(ui.shows("And the till too"));
    assert!(ui.find("new-lines").is_none());
    assert_eq!(rows(&mut ui)[..2], ["Error", "Error"]);
    assert_ne!(says(&mut ui, "logs-read"), foot);
    // At the top again, a new line comes at once.
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, "And the lights");
    ui.until_text("And the lights");
    assert!(ui.find("new-lines").is_none());
}

#[gpui_kit::test]
fn lines_that_google_left_out_of_live_are_a_line_in_the_list_with_their_number(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    live(&mut ui);
    let foot = says(&mut ui, "logs-read");
    ui.fake.leave_out(PROD, 120);
    ui.until_text("120 lines were left out here: more were written than Live can carry");
    assert_eq!(rows(&mut ui)[0], "Left out");
    // It is no line of the log: nothing counts it, and there is nothing of it to open.
    assert_eq!(says(&mut ui, "logs-read"), foot);
    ui.click_role(Role::Row, "Left out");
    ui.press("enter");
    ui.settle();
    assert!(ui.find("logs-panel").is_none());
    // Lines that come after it stand above it.
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, FIRE);
    ui.until_text(FIRE);
    assert_eq!(rows(&mut ui)[..2], ["Error", "Left out"]);
}

#[gpui_kit::test]
fn when_the_stream_is_refused_the_log_is_read_again_every_few_seconds_and_that_is_said(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(TAIL, FaultKind::Forbidden));
    let mut ui = logs(PROD, fake, cx);
    assert!(ui.find("live-way").is_none());
    live(&mut ui);
    ui.until("the other way to be said", |w, _| w.try_find("live-way").is_some());
    assert_eq!(says(&mut ui, "live-way"), "Reading every 5 seconds");
    assert_eq!(says(&mut ui, "live"), "Stop live");
    let asked = ui.fake.count(LOG);
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, FIRE);
    // The clock of the test is moved, not waited for: a wait gives it 20 ms for each time it draws.
    ui.cx.executor().advance_clock(EVERY);
    ui.until_text(FIRE);
    assert_eq!(rows(&mut ui)[0], "Error");
    assert!(ui.fake.count(LOG) > asked);
    // Only what came since is asked for, the oldest first.
    assert!(ui.fake.count(" oldest first") > 0);
    // A reading that fails is said, and the next one is tried all the same.
    ui.fake.fault(Fault::new(LOG, FaultKind::Forbidden).times(1));
    ui.cx.executor().advance_clock(EVERY);
    ui.until("the failure to be said", |w, _| {
        let way = w.try_find("live-way");
        way.is_some_and(|e| e.label().is_some_and(|l| l.contains("The last time failed")))
    });
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, "And the till too");
    ui.cx.executor().advance_clock(EVERY);
    ui.until_text("And the till too");
    assert_eq!(says(&mut ui, "live-way"), "Reading every 5 seconds");
    // Stopping ends the reading.
    ui.click("live");
    ui.settle();
    assert!(ui.find("live-way").is_none());
    let asked = ui.fake.count(LOG);
    ui.cx
        .executor()
        .advance_clock(EVERY + std::time::Duration::from_millis(600));
    ui.settle();
    // A reading that was sent all the same would need a moment to arrive.
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(ui.fake.count(LOG), asked);
}

#[gpui_kit::test]
fn stopping_live_keeps_what_is_on_screen_and_names_the_time_it_covers(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "logs-other-time"), "Last hour");
    // The key, from the list.
    let first = rows(&mut ui)[0].clone();
    ui.click_role(Role::Row, &first);
    ui.press("escape");
    ui.settle();
    let before = ui.fake.count(TAIL);
    ui.press("l");
    ui.until_asked(TAIL);
    assert_eq!(says(&mut ui, "live"), "Stop live");
    std::thread::sleep(std::time::Duration::from_millis(60));
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, FIRE);
    ui.until_text(FIRE);
    let (rows_before, foot) = (top(&mut ui), says(&mut ui, "logs-read"));
    ui.press("l");
    ui.settle();
    assert_eq!(says(&mut ui, "live"), "Live");
    assert_eq!(top(&mut ui), rows_before);
    assert!(ui.shows(FIRE));
    // The time is a fixed one now: from where the search began to the moment of stopping.
    let time = says(&mut ui, "logs-other-time");
    assert!(time.contains(" to "), "{time}");
    let now = says(&mut ui, "logs-read");
    assert_eq!(
        now.split(" · ").next(),
        foot.split(" · ").next(),
        "as many lines as before"
    );
    // Nothing is added any more, and nothing is asked.
    let asked = (ui.fake.count(LOG), ui.fake.count(TAIL));
    ui.fake.write_log(PROD, "ERROR", CHECKOUT, "After the stop");
    std::thread::sleep(std::time::Duration::from_millis(80));
    ui.settle();
    assert!(!ui.shows("After the stop"));
    assert_eq!((ui.fake.count(LOG), ui.fake.count(TAIL)), asked);
    assert_eq!(asked.1, before + 1);
    // Live again looks from the same start to now, and what was written since comes with it.
    live(&mut ui);
    ui.until_text("After the stop");
    assert_ne!(says(&mut ui, "logs-other-time"), time);
}

/// Chooses an entry of the Share menu, and gives what it copied.
fn share(ui: &mut Ui, entry: &str) -> String {
    ui.click("logs-share");
    ui.settle();
    ui.click_label(entry);
    ui.settle();
    copied(ui).unwrap_or_default()
}

/// The one file in the folder of downloads: its name and what it holds. It is taken away again.
fn the_file(ui: &mut Ui) -> (String, String) {
    let files = files(ui);
    assert_eq!(files.len(), 1, "{files:?}");
    let text = std::fs::read_to_string(&files[0]).unwrap();
    let name = files[0].file_name().unwrap().to_string_lossy().to_string();
    std::fs::remove_file(&files[0]).unwrap();
    (name, text)
}

/// Opens the question about a file.
fn ask_export(ui: &mut Ui) {
    // A question that was answered takes a moment to go.
    ui.until_gone("Export the lines");
    ui.press("cmd-e");
    ui.until("the question about the file", |w, _| {
        w.try_find("export-start").is_some()
    });
}

const LINK: &str = "gcloud-ui://logs?project=northwind-prod-4481";

#[gpui_kit::test]
fn the_line_the_message_the_json_a_value_a_path_and_the_search_are_copied_with_a_note(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, ONLY_ERRORS);
    // The line, from the list.
    ui.press("cmd-c");
    ui.until_text("Copied the row");
    let line = copied(&mut ui).unwrap();
    assert!(line.contains(CHECKOUT) && line.contains(DEADLINE), "{line}");
    entry_menu(&mut ui, "Copy message");
    ui.until_text("Copied the message");
    let message = copied(&mut ui).unwrap();
    assert!(message.contains(DEADLINE) && !message.contains(CHECKOUT), "{message}");
    entry_menu(&mut ui, "Copy JSON");
    ui.until_text("Copied the line as JSON");
    let json: serde_json::Value = serde_json::from_str(&copied(&mut ui).unwrap()).unwrap();
    assert_eq!(json["severity"], "ERROR");
    field_entry(&mut ui, "Service name", "Copy");
    ui.until_text("Copied: ");
    assert_eq!(copied(&mut ui).as_deref(), Some(CHECKOUT));
    field_entry(&mut ui, "Service name", "Copy path");
    ui.until_text("Copied the path ");
    let path = copied(&mut ui).unwrap();
    assert!(path.ends_with("service_name") && path.contains('.'), "{path}");
    // The path leads to the value in the line itself.
    assert_eq!(
        json.pointer(&format!("/{}", path.replace('.', "/"))),
        Some(&CHECKOUT.into()),
        "{path}"
    );
    assert_eq!(share(&mut ui, "Copy search"), ONLY_ERRORS);
    ui.until_text("Copied the search");
}

#[gpui_kit::test]
fn a_link_holds_the_view_with_its_time_or_one_line_and_opening_it_shows_them(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let panel = open_first(&mut ui, ONLY_ERRORS);
    let hour = share(&mut ui, "Copy link: the last hour, whenever it is opened");
    ui.until_text("Copied the link");
    assert_eq!(hour, format!("{LINK}&time=1%20hour&q=severity%3E%3DERROR"));
    let fixed = share(&mut ui, "Copy link: this time exactly");
    assert!(fixed.starts_with(&format!("{LINK}&time=between%3A")), "{fixed}");
    assert!(fixed.ends_with("&q=severity%3E%3DERROR"), "{fixed}");
    entry_menu(&mut ui, "Copy link");
    ui.until_text("Copied a link to this line");
    let one = copied(&mut ui).unwrap();
    assert!(one.contains("&q=insertId%3D") && one.contains("&line="), "{one}");
    ui.press("escape");
    ui.settle();

    // Another view, and then the link: the search and the time are those of the link.
    search(&mut ui, "");
    span(&mut ui, "6 hours");
    until_foot(&mut ui, " read back to ");
    search(&mut ui, &hour);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    assert!(ui.find("logs-panel").is_none());

    // A fixed time stays what it was. Once it is chosen, there is one link only.
    span(&mut ui, "6 hours");
    until_foot(&mut ui, " lines in the last 6 hours");
    search(&mut ui, &fixed);
    until_foot(&mut ui, &format!("{ERRORS} lines in the chosen time"));
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    assert_eq!(share(&mut ui, "Copy link"), fixed);

    // The link to one line shows that line, open.
    search(&mut ui, &one);
    ui.until("the line of the link to open", |w, _| {
        w.try_find("logs-panel").is_some()
    });
    until_foot(&mut ui, "1 line in the chosen time");
    assert_eq!(says(&mut ui, "logs-panel"), panel);
    assert_eq!(rows(&mut ui).len(), 1);

    // A link to another project says so, and asks nothing.
    switch(&mut ui, STAGING);
    until_foot(&mut ui, " in the last hour");
    let (asked, foot) = (ui.fake.count(LOG), says(&mut ui, "logs-read"));
    search(&mut ui, &hour);
    ui.until_text("This link is for the project northwind-prod-4481.");
    assert_eq!((ui.fake.count(LOG), says(&mut ui, "logs-read")), (asked, foot));
}

#[gpui_kit::test]
fn the_gcloud_command_for_the_same_search_is_copied_and_not_run(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let asked = ui.fake.count("");
    let command = share(&mut ui, "Copy gcloud command");
    ui.until_text("Copied the gcloud command");
    assert_eq!(
        command,
        "gcloud logging read 'severity>=ERROR' --project=northwind-prod-4481 --freshness=1h --format=json"
    );
    assert_eq!(ui.fake.count(""), asked, "nothing was asked");
    // A time that was chosen is part of the search, since gcloud knows no other way.
    let fixed = share(&mut ui, "Copy link: this time exactly");
    search(&mut ui, &fixed);
    until_foot(&mut ui, &format!("{ERRORS} lines in the chosen time"));
    let command = share(&mut ui, "Copy gcloud command");
    assert!(
        command.starts_with("gcloud logging read '(severity>=ERROR) AND timestamp>=\"20"),
        "{command}"
    );
    assert!(
        command.ends_with("Z\"' --project=northwind-prod-4481 --format=json"),
        "{command}"
    );
}

#[gpui_kit::test]
fn the_lines_read_or_everything_that_matches_are_written_in_three_forms(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let foot = says(&mut ui, "logs-read");
    // The lines read, one JSON value on each line.
    ask_export(&mut ui);
    ui.click("format-jsonl");
    ui.click("export-start");
    ui.until_text("Exported 1,000 lines to ");
    ui.until("the question to close", |w, _| w.try_find("export-start").is_none());
    let (name, text) = the_file(&mut ui);
    assert!(name.ends_with(", not complete.jsonl"), "{name}");
    let read: Vec<serde_json::Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(read.len(), 1000);
    assert_eq!(ui.fake.count(LOG), 1, "nothing more was read");

    // Everything, as one JSON list. The form chosen last is offered again.
    ask_export(&mut ui);
    assert_eq!(ui.find("format-jsonl").unwrap().checked(), Some(true));
    ui.click("format-json");
    ui.click("export-every");
    ui.click("export-start");
    ui.until_text(".json”");
    let (name, text) = the_file(&mut ui);
    assert!(name.ends_with(".json") && !name.contains("not complete"), "{name}");
    let all: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert!(all.len() > 2000, "{}", all.len());
    assert_eq!(
        all[..1000],
        read[..],
        "the lines read come first, as they are in the list"
    );
    let mut ids: Vec<&str> = all.iter().map(|l| l["insertId"].as_str().unwrap()).collect();
    ids.sort();
    ids.dedup();
    let twice: Vec<&&str> = ids.windows(2).filter(|w| w[0] == w[1]).map(|w| &w[0]).collect();
    let at: Vec<usize> = (0..all.len())
        .filter(|i| twice.iter().any(|t| all[*i]["insertId"] == ***t))
        .collect();
    assert!(twice.is_empty(), "no line twice: {twice:?} at {at:?}");
    assert_eq!(ui.fake.count(LOG), 3, "the two pages that were not read");
    assert_eq!(says(&mut ui, "logs-read"), foot, "the list is what it was");

    // Everything, as a table.
    ask_export(&mut ui);
    ui.click("format-csv");
    ui.click("export-start");
    ui.until_text(".csv”");
    let (name, text) = the_file(&mut ui);
    assert!(name.ends_with(".csv") && !name.contains("not complete"), "{name}");
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    assert_eq!(lines[0], "Time,Severity,Source,Message");
    assert_eq!(entries(&lines), all.len());
    assert!(!text.contains("Not complete"));
}

#[gpui_kit::test]
fn the_question_says_how_many_lines_or_at_least_and_how_long_the_rest_takes(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ask_export(&mut ui);
    assert!(ui.shows("The 1,000 lines read") && ui.shows("Everything that matches the search"));
    assert_eq!(
        says(&mut ui, "export-says"),
        "Writes 1,000 lines. Older lines in this time were not read. \
         The name of the file says that it is not complete."
    );
    ui.click("export-every");
    ui.settle();
    let all = says(&mut ui, "export-says");
    assert!(all.starts_with("Writes at least 1,000 lines. About 2,"), "{all}");
    assert!(
        all.ends_with(" seconds, at the 60 reads a minute that Google allows.") && all.contains("takes about "),
        "{all}"
    );
    ui.click("export-cancel");
    ui.until("the question to close", |w, _| w.try_find("export-start").is_none());
    assert!(files(&mut ui).is_empty());

    // A list that was read to its end has one choice only, and an exact number.
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    ask_export(&mut ui);
    assert!(ui.find("export-every").is_none());
    assert_eq!(says(&mut ui, "export-says"), format!("Writes {ERRORS} lines."));
}

#[gpui_kit::test]
fn an_export_can_be_stopped_and_the_file_and_the_question_say_that_it_is_not_complete(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(SECOND, FaultKind::Slow(60_000)));
    ask_export(&mut ui);
    ui.click("export-every");
    ui.click("export-start");
    ui.until("the count of the lines written", |w, _| {
        w.try_find("export-progress").is_some()
    });
    assert_eq!(
        says(&mut ui, "export-progress"),
        "1,000 lines written so far. Reading older ones…"
    );
    assert!(
        files(&mut ui).iter().all(|f| f.extension().unwrap() == "part"),
        "no file yet"
    );
    assert_eq!(says(&mut ui, "logs-export"), "Exporting…");
    ui.click("export-stop");
    ui.until("the export to stop", |w, _| w.try_find("export-ended").is_some());
    let said = says(&mut ui, "export-ended");
    let (name, text) = the_file(&mut ui);
    assert!(name.ends_with(", not complete.csv"), "{name}");
    assert_eq!(
        said,
        format!(
            "The export was stopped. “{name}” holds the 1,000 lines that were read before, \
             and its name says that it is not complete."
        )
    );
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    assert_eq!(lines.last().unwrap(), "Not complete: The export was stopped.");
    assert_eq!(entries(&lines), 1000);
    ui.click("export-close");
    ui.until("the question to close", |w, _| w.try_find("export-ended").is_none());
    ui.until_gone("Export the lines");
    assert_eq!(says(&mut ui, "logs-export"), "Export");

    // Google refuses the rest: the same, with the reason.
    ui.fake.clear_faults();
    ui.fake.fault(Fault::new(SECOND, FaultKind::Forbidden));
    ask_export(&mut ui);
    ui.click("format-json");
    ui.click("export-start");
    ui.until("the export to end", |w, _| w.try_find("export-ended").is_some());
    let said = says(&mut ui, "export-ended");
    assert!(
        said.starts_with("Reading stopped. ") && said.contains("logging.logEntries.list"),
        "{said}"
    );
    let (name, text) = the_file(&mut ui);
    assert!(name.ends_with(", not complete.json"), "{name}");
    let all: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(all.len(), 1000, "a file that can be read");
}

#[gpui_kit::test]
fn the_name_of_an_exported_file_holds_the_project_and_the_local_time(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let before = time::OffsetDateTime::now_utc().to_offset(gcloud_ui::ui::local_offset());
    ask_export(&mut ui);
    ui.press("enter");
    ui.until_text(&format!("Exported {ERRORS} lines to "));
    let (name, _) = the_file(&mut ui);
    let stamp = name
        .strip_prefix("Logs northwind-prod-4481 ")
        .and_then(|n| n.strip_suffix(".csv"))
        .unwrap_or_else(|| panic!("{name}"));
    let form = time::macros::format_description!("[year]-[month]-[day] [hour].[minute].[second]");
    let at = time::PrimitiveDateTime::parse(stamp, form).unwrap_or_else(|e| panic!("{stamp}: {e}"));
    let passed = at.assume_offset(before.offset()) - before;
    assert!(
        passed.whole_seconds().abs() < 120,
        "{stamp} is not the time of this clock: {before}"
    );
}

/// How high the rows of the list on the screen are.
fn row_height(ui: &mut Ui) -> f32 {
    ui.settle();
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::Row);
        let row = all
            .iter()
            .find(|r| r.visible() && r.label().is_some_and(|l| !l.is_empty()));
        f32::from(row.expect("a row").bounds().size.height)
    })
}

#[gpui_kit::test]
fn a_message_of_several_lines_shows_its_first_line_and_how_many_more(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let cells = ui.labels_of(Role::Cell);
    // The cell says what it shows, and after a comma the whole message for who points at it.
    let shown = format!("{DEADLINE}, {DEADLINE}\n");
    assert!(
        cells.iter().any(|c| c.starts_with(&shown)),
        "the first line alone: {cells:?}"
    );
    assert!(ui.shows("+3 lines"));
    // A message of one line says nothing about more.
    search(&mut ui, "severity=INFO");
    until_foot(&mut ui, "read back to ");
    assert!(!ui.shows("+3 lines") && !ui.shows("+0 lines"));
}

#[gpui_kit::test]
fn long_lines_wrap_to_three_lines_and_rows_stand_closer_when_asked(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(row_height(&mut ui), 32.);
    assert!(!view_entry(&mut ui, "Wrap long lines"));
    assert_eq!(row_height(&mut ui), 76., "room for three lines");
    assert!(!view_entry(&mut ui, "Closer lines"));
    assert_eq!(row_height(&mut ui), 70.);
    assert!(view_entry(&mut ui, "Wrap long lines"), "it was ticked");
    assert_eq!(row_height(&mut ui), 26.);
    // The project remembers it.
    switch(&mut ui, STAGING);
    switch(&mut ui, PROD);
    until_foot(&mut ui, FIRST);
    assert_eq!(row_height(&mut ui), 26.);
    assert!(view_entry(&mut ui, "Closer lines"));
    assert_eq!(row_height(&mut ui), 32.);
}

/// What is marked on the screen: inside the panel, and in the list.
fn marked(ui: &mut Ui) -> (Vec<String>, Vec<String>) {
    ui.settle();
    ui.with(|w, _| {
        let panel = w.try_find("logs-panel").map(|p| p.bounds());
        let all = w.find_all_by_role(Role::Mark);
        let said = |inside: bool| {
            let there = all
                .iter()
                .filter(|m| m.visible() && panel.is_some_and(|p| p.contains(&m.bounds().center())) == inside);
            there.filter_map(|m| m.label().map(str::to_string)).collect::<Vec<_>>()
        };
        (said(true), said(false))
    })
}

#[gpui_kit::test]
fn the_words_of_the_search_are_marked_in_the_rows_and_in_the_panel(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(marked(&mut ui), (vec![], vec![]), "nothing is searched for");
    // Written in small letters, found as the log wrote it.
    open_first(&mut ui, "severity>=ERROR deadlineexceeded");
    let (panel, list) = marked(&mut ui);
    assert!(list.len() > 3, "{list:?}");
    assert!(list.iter().all(|m| m == "Marked: DeadlineExceeded"), "{list:?}");
    assert!(panel.iter().any(|m| m == "Marked: DeadlineExceeded"), "{panel:?}");
    // What the search leaves out is not marked, and neither is the level.
    search(&mut ui, "severity>=ERROR -timeout");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(marked(&mut ui), (vec![], vec![]));
    // A value that is asked of a field is found too, wherever it stands.
    search(&mut ui, "textPayload:DeadlineExceeded");
    until_foot(&mut ui, " lines in the last hour");
    let (_, list) = marked(&mut ui);
    assert!(list.iter().any(|m| m == "Marked: DeadlineExceeded"), "{list:?}");
    // A source holds for every row, so marking it would point out nothing.
    search(&mut ui, "resource.labels.service_name=\"checkout-api\"");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(marked(&mut ui), (vec![], vec![]));
}

fn heads(ui: &mut Ui) -> Vec<String> {
    ui.settle();
    ui.labels_of(Role::ColumnHeader)
}

fn has_head(ui: &mut Ui, name: &str) -> bool {
    heads(ui).iter().any(|h| h.contains(name))
}

#[gpui_kit::test]
fn a_column_is_added_and_removed_from_the_view_menu_resized_and_hides_when_empty(cx: &mut TestAppContext) {
    const SERVICE: &str = "resource.labels.service_name";
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = heads(&mut ui);
    // A field that the lines read have is offered, and becomes a column.
    assert!(!view_entry(&mut ui, "resource.type"));
    ui.until_text("Added the column resource.type");
    assert!(has_head(&mut ui, "resource.type"));
    assert!(ui.labels_of(Role::Cell).iter().any(|c| c == "cloud_run_revision"));
    // The same entry, now ticked, takes it away.
    assert!(view_entry(&mut ui, "resource.type"));
    ui.until_text("Removed the column resource.type");
    assert_eq!(heads(&mut ui), before);
    // A column is made wider and stays so with other lines.
    let edge = |ui: &mut Ui| {
        ui.with(|w, _| {
            let heads = w.find_all_by_role(Role::ColumnHeader);
            let b = heads.iter().find(|h| h.label() == Some("Source")).unwrap().bounds();
            (b.size.width, b.right(), b.center().y)
        })
    };
    let (narrow, right, y) = edge(&mut ui);
    let from = gpui_kit::point(right - gpui_kit::px(2.), y);
    ui.with(|w, cx| w.drag(from, from + gpui_kit::point(gpui_kit::px(60.), gpui_kit::px(0.)), cx));
    ui.settle();
    let wide = edge(&mut ui).0;
    assert!(wide > narrow + gpui_kit::px(40.), "{narrow:?} {wide:?}");
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert!((edge(&mut ui).0 - wide).abs() < gpui_kit::px(2.));
    // A column that is empty in all lines read hides itself, and comes back with lines that fill it.
    assert!(!view_entry(&mut ui, SERVICE));
    assert!(has_head(&mut ui, SERVICE));
    search(&mut ui, "resource.labels.url_map_name=\"shop-front\"");
    until_foot(&mut ui, "read back to ");
    assert!(!has_head(&mut ui, SERVICE), "no line has a service name");
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert!(has_head(&mut ui, SERVICE));
    assert!(view_entry(&mut ui, SERVICE), "it stayed ticked while hidden");
}

#[gpui_kit::test]
fn a_hundred_thousand_lines_scroll_without_waiting(cx: &mut TestAppContext) {
    support::alone();
    let mut ui = logs(FLOOD, FakeCloud::start(), cx);
    let started = std::time::Instant::now();
    let mut read = 1;
    while ui.find("read-older").is_some() {
        read += 1;
        ui.click("read-older");
        let (wanted, more) = (format!("At least {read},000 lines"), "100,000 lines in the last hour");
        ui.until("the next thousand", |w, _| {
            let foot = w.try_find("logs-read").and_then(|e| e.label().map(str::to_string));
            foot.is_some_and(|f| f.contains(&wanted) || f.contains(more))
        });
        assert!(started.elapsed().as_secs() < 240, "{}", says(&mut ui, "logs-read"));
    }
    eprintln!("read in {:?}", started.elapsed());
    assert!(says(&mut ui, "logs-read").contains("100,000 lines in the last hour"));
    // Each step draws the whole window, in a build without optimisation.
    // The middle one counts, so that other work on this computer does not decide.
    let mut steps = vec![];
    for _ in 0..31 {
        let started = std::time::Instant::now();
        scroll_list(&mut ui, -40_000.);
        steps.push(started.elapsed());
    }
    steps.sort();
    let each = steps[15];
    eprintln!("each step took {each:?}");
    assert!(each.as_millis() < 100, "{each:?}");
    let far = ui.labels_of(Role::Cell);
    let newest = "Imported batch 100000 of the catalogue";
    assert!(!far.is_empty() && !far.iter().any(|c| c == newest), "far down: {far:?}");
}

#[gpui_kit::test]
fn the_list_is_walked_with_j_and_k_like_the_arrows_and_the_panel_follows(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let first = open_first(&mut ui, ONLY_ERRORS);
    ui.press("j");
    ui.settle();
    let second = says(&mut ui, "logs-panel");
    assert_ne!(second, first, "the panel shows the line below");
    ui.press("down");
    ui.settle();
    let third = says(&mut ui, "logs-panel");
    assert!(third != second && third != first);
    ui.press("k");
    ui.settle();
    assert_eq!(says(&mut ui, "logs-panel"), second);
    ui.press("up");
    ui.settle();
    assert_eq!(says(&mut ui, "logs-panel"), first);
    // In the search the letters are letters.
    into_search(&mut ui);
    ui.input("jk");
    assert_eq!(says(&mut ui, "logs-panel"), first);
}

/// Right clicks the first line of this source, and waits for its menu.
fn row_menu(ui: &mut Ui, source: &str) {
    ui.until("the menu of before to go", |w, _| {
        w.find_all_by_role(Role::MenuItem).is_empty()
    });
    ui.with(|w, cx| {
        let all = w.find_all_by_role(Role::Cell);
        let cell = all.iter().find(|c| c.visible() && c.label() == Some(source));
        let at = cell.unwrap_or_else(|| panic!("no cell {source}")).bounds().center();
        w.pointer_down(at, gpui_kit::MouseButton::Right, cx);
        w.pointer_up(at, gpui_kit::MouseButton::Right, cx);
    });
    ui.until("the menu", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
}

#[gpui_kit::test]
fn a_right_click_on_a_line_copies_it_keeps_or_hides_its_source_and_shows_around_it(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    row_menu(&mut ui, CHECKOUT);
    let offered = ui.labels_of(Role::MenuItem);
    for item in [
        "Copy the row",
        "Copy message",
        "Copy JSON",
        "Copy link",
        "Show only its source",
        "Hide its source",
        "Show around it",
    ] {
        assert!(offered.iter().any(|o| o == item), "{item} is not in {offered:?}");
    }
    ui.click_role(Role::MenuItem, "Copy the row");
    ui.until_text("Copied the row");
    let line = copied(&mut ui).unwrap();
    assert!(line.contains(CHECKOUT) && line.contains(DEADLINE), "{line}");
    row_menu(&mut ui, CHECKOUT);
    ui.click_role(Role::MenuItem, "Copy message");
    ui.until_text("Copied the message");
    let message = copied(&mut ui).unwrap();
    assert!(
        message.starts_with(DEADLINE) && message.contains("PaymentClient"),
        "{message}"
    );
    row_menu(&mut ui, CHECKOUT);
    ui.click_role(Role::MenuItem, "Copy JSON");
    ui.until_text("Copied the line as JSON");
    let json: serde_json::Value = serde_json::from_str(&copied(&mut ui).unwrap()).unwrap();
    assert_eq!(json["severity"], "ERROR");
    row_menu(&mut ui, CHECKOUT);
    ui.click_role(Role::MenuItem, "Copy link");
    ui.until_text("Copied a link to this line");
    let link = copied(&mut ui).unwrap();
    assert!(link.starts_with(LINK) && link.contains("line="), "{link}");
    // Its source alone, and then without it.
    row_menu(&mut ui, CHECKOUT);
    ui.click_role(Role::MenuItem, "Show only its source");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), format!("{ONLY_ERRORS} {ONLY_CHECKOUT}"));
    row_menu(&mut ui, CHECKOUT);
    ui.click_role(Role::MenuItem, "Hide its source");
    ui.until_text("No lines in the last hour with these filters");
    assert_eq!(written(&mut ui), format!("{ONLY_ERRORS} -{ONLY_CHECKOUT}"));
    // What its source wrote before and after it.
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    row_menu(&mut ui, CHECKOUT);
    ui.click_role(Role::MenuItem, "Show around it");
    ui.until("the lines around it", |w, _| {
        let tabs = w.find_all_by_role(Role::Tab);
        tabs.iter()
            .any(|t| t.label() == Some("Same time") && t.selected() == Some(true))
    });
    assert!(ui.shows(DEADLINE));
}

#[gpui_kit::test]
fn the_keys_of_the_list_do_what_the_list_of_keys_says(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ui.click_role(Role::Cell, CHECKOUT);
    ui.press("escape");
    ui.settle();
    // E: errors and worse alone, and back to what stood before.
    press_level(&mut ui, "Warning");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), "severity=WARNING");
    ui.click_role(Role::Cell, CHECKOUT);
    ui.press("escape");
    ui.press("e");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    ui.click_role(Role::Cell, CHECKOUT);
    ui.press("escape");
    ui.press("e");
    ui.until("the warnings again", |w, _| {
        let foot = w.try_find("logs-read").and_then(|e| e.label().map(str::to_string));
        foot.is_some_and(|f| !f.starts_with(&format!("{ERRORS} lines")))
    });
    assert_eq!(written(&mut ui), "severity=WARNING");
    // Cmd+C: the selected line.
    ui.click_role(Role::Cell, CHECKOUT);
    ui.press("cmd-c");
    ui.until_text("Copied the row");
    assert!(copied(&mut ui).unwrap().contains(CHECKOUT));
    ui.press("escape");
    // Cmd+R: Google is asked again.
    let asked = ui.fake.count(LOG);
    ui.press("cmd-r");
    ui.until("the lines to be read again", |_, _| true);
    while ui.fake.count(LOG) == asked {
        ui.settle();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    until_foot(&mut ui, " lines in the last hour");
    // Cmd+E: the question about the file.
    ask_export(&mut ui);
    ui.press("escape");
    ui.until_gone("Export the lines");
    // ?: the list of keys, with the keys of this tool.
    ui.click_role(Role::Cell, CHECKOUT);
    ui.press("escape");
    ui.press("?");
    ui.until_text("Find a shortcut");
    ui.input("a key nobody has");
    ui.settle();
    assert!(ui.find("shortcuts-Logs").is_none(), "the list is filtered");
    for said in [
        "Only errors and worse, and back",
        "This list of keys",
        "Copy the selected line",
    ] {
        ui.press("cmd-a");
        ui.input(said);
        ui.settle();
        // The rows say nothing of their own: the group of the tool stays when a row of it matches.
        assert!(ui.find("shortcuts-Logs").is_some(), "{said}");
    }
    ui.press("escape");
    ui.press("escape");
    ui.until_gone("Find a shortcut");
    // /: to the search. L: live, and back.
    ui.click_role(Role::Cell, CHECKOUT);
    ui.press("escape");
    ui.press("l");
    ui.until("live", |w, _| {
        w.try_find("live").is_some_and(|e| e.label() == Some("Stop live"))
    });
    ui.press("l");
    ui.until("live to stop", |w, _| {
        w.try_find("live").is_some_and(|e| e.label() == Some("Live"))
    });
    ui.press("/");
    ui.input("deadline");
    assert!(written(&mut ui).ends_with("deadline"), "{}", written(&mut ui));
}

#[gpui_kit::test]
fn every_key_of_the_logs_is_in_the_list_of_shortcuts(cx: &mut TestAppContext) {
    let shortcuts = gcloud_ui::tools::logging::INFO.shortcuts;
    let ui = logs(PROD, FakeCloud::start(), cx);
    let bound: Vec<(String, String)> = ui.cx.update(|cx| {
        let map = cx.key_bindings();
        let map = map.borrow();
        let ours = map.bindings().filter_map(|b| {
            let context = b.predicate()?.to_string();
            let [key] = b.keystrokes() else {
                panic!("one press only")
            };
            let (key, m) = (key.inner(), key.inner().modifiers);
            let held = [
                ("cmd-", m.platform),
                ("alt-", m.alt),
                ("ctrl-", m.control),
                ("shift-", m.shift),
            ];
            let held: String = held.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect();
            context.contains("Logs").then(|| (held + &key.key, context))
        });
        ours.collect()
    });
    assert!(bound.len() > 10, "{bound:?}");
    let listed: Vec<String> = shortcuts.iter().map(|s| s.keys.to_string()).collect();
    for (keys, context) in &bound {
        assert!(listed.contains(keys), "{keys} in {context} is not in {listed:?}");
    }
    // What the document promises is there.
    let document = include_str!("../../../docs/tools/logging.md");
    let part = document
        .split("## Shortcuts")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    for (key, row) in [
        ("/", "| `/` |"),
        ("j", "J K"),
        ("e", "| E |"),
        ("l", "| L |"),
        ("?", "| `?` |"),
        ("cmd-c", "⌘C"),
        ("cmd-e", "⌘E"),
    ] {
        assert!(part.contains(row), "{row} is not in the document");
        assert!(listed.iter().any(|l| l == key), "{key} is not in {listed:?}");
    }
}

#[gpui_kit::test]
fn at_a_thousand_wide_the_toolbar_the_list_and_the_panel_stay_usable(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let narrow = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, narrow);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let inside = |ui: &mut Ui, id: &str| {
        let b = ui.find(id).unwrap_or_else(|| panic!("no {id}")).bounds();
        assert!(
            b.left() >= gpui_kit::px(0.) && b.right() <= gpui_kit::px(1000.),
            "{id}: {b:?}"
        );
        assert!(b.size.width > gpui_kit::px(20.), "{id}: {b:?}");
    };
    for id in ["logs-view", "live", "logs-filters", "logs-filters-button", "logs-read"] {
        inside(&mut ui, id);
    }
    assert!(field(&mut ui).is_some_and(|f| f.bounds().size.width > gpui_kit::px(200.)));
    // The list keeps its four columns, with room for the message.
    let heads = ui.with(|w, _| {
        let all = w.find_all_by_role(Role::ColumnHeader);
        let shown = all.iter().filter(|h| h.visible());
        let shown = shown.map(|h| (h.label().unwrap_or_default().to_string(), h.bounds()));
        shown.collect::<Vec<_>>()
    });
    for name in ["Severity", "Time", "Source", "Message"] {
        let head = heads.iter().find(|(label, _)| label.contains(name));
        let (_, b) = head.unwrap_or_else(|| panic!("no column {name} in {heads:?}"));
        assert!(
            b.size.width >= gpui_kit::px(60.) && b.left() < gpui_kit::px(1000.),
            "{name}: {b:?}"
        );
    }
    // An open line stands beside the list, on half of the window at most, and the arrows still go on.
    ui.press("down");
    ui.press("enter");
    ui.settle();
    for id in ["logs-panel", "entry-menu", "logs-filters-button", "live"] {
        inside(&mut ui, id);
    }
    assert!(ui.shows(DEADLINE));
    let panel = ui.find("logs-panel").unwrap().bounds();
    assert!(panel.left() >= gpui_kit::px(500.), "{panel:?}");
    assert!(!rows(&mut ui).is_empty(), "the list is gone");
    let first = says(&mut ui, "logs-panel");
    ui.press("alt-down");
    ui.settle();
    assert_ne!(says(&mut ui, "logs-panel"), first);
    ui.press("escape");
    ui.settle();
    assert!(ui.find("logs-panel").is_none() && !rows(&mut ui).is_empty());
}

// The keyboard after a search

#[gpui_kit::test]
fn escape_never_throws_the_search_away(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    let foot = format!("{ERRORS} lines in the last hour");
    until_foot(&mut ui, &foot);
    for key in ["escape", "escape", "down", "enter", "escape", "escape"] {
        ui.press(key);
    }
    ui.settle();
    assert!(ui.find("logs-panel").is_none());
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    until_foot(&mut ui, &foot);
    assert!(!ui.shows("Reading was stopped"));
}

#[gpui_kit::test]
fn enter_moves_to_the_list_and_slash_goes_back(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    ui.press("j");
    ui.settle();
    assert_eq!(written(&mut ui), ONLY_ERRORS, "j moves in the list, it is not typed");
    ui.press("enter");
    assert!(ui.find("logs-panel").is_some());
    ui.press("escape");
    ui.press("/");
    ui.input(" checkout");
    assert!(written(&mut ui).ends_with("checkout"), "{}", written(&mut ui));
    // Also when the search found nothing.
    search(&mut ui, "nothingsaysthis");
    ui.press("/");
    ui.input(" more");
    assert!(written(&mut ui).ends_with("more"), "{}", written(&mut ui));
}

/// Picks one of the six times, which stand in the card of the time button.
fn span(ui: &mut Ui, label: &str) {
    ui.click("logs-other-time");
    ui.settle();
    ui.click_role(Role::Tab, label);
    ui.settle();
}

/// Runs what the palette finds first for these words.
fn from_palette(ui: &mut Ui, words: &str) {
    ui.press("cmd-k");
    ui.input(words);
    ui.settle();
    ui.press("enter");
    ui.settle();
}

#[gpui_kit::test]
fn the_palette_has_what_the_logs_screen_can_do(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    from_palette(&mut ui, "choose another time");
    assert!(ui.find("time-days").is_some(), "the card of another time is open");
    ui.press("escape");
    ui.settle();
    from_palette(&mut ui, "errors only");
    assert_eq!(written(&mut ui), ONLY_ERRORS);
    from_palette(&mut ui, "last 6 hours");
    until_foot(&mut ui, "lines in the last 6 hours");
    from_palette(&mut ui, "all severities");
    assert_eq!(written(&mut ui), "");
    from_palette(&mut ui, "live lines");
    ui.until_text("Stop live");
    from_palette(&mut ui, "stop live");
    ui.until_gone("Stop live");
    search(&mut ui, "retrying");
    ui.click("save-search");
    ui.settle();
    ui.input("Kept");
    ui.click("prompt-ok");
    ui.settle();
    search(&mut ui, "");
    from_palette(&mut ui, "saved search kept");
    assert_eq!(written(&mut ui), "retrying");
    from_palette(&mut ui, "export lines");
    assert!(ui.find("export-start").is_some());
}

#[gpui_kit::test]
fn a_wrapped_row_shows_the_lines_that_were_hidden(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert!(ui.shows("+3 lines"));
    from_palette(&mut ui, "wrap long lines");
    // Three of its four lines stand in the row, and only the last is left to be counted.
    let cells = ui.labels_of(Role::Cell);
    let three = |c: &String| c.split(", ").next().is_some_and(|shown| shown.lines().count() == 3);
    assert!(cells.iter().any(|c| c.starts_with(DEADLINE) && three(c)), "{cells:?}");
    assert!(ui.shows("+1 line") && !ui.shows("+3 lines"));
}

#[gpui_kit::test]
fn enter_in_the_search_of_the_sources_keeps_the_only_match(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ui.settle();
    ui.click("find-source");
    // Several match: nothing is chosen for the user.
    ui.input("-");
    ui.press("enter");
    ui.settle();
    assert_eq!(written(&mut ui), "");
    ui.press("backspace");
    ui.input("checkout");
    ui.press("enter");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), ONLY_CHECKOUT);
}

#[gpui_kit::test]
fn the_message_takes_the_room_that_the_other_columns_leave(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    ui.settle();
    let (head, list) = ui.with(|w, _| {
        let all = w.find_all_by_role(Role::ColumnHeader);
        let head = all.iter().find(|e| e.label().is_some_and(|l| l.contains("Message")));
        (head.expect("Message").bounds(), w.find("logs-read").bounds())
    });
    assert!(list.right() - head.right() < gpui_kit::px(40.), "{head:?} in {list:?}");
}

#[gpui_kit::test]
fn a_long_value_in_the_json_is_reached_by_scrolling_sideways(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, ONLY_ERRORS);
    tab(&mut ui, "JSON");
    // In a narrow window not even a shortened line fits.
    let narrow = gpui_kit::size(gpui_kit::px(420.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, narrow);
    ui.settle();
    // The first line that can be pressed, and where it stands.
    let at = |ui: &mut Ui| {
        let value = "More for: service_name: \"checkout-api\"";
        ui.with(|w, _| w.find_all_by_label(value)[0].bounds().left())
    };
    let before = at(&mut ui);
    let by = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(-80.), gpui_kit::px(0.)));
    ui.with(|w, cx| w.scroll("json-lines", by, cx));
    ui.settle();
    assert!(at(&mut ui) < before, "{:?} {before:?}", at(&mut ui));
}

#[gpui_kit::test]
fn a_cut_value_in_the_json_opens_with_all_of_its_text(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, ONLY_ERRORS);
    tab(&mut ui, "JSON");
    let all = ui.labels_of(Role::Button);
    let long = all
        .iter()
        .find(|l| l.starts_with("All of: textPayload"))
        .expect("a cut value")
        .clone();
    // Its middle is beyond the edge of the window.
    let by = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(-300.), gpui_kit::px(0.)));
    ui.with(|w, cx| w.scroll("json-lines", by, cx));
    ui.settle();
    ui.click_label(&long);
    ui.settle();
    let whole = ui.find("whole-text").expect("the box").label().unwrap().to_string();
    assert!(
        whole.contains("DeadlineExceeded") && whole.ends_with("(server.ts:57)"),
        "{whole}"
    );
    ui.click("whole-copy");
    assert_eq!(copied(&mut ui).as_deref(), Some(whole.as_str()));

    // It offers what the menu of a short value offers.
    for name in ["Show only", "Hide", "Add as column", "Copy path"] {
        assert!(ui.labels_of(Role::Button).iter().any(|l| l == name), "no {name}");
    }
    ui.click_label("Copy path");
    let path = copied(&mut ui).expect("the path");
    assert_eq!(path, "textPayload");
    ui.click_label("Show only");
    ui.until("the box to close", |w, _| w.try_find("whole-text").is_none());
    let search = written(&mut ui);
    assert!(search.contains("textPayload"), "{search}");
    assert!(ui.find("logs-panel").is_some(), "the line stays open");
}

#[gpui_kit::test]
fn a_very_long_condition_leaves_the_search_field_one_line_high(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, "severity>=ERROR");
    ui.settle();
    let one = ui.find("search-logs").expect("the field").bounds().size.height;
    search(&mut ui, &format!("textPayload:\"{}\"", "a long message ".repeat(14)));
    ui.settle();
    assert!(ui.find("chip-0").is_some(), "it stands as a chip");
    assert_eq!(ui.find("search-logs").unwrap().bounds().size.height, one);
}

#[gpui_kit::test]
fn tab_to_the_fields_shows_where_the_keyboard_is(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, ONLY_ERRORS);
    let chosen = |ui: &mut Ui| {
        ui.with(|w, _| {
            let all = w.find_all_by_role(Role::ListItem);
            all.iter()
                .filter(|e| e.selected() == Some(true))
                .filter_map(|e| e.label().map(str::to_string))
                .collect::<Vec<_>>()
        })
    };
    let mut seen = vec![];
    while !ui.has_keyboard("facts") {
        seen.push(ui.keyboard_on());
        assert!(seen.len() < 20, "Tab never came to the fields: {seen:?}");
        ui.press("tab");
        ui.settle();
    }
    let now = chosen(&mut ui);
    assert!(
        now.iter().any(|l| l.starts_with("Message: ")),
        "its first line: {now:?}"
    );
}

#[gpui_kit::test]
fn what_can_be_done_with_a_field_is_reached_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, ONLY_ERRORS);
    let mut tabs = 0;
    while !ui.has_keyboard("facts") {
        tabs += 1;
        assert!(tabs < 20, "Tab never came to the fields");
        ui.press("tab");
        ui.settle();
    }
    // To the second line, the severity, and from there into what can be done with it.
    ui.press("down");
    ui.press("enter");
    ui.press("enter");
    ui.settle();
    assert!(ui.shows("Show only"), "the menu of the field is open");
}

#[gpui_kit::test]
fn escape_leaves_the_search_field_and_keeps_what_is_written(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, "retrying");
    into_search(&mut ui);
    let before = written(&mut ui);
    ui.press("escape");
    ui.settle();
    ui.press("?");
    ui.settle();
    assert_eq!(written(&mut ui), before, "the key went to the list");
}

#[gpui_kit::test]
fn the_palette_keeps_one_source_alone_by_its_name(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    from_palette(&mut ui, "only checkout-api");
    assert!(written(&mut ui).contains("checkout-api"), "{}", written(&mut ui));
}

#[gpui_kit::test]
fn in_a_small_window_the_filters_make_room_for_an_open_line(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let narrow = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, narrow);
    assert!(ui.find("logs-filters").is_some());
    open_first(&mut ui, ONLY_ERRORS);
    assert!(ui.find("logs-filters").is_none(), "no room for both");
    ui.press("escape");
    ui.settle();
    assert!(ui.find("logs-filters").is_some(), "back when the line is closed");
}

#[gpui_kit::test]
fn beside_an_open_line_the_message_ends_before_the_panel(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let narrow = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, narrow);
    open_first(&mut ui, ONLY_ERRORS);
    let panel = ui.find("logs-panel").unwrap().bounds();
    let tail = ui.find("tail-0-3").expect("how many lines more").bounds();
    assert!(tail.right() <= panel.left(), "{tail:?} under {panel:?}");
}

#[gpui_kit::test]
fn escape_takes_back_what_was_written_and_never_searched(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, "retrying");
    let before = written(&mut ui);
    into_search(&mut ui);
    ui.input(" payment");
    ui.press("escape");
    ui.press("escape");
    ui.settle();
    assert_eq!(written(&mut ui), before);
}

#[gpui_kit::test]
fn tab_stays_in_the_menu_of_a_line_and_escape_closes_it(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, " in the last hour");
    ui.press("down");
    ui.press("shift-f10");
    ui.settle();
    assert!(ui.shows("Copy message"), "the menu of the line is open");
    ui.press("tab");
    ui.press("escape");
    ui.settle();
    assert!(!ui.shows("Copy message"), "and closed again");
}

#[gpui_kit::test]
fn the_key_list_says_how_the_fields_of_a_line_are_gone_through(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ui.press("cmd-/");
    ui.settle();
    ui.input("fields of a line");
    ui.settle();
    assert!(ui.find("shortcuts-Lists").is_some());
}

#[gpui_kit::test]
fn asking_for_the_filters_closes_the_line_that_took_their_place(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let narrow = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, narrow);
    open_first(&mut ui, ONLY_ERRORS);
    assert!(!view_entry(&mut ui, "Filters"), "not shown, so not ticked");
    assert!(ui.find("logs-filters").is_some());
    assert!(ui.find("logs-panel").is_none());
}

#[gpui_kit::test]
fn a_pasted_message_that_cannot_be_read_can_be_searched_as_text(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, "GET /cart: 500 <nil>");
    ui.click("search-words");
    ui.settle();
    assert_eq!(written(&mut ui), "\"GET /cart: 500 <nil>\"");
    assert!(ui.find("query-mistake").is_none());
}

#[gpui_kit::test]
fn a_pasted_message_read_as_fields_can_be_searched_as_text(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let pasted = "code = DeadlineExceeded desc = context deadline exceeded";
    search(&mut ui, pasted);
    ui.until("the offer to search the words", |w, _| {
        w.try_find("search-words").is_some()
    });
    ui.click("search-words");
    ui.settle();
    assert_eq!(written(&mut ui), format!("\"{pasted}\""));
}

#[gpui_kit::test]
fn the_keys_of_the_list_work_after_a_button_of_the_bar(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    span(&mut ui, "15 min");
    until_foot(&mut ui, " in the last ");
    ui.press("down");
    ui.press("enter");
    ui.settle();
    assert!(ui.find("logs-panel").is_some(), "after a time button");
}

#[gpui_kit::test]
fn every_field_of_a_line_says_what_it_means(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, "jsonPayload.order_id:*");
    let said: Vec<(String, Option<String>)> = (0..40)
        .filter_map(|i| ui.find(&format!("fact-{i}-name")))
        .map(|f| {
            (
                f.label().unwrap_or_default().into(),
                f.description().map(str::to_string),
            )
        })
        .collect();
    let of = |name: &str| said.iter().find(|(n, _)| n == name).and_then(|(_, d)| d.clone());
    assert!(said.iter().all(|(_, d)| d.is_some()), "{said:#?}");
    assert_eq!(
        of("Order id").unwrap(),
        "A field your own program wrote into this log line."
    );
    assert!(of("Severity").unwrap().starts_with("How serious"), "{said:#?}");
}

#[gpui_kit::test]
fn a_line_of_the_list_is_copied_for_a_spreadsheet(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    search(&mut ui, ONLY_ERRORS);
    until_foot(&mut ui, " in the last hour");
    ui.press("down");
    ui.press("cmd-c");
    let text = copied(&mut ui).unwrap_or_default();
    assert!(text.starts_with("Severity,Time,Source,Message\n"), "{text}");
    assert!(text.contains("\nError,"), "{text}");
}

#[gpui_kit::test]
fn json_inside_a_text_is_shown_opened_out_and_as_it_was_written(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, "\"Retrying the payment\"");
    tab(&mut ui, "JSON");
    // Only the lines in sight are there, and these are at the end.
    let down = |ui: &mut Ui| {
        let by = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-3000.)));
        ui.with(|w, cx| w.scroll("json-lines", by, cx));
        ui.settle();
    };
    down(&mut ui);
    let lines = ui.labels_of(Role::ListItem);
    let has = |lines: &[String], wanted: &str| lines.iter().any(|l| l == wanted);
    assert!(
        has(
            &lines,
            "textPayload: \"Retrying the payment provider, attempt 2 of 3:\""
        ),
        "{lines:?}"
    );
    // Also the JSON that stands as text inside that JSON.
    for wanted in ["provider: \"northpay\"", "status: 504", "wait_seconds: 2"] {
        assert!(has(&lines, wanted), "{wanted}: {lines:?}");
    }
    ui.click_label("Original text of textPayload");
    down(&mut ui);
    let lines = ui.labels_of(Role::ListItem);
    assert!(!has(&lines, "status: 504"), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("northpay")), "{lines:?}");
    ui.click_label("Opened out textPayload");
    down(&mut ui);
    assert!(has(&ui.labels_of(Role::ListItem), "status: 504"));
}

fn type_clock(ui: &mut Ui, field: &str, text: &str) {
    ui.click(field);
    ui.press("cmd-a");
    ui.input(text);
    ui.settle();
}

#[gpui_kit::test]
fn hours_typed_in_the_picker_are_used_without_enter(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    type_time(&mut ui, "yesterday 14:00 to 16:00");
    type_clock(&mut ui, "time-start", "09:00");
    type_clock(&mut ui, "time-end", "10:30");
    assert!(
        says(&mut ui, "time-says").ends_with("09:00 to 10:30"),
        "{}",
        says(&mut ui, "time-says")
    );
    assert_eq!(says(&mut ui, "time-length"), "1.5 hours");
    ui.click("show-time");
    ui.settle();
    let button = says(&mut ui, "logs-other-time");
    assert!(button.contains("09:00") && button.contains("10:30"), "{button}");
}

#[gpui_kit::test]
fn an_hour_typed_over_all_day_wins(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    type_time(&mut ui, "yesterday 14:00 to 16:00");
    ui.click("time-all-day");
    ui.settle();
    assert!(says(&mut ui, "time-says").ends_with("all day"));
    type_clock(&mut ui, "time-start", "09:00");
    type_clock(&mut ui, "time-end", "10:30");
    assert!(
        says(&mut ui, "time-says").ends_with("09:00 to 10:30"),
        "{}",
        says(&mut ui, "time-says")
    );
}

#[gpui_kit::test]
fn tab_keeps_a_typed_hour_and_moves_on(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    type_time(&mut ui, "yesterday 14:00 to 16:00");
    type_clock(&mut ui, "time-start", "09:00");
    ui.press("tab");
    ui.settle();
    assert!(
        says(&mut ui, "time-says").ends_with("09:00 to 16:00"),
        "{}",
        says(&mut ui, "time-says")
    );
    assert!(!ui.has_keyboard("time-start"), "Tab left the field");
}

#[gpui_kit::test]
fn an_hour_that_does_not_exist_is_said_to_be_wrong(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    type_time(&mut ui, "yesterday 14:00 to 16:00");
    type_clock(&mut ui, "time-start", "25:99");
    assert_eq!(says(&mut ui, "time-wrong"), "Type a time such as 14:00 or 2pm.");
    ui.click("show-time");
    ui.settle();
    assert!(ui.find("time-type").is_some(), "the picker stays open");
}

#[gpui_kit::test]
fn after_the_time_picker_a_key_is_not_typed_into_the_search(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ui.press("cmd-f");
    ui.click("logs-other-time");
    ui.settle();
    ui.press("escape");
    ui.settle();
    ui.press("e");
    ui.settle();
    // The key acted as the shortcut for errors, on the list.
    assert_eq!(written(&mut ui), "severity>=ERROR");
}

#[gpui_kit::test]
fn the_menu_of_a_field_is_reached_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, ONLY_ERRORS);
    tab(&mut ui, "Fields");
    ui.press("down");
    ui.press("enter");
    ui.press("enter");
    ui.settle();
    assert!(ui.shows("Show only"), "{:?}", ui.labels_of(Role::MenuItem));
}

#[gpui_kit::test]
fn a_value_in_the_json_is_chosen_and_opened_by_keyboard(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    open_first(&mut ui, ONLY_ERRORS);
    tab(&mut ui, "JSON");
    ui.press("down");
    ui.press("enter");
    ui.settle();
    let whole = ui.find("whole-text").expect("the box").label().unwrap().to_string();
    assert!(!whole.is_empty());
    assert!(ui.labels_of(Role::Button).iter().any(|l| l == "Show only"));
}

#[gpui_kit::test]
fn the_six_quick_times_are_equal_and_as_wide_as_the_box_below(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    ui.click("logs-other-time");
    ui.settle();
    let tabs: Vec<_> = ui.with(|w, _| {
        let spans = ["5 min", "15 min", "1 hour", "6 hours", "1 day", "7 days"];
        let all = w.find_all_by_role(Role::Tab);
        let ours = all.iter().filter(|t| t.label().is_some_and(|l| spans.contains(&l)));
        ours.map(|t| t.bounds()).collect()
    });
    assert_eq!(tabs.len(), 6);
    let wide = tabs[0].size.width;
    for tab in &tabs {
        assert!((tab.size.width - wide).abs() < gpui_kit::px(1.5), "{tabs:?}");
        assert_eq!(tab.top(), tabs[0].top(), "one row");
    }
    let field = ui.find("time-type").unwrap().bounds();
    assert!(
        (tabs[0].left() - field.left()).abs() < gpui_kit::px(8.),
        "{tabs:?} {field:?}"
    );
    assert!(
        (tabs[5].right() - field.right()).abs() < gpui_kit::px(8.),
        "{tabs:?} {field:?}"
    );
}

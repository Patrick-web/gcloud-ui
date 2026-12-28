//! The Logs tool as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::logging::{CHECKOUT, DEADLINE, ERRORS, FRONT};
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, PROD, STAGING};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use support::{Ui, settings_for};

/// Every request for lines.
const LOG: &str = "entries:list";
/// The request for the second thousand.
const SECOND: &str = " page entry-1000";
const FIRST: &str = "At least 1,000 lines · read back to ";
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
fn until_foot(ui: &mut Ui, part: &str) {
    ui.until(&format!("the foot to say {part}"), |w, _| {
        let foot = w.try_find("logs-read");
        foot.is_some_and(|e| e.label().is_some_and(|l| l.contains(part)))
    });
}

/// The first thousand lines of the last hour.
fn logs<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = opening(project, fake, cx);
    until_foot(&mut ui, FIRST);
    ui
}

/// The severity of every row on the screen: a row is named by its first cell.
fn rows(ui: &mut Ui) -> Vec<String> {
    let rows = ui.labels_of(Role::Row);
    rows.into_iter().filter(|r| !r.is_empty()).collect()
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

/// Writes a search and runs it.
fn search(ui: &mut Ui, text: &str) {
    ui.click("search-logs");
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
    ui.click("search-logs");
    ui.input(ONLY_ERRORS);
    ui.settle();
    assert_eq!(ui.fake.count(LOG), 1, "nothing is asked while writing");
    ui.press("enter");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    let found = rows(&mut ui);
    assert!(!found.is_empty() && found.iter().all(|r| r == "Error"), "{found:?}");
    assert!(ui.shows(CHECKOUT) && ui.shows(DEADLINE));
    assert!(!ui.shows(FRONT), "only lines of the service with the errors");
    assert!(ui.find("read-older").is_none());
}

#[gpui_kit::test]
fn a_search_that_cant_be_read_keeps_the_lines_and_asks_nothing(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    let before = top(&mut ui);
    search(&mut ui, "severity>=");
    let mistake = says(&mut ui, "query-mistake");
    assert!(mistake.starts_with("The search can't be read"), "{mistake}");
    assert_eq!(top(&mut ui), before);
    assert_eq!(ui.fake.count(LOG), 1);
    assert!(!ui.shows("No lines"));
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
        assert!(ui.shows(part), "{part}");
    }
    assert_eq!(ui.fake.count(LOG), 2, "enter in the list asks nothing");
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
    assert_eq!(says(ui, "logs-again"), "Try again", "after {after}");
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

    ui.click_role(Role::Tab, "6 hours");
    ui.settle();
    holds(&mut ui, case, "a longer time");
    assert_eq!(top(&mut ui), before);
    ui.click_role(Role::Tab, "1 hour");
    ui.settle();

    ui.click("search-logs");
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
    ui.click_role(Role::Tab, "6 hours");
    ui.settle();
    alone(&mut ui, "a longer time");
    ui.click_role(Role::Tab, "1 hour");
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
    assert_eq!(says(&mut ui, "stop-reading"), "Stop");
    ui.click("stop-reading");
    let bar = says(&mut ui, "logs-missing");
    assert!(bar.starts_with("Reading was stopped. These lines are from "), "{bar}");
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
    assert_eq!(
        bar,
        format!("Lines before {back} could not be read. Google Cloud had a problem.")
    );
    assert_eq!(says(&mut ui, "logs-read"), "At least 1,000 lines");
    assert_eq!(top(&mut ui), before);
    assert!(
        !ui.shows("No lines") && ui.find("read-older").is_none(),
        "one button: Try again"
    );
    let (name, lines) = exported(&mut ui);
    assert!(name.contains("not complete"), "{name}");
    assert_eq!(entries(&lines), 1000);
    assert!(
        lines
            .last()
            .unwrap()
            .contains(&format!("Not complete: Lines before {back} could not be read."))
    );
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
    let value = ui.find("search-logs").and_then(|e| e.value().map(|v| v.to_string()));
    value.unwrap_or_default()
}

/// The whole name of a severity button. It ends with a count, which changes.
fn level(ui: &mut Ui, word: &str) -> String {
    let start = format!("{word}: ");
    let all = ui.labels_of(Role::Tab);
    let found = all.iter().find(|l| l.starts_with(&start));
    found.unwrap_or_else(|| panic!("no button {word} in {all:?}")).clone()
}

fn press_level(ui: &mut Ui, word: &str) {
    let name = level(ui, word);
    ui.click_label(&name);
}

/// The severity button that is pressed in.
fn chosen_level(ui: &mut Ui) -> String {
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::Tab);
        let on = all
            .iter()
            .filter(|t| t.selected() == Some(true) && t.label().is_some_and(|l| l.contains(" read")));
        on.filter_map(|t| t.label())
            .map(|l| l.split(':').next().unwrap().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    })
}

#[gpui_kit::test]
fn the_severity_buttons_write_the_search_and_count_the_lines_read(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(level(&mut ui, "All"), "All: 1,000 lines read");
    assert_eq!(chosen_level(&mut ui), "All");
    // The first thousand lines go back past the six minutes in which payments failed.
    assert_eq!(
        level(&mut ui, "Errors and worse"),
        format!("Errors and worse: {ERRORS} of 1,000 lines read")
    );
    assert_eq!(
        level(&mut ui, "Warnings and worse"),
        "Warnings and worse: 108 of 1,000 lines read"
    );

    press_level(&mut ui, "Errors and worse");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), ONLY_ERRORS, "the button writes what it means");
    assert_eq!(ui.fake.count(LOG), 2, "one question to Google");
    assert!(rows(&mut ui).iter().all(|r| r == "Error"));
    assert_eq!(chosen_level(&mut ui), "Errors and worse");
    let all_errors = format!("Errors and worse: {ERRORS} of {ERRORS} lines read");
    assert_eq!(level(&mut ui, "Errors and worse"), all_errors);
    assert_eq!(level(&mut ui, "All"), format!("All: {ERRORS} lines read"));

    // A level replaces the level before it, and never stands twice.
    press_level(&mut ui, "Warnings and worse");
    until_foot(&mut ui, "108 lines in the last hour");
    assert_eq!(written(&mut ui), "severity>=WARNING");
    let found = rows(&mut ui);
    assert!(found.iter().all(|r| r == "Error" || r == "Warning") && found.contains(&"Warning".to_string()));
    assert_eq!(
        level(&mut ui, "Errors and worse"),
        format!("Errors and worse: {ERRORS} of 108 lines read")
    );

    // What the user wrote stays, in any letter case, and the button shows a level that was typed.
    search(&mut ui, "deadlineexceeded severity>=INFO");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(chosen_level(&mut ui), "Info and worse");
    press_level(&mut ui, "All");
    until_foot(&mut ui, &format!("{ERRORS} lines in the last hour"));
    assert_eq!(written(&mut ui), "deadlineexceeded");
    assert_eq!(chosen_level(&mut ui), "All");
    assert!(ui.shows(DEADLINE));
}

const ONLY_CHECKOUT: &str = "resource.labels.service_name=\"checkout-api\"";
const NO_FRONT: &str = "-resource.labels.url_map_name=\"shop-front\"";
const ONLY_REPORTS: &str = "resource.labels.container_name=\"report-builder\"";

#[gpui_kit::test]
fn the_source_menu_counts_the_sources_and_keeps_one_alone_or_hides_it(cx: &mut TestAppContext) {
    let mut ui = logs(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "logs-source"), "Source");
    assert!(ui.find("source-checkout-api").is_none(), "the menu is closed");
    ui.click("logs-source");
    ui.settle();
    assert!(
        ui.has_keyboard("find-source"),
        "one can write at once: {:?}",
        ui.keyboard_on()
    );
    let told = |ui: &mut Ui, name: &str| says(ui, &format!("source-{name}"));
    let front = told(&mut ui, FRONT);
    let lines: usize = front.split(' ').nth(1).unwrap().parse().expect(&front);
    assert!(lines > 500 && front.ends_with(" lines read"), "{front}");
    assert!(told(&mut ui, CHECKOUT).starts_with("checkout-api: "));
    assert!(told(&mut ui, "report-builder").starts_with("report-builder: "));
    assert_eq!(says(&mut ui, "only-checkout-api"), "Only checkout-api");
    assert_eq!(says(&mut ui, "hide-checkout-api"), "Hide checkout-api");

    ui.click("only-checkout-api");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), ONLY_CHECKOUT, "the menu writes what it means");
    assert_eq!(ui.fake.count(LOG), 2);
    assert_eq!(says(&mut ui, "logs-source"), "Source: checkout-api");
    assert_eq!(
        told(&mut ui, FRONT),
        "shop-front: 0 lines read",
        "it stays in the menu, to get back to it"
    );
    assert_eq!(ui.find("only-checkout-api").unwrap().checked(), Some(true));

    ui.click("hide-shop-front");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), format!("{ONLY_CHECKOUT} {NO_FRONT}"));

    // Only one source can be the only one.
    ui.click("only-report-builder");
    until_foot(&mut ui, " lines in the last hour");
    assert_eq!(written(&mut ui), format!("{NO_FRONT} {ONLY_REPORTS}"));
    assert_eq!(says(&mut ui, "logs-source"), "Source: report-builder");
    let found = rows(&mut ui);
    assert!(!found.is_empty() && found.iter().all(|r| r == "Debug"), "{found:?}");

    // Pressed again, it is taken back.
    ui.click("only-report-builder");
    until_foot(&mut ui, " lines ");
    assert_eq!(written(&mut ui), NO_FRONT);
    assert_eq!(says(&mut ui, "logs-source"), "Source: 1 hidden");
    assert_eq!(ui.find("hide-shop-front").unwrap().checked(), Some(true));
    assert_eq!(ui.fake.count(LOG), 5, "each choice is one question to Google");

    // The menu has a search of its own, which asks Google nothing.
    ui.click("find-source");
    ui.input("CHECK");
    ui.settle();
    assert!(ui.find("source-checkout-api").is_some() && ui.find("source-shop-front").is_none());
    ui.input("xx");
    ui.settle();
    assert!(ui.find("source-checkout-api").is_none());
    assert_eq!(says(&mut ui, "no-source"), "No source has this in its name.");
    assert_eq!(written(&mut ui), NO_FRONT, "the search of the log is not written over");
    assert_eq!(ui.fake.count(LOG), 5);
}

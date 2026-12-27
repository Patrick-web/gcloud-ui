//! The IAM tool as a user meets it: a real window, real key presses, a fake cloud over HTTP.

mod support;

use cloud_core::settings::Settings;
use fakecloud::iam::{INTRUDER, UNREADABLE_FOLDER};
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, PROD, STAGING};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Role, TestAppContext};
use serde_json::json;
use support::{Ui, settings_for};

/// Below a folder that can't be read.
const PARTNER: &str = "harbour-booking-widget-integration-eu-w1";
const OWN: &str = "v3/projects/";
const ABOVE: &str = ":getAncestry";
const ORGANIZATION_ACCESS: &str = "v3/organizations/480011223344:getIamPolicy";

fn settings(project: &str, group: &str) -> Settings {
    let mut s = settings_for(project);
    s.last_tool = Some("iam".into());
    s.set_tool_state(project, "iam", json!({"group": group}));
    // Never into the real Downloads folder.
    let downloads = tempfile::tempdir().unwrap().keep();
    s.download_folder = Some(downloads.display().to_string());
    s
}

fn opening<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    Ui::start(settings(project, "all"), None, fake, cx)
}

fn count(ui: &mut Ui) -> String {
    let label = ui.find("access-count").and_then(|e| e.label().map(str::to_string));
    label.unwrap_or_default()
}

/// Waits until every level was asked, and the names of the roles as well.
fn loaded(ui: &mut Ui) {
    ui.until("the access", |w, _| {
        w.try_find("access-count").is_some()
            && w.try_find("refreshing").is_none()
            && w.try_find("above-reading").is_none()
    });
}

fn access<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = opening(project, fake, cx);
    loaded(&mut ui);
    ui
}

/// Writes into the search box, which has the keyboard at the start.
fn find(ui: &mut Ui, text: &str) {
    ui.click("search-access");
    ui.press("cmd-a");
    ui.input(text);
}

fn rows(ui: &mut Ui) -> Vec<String> {
    let rows = ui.labels_of(Role::Row);
    rows.into_iter().filter(|r| !r.is_empty()).collect()
}

fn says(ui: &mut Ui, id: &str) -> String {
    let label = ui.find(id).and_then(|e| e.label().map(str::to_string));
    label.unwrap_or_else(|| panic!("{id} is not on screen"))
}

#[gpui_kit::test]
fn everybody_with_access_is_listed_with_where_it_was_given(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
    for head in ["Account", "Kind", "Role", "Given on", "Condition"] {
        assert!(ui.shows(head), "{head}");
    }
    // Given twice, on the project and on the organisation.
    find(&mut ui, "mara");
    assert_eq!(rows(&mut ui), ["mara.lindqvist@northwind.example"; 2]);
    assert_eq!(count(&mut ui), "2 of 26 roles");
    for part in [
        "Owner",
        "This project",
        "Organization Administrator",
        "northwind.example",
    ] {
        assert!(ui.shows(part), "{part}");
    }
    // From the folder.
    find(&mut ui, "tomas");
    assert!(ui.shows("Logs Viewer") && ui.shows("Products"));
}

#[gpui_kit::test]
fn a_level_that_can_not_be_read_is_named_with_what_is_missing(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
    let mut ui = access(PROD, fake, cx);
    let bar = says(&mut ui, "above-missing");
    assert!(
        bar.contains("Roles from the organisation northwind.example could not be read"),
        "{bar}"
    );
    assert!(bar.contains("resourcemanager.organizations.getIamPolicy"), "{bar}");
    assert_eq!(count(&mut ui), "At least 22 roles, 21 accounts");
    // Nothing found is not the same as nothing there.
    find(&mut ui, "platform-admins");
    assert!(ui.shows("No role matches"));
    assert!(says(&mut ui, "explanation").contains("the organisation northwind.example could not be read"));
    ui.fake.clear_faults();
    ui.click_label("Try again");
    ui.until_gone("could not be read");
    loaded(&mut ui);
    assert_eq!(rows(&mut ui), ["platform-admins@northwind.example"]);
}

#[gpui_kit::test]
fn a_level_without_a_readable_name_shows_its_number(cx: &mut TestAppContext) {
    let mut ui = access(PARTNER, FakeCloud::start(), cx);
    let bar = says(&mut ui, "above-missing");
    assert!(bar.contains(&format!("the folder {UNREADABLE_FOLDER}")), "{bar}");
    assert!(count(&mut ui).starts_with("At least "));
}

#[gpui_kit::test]
fn a_role_on_a_level_without_a_name_is_given_on_its_number(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(
        "GET cloudresourcemanager.googleapis.com/v3/organizations/",
        FaultKind::Forbidden,
    ));
    let mut ui = access(PROD, fake, cx);
    find(&mut ui, "platform-admins");
    assert!(ui.shows("Organisation 480011223344"));
}

#[gpui_kit::test]
fn not_knowing_what_is_above_is_said(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ABOVE, FaultKind::Forbidden));
    let mut ui = access(PROD, fake, cx);
    let bar = says(&mut ui, "above-missing");
    assert!(
        bar.contains("What is above this project could not be found out"),
        "{bar}"
    );
    assert!(bar.contains("resourcemanager.projects.get"), "{bar}");
    assert_eq!(count(&mut ui), "At least 19 roles, 18 accounts");
}

#[gpui_kit::test]
fn a_project_with_nothing_above_it_is_whole(cx: &mut TestAppContext) {
    let mut ui = access(EMPTY, FakeCloud::start(), cx);
    assert_eq!(count(&mut ui), "1 role, 1 account");
    assert!(ui.find("above-missing").is_none());
}

#[gpui_kit::test]
fn the_roles_of_the_project_show_while_the_rest_is_loading(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ABOVE, FaultKind::Slow(1500)));
    let mut ui = opening(PROD, fake, cx);
    ui.until_text(INTRUDER);
    assert!(says(&mut ui, "above-reading").contains("More roles may follow"));
    assert_eq!(count(&mut ui), "At least 19 roles, 18 accounts");
    loaded(&mut ui);
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
}

#[gpui_kit::test]
fn a_project_that_can_not_be_read_is_an_error_and_not_an_empty_table(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(OWN, FaultKind::Forbidden));
    let mut ui = opening(PROD, fake, cx);
    ui.until_text("resourcemanager.projects.getIamPolicy");
    assert!(ui.find("access-error").is_some());
    assert!(ui.find("access-count").is_none() && rows(&mut ui).is_empty());
}

#[gpui_kit::test]
fn every_kind_of_account_has_its_word(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    for (who, word) in [
        ("jonas.petit", "Person"),
        ("product-engineers", "Group"),
        ("ci-deployer", "Service account"),
        ("gcp-sa-spanner", "Google's service account"),
        ("roles/browser", "Everybody in the domain"),
        ("build-pool", "Workload identity"),
        ("on the internet", "Public"),
        ("oskar.brandt", "Deleted account"),
    ] {
        find(&mut ui, who);
        assert_eq!(rows(&mut ui).len(), 1, "{who}");
        assert!(ui.labels_of(Role::Cell).iter().any(|c| c == word), "{who}");
    }
}

#[gpui_kit::test]
fn an_unknown_kind_of_account_is_shown_as_it_is_written(cx: &mut TestAppContext) {
    let mut ui = access(STAGING, FakeCloud::start(), cx);
    find(&mut ui, "futureKind");
    assert_eq!(rows(&mut ui), ["futureKind:robots/7"]);
}

#[gpui_kit::test]
fn conditions_are_said_and_access_that_ended_stays(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "lena.roth");
    assert!(ui.labels_of(Role::Cell).iter().any(|c| c.starts_with("Ended ")));
    find(&mut ui, "harbour-partners.example");
    assert!(ui.labels_of(Role::Cell).iter().any(|c| c.starts_with("Until ")));
    find(&mut ui, "objectAdmin");
    assert!(ui.shows("Only the exports bucket"));
}

#[gpui_kit::test]
fn a_role_has_its_title_and_its_exact_name(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "jonas");
    assert!(ui.shows("Service Account User, roles/iam.serviceAccountUser"));
    ui.press("down");
    ui.press("cmd-shift-c");
    let copied = ui.cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("jonas.petit@northwind.example"));
}

#[gpui_kit::test]
fn a_level_finds_the_roles_given_on_it(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "produc");
    let found = rows(&mut ui);
    for who in ["tomas.okafor@northwind.example", "ines.varga@northwind.example"] {
        assert!(found.iter().any(|r| r == who), "{who} in {found:?}");
    }
    assert!(!found.iter().any(|r| r == INTRUDER));
}

#[gpui_kit::test]
fn a_refresh_brings_new_rows_and_keeps_the_search_and_the_selection(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "tomas");
    ui.press("down");
    let asked = ui.fake.count(OWN);
    ui.press("cmd-r");
    loaded(&mut ui);
    assert!(ui.fake.count(OWN) > asked);
    assert_eq!(rows(&mut ui), ["tomas.okafor@northwind.example"]);
    let kept = ui.with(|w, _| w.find_all_by_role(Role::Row).iter().any(|r| r.selected() == Some(true)));
    assert!(kept);
}

#[gpui_kit::test]
fn accounts_and_roles_can_be_gathered(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.click_label("By account");
    // The role that was not searched for is there as well.
    find(&mut ui, "organizationAdmin");
    assert_eq!(rows(&mut ui), ["mara.lindqvist@northwind.example"]);
    assert_eq!(count(&mut ui), "1 of 24 accounts");
    assert!(ui.shows("Owner, Organization Administrator"));
    assert!(ui.shows("This project, northwind.example"));
    find(&mut ui, "lena");
    assert!(ui.shows("Viewer (ended)"));
    ui.click_label("By role");
    find(&mut ui, "roles/owner");
    assert_eq!(rows(&mut ui), ["Owner"]);
    assert!(ui.shows(&format!(
        "mara.lindqvist@northwind.example, {INTRUDER}, platform-admins@northwind.example"
    )));
    // The choice stays.
    let kept = ui.settings().tool_state(PROD, "iam").cloned();
    assert_eq!(kept.unwrap()["group"], "role");
}

#[gpui_kit::test]
fn what_is_left_out_stands_below_the_table(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let line = says(&mut ui, "left-out");
    for part in ["members of groups", "deny rules", "single things"] {
        assert!(line.contains(part), "{line}");
    }
}

#[gpui_kit::test]
fn a_refresh_keeps_what_is_on_screen_also_when_it_fails(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "mara");
    ui.press("down");
    let chosen = |ui: &mut Ui| {
        ui.with(|w, _| {
            let rows = w.find_all_by_role(Role::Row);
            rows.iter().position(|r| r.selected() == Some(true))
        })
    };
    let before = chosen(&mut ui);
    assert!(before.is_some());
    ui.fake.fault(Fault::new(OWN, FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the old rows with their age", |w, _| {
        w.try_find("access-stale").is_some()
    });
    assert!(says(&mut ui, "access-stale").contains("Showing what was loaded"));
    assert_eq!(rows(&mut ui), ["mara.lindqvist@northwind.example"; 2]);
    assert_eq!(chosen(&mut ui), before);
}

#[gpui_kit::test]
fn a_failed_refresh_of_the_levels_above_says_how_old_they_are(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(ABOVE, FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the old rows with their age", |w, _| {
        w.try_find("above-stale").is_some()
    });
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
}

#[gpui_kit::test]
fn loading_can_be_stopped_and_says_so(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(OWN, FaultKind::Slow(60_000)));
    let mut ui = opening(PROD, fake, cx);
    ui.until_asked(OWN);
    ui.press("escape");
    ui.until_text("Loading was cancelled");
    ui.fake.clear_faults();
    ui.click_label("Load again");
    ui.until_text(INTRUDER);
}

#[gpui_kit::test]
fn stopping_only_the_levels_above_is_not_taken_for_everything(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ABOVE, FaultKind::Slow(60_000)));
    let mut ui = opening(PROD, fake, cx);
    ui.until_text(INTRUDER);
    ui.press("escape");
    ui.until("what was not read", |w, _| w.try_find("above-missing").is_some());
    assert!(says(&mut ui, "above-missing").contains("were not read"));
    assert!(count(&mut ui).starts_with("At least 19 roles"));
}

#[gpui_kit::test]
fn the_table_sorts_by_every_column(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "northwind.example");
    for head in ["Account", "Kind", "Role", "Given on", "Condition"] {
        let before = rows(&mut ui);
        ui.click_role(Role::ColumnHeader, head);
        let up = rows(&mut ui);
        ui.click_role(Role::ColumnHeader, head);
        let down = rows(&mut ui);
        assert!(up != before || down != before, "{head}");
        ui.click_role(Role::ColumnHeader, head);
    }
}

#[gpui_kit::test]
fn every_column_is_in_sight(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    // Also when the window becomes smaller while the rows stay the same.
    for width in [1440., 1000.] {
        let size = gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.));
        ui.cx.simulate_window_resize(ui.window, size);
        let (end, window) = ui.with(|w, _| {
            let all = w.find_all_by_role(Role::ColumnHeader);
            let end = all.iter().map(|e| e.bounds().right()).max();
            (end.unwrap(), w.viewport_size().width)
        });
        assert!(end <= window, "{end:?} of {window:?}");
    }
}

#[gpui_kit::test]
fn other_columns_do_not_leave_their_widths_behind(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let widths = |ui: &mut Ui| {
        ui.with(|w, _| {
            let all = w.find_all_by_role(Role::ColumnHeader);
            all.iter().map(|e| e.bounds().size.width).collect::<Vec<_>>()
        })
    };
    let before = widths(&mut ui);
    ui.click_label("By role");
    assert_ne!(widths(&mut ui), before);
    ui.click_label("All");
    assert_eq!(widths(&mut ui), before);
}

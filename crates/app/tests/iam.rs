//! The IAM tool as a user meets it: a real window, real key presses, a fake cloud over HTTP.

use crate::support;

use cloud_core::settings::Settings;
use fakecloud::iam::{FOLDER, INTRUDER, UNREADABLE_FOLDER};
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

pub(crate) fn access<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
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
        bar.contains("Roles inherited from the organisation northwind.example are not shown"),
        "{bar}"
    );
    assert!(bar.contains("resourcemanager.organizations.getIamPolicy"), "{bar}");
    assert_eq!(count(&mut ui), "At least 22 roles, 21 accounts");
    // Nothing found is not the same as nothing there.
    find(&mut ui, "platform-admins");
    assert!(ui.shows("No match in what was read"));
    assert!(says(&mut ui, "explanation").contains("inherited from the organisation northwind.example are not shown"));
    ui.fake.clear_faults();
    ui.click_label("Try again");
    ui.until_gone("are not shown");
    loaded(&mut ui);
    assert_eq!(rows(&mut ui), ["platform-admins@northwind.example"]);
}

#[gpui_kit::test]
fn many_places_that_can_not_be_read_are_one_line_with_the_rest_in_details(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
    fake.fault(Fault::new(
        &format!("v3/folders/{FOLDER}:getIamPolicy"),
        FaultKind::Forbidden,
    ));
    let mut ui = access(PROD, fake, cx);
    let bar = says(&mut ui, "above-missing");
    assert_eq!(bar, "Roles inherited from 1 folder and 1 organisation are not shown.");
    assert_eq!(says(&mut ui, "access-unknown"), "Inherited roles unknown");

    ui.click_label("Details");
    ui.until_text("What could not be read");
    let folder = says(&mut ui, "unread-0");
    let organization = says(&mut ui, "unread-1");
    assert!(
        folder.contains("Folder Products") && folder.contains(&format!("folders/{FOLDER}")),
        "{folder}"
    );
    assert!(
        organization.contains("Organisation northwind.example"),
        "{organization}"
    );
    assert_eq!(says(&mut ui, "permission-0"), "resourcemanager.folders.getIamPolicy");
    assert_eq!(
        says(&mut ui, "permission-1"),
        "resourcemanager.organizations.getIamPolicy"
    );
    assert_eq!(says(&mut ui, "unread-role"), "roles/iam.securityReviewer");
    ui.click_label("Copy request for an admin");
    let message = clipboard(&mut ui);
    for part in [
        "on the organisation northwind.example?",
        "Account: ",
        "- The folder Products (folders/",
        "- resourcemanager.folders.getIamPolicy",
    ] {
        assert!(message.contains(part), "{part} in {message}");
    }
    ui.press("escape");
    ui.until_gone("What could not be read");
}

#[gpui_kit::test]
fn a_project_that_can_not_be_read_says_what_you_need_and_offers_the_request(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(
        "v3/projects/northwind-prod-4481:getIamPolicy",
        FaultKind::Forbidden,
    ));
    let mut ui = opening(PROD, fake, cx);
    ui.until_text("You can't see who has access");
    ui.click_label("Copy request for an admin");
    let message = clipboard(&mut ui);
    assert!(message.contains("resourcemanager.projects.getIamPolicy"), "{message}");
    assert!(message.contains("on the project northwind-prod-4481?"), "{message}");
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
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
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
    let bar = says(&mut ui, "access-stale");
    assert!(
        bar.contains("The roles of this project could not be read again and are from"),
        "{bar}"
    );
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
    let bar = says(&mut ui, "above-stale");
    assert!(
        bar.contains("The roles from above this project could not be read again and are from"),
        "{bar}"
    );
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

fn widths(ui: &mut Ui) -> Vec<f32> {
    ui.with(|w, _| {
        let all = w.find_all_by_role(Role::ColumnHeader);
        all.iter().map(|e| e.bounds().size.width.as_f32()).collect()
    })
}

#[gpui_kit::test]
fn a_column_can_be_made_wider_and_stays_so(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let before = widths(&mut ui);
    ui.with(|w, cx| {
        // Just inside the column, where the line to its right is taken.
        let edge = w.find_all_by_role(Role::ColumnHeader)[1].bounds();
        let from = gpui_kit::point(edge.right() - gpui_kit::px(1.), edge.center().y);
        w.drag(from, from + gpui_kit::point(gpui_kit::px(60.), gpui_kit::px(0.)), cx);
    });
    ui.settle();
    let after = widths(&mut ui);
    assert!((after[1] - before[1] - 60.).abs() < 8., "{before:?} {after:?}");
    find(&mut ui, "northwind.example");
    assert_eq!(widths(&mut ui), after, "other rows keep the width");
}

#[gpui_kit::test]
fn other_columns_do_not_leave_their_widths_behind(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let first = widths(&mut ui);
    let mut around = || {
        ["By role", "By account", "All"].map(|group| {
            ui.click_label(group);
            widths(&mut ui)
        })
    };
    // Widths that stay behind add up, so each group has to look the same the second time.
    let before = around();
    assert_ne!(before[0], before[2]);
    assert_eq!(before[2], first);
    assert_eq!(around(), before);
}

#[gpui_kit::test]
fn the_long_name_of_a_role_leaves_no_width_behind(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    // The rows are there first, with "iam.serviceAccountTokenCreator" in the place of its title.
    fake.fault(Fault::new("/roles", FaultKind::Slow(1500)));
    let mut ui = opening(PROD, fake, cx);
    // Wide enough that no column has to give way.
    let size = gpui_kit::size(gpui_kit::px(3000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, size);
    ui.until("the rows", |w, _| w.find_all_by_role(Role::Row).len() > 5);
    let long = widths(&mut ui)[2];
    loaded(&mut ui);
    let title = widths(&mut ui)[2];
    assert!(title < long, "{title} and {long}");
}

// What is worth a look

/// The company, its own domain set. The login of the tests has another one.
fn company(own: &[&str]) -> Settings {
    let mut s = settings(PROD, "all");
    s.domains = Some(own.iter().map(|d| d.to_string()).collect());
    s
}

fn looking<'a>(own: &[&str], fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = Ui::start(company(own), None, fake, cx);
    loaded(&mut ui);
    ui.until("the projects", |w, _| {
        w.try_find("look-outside")
            .is_some_and(|e| !e.label().unwrap_or_default().contains("at least"))
    });
    ui
}

/// Only what this filter finds, or everything again.
fn look(ui: &mut Ui, id: &str) -> Vec<String> {
    ui.click(&format!("look-{id}"));
    rows(ui)
}

fn looks(ui: &mut Ui) -> Vec<String> {
    ["public", "basic", "outside", "acting", "deleted"]
        .map(|id| says(ui, &format!("look-{id}")))
        .to_vec()
}

#[gpui_kit::test]
fn every_filter_says_how_much_it_finds(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    assert_eq!(
        looks(&mut ui),
        [
            "Public: 1",
            "Service accounts with Owner or Editor: 2",
            "Outside your domains: 3",
            "Can act as service accounts: 9",
            "Deleted accounts: 1",
        ]
    );
}

#[gpui_kit::test]
fn a_filter_shows_what_it_counted_and_gives_everything_back(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    assert_eq!(look(&mut ui, "public"), ["Everybody on the internet"]);
    assert_eq!(count(&mut ui), "1 of 26 roles");
    // One at a time.
    let basic = look(&mut ui, "basic");
    assert_eq!(basic.len(), 2, "{basic:?}");
    assert!(basic.iter().any(|r| r.starts_with("ci-deployer@")), "{basic:?}");
    let outside = look(&mut ui, "outside");
    assert_eq!(
        outside,
        [
            INTRUDER,
            "dev@harbour-partners.example",
            "contractors@harbour-partners.example"
        ]
    );
    let acting = look(&mut ui, "acting");
    assert_eq!(acting.len(), 9, "{acting:?}");
    // Through a role that the company made itself.
    assert!(
        acting.iter().any(|r| r == "contractors@harbour-partners.example"),
        "{acting:?}"
    );
    assert_eq!(look(&mut ui, "deleted"), ["oskar.brandt@northwind.example"]);
    look(&mut ui, "deleted");
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
}

#[gpui_kit::test]
fn a_filter_and_a_search_narrow_down_together(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    look(&mut ui, "outside");
    find(&mut ui, "owner");
    assert_eq!(rows(&mut ui), [INTRUDER]);
    // First the search, then the filter.
    ui.press("escape");
    assert_eq!(count(&mut ui), "3 of 26 roles");
    ui.press("escape");
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
    look(&mut ui, "deleted");
    ui.click_role(Role::Tab, "By account");
    assert_eq!(rows(&mut ui), ["oskar.brandt@northwind.example"]);
    assert_eq!(count(&mut ui), "1 of 24 accounts");
}

#[gpui_kit::test]
fn a_filter_that_finds_nothing_stays_with_a_zero(cx: &mut TestAppContext) {
    let mut s = settings(EMPTY, "all");
    s.domains = Some(vec!["northwind.example".into()]);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    loaded(&mut ui);
    ui.until("the roles", |w, _| {
        w.try_find("look-acting")
            .is_some_and(|e| e.label() == Some("Can act as service accounts: 1"))
    });
    assert_eq!(says(&mut ui, "look-public"), "Public: 0");
    assert!(look(&mut ui, "public").is_empty());
    assert!(ui.shows("No role matches"));
    let text = says(&mut ui, "explanation");
    assert!(!text.contains("could not"), "everything was read: {text}");
}

#[gpui_kit::test]
fn a_filter_never_counts_what_was_not_read_as_nothing(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
    let mut ui = Ui::start(company(&["northwind.example"]), None, fake, cx);
    loaded(&mut ui);
    ui.until("the count", |w, _| {
        w.try_find("look-public")
            .is_some_and(|e| e.label() == Some("Public: at least 1"))
    });
    assert_eq!(says(&mut ui, "look-deleted"), "Deleted accounts: at least 1");
    look(&mut ui, "public");
    find(&mut ui, "nobody-here");
    assert!(ui.shows("No match in what was read"));
    let text = says(&mut ui, "explanation");
    assert!(
        text.contains("inherited from the organisation northwind.example are not shown"),
        "{text}"
    );
}

#[gpui_kit::test]
fn a_custom_role_that_can_not_be_read_is_named_and_never_harmless(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("roles/deployHelper", FaultKind::Forbidden));
    fake.fault(Fault::new(&format!("v1/projects/{PROD}/roles"), FaultKind::Forbidden));
    let mut ui = Ui::start(company(&["northwind.example"]), None, fake, cx);
    loaded(&mut ui);
    assert_eq!(says(&mut ui, "look-acting"), "Can act as service accounts: at least 8");
    look(&mut ui, "acting");
    let unsure = says(&mut ui, "look-unsure");
    assert!(unsure.contains("1 more role could not be judged"), "{unsure}");
    assert!(
        unsure.contains(&format!("projects/{PROD}/roles/deployHelper")),
        "{unsure}"
    );
    // Only where it matters.
    look(&mut ui, "public");
    assert!(ui.find("look-unsure").is_none());
}

#[gpui_kit::test]
fn without_the_list_of_projects_their_accounts_are_not_called_own(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(
        "GET cloudresourcemanager.googleapis.com/v3/projects:search",
        FaultKind::Unavailable,
    ));
    let mut ui = Ui::start(company(&["northwind.example"]), None, fake, cx);
    loaded(&mut ui);
    assert_eq!(says(&mut ui, "look-outside"), "Outside your domains: at least 3");
    look(&mut ui, "outside");
    let unsure = says(&mut ui, "look-unsure");
    assert!(unsure.contains("the list of your projects"), "{unsure}");
}

#[gpui_kit::test]
fn a_project_of_somebody_else_is_not_an_own_one_because_it_can_be_opened(cx: &mut TestAppContext) {
    let mut s = settings(STAGING, "all");
    s.domains = Some(vec!["northwind.example".into()]);
    let mut ui = Ui::start(s, None, FakeCloud::start(), cx);
    loaded(&mut ui);
    let importer = format!("importer@{EMPTY}.iam.gserviceaccount.com");
    find(&mut ui, "importer");
    assert_eq!(rows(&mut ui), [importer]);
    find(&mut ui, "");
    // The account of the project beside it, in the same folder, is an own one.
    assert_eq!(says(&mut ui, "look-outside"), "Outside your domains: at least 0");
    look(&mut ui, "outside");
    ui.until("the list of projects", |w, _| {
        w.try_find("look-unsure")
            .is_some_and(|e| !e.label().unwrap_or_default().contains("list of your projects"))
    });
    let unsure = says(&mut ui, "look-unsure");
    assert!(unsure.contains("2 roles could not be judged"), "{unsure}");
    assert!(
        unsure.contains(&format!(
            "You can open the project {EMPTY}, but it is not known to belong to your company"
        )),
        "{unsure}"
    );
}

#[gpui_kit::test]
fn what_should_be_seen_first_stands_out_in_the_row(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    let cells = |ui: &mut Ui| ui.labels_of(Role::Cell);
    look(&mut ui, "public");
    let public = cells(&mut ui);
    assert!(public.iter().any(|c| c == "Public"), "{public:?}");
    look(&mut ui, "public");
    find(&mut ui, INTRUDER);
    let strange = cells(&mut ui);
    assert!(
        strange.iter().any(|c| c == "Person, outside your domains"),
        "{strange:?}"
    );
    find(&mut ui, "mara");
    let own = cells(&mut ui);
    assert!(own.iter().any(|c| c == "Person"), "{own:?}");
    assert!(!own.iter().any(|c| c.contains("outside")), "{own:?}");
}

#[gpui_kit::test]
fn the_own_domain_is_the_one_of_the_login_until_it_is_set(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let outside = |ui: &mut Ui| {
        ui.until("the projects", |w, _| {
            w.try_find("look-outside")
                .is_some_and(|e| !e.label().unwrap_or_default().contains("at least"))
        });
        says(ui, "look-outside")
    };
    // Signed in as ada@example.com, so all 16 people, groups and domains are strangers.
    assert_eq!(outside(&mut ui), "Outside your domains: 16");
    ui.press("cmd-,");
    assert!(ui.shows("example.com"));
    ui.click("new-domain");
    ui.input("@Northwind.example");
    ui.press("enter");
    ui.click("remove-domain-example.com");
    assert_eq!(ui.settings().domains, Some(vec!["northwind.example".to_string()]));
    ui.press("escape");
    assert_eq!(outside(&mut ui), "Outside your domains: 3");
}

#[gpui_kit::test]
fn a_domain_that_everybody_can_use_is_not_taken_as_the_own_one(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.press("cmd-,");
    for (text, why) in [
        ("gmail.com", "Anybody can have an address at gmail.com"),
        ("northwind", "Write a domain such as example.com"),
    ] {
        ui.click("new-domain");
        ui.press("cmd-a");
        ui.input(text);
        ui.click("add-domain");
        let wrong = says(&mut ui, "domain-wrong");
        assert!(wrong.contains(why), "{wrong}");
    }
    assert_eq!(ui.settings().domains, None, "nothing was changed");
}

/// Everything that the panel says, line by line.
fn panel(ui: &mut Ui) -> Vec<String> {
    let mut lines = vec![];
    while let Some(line) = ui.find(&format!("fact-{}", lines.len())) {
        lines.push(line.label().unwrap_or_default().to_string());
    }
    lines
}

/// Finds the first row with this text and opens it.
fn opened(ui: &mut Ui, text: &str) -> Vec<String> {
    find(ui, text);
    ui.press("down");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    panel(ui)
}

fn has(lines: &[String], start: &str) -> bool {
    lines.iter().any(|l| l.starts_with(start))
}

#[gpui_kit::test]
fn the_panel_has_every_role_of_the_account_and_where_each_was_given(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    // Found by one of the two roles: the panel has both.
    let lines = opened(&mut ui, "mara this project");
    assert_eq!(says(&mut ui, "panel-title"), "mara.lindqvist@northwind.example");
    let given: Vec<_> = lines
        .iter()
        .filter(|l| l.starts_with("Role: ") || l.starts_with("Given on: "))
        .map(String::as_str)
        .collect();
    assert_eq!(
        given,
        [
            "Role: roles/owner",
            "Given on: This project",
            "Role: roles/resourcemanager.organizationAdmin",
            "Given on: northwind.example",
        ]
    );
    assert!(has(&lines, "Address: mara.lindqvist@northwind.example"));
    assert!(has(&lines, "What it is for: "), "{lines:?}");
}

#[gpui_kit::test]
fn the_panel_says_what_to_check(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    let lines = opened(&mut ui, INTRUDER);
    assert!(has(&lines, "Outside your domains: mailbox.example"), "{lines:?}");
    let lines = opened(&mut ui, "allUsers");
    assert!(
        has(&lines, "Public: Everybody on the internet has these roles"),
        "{lines:?}"
    );
    let lines = opened(&mut ui, "ci-deployer");
    assert!(
        has(
            &lines,
            "Service accounts with Owner or Editor: A service account with Editor"
        ),
        "{lines:?}"
    );
    assert!(has(&lines, "Can act as service accounts: Through Editor"), "{lines:?}");
    let lines = opened(&mut ui, "oskar.brandt");
    assert!(has(&lines, "Deleted accounts: The account was deleted"), "{lines:?}");
    // Nothing to check has no words about it, least of all that it is fine.
    let lines = opened(&mut ui, "tomas");
    assert!(ui.find("facts-1").unwrap().label().unwrap() != "To check");
    assert!(!lines.iter().any(|l| l.contains("Not known")), "{lines:?}");
}

#[gpui_kit::test]
fn the_panel_names_what_could_not_be_read(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
    fake.fault(Fault::new("roles/deployHelper", FaultKind::Forbidden));
    fake.fault(Fault::new("projects/northwind-prod-4481/roles", FaultKind::Forbidden));
    let mut ui = access(PROD, fake, cx);
    let lines = opened(&mut ui, "contractors");
    let missing = lines.iter().find(|l| l.starts_with("Other roles: Not known"));
    assert!(
        missing
            .unwrap()
            .contains("inherited from the organisation northwind.example are not shown"),
        "{lines:?}"
    );
    assert!(has(&lines, "What it is for: Could not be read"), "{lines:?}");
    let acting = lines
        .iter()
        .find(|l| l.starts_with("Can act as service accounts: Not known"))
        .unwrap();
    // "1 more" would say that another one was found.
    assert!(acting.contains("1 role could not be judged"), "{acting}");
}

#[gpui_kit::test]
fn a_condition_is_in_full_in_the_panel(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let lines = opened(&mut ui, "dev@harbour");
    assert!(has(&lines, "Condition: Until "), "{lines:?}");
    assert!(has(&lines, "Its title: Partner access until the audit is done"));
    assert!(has(&lines, "Its description: Agreed with the security team"));
    assert!(has(&lines, "As it is written: request.time < timestamp(\""));
    let lines = opened(&mut ui, "lena.roth");
    assert!(has(&lines, "Condition: Ended "), "{lines:?}");
    let lines = opened(&mut ui, "objectAdmin");
    assert!(has(&lines, "Condition: Only under a condition"), "{lines:?}");
    assert!(has(&lines, "As it is written: resource.name.startsWith(\"projects/_/"));
}

#[gpui_kit::test]
fn a_group_says_that_its_members_are_not_listed(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let lines = opened(&mut ui, "platform-admins");
    assert!(
        has(
            &lines,
            "Members: Not listed here. Everybody in this group has these roles."
        ),
        "{lines:?}"
    );
    assert!(!has(&opened(&mut ui, "mara"), "Members"));
}

#[gpui_kit::test]
fn the_panel_follows_the_rows_and_escape_closes_it(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.press("down");
    assert!(ui.find("iam-panel").is_none(), "the arrows alone don't open it");
    ui.press("enter");
    let title = |ui: &mut Ui| says(ui, "panel-title");
    let first = title(&mut ui);
    ui.press("down");
    let second = title(&mut ui);
    assert_ne!(first, second);
    ui.press("up");
    assert_eq!(title(&mut ui), first);
    // Also from inside the panel, where the arrows go through its lines.
    ui.click("fact-0");
    ui.press("alt-down");
    assert_eq!(title(&mut ui), second);
    ui.click("row-before");
    assert_eq!(title(&mut ui), first);
    ui.press("escape");
    assert!(ui.find("iam-panel").is_none());
    // The list has the keyboard again.
    ui.press("space");
    assert_eq!(title(&mut ui), first);
    ui.press("space");
    assert!(ui.find("iam-panel").is_none());
}

#[gpui_kit::test]
fn a_selected_row_says_how_its_details_open(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    assert!(ui.find("open-hint").is_none(), "nothing is selected");
    find(&mut ui, "quiet");
    ui.press("down");
    assert_eq!(says(&mut ui, "open-hint"), "Enter or a double click shows the details");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    assert!(ui.find("open-hint").is_none(), "they are open");
    ui.press("escape");
    assert!(ui.find("open-hint").is_some());
    // The same on the other pages.
    ui.click_role(Role::Tab, "Changes");
    searched(&mut ui);
    ui.press("down");
    assert!(ui.find("open-hint").is_some());
}

#[gpui_kit::test]
fn escape_closes_the_panel_before_it_clears_the_search_and_the_filter(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    look(&mut ui, "outside");
    opened(&mut ui, "quiet");
    assert_eq!(count(&mut ui), "1 of 26 roles");
    ui.press("escape");
    assert!(ui.find("iam-panel").is_none());
    assert_eq!(count(&mut ui), "1 of 26 roles", "the search stays");
    ui.press("escape");
    assert_eq!(count(&mut ui), "3 of 26 roles");
    ui.press("escape");
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
}

#[gpui_kit::test]
fn a_role_opens_with_everybody_who_has_it(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    ui.click_label("By role");
    let lines = opened(&mut ui, "roles/owner");
    assert_eq!(says(&mut ui, "panel-title"), "Owner");
    assert!(
        has(&lines, &format!("Person: {INTRUDER}, user:{INTRUDER}. This project")),
        "{lines:?}"
    );
    assert!(has(&lines, "Group: platform-admins@northwind.example"), "{lines:?}");
}

#[gpui_kit::test]
fn a_small_window_shows_the_panel_alone_and_a_refresh_keeps_it(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    opened(&mut ui, "tomas");
    let before = panel(&mut ui);
    ui.press("cmd-r");
    loaded(&mut ui);
    assert_eq!(panel(&mut ui), before);
    for width in [1000., 700.] {
        let size = gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.));
        ui.cx.simulate_window_resize(ui.window, size);
        assert!(ui.find("iam-panel").is_some() && ui.find("search-access").is_some());
        assert!(rows(&mut ui).is_empty(), "the list is covered at {width}");
    }
    ui.click("close-panel");
    assert_eq!(rows(&mut ui).len(), 1);
}

// Copying and the file

fn clipboard(ui: &mut Ui) -> String {
    ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

/// Right-clicks a cell and chooses from its menu.
fn from_menu(ui: &mut Ui, cell: &str, command: &str) {
    ui.until("no menu", |w, _| w.find_all_by_role(Role::MenuItem).is_empty());
    let at = ui.with(|w, _| {
        let cells = w.find_all_by_role(Role::Cell);
        let cell = cells.iter().find(|c| c.label() == Some(cell));
        cell.unwrap_or_else(|| panic!("no cell in {:?}", cells.iter().map(|c| c.label()).collect::<Vec<_>>()))
            .bounds()
            .center()
    });
    ui.with(|w, cx| {
        use gpui_kit::test::TestEventExt as _;
        w.pointer_down(at, gpui_kit::MouseButton::Right, cx);
        w.pointer_up(at, gpui_kit::MouseButton::Right, cx);
    });
    ui.click_role(Role::MenuItem, command);
}

#[gpui_kit::test]
fn a_row_an_address_and_a_role_name_are_copied(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    find(&mut ui, "jonas.petit");
    from_menu(&mut ui, "Person", "Copy the row");
    let row = clipboard(&mut ui);
    let mut lines = row.lines();
    let (names, cells) = (lines.next().unwrap(), lines.next().unwrap_or_default());
    assert!(names.split(',').count() > 2 && !names.contains('@'), "{row}");
    assert!(cells.contains("jonas.petit@northwind.example"), "{row}");
    from_menu(&mut ui, "Person", "Copy the address of the account");
    assert_eq!(clipboard(&mut ui), "jonas.petit@northwind.example");
    from_menu(&mut ui, "Person", "Copy the name of the role");
    let role = clipboard(&mut ui);
    assert!(role.starts_with("roles/") && row.contains(&role), "{role}: {row}");
}

#[gpui_kit::test]
fn the_bar_copies_what_the_selected_row_is_about(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "jonas.petit");
    ui.press("down");
    ui.click("copy");
    assert_eq!(clipboard(&mut ui), "jonas.petit@northwind.example");
    ui.click_label("By role");
    find(&mut ui, "roles/browser");
    ui.press("down");
    ui.click("copy");
    assert_eq!(clipboard(&mut ui), "roles/browser");
}

/// Exports, and gives the name of the only file with its lines.
fn exported(ui: &mut Ui) -> (String, Vec<String>) {
    ui.press("cmd-shift-s");
    ui.until_text("Exported");
    let folder = ui.settings().download_folder.clone().unwrap();
    let files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    let text = std::fs::read_to_string(&files[0]).unwrap();
    let name = files[0].file_name().unwrap().to_string_lossy().to_string();
    (name, text.lines().map(str::to_string).collect())
}

#[gpui_kit::test]
fn a_new_export_takes_the_place_of_the_message_of_the_last_one(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let told = |ui: &mut Ui| -> Vec<String> { ui.labels().into_iter().filter(|l| l.contains("Exported ")).collect() };
    ui.press("cmd-shift-s");
    ui.until_text("Exported 26 roles");
    let one = told(&mut ui).len();
    ui.click_role(Role::Tab, "Changes");
    searched(&mut ui);
    ui.press("cmd-shift-s");
    ui.until_text("Exported 9 changes");
    assert!(!ui.shows("Exported 26 roles"), "{:?}", told(&mut ui));
    assert_eq!(told(&mut ui).len(), one);
}

#[gpui_kit::test]
fn the_file_has_what_is_on_screen_in_the_same_order(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "northwind.example");
    ui.click_role(Role::ColumnHeader, "Role");
    let shown = rows(&mut ui);
    let (name, lines) = exported(&mut ui);
    assert_eq!(name, format!("Access to {PROD}.csv"));
    assert!(
        lines[0].starts_with("Account,Kind,Role,Exact name of the role,Given on"),
        "{}",
        lines[0]
    );
    // The table draws only the rows in sight.
    assert!(shown.len() > 5 && lines.len() > shown.len());
    for (row, line) in shown.iter().zip(&lines[1..]) {
        let who = row.split_whitespace().next().unwrap();
        assert!(line.contains(who), "{row}: {line}");
    }
    assert!(!lines.last().unwrap().contains("Not complete"));
}

#[gpui_kit::test]
fn a_gathered_row_is_exported_with_each_of_its_roles(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "mara.lindqvist");
    let given = rows(&mut ui).len();
    ui.click_label("By account");
    assert_eq!(rows(&mut ui).len(), 1);
    let (_, lines) = exported(&mut ui);
    assert!(given > 1);
    assert_eq!(lines.len(), given + 1, "{lines:?}");
}

#[gpui_kit::test]
fn a_file_that_misses_a_level_says_so_in_its_name_and_its_last_line(cx: &mut TestAppContext) {
    let mut ui = access(PARTNER, FakeCloud::start(), cx);
    let (name, lines) = exported(&mut ui);
    assert_eq!(name, format!("Access to {PARTNER}, not complete.csv"));
    let last = lines.last().unwrap();
    assert!(
        last.contains("Not complete") && last.contains(UNREADABLE_FOLDER),
        "{last}"
    );
    ui.until_text("The list is not complete");
}

#[gpui_kit::test]
fn a_file_made_while_the_rest_is_still_loading_is_not_complete(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ABOVE, FaultKind::Slow(5000)));
    let mut ui = opening(PROD, fake, cx);
    ui.until("the project's roles", |w, _| w.try_find("access-count").is_some());
    let (name, lines) = exported(&mut ui);
    assert!(name.ends_with("not complete.csv"), "{name}");
    assert!(lines.last().unwrap().contains("still being read"));
}

#[gpui_kit::test]
fn a_filter_that_could_not_judge_everything_makes_the_file_not_complete(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("roles/deployHelper", FaultKind::Forbidden));
    fake.fault(Fault::new(&format!("v1/projects/{PROD}/roles"), FaultKind::Forbidden));
    let mut ui = looking(&["northwind.example"], fake, cx);
    ui.click("look-acting");
    let (name, lines) = exported(&mut ui);
    assert!(name.ends_with("not complete.csv"), "{name}");
    let last = lines.last().unwrap();
    assert!(
        last.contains("could not be judged") && last.contains("deployHelper"),
        "{last}"
    );
}

#[gpui_kit::test]
fn a_file_that_can_not_be_written_is_said(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let folder = ui.settings().download_folder.clone().unwrap();
    let mut rights = std::fs::metadata(&folder).unwrap().permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(&folder, rights).unwrap();
    ui.click("export");
    ui.until_text("Nothing was written");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
}

// Service accounts and their keys.

const KEYS_OF: &str = "/keys?keyTypes";
const KEY_USE: &str = "serviceAccountKeyLastAuthentication";
const ACCOUNT_USE: &str = "/serviceAccountLastAuthentication";

fn email(name: &str) -> String {
    format!("{name}@{PROD}.iam.gserviceaccount.com")
}

fn read(ui: &mut Ui) {
    ui.until("the service accounts", |w, _| {
        w.try_find("accounts-count").is_some()
            && w.try_find("refreshing").is_none()
            && w.try_find("accounts-reading").is_none()
    });
}

fn accounts<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = access(project, fake, cx);
    ui.click_role(Role::Tab, "Service accounts");
    ui
}

fn service<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = accounts(project, fake, cx);
    read(&mut ui);
    ui
}

/// The cells of the one account that is searched for.
fn cells(ui: &mut Ui, name: &str) -> Vec<String> {
    search(ui, name);
    let rows = rows(ui);
    assert_eq!(rows.len(), 1, "{rows:?}");
    ui.labels_of(Role::Cell)
}

/// The words of a cell, and the start of what a tooltip adds to them.
#[track_caller]
fn cell(cell: &str, words: &str, more: &str) {
    let rest = cell.strip_prefix(words).and_then(|r| r.strip_prefix(", "));
    assert!(
        rest.is_some_and(|r| r.contains(more)),
        "{cell:?} is not {words:?} with {more:?}"
    );
}

fn search(ui: &mut Ui, text: &str) {
    ui.click("search-accounts");
    ui.press("cmd-a");
    ui.input(text);
}

/// Opens the account and waits until it is known who can act as it.
fn account(ui: &mut Ui, name: &str) -> Vec<String> {
    search(ui, name);
    ui.press("down");
    ui.press("enter");
    ui.until("the panel", |w, _| {
        w.try_find("iam-panel").is_some() && !support::shows(w, "Still being read")
    });
    panel(ui)
}

fn line<'a>(lines: &'a [String], start: &str) -> &'a str {
    let found = lines.iter().find(|l| l.starts_with(start));
    found.unwrap_or_else(|| panic!("no line {start:?} in {lines:#?}"))
}

#[gpui_kit::test]
fn every_service_account_is_listed_with_its_keys_and_last_use(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "accounts-count"), "8 service accounts, 7 keys");
    assert_eq!(rows(&mut ui).len(), 8);
    for head in ["Account", "State", "Keys", "Oldest key", "Last used"] {
        assert!(ui.shows(head), "{head}");
    }
    let first = cells(&mut ui, "report-builder");
    assert_eq!(first[..3], [&email("report-builder"), "On", "1"]);
    cell(&first[3], "45 days", "Made ");
    cell(&first[4], "3 days ago", ":");
    assert_eq!(cells(&mut ui, "web-frontend")[2..4], ["0", "No keys"]);
    let old = cells(&mut ui, "old-importer");
    assert_eq!(old[1..3], ["Off", "1"]);
    cell(&old[3], "611 days, off", "Made ");
    // Google does not name this one at all.
    let unnamed = cells(&mut ui, "100000-compute");
    cell(&unnamed[4], "Not known", "does not name it");
}

#[gpui_kit::test]
fn many_service_accounts_are_all_read(cx: &mut TestAppContext) {
    let mut ui = service(fakecloud::iam::MANY, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "accounts-count"), "120 service accounts, no keys");
}

#[gpui_kit::test]
fn only_keys_that_people_made_count_and_the_panel_says_so(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    assert_eq!(cells(&mut ui, "ci-deployer")[2], "2");
    let lines = account(&mut ui, "ci-deployer");
    assert!(!lines.iter().any(|l| l.contains("0d3a7755e1")), "{lines:#?}");
    assert!(line(&lines, "Google's own keys").contains("Not shown"));
    let lines = account(&mut ui, "web-frontend");
    assert!(line(&lines, "Keys that people made").contains("None"));
    assert!(has(&lines, "Google's own keys: Not shown"));
}

#[gpui_kit::test]
fn keys_that_can_not_be_read_are_not_known_and_their_accounts_are_named(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    for name in ["ci-deployer", "backup-sync"] {
        fake.fault(Fault::new(
            &format!("{name}%40{PROD}.iam.gserviceaccount.com{KEYS_OF}"),
            FaultKind::Forbidden,
        ));
        fake.fault(Fault::new(
            &format!("{name}@{PROD}.iam.gserviceaccount.com{KEYS_OF}"),
            FaultKind::Forbidden,
        ));
    }
    let mut ui = service(PROD, fake, cx);
    let bar = says(&mut ui, "keys-missing");
    assert!(
        bar.contains("The keys of 2 service accounts could not be read"),
        "{bar}"
    );
    assert!(
        bar.contains(&email("ci-deployer")) && bar.contains(&email("backup-sync")),
        "{bar}"
    );
    assert!(bar.contains("iam.serviceAccountKeys.list"), "{bar}");
    assert_eq!(says(&mut ui, "accounts-count"), "8 service accounts, at least 4 keys");
    assert!(says(&mut ui, "look-exposed").contains("at least 0"));
    // An exposed key would show here.
    let state = cells(&mut ui, "ci-deployer").swap_remove(1);
    cell(&state, "On, keys not known", "iam.serviceAccountKeys.list");
    for unread in &cells(&mut ui, "ci-deployer")[2..4] {
        cell(unread, "Not known", "iam.serviceAccountKeys.list");
    }
    let lines = account(&mut ui, "ci-deployer");
    let keys = line(&lines, "Keys that people made");
    assert!(
        keys.contains("Not known") && keys.contains("iam.serviceAccountKeys.list"),
        "{keys}"
    );
    // A filter that finds nothing does not say that there is nothing.
    ui.press("escape");
    search(&mut ui, "");
    ui.click("look-exposed");
    assert!(says(&mut ui, "explanation").contains("could not be read"));
    ui.fake.clear_faults();
    ui.click("keys-again");
    ui.until("the keys", |w, _| w.try_find("keys-missing").is_none());
    read(&mut ui);
    assert_eq!(says(&mut ui, "accounts-count"), "1 of 8 service accounts");
}

#[gpui_kit::test]
fn a_project_without_service_accounts_says_so(cx: &mut TestAppContext) {
    let mut ui = service(EMPTY, FakeCloud::start(), cx);
    assert!(ui.shows("This project has no service accounts"));
}

#[gpui_kit::test]
fn service_accounts_that_can_not_be_read_show_the_error(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/serviceAccounts?", FaultKind::Forbidden));
    let mut ui = accounts(EMPTY, fake, cx);
    ui.until("the error", |w, _| w.try_find("accounts-error").is_some());
    assert!(ui.shows("iam.serviceAccounts.list"));
    assert!(!ui.shows("no service accounts"));
    ui.fake.clear_faults();
    ui.click_label("Try again");
    ui.until_text("This project has no service accounts");
}

#[gpui_kit::test]
fn each_key_says_its_age_its_end_its_state_and_its_last_use(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let lines = account(&mut ui, "report-builder");
    assert!(
        has(&lines, "Number: 4f6d21c8a90e4b37951c3eaf07d8b264c5190ad2"),
        "{lines:#?}"
    );
    assert!(line(&lines, "Made").contains("45 days ago"), "{lines:#?}");
    let end = line(&lines, "Ends");
    assert!(end.contains("In 4") && end.contains("days"), "{end}");
    let states: Vec<_> = lines.iter().filter(|l| l.starts_with("State")).collect();
    assert_eq!(states, ["State: On"; 2], "the account and its key");
    let used = lines.iter().filter(|l| l.starts_with("Last used: 3 days ago"));
    assert_eq!(used.count(), 2);
    let lines = account(&mut ui, "legacy-export");
    assert_eq!(line(&lines, "Ends"), "Ends: Never");
}

#[gpui_kit::test]
fn a_key_that_got_out_is_marked_with_googles_reason(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let state = cells(&mut ui, "ci-deployer").swap_remove(1);
    cell(&state, "On, with an exposed key", "Found in public. ");
    let lines = account(&mut ui, "ci-deployer");
    let found = line(&lines, "Google's warning");
    assert!(found.contains("Found in public"), "{found}");
    assert!(
        found.contains("The key was found in a public code repository"),
        "{found}"
    );
}

#[gpui_kit::test]
fn no_recorded_use_stands_with_its_limits(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    assert_eq!(cells(&mut ui, "legacy-export")[4], "No recorded use");
    let below = says(&mut ui, "accounts-left-out");
    assert!(below.contains("“No recorded use”"), "{below}");
    let lines = account(&mut ui, "legacy-export");
    for used in lines.iter().filter(|l| l.starts_with("Last used")) {
        assert!(used.contains("No recorded use"), "{used}");
        // From when to when Google looked, and what it does not see.
        assert!(used.contains("between ") && used.contains("Cloud Storage"), "{used}");
    }
    assert!(!ui.shows("ever used"));
}

#[gpui_kit::test]
fn a_key_that_is_off_is_not_told(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let lines = account(&mut ui, "link-signer");
    let used: Vec<_> = lines.iter().filter(|l| l.starts_with("Last used")).collect();
    assert!(
        used[1].contains("Not told") && used[1].contains("switched off"),
        "{used:?}"
    );
    let states: Vec<_> = lines.iter().filter(|l| l.starts_with("State")).collect();
    assert!(
        states[1].contains("Off") && states[1].contains("Somebody switched it off"),
        "{states:?}"
    );
}

#[gpui_kit::test]
fn last_use_that_is_switched_off_is_not_known_and_says_how_to_switch_it_on(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("policyanalyzer.googleapis.com", FaultKind::SwitchedOff));
    let mut ui = service(PROD, fake, cx);
    let bar = says(&mut ui, "use-missing");
    assert!(bar.contains("The Policy Analyzer API is switched off"), "{bar}");
    assert!(bar.contains("policyanalyzer.googleapis.com has to be enabled"), "{bar}");
    assert!(ui.shows("Enable in the console"));
    // Once for both.
    assert!(ui.find("account-use-missing").is_none());
    let row = cells(&mut ui, "ci-deployer");
    assert_eq!(row[2], "2");
    cell(&row[3], "412 days", "Made ");
    cell(&row[4], "Not known", "policyanalyzer.googleapis.com");
    let lines = account(&mut ui, "ci-deployer");
    for used in lines.iter().filter(|l| l.starts_with("Last used")) {
        assert!(used.contains("Not known") && used.contains("switched off"), "{used}");
    }
}

#[gpui_kit::test]
fn last_use_that_is_refused_names_each_permission(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(KEY_USE, FaultKind::Forbidden));
    fake.fault(Fault::new(ACCOUNT_USE, FaultKind::Forbidden));
    let mut ui = service(PROD, fake, cx);
    let bar = says(&mut ui, "accounts-gaps");
    let (keys, own) = (bar.clone(), bar);
    assert!(
        keys.contains("policyanalyzer.serviceAccountKeyLastAuthenticationActivities.query"),
        "{keys}"
    );
    assert!(
        own.contains("policyanalyzer.serviceAccountLastAuthenticationActivities.query"),
        "{own}"
    );
    ui.fake.clear_faults();
    ui.click("accounts-gaps-again");
    ui.until("the use", |w, _| w.try_find("accounts-gaps").is_none());
    read(&mut ui);
    let known = cells(&mut ui, "report-builder").swap_remove(4);
    cell(&known, "3 days ago", ":");
}

/// The bars that Service accounts can have. Never more than one stands above the list.
fn bars(ui: &mut Ui) -> Vec<&'static str> {
    let all = [
        "accounts-stale",
        "accounts-gaps",
        "keys-stale",
        "keys-older",
        "keys-missing",
        "use-stale",
        "use-missing",
        "account-use-stale",
        "account-use-missing",
    ];
    all.into_iter().filter(|id| ui.find(id).is_some()).collect()
}

#[gpui_kit::test]
fn all_that_is_older_under_service_accounts_is_named_in_one_bar(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    read(&mut ui);
    ui.fake.fault(Fault::new(KEY_USE, FaultKind::Unavailable));
    ui.fake.fault(Fault::new(ACCOUNT_USE, FaultKind::Unavailable));
    ui.fake
        .fault(Fault::new("serviceAccounts/ci-deployer", FaultKind::Unavailable));
    asked_again(&mut ui, "accounts-stale");
    ui.until("the last answer", |w, _| w.try_find("accounts-reading").is_none());
    assert_eq!(bars(&mut ui), ["accounts-stale"]);
    let bar = says(&mut ui, "accounts-stale");
    for part in [
        "The keys of 1 service account (",
        &email("ci-deployer"),
        "the last uses of the keys",
        "the last uses of the accounts",
        "could not be read again and are from",
    ] {
        assert!(bar.contains(part), "{part}: {bar}");
    }
    // The same with a part that was never there.
    ui.fake.clear_faults();
    ui.click("accounts-stale-action");
    ui.until("the new answer", |w, _| w.try_find("accounts-stale").is_none());
    read(&mut ui);
    assert!(bars(&mut ui).is_empty());
}

#[gpui_kit::test]
fn older_and_missing_under_service_accounts_stand_in_one_bar(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(KEY_USE, FaultKind::Forbidden));
    let mut ui = service(PROD, fake, cx);
    read(&mut ui);
    assert_eq!(bars(&mut ui), ["use-missing"]);
    ui.fake.fault(Fault::new(ACCOUNT_USE, FaultKind::Unavailable));
    asked_again(&mut ui, "accounts-gaps");
    assert_eq!(bars(&mut ui), ["accounts-gaps"]);
    let bar = says(&mut ui, "accounts-gaps");
    assert!(
        bar.contains("The last uses of the accounts could not be read again"),
        "{bar}"
    );
    assert!(bar.contains("When keys were last used is not known."), "{bar}");
}

#[gpui_kit::test]
fn the_page_of_a_service_account_has_one_bar_as_well(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    page_of(&mut ui, "ci-deployer");
    part(&mut ui, "Keys");
    ui.until("the keys", |w, _| {
        w.try_find("fact-0").is_some() && w.try_find("credentials-reading").is_none()
    });
    ui.fake.fault(Fault::new("serviceAccounts", FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| {
        w.try_find("credentials-reading").is_none()
            && (w.try_find("credentials-stale").is_some() || w.try_find("credentials-missing").is_some())
    });
    assert!(ui.find("credentials-missing").is_none(), "two bars for one page");
    let bar = says(&mut ui, "credentials-stale");
    for part in [
        "the keys",
        "the roles on the account",
        "could not be read again and are from",
    ] {
        assert!(bar.contains(part), "{part}: {bar}");
    }
}

#[gpui_kit::test]
fn opening_the_panel_moves_nothing_above_the_list(cx: &mut TestAppContext) {
    for tab in ["Access", "Service accounts"] {
        let mut ui = access(PROD, FakeCloud::start(), cx);
        ui.click_role(Role::Tab, tab);
        ui.until("the rows", |w, _| w.find_all_by_role(Role::Row).len() > 3);
        let place = |ui: &mut Ui| {
            ui.with(|w, _| {
                let filters = w.find("looks").bounds();
                (filters, w.find_all_by_role(Role::Row)[0].bounds().origin.y)
            })
        };
        let before = place(&mut ui);
        ui.press("down");
        ui.press("enter");
        ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
        assert_eq!(place(&mut ui), before, "{tab}");
    }
}

#[gpui_kit::test]
fn the_access_panel_names_an_exposed_key_once_it_is_known(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    // Nothing was read about keys, so nothing is said about them but where to look.
    let lines = opened(&mut ui, "ci-deployer").join("\n");
    assert!(lines.contains("look at its keys under Service accounts"), "{lines}");
    assert!(!lines.contains("Found in public"), "{lines}");
    ui.click_role(Role::Tab, "Service accounts");
    read(&mut ui);
    ui.click_role(Role::Tab, "Access");
    let lines = opened(&mut ui, "ci-deployer").join("\n");
    assert!(lines.contains("Found in public"), "{lines}");
}

#[gpui_kit::test]
fn the_filters_find_keys_that_are_worth_a_look(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let found = |ui: &mut Ui, id: &str| {
        ui.click(id);
        rows(ui)
    };
    assert_eq!(says(&mut ui, "look-exposed"), "Exposed keys: 1");
    assert_eq!(found(&mut ui, "look-exposed"), [email("ci-deployer")]);
    // The two that are older but off are left out.
    assert_eq!(says(&mut ui, "look-old"), "Keys older than 90 days: 2");
    let mut old = found(&mut ui, "look-old");
    old.sort();
    assert_eq!(old, [email("ci-deployer"), email("legacy-export")]);
    assert_eq!(says(&mut ui, "look-unused"), "Keys without recorded use: 1");
    assert_eq!(found(&mut ui, "look-unused"), [email("legacy-export")]);
    assert_eq!(says(&mut ui, "accounts-count"), "1 of 8 service accounts");
    // Escape gives everything back.
    ui.press("escape");
    assert_eq!(rows(&mut ui).len(), 8);
}

#[gpui_kit::test]
fn keys_whose_use_is_not_known_are_not_called_unused(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(KEY_USE, FaultKind::Empty));
    let mut ui = service(PROD, fake, cx);
    assert!(says(&mut ui, "look-unused").contains("at least 0"));
    ui.click("look-unused");
    assert!(rows(&mut ui).is_empty());
    let why = says(&mut ui, "explanation");
    assert!(ui.shows("No match in what was read"));
    assert!(why.contains("The use of 5 keys is not known"), "{why}");
    let bar = says(&mut ui, "look-unsure");
    assert!(bar.contains("The use of 5 keys is not known"), "{bar}");
}

#[gpui_kit::test]
fn the_panel_has_the_roles_of_the_account_and_who_can_act_as_it(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let lines = account(&mut ui, "ci-deployer");
    assert!(has(&lines, "Role: roles/editor"), "{lines:#?}");
    // From the account itself.
    let team = line(&lines, "Group: release-team@northwind.example");
    assert!(
        team.contains("Service Account User") && team.contains("On this account"),
        "{team}"
    );
    assert!(lines.iter().any(|l| l.contains("build-pool")), "{lines:#?}");
    // From the project and from above it.
    let jonas = line(&lines, "Person: jonas.petit@northwind.example");
    assert!(
        jonas.contains("Service Account User") && jonas.contains("This project"),
        "{jonas}"
    );
    let lines = account(&mut ui, "backup-sync");
    assert!(line(&lines, &format!("Person: {INTRUDER}")).contains("Service Account Token Creator"));
}

#[gpui_kit::test]
fn who_can_act_as_an_account_that_can_not_be_read_is_said(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(
        "iam.googleapis.com/v1/projects/northwind-prod-4481/serviceAccounts/backup-sync",
        FaultKind::Forbidden,
    ));
    fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
    let mut ui = service(PROD, fake, cx);
    let lines = account(&mut ui, "backup-sync");
    let own = line(&lines, "On this account");
    assert!(
        own.contains("Not known") && own.contains("iam.serviceAccounts.getIamPolicy"),
        "{own}"
    );
    let above = line(&lines, "From above");
    assert!(
        above.contains("Not known") && above.contains("resourcemanager.organizations.getIamPolicy"),
        "{above}"
    );
}

/// Copies a line of the panel by keyboard, which also brings it into view.
fn copied(ui: &mut Ui, lines: &[String], start: &str) -> String {
    let at = lines.iter().position(|l| l.starts_with(start));
    let at = at.unwrap_or_else(|| panic!("no line {start:?} in {lines:#?}"));
    ui.press("tab");
    while !ui.has_keyboard("facts") {
        ui.press("tab");
    }
    for _ in lines {
        ui.press("up");
    }
    for _ in 0..at {
        ui.press("down");
    }
    ui.press("cmd-c");
    clipboard(ui)
}

#[gpui_kit::test]
fn commands_are_copied_and_never_run(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let lines = account(&mut ui, "legacy-export");
    let key = line(&lines, "Number: ").trim_start_matches("Number: ");
    let of = email("legacy-export");
    assert_eq!(
        copied(&mut ui, &lines, "Command to switch the key off"),
        format!("gcloud iam service-accounts keys disable '{key}' --iam-account='{of}' --project='{PROD}'")
    );
    assert!(line(&lines, "Command to switch the key off").contains("stops working"));
    assert_eq!(
        copied(&mut ui, &lines, "Command to switch the account off"),
        format!("gcloud iam service-accounts disable '{of}' --project='{PROD}'")
    );
    assert!(line(&lines, "Command to switch the account off").contains("stops working"));
    let lines = account(&mut ui, "ci-deployer");
    let away = copied(&mut ui, &lines, "Command to take the role away");
    assert!(away.starts_with("gcloud projects remove-iam-policy-binding"), "{away}");
    // Who was let in on the account itself is taken away there, not on the project.
    let end = line(&lines, "Command to end this");
    let on = format!(
        "gcloud iam service-accounts remove-iam-policy-binding '{}' --project='{PROD}' --member='",
        email("ci-deployer")
    );
    assert!(end.starts_with(&format!("Command to end this: {on}")), "{end}");
    // What is off already has no such command.
    let lines = account(&mut ui, "old-importer");
    assert!(!lines.iter().any(|l| l.starts_with("Command to switch")), "{lines:#?}");
    let asked = ui.fake.requests();
    assert!(
        !asked
            .iter()
            .any(|r| r.contains(":disable") || r.contains("setIamPolicy"))
    );
}

#[gpui_kit::test]
fn the_access_panel_has_the_command_that_takes_a_role_away(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let lines = opened(&mut ui, INTRUDER);
    let command = line(&lines, "Command to take the role away");
    let wanted = format!("--member='user:{INTRUDER}' --role='roles/owner' --condition=None");
    assert!(command.contains(&wanted), "{command}");
}

const LOG: &str = "entries:list";
const PROJECT_LOG: &str = "entries:list of projects/";
const COMPANY_LOG: &str = "entries:list of organizations/";
const LEAKED: &str = "203.0.113.77";

/// The page with the changes, without waiting for them.
fn timeline<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = access(project, fake, cx);
    ui.click_role(Role::Tab, "Changes");
    ui
}

fn searched(ui: &mut Ui) {
    ui.until("the changes", |w, _| {
        w.try_find("changes-count").is_some()
            && w.try_find("changes-searching").is_none()
            && w.try_find("refreshing").is_none()
    });
}

fn changes<'a>(project: &str, fake: FakeCloud, cx: &'a mut TestAppContext) -> Ui<'a> {
    let mut ui = timeline(project, fake, cx);
    searched(&mut ui);
    ui
}

fn look_for(ui: &mut Ui, text: &str) {
    ui.click("search-changes");
    ui.press("cmd-a");
    match text {
        "" => ui.press("backspace"),
        _ => ui.input(text),
    }
    searched(ui);
}

/// Scrolls the panel down until this button is on screen, and presses it.
#[track_caller]
fn click_in_panel(ui: &mut Ui, label: &str) {
    let by = |y| gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(y)));
    let step = by(-60.);
    // Reading the lines can have left it at its end.
    ui.with(|w, cx| w.scroll("facts", by(9999.), cx));
    ui.settle();
    for _ in 0..60 {
        let panel = ui.find("facts").expect("the panel").bounds();
        let there = |w: &mut gpui_kit::Window| {
            let all = w.find_all_by_label(label);
            all.iter().any(|e| e.visible() && panel.contains(&e.bounds().center()))
        };
        if ui.with(|w, _| there(w)) {
            return ui.click_label(label);
        }
        ui.with(|w, cx| w.scroll("facts", step, cx));
        ui.settle();
    }
    panic!("no {label} in the panel");
}

/// The lines on screen, each with all of its cells.
fn lines_of(ui: &mut Ui) -> Vec<String> {
    let cells = ui.labels_of(Role::Cell);
    cells.chunks(5).map(|c| c.join(" | ")).collect()
}

/// The first line on screen that has all of these.
#[track_caller]
fn change(ui: &mut Ui, parts: &[&str]) -> String {
    let rows = lines_of(ui);
    let found = rows.iter().find(|r| parts.iter().all(|p| r.contains(p)));
    found
        .cloned()
        .unwrap_or_else(|| panic!("no line with {parts:?} in {rows:#?}"))
}

fn open_change(ui: &mut Ui, parts: &[&str]) -> Vec<String> {
    let row = change(ui, parts);
    ui.click_role(Role::Cell, row.split(" | ").nth(2).unwrap());
    ui.press("space");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    panel(ui)
}

#[gpui_kit::test]
fn changes_are_listed_the_newest_first_with_who_what_on_what_and_from_where(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let all = lines_of(&mut ui);
    assert!(all[0].contains("Switched off a key"), "{all:#?}");
    assert!(all[0].contains("mara.lindqvist@") && all[0].contains("198.51.100.24"));
    assert!(all[0].contains(&email("link-signer")));
    let at = |part: &str| all.iter().position(|r| r.contains(part)).expect(part);
    assert!(at("Made a key") < at("Made a service account"));
    // One of the organisation stands between those of the project.
    assert!(at("Made a service account") < at("Failed: ") && at("Failed: ") < at("Gave Owner to"));
    change(&mut ui, &["Made a key", INTRUDER, &email("backup-sync"), LEAKED]);
    change(&mut ui, &["Gave Owner to", "This project"]);
}

#[gpui_kit::test]
fn a_change_to_access_says_who_got_and_who_lost_what_line_by_line(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    change(&mut ui, &[&format!("Gave Owner to {INTRUDER}"), &email("ci-deployer")]);
    ui.click_role(Role::Tab, "30 days");
    ui.until_text("dev@harbour-partners.example");
    searched(&mut ui);
    change(&mut ui, &["Gave ", " to dev@harbour-partners.example"]);
    change(&mut ui, &["Took Viewer from oskar.brandt@"]);
}

#[gpui_kit::test]
fn a_change_that_google_does_not_describe_says_so(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    change(
        &mut ui,
        &["jonas.petit@", "Changed access. The entry does not say what changed"],
    );
    let lines = open_change(&mut ui, &["The entry does not say what changed"]);
    line(&lines, "What changed: The entry does not say");
}

#[gpui_kit::test]
fn an_attempt_that_failed_is_marked_with_its_reason(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let parts = ["Failed: Tried to change access", "The caller does not have permission"];
    change(&mut ui, &parts);
    let lines = open_change(&mut ui, &parts);
    line(&lines, "Result: Failed");
}

#[gpui_kit::test]
fn the_time_to_look_back_is_chosen(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "changes-count"), "9 changes in the last 7 days");
    ui.click_role(Role::Tab, "24 hours");
    ui.until_label("No changes in the last 24 hours");
    ui.click_role(Role::Tab, "30 days");
    ui.until_label("14 changes in the last 30 days");
    // One entry of the log gave a role and took another: the number is of the lines.
    assert_eq!(lines_of(&mut ui).len(), 14);
    ui.click_role(Role::Tab, "400 days");
    ui.until_text("searched back to");
    searched(&mut ui);
    assert!(says(&mut ui, "changes-count").starts_with("At least "));
}

#[gpui_kit::test]
fn an_answer_without_entries_is_read_on(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    ui.click_role(Role::Tab, "30 days");
    ui.until_label("14 changes in the last 30 days");
    let asked = ui.fake.requests();
    assert!(
        asked
            .iter()
            .any(|r| r.contains(PROJECT_LOG) && r.ends_with(" page entry-0"))
    );
    // Not one line, and Google still says to go on: it is still searching, not empty.
    ui.fake.fault(Fault::new(" page entry-0", FaultKind::Slow(60_000)));
    look_for_without_waiting(&mut ui, "priya.nand");
    ui.click_role(Role::Tab, "400 days");
    ui.until_text("Nothing yet, searched back to");
    assert!(!ui.shows("No change matches"));
    assert!(ui.find("changes-searching").is_some());
}

fn look_for_without_waiting(ui: &mut Ui, text: &str) {
    ui.click("search-changes");
    ui.press("cmd-a");
    ui.input(text);
}

#[gpui_kit::test]
fn older_changes_load_at_the_end_and_a_page_that_fails_keeps_the_lines(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    ui.click_role(Role::Tab, "400 days");
    ui.until_text("At least ");
    searched(&mut ui);
    let before = says(&mut ui, "changes-count");
    ui.fake.fault(Fault::new(PROJECT_LOG, FaultKind::Unavailable));
    ui.click("load-more-changes");
    ui.until_text("could not be read further back than");
    assert_eq!(says(&mut ui, "changes-count"), before);
    change(&mut ui, &["Gave Owner to"]);
    ui.fake.clear_faults();
    ui.click("changes-again");
    ui.until_gone("could not be read further back than");
    for _ in 0..8 {
        searched(&mut ui);
        if ui.find("load-more-changes").is_none() {
            break;
        }
        ui.click("load-more-changes");
    }
    ui.until_label("55 changes in the last 400 days");
}

#[gpui_kit::test]
fn an_empty_list_of_changes_does_not_repeat_what_its_bar_says(cx: &mut TestAppContext) {
    let mut ui = opening("locked-analytics", FakeCloud::start(), cx);
    ui.until_label("Changes");
    ui.click_role(Role::Tab, "Changes");
    ui.until("the bar", |w, _| w.try_find("logs-missing").is_some());
    searched(&mut ui);
    let bar = says(&mut ui, "logs-missing");
    let why = "its logs are missing";
    assert!(bar.contains(why), "{bar}");
    let twice: Vec<String> = ui.labels().into_iter().filter(|l| l.contains(why)).collect();
    assert_eq!(twice.len(), 1, "{twice:#?}");
    assert!(ui.shows("the bar above says what is missing"));
    promises_nothing(&mut ui);
}

#[gpui_kit::test]
fn older_changes_load_while_one_scrolls(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    ui.click_role(Role::Tab, "400 days");
    ui.until_text("At least 45 changes");
    searched(&mut ui);
    ui.click_role(Role::Cell, "Switched off a key");
    ui.press("end");
    ui.until_label("55 changes in the last 400 days");
}

#[gpui_kit::test]
fn no_changes_says_what_was_searched_and_offers_a_longer_time(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    look_for(&mut ui, "priya.nand");
    assert!(ui.shows("No change matches in the last 7 days"));
    let text = says(&mut ui, "explanation");
    for part in ["this project", "the folder Products", "the organisation "] {
        assert!(text.contains(part), "{text}");
    }
    ui.click("look-longer");
    ui.until_label("No change matches in the last 30 days");
    ui.click("look-longer");
    ui.until_text("Made a key");
    ui.until_label("1 matching change in the last 400 days");
}

#[gpui_kit::test]
fn a_log_that_can_not_be_read_is_an_error_and_never_empty(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(LOG, FaultKind::Forbidden));
    let mut ui = timeline(PROD, fake, cx);
    ui.until("the error", |w, _| w.try_find("changes-error").is_some());
    assert!(ui.shows("logging.logEntries.list"));
    assert!(!ui.shows("No changes"));
    ui.fake.clear_faults();
    ui.click_label("Try again");
    ui.until_label("9 changes in the last 7 days");
}

#[gpui_kit::test]
fn the_logs_above_are_included_and_one_that_can_not_be_read_is_named(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(COMPANY_LOG, FaultKind::Forbidden));
    let mut ui = changes(PROD, fake, cx);
    let missing = says(&mut ui, "logs-missing");
    assert!(missing.contains("the organisation northwind.example"), "{missing}");
    assert!(missing.contains("logging.logEntries.list"), "{missing}");
    assert_eq!(says(&mut ui, "changes-count"), "At least 8 changes in the last 7 days");
    look_for(&mut ui, "nobody-at-all");
    assert!(ui.shows("No match in what was read"));
    look_for(&mut ui, "");
    ui.fake.clear_faults();
    ui.click("changes-again");
    ui.until_label("9 changes in the last 7 days");
    ui.click_role(Role::Tab, "30 days");
    ui.until_label("14 changes in the last 30 days");
    change(&mut ui, &["Gave ", " to tomas.okafor@", "Products"]);
}

#[gpui_kit::test]
fn when_what_is_above_is_not_known_its_logs_are_missing(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ABOVE, FaultKind::Forbidden));
    let mut ui = changes(PROD, fake, cx);
    assert!(says(&mut ui, "logs-missing").contains("What is above this project could not be found out"));
    assert_eq!(says(&mut ui, "changes-count"), "At least 8 changes in the last 7 days");
    ui.fake.clear_faults();
    ui.click("changes-again");
    ui.until_label("9 changes in the last 7 days");
}

#[gpui_kit::test]
fn changes_are_narrowed_down_by_account_address_and_kind(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    look_for(&mut ui, LEAKED);
    assert_eq!(says(&mut ui, "changes-count"), "7 matching changes in the last 7 days");
    assert!(lines_of(&mut ui).iter().all(|r| r.contains(LEAKED)));
    ui.click_role(Role::Tab, "Keys");
    ui.until_label("1 matching change in the last 7 days");
    look_for(&mut ui, "mara.lindqvist");
    assert!(
        lines_of(&mut ui)
            .iter()
            .all(|r| r.contains("mara.lindqvist") && r.contains(" a key"))
    );
    // The first Escape gives the search back, the next one the kind.
    ui.press("escape");
    ui.until_label("2 matching changes in the last 7 days");
    ui.press("escape");
    ui.until_label("9 changes in the last 7 days");
}

#[gpui_kit::test]
fn the_menu_of_a_change_narrows_down_to_its_account_or_address(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    from_menu(&mut ui, "Switched off a key", "Only this account");
    ui.until_label("1 matching change in the last 7 days");
    ui.press("escape");
    ui.until_label("9 changes in the last 7 days");
    from_menu(&mut ui, "Made a key", "Only from this address");
    ui.until_label("7 matching changes in the last 7 days");
}

#[gpui_kit::test]
fn a_change_opens_with_the_whole_entry(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let lines = open_change(&mut ui, &["Made a key", INTRUDER]);
    line(&lines, &format!("Who: {INTRUDER}"));
    line(&lines, &format!("From address: {LEAKED}"));
    let program = line(&lines, "Program: ");
    assert!(program.contains("what the program said of itself"), "{program}");
    click_in_panel(&mut ui, "Copy: The whole entry");
    let copied = ui
        .with(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap();
    let copied: serde_json::Value = serde_json::from_str(&copied).unwrap();
    assert_eq!(copied["protoPayload"]["requestMetadata"]["callerIp"], LEAKED);
    // The panel follows the lines.
    ui.press("escape");
    let lines = open_change(&mut ui, &["Switched off a key"]);
    assert!(lines.iter().any(|l| l.contains("mara.lindqvist@")));
}

#[gpui_kit::test]
fn the_key_that_was_used_leads_to_that_key(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let lines = open_change(&mut ui, &["Made a key", INTRUDER]);
    assert!(!lines.iter().any(|l| l.starts_with("Key that was used")));
    ui.press("escape");
    let lines = open_change(&mut ui, &["Gave Owner to"]);
    line(&lines, &format!("Key that was used: {}", fakecloud::iam::LEAKED_KEY));
    click_in_panel(&mut ui, "Show this key");
    read(&mut ui);
    let rows = rows(&mut ui);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains(&email("ci-deployer")));
}

#[gpui_kit::test]
fn a_change_has_its_local_time_with_the_exact_one_on_pointing(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let cells = ui.labels_of(Role::Cell);
    // "24 Dec 2026, 02:14", and then the same with the seconds and the zone.
    let (day, _) = cells[0].split_once(',').unwrap();
    let (short, exact) = cells[0].split_at(cells[0].rfind(day).unwrap());
    let short = short.trim_end_matches(", ");
    assert!(exact.starts_with(short) && exact.contains(" UTC"), "{short} {exact}");
    assert_eq!(exact.split(' ').nth(3).unwrap().split(':').count(), 3, "{exact}");
}

#[gpui_kit::test]
fn a_refresh_that_fails_keeps_the_changes_and_says_so(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(LOG, FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("changes-stale").is_some());
    change(&mut ui, &["Gave Owner to"]);
    ui.fake.clear_faults();
    ui.press("cmd-r");
    ui.until("the bar to go", |w, _| w.try_find("changes-stale").is_none());
    searched(&mut ui);
    assert_eq!(says(&mut ui, "changes-count"), "9 changes in the last 7 days");
}

/// What stands in the lines, to see later that none of them went away.
fn nothing_went(ui: &mut Ui, before: &[String]) {
    let now = lines_of(ui);
    for line in before {
        assert!(now.contains(line), "gone: {line}\n{now:?}");
    }
}

#[gpui_kit::test]
fn a_log_that_can_not_be_read_again_keeps_its_changes(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let before = lines_of(&mut ui);
    minutes_pass(&mut ui, 5);
    ui.fake.fault(Fault::new(COMPANY_LOG, FaultKind::Forbidden));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| w.try_find("changes-stale").is_some());
    searched(&mut ui);
    nothing_went(&mut ui, &before);
    assert_eq!(says(&mut ui, "changes-count"), "9 changes in the last 7 days");
    let bar = says(&mut ui, "changes-stale");
    for part in [
        "The changes in the log of the organisation northwind.example could not be read again and are from ",
        "logging.logEntries.list",
    ] {
        assert!(bar.contains(part), "{bar}");
    }
    assert!(ui.find("logs-missing").is_none());
    assert!(
        ui.shows("Read 5 minutes ago"),
        "the oldest part says how old the page is"
    );
    // A second failure makes nothing younger.
    ui.press("cmd-r");
    searched(&mut ui);
    nothing_went(&mut ui, &before);
    assert_eq!(says(&mut ui, "changes-stale"), bar);
    // The file says it too.
    ui.fake.clear_faults();
    ui.click("changes-again");
    ui.until("the new answer", |w, _| w.try_find("changes-stale").is_none());
    searched(&mut ui);
    assert_eq!(says(&mut ui, "changes-count"), "9 changes in the last 7 days");
}

#[gpui_kit::test]
fn another_time_keeps_the_changes_that_are_known_when_a_log_fails(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let before = lines_of(&mut ui);
    ui.fake.fault(Fault::new(PROJECT_LOG, FaultKind::Unavailable));
    ui.click_role(Role::Tab, "30 days");
    ui.until("what is missing", |w, _| w.try_find("logs-missing").is_some());
    searched(&mut ui);
    // Seven days of it are known, and no more.
    nothing_went(&mut ui, &before);
    let bar = says(&mut ui, "logs-missing");
    assert!(
        bar.contains("The changes in the log of this project could not be read again"),
        "{bar}"
    );
    assert!(
        bar.contains("The log of this project was read no further back than "),
        "{bar}"
    );
    assert!(says(&mut ui, "changes-count").starts_with("At least "));
    ui.click_role(Role::Tab, "7 days");
    ui.until("the bar", |w, _| w.try_find("changes-stale").is_some());
    searched(&mut ui);
    nothing_went(&mut ui, &before);
    assert_eq!(says(&mut ui, "changes-count"), "9 changes in the last 7 days");
    // What is known of a longer time is not all shown for a shorter one.
    ui.click_role(Role::Tab, "24 hours");
    ui.until_label("No changes in what was read");
    assert!(lines_of(&mut ui).is_empty());
    assert_eq!(says(&mut ui, "changes-count"), "No changes in what was read");
}

#[gpui_kit::test]
fn an_ended_search_keeps_the_changes_that_are_known_when_a_log_fails(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let before = lines_of(&mut ui);
    look_for(&mut ui, LEAKED);
    ui.fake.fault(Fault::new(PROJECT_LOG, FaultKind::Unavailable));
    look_for(&mut ui, "");
    ui.until("the bar", |w, _| w.try_find("changes-stale").is_some());
    nothing_went(&mut ui, &before);
    assert_eq!(says(&mut ui, "changes-count"), "9 changes in the last 7 days");
}

/// The words that would promise that nothing, or nothing more, was there.
#[track_caller]
fn promises_nothing(ui: &mut Ui) {
    for wrong in ["Nothing yet", "No change matches", "in the last 7 days."] {
        assert!(!ui.shows(wrong), "{wrong}");
    }
}

#[gpui_kit::test]
fn a_search_shows_the_known_changes_that_match_when_a_log_fails(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let before = lines_of(&mut ui);
    let of = |what: &str| -> Vec<String> { before.iter().filter(|r| r.contains(what)).cloned().collect() };
    ui.fake.fault(Fault::new(PROJECT_LOG, FaultKind::Unavailable));
    look_for(&mut ui, LEAKED);
    assert_eq!(lines_of(&mut ui), of(LEAKED));
    // An address is certain, so nothing else was there.
    let bar = says(&mut ui, "changes-stale");
    assert!(
        bar.contains("The changes in the log of this project could not be read again and are from"),
        "{bar}"
    );
    look_for(&mut ui, "MARA.lindqvist");
    assert_eq!(lines_of(&mut ui), of("mara.lindqvist"));
    let bar = says(&mut ui, "logs-missing");
    assert!(bar.contains("The log of this project could not be read."), "{bar}");
    assert!(
        bar.contains("What is shown of the log of this project is from ") && bar.contains(", and more may match."),
        "{bar}"
    );
    assert!(says(&mut ui, "changes-count").starts_with("At least "));
    // Nothing known has this text, and only Google could say whether that is all.
    look_for(&mut ui, "nobody-at-all");
    assert!(ui.shows("No match in what was read"));
    assert_eq!(says(&mut ui, "changes-count"), "No matching changes in what was read");
    assert!(says(&mut ui, "logs-missing").contains("The log of this project could not be read."));
    promises_nothing(&mut ui);
}

#[gpui_kit::test]
fn known_changes_are_found_when_no_log_answers_or_the_login_ran_out(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let before = lines_of(&mut ui);
    let keys: Vec<String> = before.iter().filter(|r| r.contains(" a key")).cloned().collect();
    assert!(!keys.is_empty());
    minutes_pass(&mut ui, 5);
    for kind in [FaultKind::Unavailable, FaultKind::Expired] {
        ui.fake.clear_faults();
        ui.fake.fault(Fault::new(LOG, kind));
        look_for(&mut ui, LEAKED);
        assert!(lines_of(&mut ui).iter().all(|r| r.contains(LEAKED)));
        assert_eq!(says(&mut ui, "changes-count"), "7 matching changes in the last 7 days");
        assert_eq!(says(&mut ui, "read-at"), "Read 5 minutes ago");
        // What matches a text is never all there is, and still has its time.
        look_for(&mut ui, "mara.lindqvist");
        assert_eq!(says(&mut ui, "read-at"), "Read 5 minutes ago");
        look_for(&mut ui, "nobody-at-all");
        assert!(ui.shows("No match in what was read"));
        let bar = says(&mut ui, "logs-missing");
        // One reason is said once.
        assert!(bar.starts_with("The logs of this project"), "{bar}");
        assert_eq!(bar.matches("could not be read").count(), 1, "{bar}");
        promises_nothing(&mut ui);
        look_for(&mut ui, "");
        ui.click_role(Role::Tab, "Keys");
        searched(&mut ui);
        assert_eq!(lines_of(&mut ui), keys);
        ui.click_role(Role::Tab, "Everything");
        searched(&mut ui);
        nothing_went(&mut ui, &before);
    }
}

#[gpui_kit::test]
fn known_changes_that_match_are_there_while_google_searches(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let before = lines_of(&mut ui);
    ui.fake.fault(Fault::new(LOG, FaultKind::Slow(3000)));
    look_for_without_waiting(&mut ui, "mara.lindqvist");
    ui.until("the search", |w, _| w.try_find("changes-searching").is_some());
    ui.until("only what matches", |w, _| !support::shows(w, LEAKED));
    let known: Vec<String> = before
        .iter()
        .filter(|r| r.contains("mara.lindqvist"))
        .cloned()
        .collect();
    assert_eq!(lines_of(&mut ui), known);
    assert!(says(&mut ui, "changes-searching").contains("Until then you see what was read before"));
    assert!(says(&mut ui, "changes-count").starts_with("At least "));
    assert!(ui.find("logs-missing").is_none(), "nothing failed");
    // The answer takes its place.
    searched(&mut ui);
    let count = says(&mut ui, "changes-count");
    assert!(count.ends_with("in the last 7 days"), "{count}");
    assert!(!count.starts_with("At least"));
    assert!(ui.find("logs-missing").is_none() && ui.find("changes-stale").is_none());
}

#[gpui_kit::test]
fn a_narrow_search_leaves_what_it_found_when_the_whole_log_fails(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    let mut ui = changes(PROD, fake, cx);
    ui.click_role(Role::Tab, "Keys");
    ui.until_label("2 matching changes in the last 7 days");
    let keys = lines_of(&mut ui);
    ui.click_role(Role::Tab, "30 days");
    searched(&mut ui);
    ui.fake.fault(Fault::new(PROJECT_LOG, FaultKind::Unavailable));
    ui.click_role(Role::Tab, "Everything");
    ui.until("what is missing", |w, _| w.try_find("logs-missing").is_some());
    searched(&mut ui);
    nothing_went(&mut ui, &keys);
}

#[gpui_kit::test]
fn a_search_among_changes_says_that_it_is_one(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    look_for(&mut ui, LEAKED);
    assert_eq!(says(&mut ui, "changes-count"), "7 matching changes in the last 7 days");
    look_for(&mut ui, "nobody-at-all");
    assert_eq!(says(&mut ui, "changes-count"), "No matching changes in the last 7 days");
    look_for(&mut ui, "");
    assert_eq!(says(&mut ui, "changes-count"), "9 changes in the last 7 days");
}

#[gpui_kit::test]
fn a_role_is_found_by_the_title_that_the_list_shows(cx: &mut TestAppContext) {
    const TITLE: &str = "Logs Viewer";
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    ui.click_role(Role::Tab, "30 days");
    searched(&mut ui);
    ui.until_text(TITLE);
    let before = lines_of(&mut ui);
    // One entry of the log can be two lines: everything of an entry that matches stays.
    let moment = |r: &String| r.split(" | ").next().unwrap().to_string();
    let moments: Vec<String> = before.iter().filter(|r| r.contains(TITLE)).map(moment).collect();
    let named: Vec<String> = before
        .iter()
        .filter(|r| moments.contains(&moment(r)))
        .cloned()
        .collect();
    assert!(!named.is_empty() && named.len() < before.len(), "{before:?}");
    // The log has only "roles/logging.viewer", without the first word.
    look_for(&mut ui, TITLE);
    assert!(lines_of(&mut ui).iter().any(|r| r.contains(TITLE)));
    let asked = ui.fake.requests();
    assert!(
        asked.iter().any(|r| r.ends_with(" named roles/logging.viewer")),
        "{asked:?}"
    );
    // Every word has to be there, in any order and in any case.
    look_for(&mut ui, "viewer  LOGS");
    assert!(lines_of(&mut ui).iter().any(|r| r.contains(TITLE)));
    look_for(&mut ui, "Logs nobody-at-all");
    assert_eq!(
        says(&mut ui, "changes-count"),
        "No matching changes in the last 30 days"
    );
    ui.until_text("A log knows a role by its exact name");
    // A word and who did it.
    let who = named[0]
        .split(" | ")
        .nth(1)
        .unwrap()
        .split('@')
        .next()
        .unwrap()
        .to_string();
    let both: Vec<String> = named.iter().filter(|r| r.contains(&who)).cloned().collect();
    look_for(&mut ui, &format!("{who} logging.viewer"));
    assert_eq!(lines_of(&mut ui), both);
}

#[gpui_kit::test]
fn a_search_that_is_stopped_says_what_was_not_read(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(COMPANY_LOG, FaultKind::Slow(60_000)));
    let mut ui = timeline(PROD, fake, cx);
    ui.until_text("Gave Owner to");
    assert!(ui.shows("Still being read: the log of the organisation northwind.example"));
    ui.press("escape");
    ui.until_text("The log of the organisation northwind.example was not read");
    assert!(says(&mut ui, "changes-count").starts_with("At least 8 changes"));
}

/// Opens the page of the first account that this search finds.
fn page_of(ui: &mut Ui, text: &str) {
    opened(ui, text);
    ui.click("open-account");
    ui.until("the page of the account", |w, _| w.try_find("reach-count").is_some());
}

/// Waits until every project was asked.
fn all_read(ui: &mut Ui) {
    ui.until("every project", |w, _| {
        w.try_find("reach-count").is_some()
            && w.try_find("reach-reading").is_none()
            && w.try_find("refreshing").is_none()
    });
}

fn find_role(ui: &mut Ui, text: &str) {
    ui.click("search-reach");
    ui.press("cmd-a");
    ui.input(text);
}

const DEPLOYER: &str = "ci-deployer@northwind-prod-4481.iam.gserviceaccount.com";

#[gpui_kit::test]
fn an_account_opens_with_its_roles_in_every_project(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    assert_eq!(says(&mut ui, "account-title"), DEPLOYER);
    for head in ["Project", "Role", "Given on", "Through", "Note"] {
        assert!(ui.shows(head), "{head}");
    }
    find_role(&mut ui, "editor");
    assert_eq!(rows(&mut ui), [PROD, STAGING]);
    assert!(ui.shows("Editor") && ui.shows("The project itself"));
    // The path leads to the page, and the tool in it leads back.
    assert_eq!(says(&mut ui, "path-account"), format!("Account {DEPLOYER}"));
    ui.click("path-iam-pages");
    assert!(ui.find("access-count").is_some());
}

#[gpui_kit::test]
fn a_level_above_counts_for_each_project_below_it(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    page_of(&mut ui, "ines.varga");
    all_read(&mut ui);
    find_role(&mut ui, "Products");
    let mut found = rows(&mut ui);
    found.sort();
    assert_eq!(found, ["northwind-dev-9913", PROD, STAGING]);
    assert!(ui.shows("Release manager"));
    // Everything in the panel about one of them.
    ui.click_label(STAGING);
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    let lines = panel(&mut ui);
    assert!(has(&lines, "Given on: the folder Products"), "{lines:#?}");
}

#[gpui_kit::test]
fn access_for_the_domain_and_for_everybody_is_on_the_page_as_well(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    page_of(&mut ui, "ines.varga");
    all_read(&mut ui);
    find_role(&mut ui, "browser northwind-prod");
    assert_eq!(rows(&mut ui), [PROD]);
    assert!(ui.shows("Everybody in northwind.example"));
    find_role(&mut ui, "internet");
    assert_eq!(rows(&mut ui), [PROD]);
    assert!(ui.shows("Storage Object Viewer") && ui.shows("Everybody on the internet"));
    // A service account is not one of the people of a domain.
    ui.click("path-iam-pages");
    page_of(&mut ui, "ci-deployer");
    find_role(&mut ui, "browser");
    assert!(ui.shows("No match in what was read"));
}

#[gpui_kit::test]
fn the_roles_in_one_project_stand_together_and_what_is_not_known_comes_last(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    page_of(&mut ui, "ines.varga");
    all_read(&mut ui);
    // The file has every line in the order of the screen, also those further down.
    let (_, lines) = exported(&mut ui);
    let all: Vec<&str> = lines[1..].iter().map(|l| l.split(',').next().unwrap()).collect();
    let all: Vec<&str> = all.into_iter().filter(|p| !p.is_empty() && !p.contains(' ')).collect();
    let places: Vec<usize> = (0..all.len()).filter(|i| all[*i] == PROD).collect();
    assert!(places.len() > 1, "{all:?}");
    assert!(places.windows(2).all(|two| two[1] == two[0] + 1), "{all:?}");
    let unknown = ["locked-analytics", "fresh-start-731"];
    let first = all
        .iter()
        .position(|r| unknown.contains(r))
        .expect("a project that is not known");
    assert!(all[first..].iter().all(|r| unknown.contains(r)), "{all:?}");
    assert_eq!(all.len() - first, 2, "{all:?}");
}

#[gpui_kit::test]
fn projects_that_could_not_be_read_are_named_and_only_those_are_asked_again(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(
        "v3/projects/atlas-services-prod:getIamPolicy",
        FaultKind::Forbidden,
    ));
    let mut ui = access(PROD, fake, cx);
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    let bar = says(&mut ui, "reach-missing");
    assert!(bar.starts_with("3 of 48 projects could not be read"), "{bar}");
    ui.click("reach-details");
    ui.until("the details", |w, _| w.try_find("unread-0").is_some());
    let places: Vec<String> = (0..3).map(|i| says(&mut ui, &format!("unread-{i}"))).collect();
    for name in ["atlas-services-prod", "locked-analytics", "fresh-start-731"] {
        assert!(places.iter().any(|p| p.contains(name)), "{name} in {places:?}");
    }
    ui.press("escape");
    ui.until("the page again", |w, _| w.try_find("unread-0").is_none());
    assert_eq!(says(&mut ui, "reach-count"), "At least 3 roles in 2 of 48 projects");
    find_role(&mut ui, "atlas-services-prod");
    assert!(ui.shows("Not known"));
    find_role(&mut ui, "");
    ui.fake.clear_faults();
    let before = ui.fake.requests().len();
    ui.click("reach-again");
    ui.until("the answer", |w, _| {
        w.try_find("reach-missing")
            .and_then(|e| e.label().map(|l| l.starts_with("2 of 48")))
            .unwrap_or_default()
    });
    all_read(&mut ui);
    let asked = ui.fake.requests()[before..].join("\n");
    assert!(
        asked.contains("atlas-services-prod") && !asked.contains(STAGING),
        "{asked}"
    );
}

#[gpui_kit::test]
fn reading_the_projects_says_how_far_it_is_and_can_be_stopped(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    let mut ui = access(PROD, fake, cx);
    // Only the projects after the first few are slow.
    ui.fake.fault(Fault::new("v3/projects/", FaultKind::Slow(400)));
    page_of(&mut ui, "ci-deployer");
    ui.until("some of the projects", |w, _| {
        let said = w.try_find("reach-reading").and_then(|e| e.label().map(str::to_string));
        said.is_some_and(|s| s.starts_with("Read ") && !s.starts_with("Read 0 ") && s.contains(" of 48 projects"))
    });
    assert!(says(&mut ui, "reach-count").starts_with("At least"));
    ui.click("reach-stop");
    ui.until("the end", |w, _| w.try_find("reach-stopped").is_some());
    let bar = says(&mut ui, "reach-stopped");
    assert!(bar.contains("Stopped") && bar.contains("of 48 projects"), "{bar}");
    ui.fake.clear_faults();
    ui.click("reach-go-on");
    all_read(&mut ui);
    assert!(ui.find("reach-stopped").is_none());
    assert_eq!(says(&mut ui, "reach-count"), "At least 3 roles in 2 of 48 projects");
}

#[gpui_kit::test]
fn an_address_without_access_here_opens_its_page_too(cx: &mut TestAppContext) {
    let mut ui = access(STAGING, FakeCloud::start(), cx);
    find(&mut ui, "tomas");
    assert!(ui.find("open-typed").is_none());
    find(&mut ui, "priya.nand@northwind.example");
    ui.until("the offer", |w, _| w.try_find("open-typed").is_some());
    ui.press("cmd-enter");
    ui.until("the page", |w, _| w.try_find("reach-count").is_some());
    all_read(&mut ui);
    assert_eq!(says(&mut ui, "account-title"), "priya.nand@northwind.example");
    find_role(&mut ui, "Database User");
    assert_eq!(rows(&mut ui), [PROD]);
    // One that has nothing anywhere: said with what was not read.
    ui.click("path-iam-pages");
    find(&mut ui, "ghost@nowhere.example");
    ui.click("open-typed");
    ui.until("the page", |w, _| w.try_find("reach-count").is_some());
    all_read(&mut ui);
    assert_eq!(says(&mut ui, "account-title"), "ghost@nowhere.example");
    // What everybody has reaches this one as well.
    assert_eq!(says(&mut ui, "reach-count"), "At least 1 role in 1 of 48 projects");
}

/// Turns to another part of the page of an account.
fn part(ui: &mut Ui, name: &str) {
    ui.click_label(name);
    ui.settle();
}

#[gpui_kit::test]
fn the_page_of_a_service_account_has_its_keys_and_who_can_act_as_it(cx: &mut TestAppContext) {
    // From the access list of another project than its own.
    let mut ui = access(STAGING, FakeCloud::start(), cx);
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    part(&mut ui, "Keys");
    ui.until("the keys", |w, _| {
        w.try_find("fact-0").is_some() && w.try_find("credentials-reading").is_none()
    });
    let lines = panel(&mut ui);
    let leaked = |l: &String| l.contains(fakecloud::iam::LEAKED_KEY);
    assert!(lines.iter().any(leaked), "{lines:#?}");
    let team = line(&lines, "Group: release-team@northwind.example");
    assert!(team.contains("Service Account User"), "{team}");
    assert!(!has(&lines, "Role: "), "the roles have a part of their own");
    let asked = ui.fake.requests();
    let keys: Vec<_> = asked.iter().filter(|r| r.contains("/keys")).collect();
    assert!(!keys.is_empty());
    assert!(keys.iter().all(|r| r.contains("ci-deployer")), "only its own keys");
    // A person has no keys here.
    ui.click("path-iam-pages");
    page_of(&mut ui, "jonas.petit");
    assert!(ui.shows("Roles") && ui.shows("Changes") && !ui.shows("Keys"));
}

#[gpui_kit::test]
fn keys_on_the_page_of_an_account_that_can_not_be_read_are_said(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/keys", FaultKind::Forbidden));
    let mut ui = access(PROD, fake, cx);
    page_of(&mut ui, "ci-deployer");
    part(&mut ui, "Keys");
    ui.until("what is missing", |w, _| w.try_find("credentials-missing").is_some());
    let lines = panel(&mut ui);
    assert!(!lines.iter().any(|l| l.contains("No keys")), "{lines:#?}");
    ui.fake.clear_faults();
    ui.click("credentials-again");
    ui.until("everything", |w, _| w.try_find("credentials-missing").is_none());
    let lines = panel(&mut ui);
    assert!(
        lines.iter().any(|l| l.contains(fakecloud::iam::LEAKED_KEY)),
        "{lines:#?}"
    );
}

#[gpui_kit::test]
fn an_account_that_is_not_in_its_project_is_said_to_be_gone(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "old-robot@northwind-prod-4481.iam.gserviceaccount.com");
    ui.click("open-typed");
    all_read(&mut ui);
    part(&mut ui, "Keys");
    ui.until_text("Not in its project");
}

#[gpui_kit::test]
fn the_page_of_an_account_has_what_it_changed_and_what_was_changed_about_it(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    page_of(&mut ui, INTRUDER);
    part(&mut ui, "Changes");
    searched(&mut ui);
    let lines = lines_of(&mut ui);
    // By the account, and to it by another.
    assert!(
        lines.iter().any(|l| l.contains(INTRUDER) && l.contains("Made a key")),
        "{lines:#?}"
    );
    let given = change(&mut ui, &["Gave Owner to", INTRUDER]);
    assert!(given.contains("ci-deployer"), "{given}");
    assert!(lines.iter().all(|l| l.contains(INTRUDER)), "{lines:#?}");
    // Only the logs of this project and above it were searched.
    assert!(ui.shows("not those of other projects"));
}

#[gpui_kit::test]
fn an_expired_login_stops_the_reading_of_the_projects(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    opened(&mut ui, "ci-deployer");
    ui.fake.fault(Fault::new("getIamPolicy", FaultKind::Expired));
    ui.click("open-account");
    ui.until_text("session has expired");
    let asked = ui.fake.requests();
    let tried = asked.iter().filter(|r| r.contains("-services-")).count();
    assert!(tried < 20, "{tried} requests");
    // The login is asked for above the page, which stays.
    assert!(ui.find("trouble").is_some());
    // Only what the list knew is there, and it is not called everything.
    assert_eq!(says(&mut ui, "reach-count"), "At least 2 roles in 1 of 48 projects");
    ui.fake.clear_faults();
    ui.click("reach-go-on");
    all_read(&mut ui);
    find_role(&mut ui, "editor");
    assert_eq!(rows(&mut ui), [PROD, STAGING]);
}

#[gpui_kit::test]
fn a_refresh_elsewhere_makes_the_next_page_of_an_account_read_anew(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let staging = |ui: &Ui| {
        let asked = ui.fake.requests();
        let policy = format!("projects/{STAGING}:getIamPolicy");
        asked.iter().filter(|r| r.contains(&policy)).count()
    };
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    assert_eq!(staging(&ui), 1);
    ui.click("path-iam-pages");
    page_of(&mut ui, "jonas.petit");
    all_read(&mut ui);
    assert_eq!(staging(&ui), 1, "what was read serves every account");
    ui.press("cmd-[");
    assert!(ui.find("access-count").is_some());
    ui.press("cmd-r");
    loaded(&mut ui);
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    assert_eq!(staging(&ui), 2);
}

#[gpui_kit::test]
fn the_page_of_an_account_opens_from_every_list(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "ci-deployer");
    from_menu(
        &mut ui,
        &format!("{DEPLOYER}, serviceAccount:{DEPLOYER}"),
        "Open the account",
    );
    ui.until("the page", |w, _| w.try_find("reach-count").is_some());
    ui.press("cmd-[");
    ui.click_role(Role::Tab, "Service accounts");
    read(&mut ui);
    ui.press("down");
    ui.press("cmd-enter");
    ui.until("the page", |w, _| w.try_find("reach-count").is_some());
    // It leads back to the list that it was opened from.
    assert_eq!(says(&mut ui, "path-iam-pages"), "Service accounts");
    ui.press("cmd-[");
    assert!(ui.find("accounts-count").is_some());
    ui.click_role(Role::Tab, "Changes");
    searched(&mut ui);
    open_change(&mut ui, &["Made a key", INTRUDER]);
    ui.click("open-account");
    ui.until("the page", |w, _| w.try_find("reach-count").is_some());
    assert_eq!(says(&mut ui, "account-title"), INTRUDER);
}

// Roles

/// The permissions of the role in the panel, as far as they are on screen.
fn permissions(ui: &mut Ui) -> Vec<String> {
    ui.click_role(Role::Tab, "Permissions");
    ui.until("the permissions", |w, _| {
        w.try_find("permissions").is_some() && w.try_find("loading").is_none()
    });
    allowed(ui)
}

fn allowed(ui: &mut Ui) -> Vec<String> {
    let rows = rows(ui);
    rows.into_iter()
        .filter(|r| r.contains('.') && !r.contains(['@', ' ']))
        .collect()
}

/// The role that this person has in the project for development, in the panel.
fn made_role(ui: &mut Ui, name: &str) -> Vec<String> {
    if ui.find("iam-panel").is_some() {
        ui.click("close-panel");
    }
    ui.click_label("By role");
    opened(ui, name)
}

#[gpui_kit::test]
fn a_role_opens_from_an_account_with_what_it_allows_and_leads_back(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    opened(&mut ui, "contractors");
    click_in_panel(&mut ui, "Show this role");
    assert_eq!(says(&mut ui, "panel-title"), "Deploy helper");
    let lines = panel(&mut ui);
    assert!(has(&lines, &format!("Role: projects/{PROD}/roles/deployHelper")));
    assert!(has(&lines, "What it is for: For contractors who help with releases"));
    assert!(
        has(&lines, &format!("Made by: Somebody in the project {PROD}")),
        "{lines:#?}"
    );
    assert!(has(&lines, "Group: contractors@harbour-partners.example"), "{lines:#?}");
    let all = permissions(&mut ui);
    assert_eq!(
        all,
        ["iam.serviceAccounts.actAs", "run.services.get", "run.services.update"]
    );
    assert_eq!(says(&mut ui, "permissions-count"), "3 permissions");
    // The keyboard is in the search already.
    ui.input("run up");
    assert_eq!(allowed(&mut ui), ["run.services.update"]);
    assert_eq!(says(&mut ui, "permissions-count"), "1 of 3 permissions");
    ui.press("cmd-a");
    ui.input("zebra");
    assert!(ui.shows("No permission matches"));
    // One step back at a time: the search, the role, the panel.
    ui.press("escape");
    assert_eq!(says(&mut ui, "permissions-count"), "3 permissions");
    ui.press("escape");
    assert_eq!(says(&mut ui, "panel-title"), "contractors@harbour-partners.example");
    assert!(has(&panel(&mut ui), "Address: "), "the account again");
    ui.press("escape");
    assert!(ui.find("iam-panel").is_none());
}

#[gpui_kit::test]
fn the_keyboard_goes_through_permissions_and_not_the_list_behind(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.click_label("By role");
    opened(&mut ui, "deployHelper");
    find(&mut ui, "");
    ui.press("backspace");
    permissions(&mut ui);
    let title = says(&mut ui, "panel-title");
    ui.press("down");
    ui.press("down");
    ui.press("enter");
    assert_eq!(says(&mut ui, "panel-title"), title);
    ui.click_role(Role::Cell, "run.services.get");
    ui.press("cmd-c");
    assert_eq!(clipboard(&mut ui), "run.services.get");
    // It searches where the keyboard is.
    ui.press("cmd-f");
    ui.input("actas");
    assert_eq!(allowed(&mut ui), ["iam.serviceAccounts.actAs"]);
    // The next role stays with its permissions, and with the search.
    ui.press("alt-down");
    assert_ne!(says(&mut ui, "panel-title"), title);
    assert!(says(&mut ui, "permissions-count").contains(" of "));
    ui.click("close-panel");
    assert!(ui.find("permissions").is_none());
}

#[gpui_kit::test]
fn a_role_with_thousands_of_permissions_is_searched_at_once(cx: &mut TestAppContext) {
    let mut ui = access(fakecloud::iam::DEV, FakeCloud::start(), cx);
    made_role(&mut ui, "wholeWorkshop");
    permissions(&mut ui);
    assert_eq!(says(&mut ui, "permissions-count"), "3,000 permissions");
    ui.input("spanner.kind42");
    assert_eq!(
        allowed(&mut ui),
        ["create", "delete", "get", "list", "update"].map(|v| format!("spanner.kind42.{v}"))
    );
}

#[gpui_kit::test]
fn a_role_that_does_not_work_or_is_gone_says_so(cx: &mut TestAppContext) {
    let mut ui = access(fakecloud::iam::DEV, FakeCloud::start(), cx);
    let lines = made_role(&mut ui, "oldDeploys");
    assert!(line(&lines, "State: Deleted").contains("gives nothing"), "{lines:#?}");
    assert_eq!(permissions(&mut ui), ["run.services.update"]);
    assert!(says(&mut ui, "role-standing").contains("Deleted"));
    let lines = made_role(&mut ui, "nightShift");
    assert!(
        line(&lines, "State: Switched off").contains("gives nothing"),
        "{lines:#?}"
    );
    let lines = made_role(&mut ui, "longGone");
    let gone = line(&lines, "What it is for: Not found");
    assert!(gone.contains("deleted for good"), "{gone}");
    permissions(&mut ui);
    assert!(ui.shows("deleted for good") && !ui.shows("0 permissions"));
    // Nothing named is no proof of nothing allowed.
    made_role(&mut ui, "emptyBox");
    permissions(&mut ui);
    assert!(ui.shows("Google names no permissions for this role"));
}

#[gpui_kit::test]
fn a_role_that_can_not_be_read_says_what_is_missing(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("roles/deployHelper", FaultKind::Forbidden));
    fake.fault(Fault::new("projects/northwind-prod-4481/roles", FaultKind::Forbidden));
    let mut ui = access(PROD, fake, cx);
    opened(&mut ui, "contractors");
    click_in_panel(&mut ui, "Show this role");
    let lines = panel(&mut ui);
    assert!(has(&lines, "What it is for: Could not be read"), "{lines:#?}");
    // Whoever has it is known all the same.
    assert!(has(&lines, "Group: contractors@harbour-partners.example"));
    ui.click_role(Role::Tab, "Permissions");
    ui.until("the error", |w, _| w.try_find("permissions-error").is_some());
    assert!(ui.shows("iam.roles.get"));
    assert!(ui.find("permissions-count").is_none());
    ui.fake.clear_faults();
    ui.click_label("Try again");
    ui.until("the permissions", |w, _| w.try_find("permissions-count").is_some());
    assert_eq!(says(&mut ui, "permissions-count"), "3 permissions");
}

#[gpui_kit::test]
fn who_has_a_role_is_never_nobody_when_something_was_not_read(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
    let mut ui = access(PROD, fake, cx);
    ui.click_label("By role");
    let lines = opened(&mut ui, "roles/owner");
    let missing = line(&lines, "Others with it: Not known");
    assert!(missing.contains("inherited from the organisation northwind.example are not shown"));
    // A role that nobody has here, on the page about every project.
    ui.click_label("All");
    page_of(&mut ui, "jonas.petit");
    all_read(&mut ui);
    find_role(&mut ui, "editor");
    ui.press("down");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    click_in_panel(&mut ui, "Show this role");
    assert_eq!(says(&mut ui, "panel-title"), "Editor");
    assert!(
        ui.shows(&format!("Who has it in {PROD}")),
        "not in the project of the row"
    );
    let lines = panel(&mut ui);
    assert!(has(&lines, "Others with it: Not known"), "{lines:#?}");
}

#[gpui_kit::test]
fn a_role_that_nobody_has_here_says_where_that_was_looked_for(cx: &mut TestAppContext) {
    let shown = |refused: bool, cx: &mut TestAppContext| {
        let fake = FakeCloud::start();
        if refused {
            fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
        }
        let mut ui = access(STAGING, fake, cx);
        find(&mut ui, "priya.nand@northwind.example");
        ui.press("cmd-enter");
        ui.until("the page", |w, _| w.try_find("reach-count").is_some());
        all_read(&mut ui);
        find_role(&mut ui, "Database User");
        ui.press("down");
        ui.press("enter");
        ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
        click_in_panel(&mut ui, "Show this role");
        assert!(ui.shows(&format!("Who has it in {STAGING}")) != refused);
        panel(&mut ui)
    };
    let lines = shown(false, cx);
    let nobody = line(&lines, "Accounts: Nobody on this project or above it");
    assert!(nobody.contains("on another project"), "{nobody}");
    let lines = shown(true, cx);
    assert!(has(&lines, "Others with it: Not known"), "{lines:#?}");
    assert!(!lines.iter().any(|l| l.contains("Nobody")), "{lines:#?}");
}

#[gpui_kit::test]
fn a_role_opens_from_a_menu_a_change_and_the_keys_of_an_account(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "contractors");
    from_menu(&mut ui, "Group, outside your domains", "Show the role");
    ui.until("the role", |w, _| w.try_find("iam-panel").is_some());
    assert_eq!(says(&mut ui, "panel-title"), "Deploy helper");
    // Whoever has it has a page.
    ui.click_role(Role::Tab, "Changes");
    searched(&mut ui);
    open_change(&mut ui, &["Gave Owner to", INTRUDER]);
    click_in_panel(&mut ui, "Show this role");
    assert_eq!(says(&mut ui, "panel-title"), "Owner");
    let lines = panel(&mut ui);
    assert!(has(&lines, &format!("Person: {INTRUDER}")), "{lines:#?}");
    click_in_panel(&mut ui, "Open the account");
    ui.until("the page", |w, _| w.try_find("reach-count").is_some());
    ui.click("path-iam-pages");
    ui.click_role(Role::Tab, "Access");
    loaded(&mut ui);
    page_of(&mut ui, "ci-deployer");
    part(&mut ui, "Keys");
    ui.until("the keys", |w, _| {
        w.try_find("fact-0").is_some() && w.try_find("credentials-reading").is_none()
    });
    click_in_panel(&mut ui, "Show this role");
    assert_eq!(says(&mut ui, "panel-title"), "Service Account User");
    ui.press("escape");
    assert!(ui.find("iam-panel").is_none(), "the keys again");
    assert!(has(&panel(&mut ui), "Group: release-team@northwind.example"));
}

/// The lines of the palette for these words.
fn offered(ui: &mut Ui, words: &str) -> Vec<String> {
    if ui.find("palette-input").is_none() {
        ui.press("cmd-k");
    }
    ui.press("cmd-a");
    ui.input(words);
    ui.settle();
    ui.labels_of(Role::ListBoxOption)
}

/// Opens the palette and waits until nothing is missing in it.
fn palette(ui: &mut Ui) {
    ui.press("cmd-k");
    ui.until("everything", |w, _| w.try_find("palette-gap-0").is_none());
}

#[gpui_kit::test]
fn cmd_k_finds_accounts_service_accounts_and_roles(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    palette(&mut ui);
    let first = |ui: &mut Ui, words: &str| offered(ui, words).first().cloned().unwrap_or_default();
    assert_eq!(
        first(&mut ui, "quiet.fox"),
        format!("{INTRUDER} Person, outside your domains")
    );
    // One that no role names is in no list of who has access.
    let old = first(&mut ui, "old-importer");
    assert!(
        old.starts_with(&format!("old-importer@{PROD}.iam.gserviceaccount.com Service account")),
        "{old}"
    );
    // Before the name, which can be cut.
    assert!(old.contains("Service account, no role of its own, "), "{old}");
    // An account opens its page.
    offered(&mut ui, "quiet.fox");
    ui.press("enter");
    ui.until("its page", |w, _| w.try_find("reach-count").is_some());
    assert_eq!(says(&mut ui, "account-title"), INTRUDER);
    // A role opens beside the list, from any page.
    palette(&mut ui);
    let role = first(&mut ui, "deploy helper");
    assert_eq!(role, format!("Deploy helper Role, projects/{PROD}/roles/deployHelper"));
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("role-bar").is_some());
    assert_eq!(says(&mut ui, "panel-title"), "Deploy helper");
    ui.press("escape");
    assert!(ui.find("iam-panel").is_none());
    // The public has no page: it opens beside the list.
    palette(&mut ui);
    offered(&mut ui, "everybody on the internet");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    assert!(has(&panel(&mut ui), "Address: allUsers"));
}

#[gpui_kit::test]
fn cmd_k_lists_every_account_and_every_role_and_goes_to_the_pages(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    palette(&mut ui);
    let all = |ui: &mut Ui, way: &str| {
        offered(ui, way);
        ui.press("enter");
        ui.settle();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..60 {
            seen.extend(ui.labels_of(Role::ListBoxOption));
            ui.press("down");
            ui.settle();
        }
        ui.press("escape");
        seen
    };
    let accounts = all(&mut ui, "find an account");
    assert!(accounts.iter().any(|a| a.starts_with(INTRUDER)), "{accounts:#?}");
    assert!(accounts.iter().any(|a| a.starts_with("old-importer@")), "{accounts:#?}");
    assert!(!accounts.iter().any(|a| a.contains(" Role, ")), "{accounts:#?}");
    let roles = all(&mut ui, "find a role");
    assert_eq!(roles.len(), 19, "{roles:#?}");
    offered(&mut ui, "changes to access");
    ui.press("enter");
    ui.until("the changes", |w, _| w.try_find("search-changes").is_some());
}

#[gpui_kit::test]
fn cmd_k_opens_an_address_that_nothing_here_names(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    palette(&mut ui);
    // Still being typed: the account that is here stays in sight.
    let lines = offered(&mut ui, "quiet.fox.8841@mailbox.ex");
    assert!(lines[0].starts_with(INTRUDER), "{lines:?}");
    let lines = offered(&mut ui, "ghost@nowhere.example");
    assert_eq!(
        lines,
        ["Open the page of ghost@nowhere.example Reads its roles in every project"]
    );
    ui.press("enter");
    ui.until("the page", |w, _| w.try_find("reach-count").is_some());
    assert_eq!(says(&mut ui, "account-title"), "ghost@nowhere.example");
}

#[gpui_kit::test]
fn cmd_k_says_why_an_account_or_a_role_can_be_missing(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
    fake.fault(Fault::new("/serviceAccounts?", FaultKind::Forbidden));
    let mut ui = access(PROD, fake, cx);
    ui.press("cmd-k");
    ui.until("the refusal", |w, _| {
        let gap = w.try_find("palette-gap-0");
        gap.and_then(|g| g.label().map(str::to_string))
            .is_some_and(|l| l.contains("iam.serviceAccounts.list"))
    });
    let gap = says(&mut ui, "palette-gap-0");
    assert!(gap.contains("resourcemanager.organizations.getIamPolicy"), "{gap}");
    assert!(gap.contains("The service accounts of this project: not read"), "{gap}");
    ui.press("escape");
    // The next time it asks again. Without the organisation, nobody is said to have nothing.
    ui.fake.clear_faults();
    ui.press("cmd-k");
    ui.until("the service accounts", |w, _| {
        let gap = w.try_find("palette-gap-0");
        gap.and_then(|g| g.label().map(str::to_string))
            .is_some_and(|l| !l.contains("service accounts"))
    });
    let old = offered(&mut ui, "old-importer").remove(0);
    assert!(old.contains("Service account") && !old.contains("no role"), "{old}");
}

#[gpui_kit::test]
fn cmd_k_says_when_who_has_access_is_not_read_yet_or_was_refused(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(OWN, FaultKind::Slow(60_000)));
    let mut ui = opening(PROD, fake, cx);
    ui.press("cmd-k");
    ui.until_text("Who has access to this project: still being read");
    let fake = FakeCloud::start();
    fake.fault(Fault::new(OWN, FaultKind::Forbidden));
    let mut ui = opening(PROD, fake, cx);
    ui.until("the error", |w, _| w.try_find("access-error").is_some());
    ui.press("cmd-k");
    ui.until_text("Who has access to this project: not read");
}

#[gpui_kit::test]
fn cmd_k_says_once_that_the_session_expired(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("", FaultKind::Expired));
    let mut ui = opening(PROD, fake, cx);
    ui.press("cmd-k");
    ui.until("the reason", |w, _| {
        let gap = w.try_find("palette-gap-0");
        gap.and_then(|g| g.label().map(str::to_string))
            .is_some_and(|l| l.contains("expired"))
    });
    let gap = says(&mut ui, "palette-gap-0");
    assert!(gap.starts_with("Accounts and roles can be missing here."), "{gap}");
    assert_eq!(gap.matches("expired").count(), 1, "{gap}");
}

#[gpui_kit::test]
fn after_a_failed_refresh_nobody_is_said_to_have_nothing(cx: &mut TestAppContext) {
    for (path, what) in [(ABOVE, "The roles from above"), (OWN, "The roles of")] {
        let mut ui = access(PROD, FakeCloud::start(), cx);
        palette(&mut ui);
        let old = offered(&mut ui, "old-importer").remove(0);
        assert!(old.contains("no role of its own"), "{old}");
        ui.press("escape");
        ui.press("escape");
        ui.fake.fault(Fault::new(path, FaultKind::Unavailable));
        ui.press("cmd-r");
        ui.until("the old rows with their age", |w, _| {
            w.try_find("above-stale").is_some() || w.try_find("access-stale").is_some()
        });
        ui.press("cmd-k");
        ui.until("why something can be missing", |w, _| {
            let gap = w.try_find("palette-gap-0");
            gap.and_then(|g| g.label().map(str::to_string))
                .is_some_and(|l| l.contains(what) && l.contains("could not be read again"))
        });
        let gap = says(&mut ui, "palette-gap-0");
        assert_eq!(gap.matches("could not be read again").count(), 1, "{gap}");
        let old = offered(&mut ui, "old-importer").remove(0);
        assert!(!old.contains("no role"), "{old}");
        ui.press("escape");
        ui.press("escape");
        // The panel lists what was read then, and doesn't call it everything.
        let lines = opened(&mut ui, "quiet.fox");
        assert!(lines.iter().any(|l| l.contains(what)), "{lines:#?}");
    }
}

/// Goes there with Tab alone.
fn tab_to(ui: &mut Ui, what: &str) {
    let mut seen = vec![];
    for _ in 0..50 {
        let on = ui.keyboard_on().unwrap_or_default();
        if on == what {
            return;
        }
        seen.push(on);
        ui.press("tab");
    }
    panic!("Tab never reaches {what}: {seen:#?}");
}

/// Goes to another tab with the arrows, which only move, and chooses it.
fn choose(ui: &mut Ui, arrows: &[&str]) {
    arrows.iter().for_each(|key| ui.press(key));
    ui.press("enter");
    ui.settle();
}

#[gpui_kit::test]
fn a_round_through_the_tool_without_the_mouse(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    // The keyboard is in the search from the start.
    ui.input("quiet.fox");
    ui.press("down");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    ui.press("escape");
    assert!(ui.find("iam-panel").is_none());
    ui.press("escape");
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
    // The ways of looking, and what is worth a look.
    tab_to(&mut ui, "Tab All");
    choose(&mut ui, &["right", "right"]);
    ui.until("a row for each role", |w, _| {
        w.try_find("panel").is_none() && support::shows(w, "Owner")
    });
    assert!(rows(&mut ui).contains(&"Owner".to_string()));
    choose(&mut ui, &["left", "left"]);
    tab_to(&mut ui, "Button Public: 1");
    ui.press("enter");
    ui.settle();
    assert_eq!(rows(&mut ui).len(), 1);
    ui.press("escape");
    ui.settle();
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
    // The other pages, where the search has the keyboard again.
    tab_to(&mut ui, "Tab Access");
    choose(&mut ui, &["right"]);
    read(&mut ui);
    ui.press("cmd-f");
    ui.input("ci-deployer");
    ui.press("down");
    ui.press("cmd-enter");
    ui.until("its page", |w, _| w.try_find("reach-count").is_some());
    tab_to(&mut ui, "Tab Roles");
    choose(&mut ui, &["right"]);
    ui.until_label("The keys of the account and who can act as it");
    ui.press("cmd-[");
    read(&mut ui);
    tab_to(&mut ui, "Tab Service accounts");
    choose(&mut ui, &["right"]);
    searched(&mut ui);
    tab_to(&mut ui, "Tab 7 days");
    choose(&mut ui, &["right"]);
    ui.until_text("in the last 30 days");
    tab_to(&mut ui, "Tab Everything");
    choose(&mut ui, &["right"]);
    ui.press("cmd-f");
    ui.press("down");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    // The menu of a row has all that its buttons do.
    ui.press("escape");
    tab_to(&mut ui, "Grid Changes");
    ui.press("shift-f10");
    ui.until("the menu", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
}

#[gpui_kit::test]
fn every_key_of_the_tool_is_in_the_list_of_shortcuts_and_in_the_document(cx: &mut TestAppContext) {
    let shortcuts = gcloud_ui::tools::iam::INFO.shortcuts;
    let ui = access(PROD, FakeCloud::start(), cx);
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
            context.contains("Iam").then(|| (held + &key.key, context))
        });
        ours.collect()
    });
    assert!(bound.len() > 10, "{bound:?}");
    let listed: Vec<String> = shortcuts.iter().map(|s| s.keys.to_string()).collect();
    for (keys, context) in &bound {
        assert!(listed.contains(keys), "{keys} in {context} is not in {listed:?}");
    }
    let document = include_str!("../../../docs/tools/iam.md");
    let part = document
        .split("## Shortcuts")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    for s in shortcuts {
        let words = s.keys.split('-').map(|k| match k {
            "cmd" => "Cmd".to_string(),
            "alt" => "Option".into(),
            "escape" => "Esc".into(),
            other => other[..1].to_uppercase() + &other[1..],
        });
        let words = words.collect::<Vec<_>>().join("+");
        assert!(part.contains(&words), "{words} is not in the document");
    }
}

/// Opens the app again with what it had written down.
fn restarted<'a>(mut ui: Ui<'a>) -> Ui<'a> {
    let kept = ui.settings();
    // It writes them to a file and reads them from there.
    Ui::start(kept, None, FakeCloud::start(), ui.cx)
}

fn written(ui: &mut Ui, id: &str) -> String {
    let value = ui.find(id).and_then(|e| e.value().map(|v| v.to_string()));
    value.unwrap_or_default()
}

fn switch(ui: &mut Ui, project: &str) {
    ui.press("cmd-p");
    ui.input(project);
    ui.press("enter");
    assert_eq!(ui.project().as_deref(), Some(project));
}

#[gpui_kit::test]
fn the_way_of_looking_comes_back_after_a_restart_and_says_that_it_hides_something(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.click_label("By account");
    find(&mut ui, "in");
    let searched = rows(&mut ui);
    ui.click_label("Outside your domains: 16");
    let (before, said) = (rows(&mut ui), count(&mut ui));
    assert!(before.len() < searched.len(), "{searched:?} {before:?}");
    assert!(!before.is_empty() && said.contains(" of 24 accounts"), "{said}");
    let mut ui = restarted(ui);
    loaded(&mut ui);
    assert_eq!((rows(&mut ui), count(&mut ui)), (before, said));
    assert_eq!(written(&mut ui, "search-access"), "in");
    // Two steps back to the whole list, which is remembered too.
    ui.press("escape");
    ui.press("escape");
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
    let mut ui = restarted(ui);
    loaded(&mut ui);
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
}

#[gpui_kit::test]
fn service_accounts_and_changes_come_back_as_they_were_left(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let look = ui
        .labels_of(Role::Button)
        .into_iter()
        .find(|l| l.starts_with("Keys older than"));
    ui.click_label(&look.expect("the filter for old keys"));
    ui.settle();
    let before = rows(&mut ui);
    let mut ui = restarted(ui);
    read(&mut ui);
    assert_eq!(rows(&mut ui), before);
    ui.click_role(Role::Tab, "Changes");
    searched(&mut ui);
    look_for(&mut ui, "mara.lindqvist");
    ui.click_role(Role::Tab, "Keys");
    ui.click_role(Role::Tab, "30 days");
    searched(&mut ui);
    let before = (says(&mut ui, "changes-count"), lines_of(&mut ui));
    assert!(before.0.contains("in the last 30 days"), "{}", before.0);
    let mut ui = restarted(ui);
    searched(&mut ui);
    assert_eq!((says(&mut ui, "changes-count"), lines_of(&mut ui)), before);
    assert_eq!(written(&mut ui, "search-changes"), "mara.lindqvist");
}

#[gpui_kit::test]
fn the_page_of_an_account_comes_back_and_leads_back_to_where_it_was_opened(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    ui.press("cmd-f");
    ui.input("ci-deployer");
    ui.press("down");
    ui.press("cmd-enter");
    ui.until("its page", |w, _| w.try_find("reach-count").is_some());
    part(&mut ui, "Keys");
    let keys = "The keys of the account and who can act as it";
    ui.until_label(keys);
    let mut ui = restarted(ui);
    ui.until_label(keys);
    assert!(ui.shows(&email("ci-deployer")));
    ui.press("cmd-[");
    read(&mut ui);
    assert_eq!(rows(&mut ui).len(), 1, "with its search");
    // The page that was left doesn't come back.
    let mut ui = restarted(ui);
    read(&mut ui);
    assert!(ui.find("search-accounts").is_some());
}

#[gpui_kit::test]
fn a_late_answer_of_a_project_that_was_left_never_shows_in_the_next(cx: &mut TestAppContext) {
    /// What stands on every page.
    fn all(ui: &mut Ui) -> Vec<(String, Vec<String>)> {
        let mut out = vec![];
        for (tab, wait) in [
            ("Access", loaded as fn(&mut Ui)),
            ("Service accounts", read),
            ("Changes", searched),
        ] {
            ui.click_role(Role::Tab, tab);
            wait(ui);
            out.push((
                says(ui, &format!("{}-count", tab.to_lowercase().replace("service ", ""))),
                rows(ui),
            ));
        }
        ui.click_role(Role::Tab, "Access");
        out
    }
    let mut ui = access(STAGING, FakeCloud::start(), cx);
    let right = all(&mut ui);
    let slow = || Fault::new("northwind-prod-4481", FaultKind::Slow(700));
    for page in ["Access", "Service accounts", "Changes"] {
        ui.fake.fault(slow());
        let before = ui.fake.count(PROD);
        switch(&mut ui, PROD);
        ui.click_role(Role::Tab, page);
        ui.settle();
        let sent = std::time::Instant::now();
        while ui.fake.count(PROD) == before {
            assert!(sent.elapsed().as_secs() < 5, "nothing was asked for {page}");
            ui.settle();
        }
        switch(&mut ui, STAGING);
        assert_eq!(all(&mut ui), right, "right after {page}");
        std::thread::sleep(std::time::Duration::from_millis(900));
        assert_eq!(all(&mut ui), right, "long after {page}");
        ui.fake.clear_faults();
    }
}

#[gpui_kit::test]
fn five_thousand_roles_scroll_and_search_without_waiting(cx: &mut TestAppContext) {
    support::alone();
    let mut ui = access(fakecloud::iam::MANY, FakeCloud::start(), cx);
    assert_eq!(count(&mut ui), "5,004 roles, 1,254 accounts");
    // Each step draws the whole window, in a build without optimisation. The middle one counts, so
    // that other work on this computer does not decide.
    let middle = |ui: &mut Ui, keys: &mut dyn Iterator<Item = &str>, typed: bool| {
        let mut steps: Vec<_> = keys
            .map(|key| {
                let started = std::time::Instant::now();
                if typed {
                    ui.input(key)
                } else {
                    ui.press(key)
                }
                started.elapsed()
            })
            .collect();
        steps.sort();
        steps[steps.len() / 2].as_millis()
    };
    ui.click_label("colleague.0000@northwind.example");
    let first = rows(&mut ui);
    let scroll = middle(&mut ui, &mut std::iter::repeat_n("pagedown", 31), false);
    let now = rows(&mut ui);
    assert!(
        !now.iter().any(|r| first.contains(r)),
        "the list did not scroll: {now:?}"
    );
    ui.click("search-access");
    let typing = middle(&mut ui, &mut "colleague.0123".split("").filter(|c| !c.is_empty()), true);
    assert_eq!(count(&mut ui), "4 of 5,004 roles");
    eprintln!("a page took {scroll} ms, a letter {typing} ms");
    assert!(
        scroll < 100 && typing < 100,
        "a page took {scroll} ms, a letter {typing} ms"
    );
}

#[gpui_kit::test]
fn the_web_console_opens_at_the_same_page(cx: &mut TestAppContext) {
    fn leads(ui: &mut Ui) -> String {
        ui.press("cmd-shift-o");
        ui.cx.opened_url().unwrap()
    }
    let admin = |page: &str| format!("https://console.cloud.google.com/iam-admin/{page}?project={PROD}");
    let mut ui = access(PROD, FakeCloud::start(), cx);
    assert_eq!(leads(&mut ui), admin("iam"));
    ui.click_role(Role::Tab, "Service accounts");
    read(&mut ui);
    assert_eq!(leads(&mut ui), admin("serviceaccounts"));
    ui.click_role(Role::Tab, "Changes");
    searched(&mut ui);
    let url = leads(&mut ui);
    assert!(
        url.starts_with("https://console.cloud.google.com/logs/query;query="),
        "{url}"
    );
    assert!(url.contains("SetIamPolicy") && url.ends_with(PROD), "{url}");
    // The page of one account, and its parts.
    ui.click_role(Role::Tab, "Access");
    page_of(&mut ui, "ci-deployer");
    assert_eq!(leads(&mut ui), admin("iam"));
    part(&mut ui, "Keys");
    ui.until_label("The keys of the account and who can act as it");
    assert_eq!(leads(&mut ui), admin("serviceaccounts"));
    part(&mut ui, "Changes");
    searched(&mut ui);
    assert!(leads(&mut ui).contains("ci-deployer"));
}

#[gpui_kit::test]
fn the_tool_only_asks_and_never_changes_anything(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    opened(&mut ui, "quiet.fox");
    ui.click_role(Role::Tab, "Service accounts");
    read(&mut ui);
    account(&mut ui, "ci-deployer");
    ui.click_role(Role::Tab, "Changes");
    searched(&mut ui);
    ui.click_role(Role::Tab, "Access");
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    for name in ["Keys", "Changes"] {
        part(&mut ui, name);
        ui.settle();
    }
    searched(&mut ui);
    ui.press("cmd-k");
    ui.settle();
    let asked = ui.fake.requests();
    assert!(asked.len() > 50, "{}", asked.len());
    // These are sent with a body, and only read.
    // The last asks whether the person may see one kind of log. Logs can ask it at any moment.
    let reads = [":getAncestry", ":getIamPolicy", "entries:list", ":testIamPermissions"];
    for line in &asked {
        let (method, rest) = line.split_once(' ').unwrap();
        let path = rest.split([' ', '?', '\n']).next().unwrap();
        let fine = method == "GET" || (method == "POST" && reads.iter().any(|r| path.ends_with(r)));
        assert!(fine, "{line}");
    }
}

/// Asks again and waits for the end, with this on screen.
fn asked_again(ui: &mut Ui, id: &'static str) {
    ui.press("cmd-r");
    ui.until(id, |w, _| {
        w.try_find(id).is_some() && w.try_find("refreshing").is_none() && w.try_find("reach-reading").is_none()
    });
}

#[gpui_kit::test]
fn the_page_of_an_account_keeps_its_roles_when_a_refresh_fails(cx: &mut TestAppContext) {
    for kind in [FaultKind::Unavailable, FaultKind::Forbidden] {
        let mut ui = access(PROD, FakeCloud::start(), cx);
        page_of(&mut ui, "ci-deployer");
        all_read(&mut ui);
        let before = says(&mut ui, "reach-count");
        let known = rows(&mut ui);
        ui.fake.fault(Fault::new("getIamPolicy", kind));
        // Two projects are always refused, and stand in the same bar.
        asked_again(&mut ui, "reach-gaps");
        assert_eq!(says(&mut ui, "reach-count"), before);
        assert_eq!(rows(&mut ui), known);
        let bar = says(&mut ui, "reach-gaps");
        assert!(
            bar.contains("could not be read again") && bar.contains("are from"),
            "{bar}"
        );
        // The panel doesn't call it everything either.
        find_role(&mut ui, "editor northwind-prod");
        ui.press("down");
        ui.press("enter");
        ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
        let lines = panel(&mut ui);
        assert!(
            lines.iter().any(|l| l.contains("could not be read again")),
            "{lines:#?}"
        );
        // Asked again, only those that failed.
        ui.fake.clear_faults();
        ui.click("reach-again");
        ui.until("the new answer", |w, _| w.try_find("reach-gaps").is_none());
        all_read(&mut ui);
        ui.click("search-reach");
        ui.press("cmd-a");
        ui.press("backspace");
        assert_eq!(says(&mut ui, "reach-count"), before);
    }
}

#[gpui_kit::test]
fn the_page_of_an_account_starts_with_what_the_list_knows(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    minutes_pass(&mut ui, 5);
    ui.fake.fault(Fault::new("getIamPolicy", FaultKind::Unavailable));
    page_of(&mut ui, INTRUDER);
    all_read(&mut ui);
    let lines = ui.labels_of(Role::Cell).join(" | ");
    assert!(lines.contains("Owner"), "{lines}");
    assert!(!ui.shows("Roles not known"));
    let bar = says(&mut ui, "reach-gaps");
    assert!(bar.contains("could not be read again and are from"), "{bar}");
    // One reason is said once.
    assert_eq!(bar.matches("Google Cloud had a problem").count(), 1, "{bar}");
    assert_eq!(says(&mut ui, "read-at"), "Read 5 minutes ago");
    // Who it is was known as well.
    assert!(!ui.shows("Person or group"));
    // The same when only the project can't be read again.
    ui.fake.clear_faults();
    ui.fake.fault(Fault::new(
        &format!("projects/{PROD}:getIamPolicy"),
        FaultKind::Unavailable,
    ));
    ui.click("reach-again");
    all_read(&mut ui);
    assert_eq!(says(&mut ui, "read-at"), "Read 5 minutes ago");
    assert!(ui.labels_of(Role::Cell).join(" | ").contains("Owner"));
}

#[gpui_kit::test]
fn an_account_of_which_nothing_could_be_read_is_not_known(cx: &mut TestAppContext) {
    // From the service accounts, which are there also when no role can be read.
    let fake = FakeCloud::start();
    fake.fault(Fault::new("getIamPolicy", FaultKind::Forbidden));
    let mut ui = opening(PROD, fake, cx);
    ui.click_role(Role::Tab, "Service accounts");
    account(&mut ui, "ci-deployer");
    ui.click("open-account");
    ui.until("the page of the account", |w, _| w.try_find("reach-count").is_some());
    all_read(&mut ui);
    assert_eq!(says(&mut ui, "reach-count"), "Roles not known");
    assert!(!ui.shows("No roles"));
}

#[gpui_kit::test]
fn a_level_that_can_not_be_read_again_keeps_its_roles(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Unavailable));
    asked_again(&mut ui, "above-older");
    let bar = says(&mut ui, "above-older");
    assert!(
        bar.contains("northwind.example") && bar.contains("could not be read again") && bar.contains("are from"),
        "{bar}"
    );
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
    // A second failure doesn't make them younger or lose them.
    asked_again(&mut ui, "above-older");
    assert_eq!(says(&mut ui, "above-older"), bar);
    let lines = opened(&mut ui, "mara");
    assert!(
        lines.iter().any(|l| l.contains("could not be read again")),
        "{lines:#?}"
    );
    ui.press("escape");
    // What is exported says it as well.
    ui.click("export");
    ui.until_text("The list is not complete");
    ui.fake.clear_faults();
    ui.click("above-again");
    ui.until("the new answer", |w, _| w.try_find("above-older").is_none());
}

#[gpui_kit::test]
fn one_reason_for_everything_is_said_once(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new("getIamPolicy", FaultKind::Quota));
    asked_again(&mut ui, "access-stale");
    assert!(ui.find("above-older").is_none() && ui.find("above-stale").is_none());
    ui.fake.clear_faults();
    ui.click("access-stale-action");
    ui.until("the new answer", |w, _| w.try_find("access-stale").is_none());
    loaded(&mut ui);
    assert!(ui.find("above-older").is_none());
}

#[gpui_kit::test]
fn an_exposed_key_is_not_forgotten_when_a_refresh_fails(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let exposed = says(&mut ui, "look-exposed");
    ui.fake
        .fault(Fault::new("serviceAccounts/ci-deployer", FaultKind::Unavailable));
    asked_again(&mut ui, "keys-older");
    let bar = says(&mut ui, "keys-older");
    assert!(
        bar.contains(&email("ci-deployer")) && bar.contains("could not be read again") && bar.contains("are from"),
        "{bar}"
    );
    assert_eq!(says(&mut ui, "look-exposed"), exposed);
    assert_eq!(says(&mut ui, "accounts-count"), "8 service accounts, 7 keys");
    let row = cells(&mut ui, "ci-deployer");
    cell(&row[1], "On, with an exposed key", "could not be read again");
    // One without a warning says as well that it is from before.
    ui.fake.clear_faults();
    ui.fake
        .fault(Fault::new("serviceAccounts/report-builder", FaultKind::Unavailable));
    asked_again(&mut ui, "keys-older");
    let row = cells(&mut ui, "report-builder");
    cell(&row[1], "On", "could not be read again");
    let lines = account(&mut ui, "report-builder");
    let keys = line(&lines, "Keys that people made");
    assert!(keys.contains("could not be read again"), "{keys}");
    ui.press("escape");
    ui.fake.clear_faults();
    ui.click("keys-again");
    ui.until("the new answer", |w, _| w.try_find("keys-older").is_none());
}

#[gpui_kit::test]
fn a_part_of_the_unique_number_finds_no_account_but_the_whole_number_does(cx: &mut TestAppContext) {
    let mut ui = accounts(PROD, FakeCloud::start(), cx);
    read(&mut ui);
    let lines = account(&mut ui, "backup-sync");
    let number = line(&lines, "Unique number")
        .split_whitespace()
        .last()
        .unwrap()
        .to_string();
    ui.press("escape");
    search(&mut ui, &number[..number.len() - 1]);
    ui.until_text("No service account matches");
    search(&mut ui, &number);
    ui.until("the account", |w, _| support::shows(w, &email("backup-sync")));
}

#[gpui_kit::test]
fn the_menu_of_the_row_opens_on_the_panel_when_that_covers_the_list(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let size = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, size);
    for page in ["Access", "Changes"] {
        ui.click_role(Role::Tab, page);
        if page == "Access" {
            find(&mut ui, "quiet");
        } else {
            searched(&mut ui);
            look_for(&mut ui, "quiet");
        }
        ui.press("down");
        ui.press("enter");
        ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
        // From the search, and from the panel itself.
        for from in ["search", "panel"] {
            if from == "panel" {
                tab_to(&mut ui, "List Everything about this line");
            }
            ui.press("shift-f10");
            ui.until("the menu", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
            // It goes, and the panel stays with the keyboard where it was.
            ui.press("escape");
            ui.until("no menu", |w, _| w.find_all_by_role(Role::MenuItem).is_empty());
            assert!(ui.find("iam-panel").is_some(), "{page}, {from}");
        }
        ui.press("shift-f10");
        ui.click_label("Copy the row");
        let copied = ui.cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        assert!(copied.contains(INTRUDER), "{page}: {copied}");
        ui.press("escape");
        ui.until("the list", |w, _| w.try_find("iam-panel").is_none());
    }
}

#[gpui_kit::test]
fn the_menu_of_the_row_opens_while_the_keyboard_is_in_the_search(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.press("cmd-f");
    // Nothing is selected, so there is no menu.
    ui.press("shift-f10");
    ui.press("down");
    ui.press("down");
    ui.press("shift-f10");
    ui.until("the menu", |w, _| !w.find_all_by_role(Role::MenuItem).is_empty());
    ui.press("escape");
    ui.press("down");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
}

#[gpui_kit::test]
fn back_works_by_keyboard_when_the_keys_of_an_account_can_not_be_read(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("serviceAccounts", FaultKind::Forbidden));
    let mut ui = access(PROD, fake, cx);
    page_of(&mut ui, "ci-deployer");
    part(&mut ui, "Keys");
    ui.until("the reason", |w, _| w.try_find("credentials-error").is_some());
    ui.press("cmd-[");
    loaded(&mut ui);
}

/// Writes this in the search and waits until the panel is gone.
fn the_panel_goes(ui: &mut Ui, text: &str) {
    ui.press("cmd-f");
    ui.press("cmd-a");
    ui.input(text);
    ui.until("no panel", |w, _| w.try_find("iam-panel").is_none());
}

#[gpui_kit::test]
fn the_panel_never_shows_another_account_than_the_search_finds(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    opened(&mut ui, "ci-deployer");
    // Still in the list, so it stays.
    ui.press("cmd-f");
    ui.press("cmd-a");
    ui.input("ci-dep");
    ui.settle();
    assert!(ui.shows("ci-deployer") && ui.find("iam-panel").is_some());
    the_panel_goes(&mut ui, "nobody@nowhere.example");
    // A filter leaves things out as well.
    ui.press("cmd-a");
    ui.press("backspace");
    opened(&mut ui, "jonas.petit");
    ui.press("cmd-f");
    ui.press("cmd-a");
    ui.press("backspace");
    assert!(ui.find("iam-panel").is_some());
    ui.click("look-public");
    ui.until("no panel", |w, _| w.try_find("iam-panel").is_none());

    ui.click_role(Role::Tab, "Service accounts");
    read(&mut ui);
    account(&mut ui, "backup-sync");
    the_panel_goes(&mut ui, "ci-deployer");
}

#[gpui_kit::test]
fn the_panel_of_a_change_and_of_a_role_goes_when_the_search_leaves_it_out(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    ui.press("down");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    the_panel_goes(&mut ui, "nobody@nowhere.example");

    ui.click_role(Role::Tab, "Access");
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    ui.press("down");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    the_panel_goes(&mut ui, "no such project");
}

#[gpui_kit::test]
fn what_the_palette_opens_stands_in_the_list_too(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    find(&mut ui, "ci-deployer");
    offered(&mut ui, "roles/browser");
    ui.press("enter");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    assert!(count(&mut ui).starts_with("26 roles"), "the search is empty again");
}

#[gpui_kit::test]
fn the_filter_for_strangers_says_whose_domain_counts_as_the_own_one(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    assert!(ui.find("own-domains").is_none());
    ui.click("look-outside");
    let said = says(&mut ui, "own-domains");
    assert!(said.contains("example.com") && said.contains("Settings"), "{said}");
    ui.click("set-domains");
    ui.click("new-domain");
    ui.input("northwind.example");
    ui.press("enter");
    ui.press("escape");
    // They are set by hand now, so there is nothing to explain.
    ui.until("the hint is gone", |w, _| w.try_find("own-domains").is_none());
    assert_eq!(says(&mut ui, "look-outside"), "Outside your domains: 3");
}

/// The cells of one line of a file. No cell in these tests has a quote in it.
fn values(line: &str) -> Vec<String> {
    let (mut all, mut quoted) = (vec![String::new()], false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => all.push(String::new()),
            _ => all.last_mut().unwrap().push(c),
        }
    }
    all
}

#[gpui_kit::test]
fn service_accounts_are_exported_with_every_key(cx: &mut TestAppContext) {
    let mut ui = accounts(PROD, FakeCloud::start(), cx);
    read(&mut ui);
    let shown = rows(&mut ui).len();
    let (name, lines) = exported(&mut ui);
    assert_eq!(name, format!("Service accounts of {PROD}.csv"));
    assert!(
        lines[0].starts_with("Account,Name,State,Key,State of the key"),
        "{}",
        lines[0]
    );
    let mut all: Vec<String> = lines[1..].iter().map(|l| values(l)[0].clone()).collect();
    assert!(all.len() > shown, "one line for each key");
    all.dedup();
    assert_eq!(all.len(), shown);
    let text = lines.join("\n");
    assert!(text.contains("No recorded use") && text.contains("Found in public") && text.contains("No keys"));
    assert!(!text.contains("Not complete"));
}

#[gpui_kit::test]
fn a_file_of_service_accounts_says_which_keys_it_misses(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    for at in ["%40", "@"] {
        let keys = format!("ci-deployer{at}{PROD}.iam.gserviceaccount.com{KEYS_OF}");
        fake.fault(Fault::new(&keys, FaultKind::Forbidden));
    }
    let mut ui = accounts(PROD, fake, cx);
    ui.until("the missing keys", |w, _| w.try_find("keys-missing").is_some());
    let (name, lines) = exported(&mut ui);
    assert!(name.ends_with(", not complete.csv"), "{name}");
    let line = lines.iter().find(|l| l.starts_with("ci-deployer@")).unwrap();
    assert!(values(line)[3].starts_with("Not known"), "{line}");
    let last = lines.last().unwrap();
    assert!(
        last.contains("Not complete") && last.contains("could not be read"),
        "{last}"
    );
}

#[gpui_kit::test]
fn changes_are_exported_with_who_what_and_from_where(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    let (name, lines) = exported(&mut ui);
    assert_eq!(name, format!("Changes in {PROD}, last 7 days.csv"));
    assert!(
        lines[0].starts_with("When,Who,What was done,Result,Gave or took,Role"),
        "{}",
        lines[0]
    );
    let (shown, first) = (rows(&mut ui).len(), values(&lines[1]));
    assert!(lines.len() > 3 && shown > 3);
    // The changes are made up to lie just before now: a year written here ran out.
    let ago = |days| {
        let at = time::OffsetDateTime::now_utc() - time::Duration::days(days);
        let at = at.format(&time::format_description::well_known::Rfc3339).unwrap();
        at[..19].to_string()
    };
    let when = first[0].get(..19).unwrap_or_default();
    assert!(
        *when > *ago(7) && *when <= *ago(0) && first[0].ends_with('Z'),
        "{first:?}"
    );
    let text = lines.join("\n");
    assert!(text.contains("roles/owner") && text.contains("Gave"));
    assert!(text.contains("does not say what changed"));
    assert!(!text.contains("Not complete"));
}

#[gpui_kit::test]
fn a_file_of_changes_says_how_far_the_search_came(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(COMPANY_LOG, FaultKind::Forbidden));
    let mut ui = changes(PROD, fake, cx);
    ui.until("what is missing", |w, _| w.try_find("logs-missing").is_some());
    let (name, lines) = exported(&mut ui);
    assert!(name.ends_with(", not complete.csv"), "{name}");
    let last = lines.last().unwrap();
    assert!(
        last.contains("Not complete") && last.contains("could not be read"),
        "{last}"
    );
}

#[gpui_kit::test]
fn each_part_of_the_page_of_an_account_has_a_file(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let email = format!("ci-deployer@{PROD}.iam.gserviceaccount.com");
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    let folder = std::path::PathBuf::from(ui.settings().download_folder.clone().unwrap());
    for (part_name, name, head) in [
        ("Roles", format!("Roles of {email}"), "Project,Through,Account"),
        ("Keys", format!("Keys of {email}"), "Account,Name,State"),
        ("Changes", format!("Changes of {email}, last "), "When,Who"),
    ] {
        part(&mut ui, part_name);
        ui.until("something to export", |w, _| w.find("export").disabled() != Some(true));
        ui.click("export");
        let made = |folder: &std::path::Path| {
            let all = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path());
            all.into_iter()
                .find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&name))
        };
        ui.until("the file", |_, _| made(&folder).is_some());
        let text = std::fs::read_to_string(made(&folder).unwrap()).unwrap();
        assert!(text.starts_with(head), "{text}");
        assert!(text.lines().count() > 1, "{text}");
    }
}

#[gpui_kit::test]
fn a_file_of_changes_that_go_on_says_how_far_back_it_goes(cx: &mut TestAppContext) {
    let mut ui = changes(PROD, FakeCloud::start(), cx);
    ui.click_role(Role::Tab, "400 days");
    ui.until_text("At least ");
    searched(&mut ui);
    let (name, lines) = exported(&mut ui);
    assert_eq!(name, format!("Changes in {PROD}, last 400 days, not complete.csv"));
    let last = lines.last().unwrap();
    assert!(last.contains("Not complete: Searched back to 20"), "{last}");
}

/// The app stays open for so long, with nobody at it.
fn minutes_pass(ui: &mut Ui, minutes: i64) {
    gcloud_ui::clock::pass(time::Duration::minutes(minutes));
    ui.cx.executor().advance_clock(std::time::Duration::from_secs(60));
    ui.settle();
}

#[gpui_kit::test]
fn every_page_says_when_it_was_read(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    assert_eq!(says(&mut ui, "read-at"), "Read just now");
    minutes_pass(&mut ui, 3);
    assert_eq!(says(&mut ui, "read-at"), "Read 3 minutes ago");
    // A page that is opened later is newer. Back on the first one, that is as old as it is.
    ui.click_role(Role::Tab, "Service accounts");
    read(&mut ui);
    assert_eq!(says(&mut ui, "read-at"), "Read just now");
    ui.click_role(Role::Tab, "Changes");
    searched(&mut ui);
    assert_eq!(says(&mut ui, "read-at"), "Read just now");
    minutes_pass(&mut ui, 2);
    assert_eq!(says(&mut ui, "read-at"), "Read 2 minutes ago");
    ui.click_role(Role::Tab, "Service accounts");
    ui.settle();
    assert_eq!(says(&mut ui, "read-at"), "Read 2 minutes ago");
    ui.click_role(Role::Tab, "Access");
    ui.settle();
    assert_eq!(says(&mut ui, "read-at"), "Read 5 minutes ago");
    // Read again, it is new.
    ui.press("cmd-r");
    ui.until("the new answer", |w, _| {
        let at = w.try_find("read-at").and_then(|e| e.label().map(str::to_string));
        at.as_deref() == Some("Read just now")
    });
}

#[gpui_kit::test]
fn each_part_of_the_page_of_an_account_says_when_it_was_read(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    assert_eq!(says(&mut ui, "read-at"), "Read just now");
    minutes_pass(&mut ui, 4);
    assert_eq!(says(&mut ui, "read-at"), "Read 4 minutes ago");
    part(&mut ui, "Keys");
    ui.until("the keys", |w, _| {
        w.try_find("credentials-reading").is_none() && w.try_find("read-at").is_some()
    });
    assert_eq!(says(&mut ui, "read-at"), "Read just now");
    part(&mut ui, "Changes");
    searched(&mut ui);
    assert_eq!(says(&mut ui, "read-at"), "Read just now");
    minutes_pass(&mut ui, 6);
    assert_eq!(says(&mut ui, "read-at"), "Read 6 minutes ago");
    part(&mut ui, "Keys");
    assert_eq!(says(&mut ui, "read-at"), "Read 6 minutes ago");
    part(&mut ui, "Roles");
    assert_eq!(says(&mut ui, "read-at"), "Read 10 minutes ago");
}

/// The oldest part counts: a page is not newer than what was read first.
#[gpui_kit::test]
fn a_page_is_as_old_as_its_oldest_part(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    minutes_pass(&mut ui, 7);
    // The project answers anew, and what is above it does not.
    ui.fake.fault(Fault::new(ABOVE, FaultKind::Unavailable));
    ui.press("cmd-r");
    ui.until("the bar", |w, _| {
        w.try_find("refreshing").is_none()
            && (w.try_find("above-stale").is_some() || w.try_find("above-older").is_some())
    });
    assert_eq!(says(&mut ui, "read-at"), "Read 7 minutes ago");
}

const ROLES: &str = "/roles";

#[gpui_kit::test]
fn what_a_role_allows_is_not_forgotten_when_a_refresh_fails(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    let (before, found) = (ui.labels_of(Role::Cell), looks(&mut ui));
    assert!(before.iter().any(|c| c.contains("Owner")), "{before:#?}");
    ui.fake.fault(Fault::new(ROLES, FaultKind::Unavailable));
    asked_again(&mut ui, "roles-older");
    let bar = says(&mut ui, "roles-older");
    assert!(
        bar.contains("could not be read again") && bar.contains("are from"),
        "{bar}"
    );
    assert_eq!(looks(&mut ui), found);
    // The bar takes the room of a line or two.
    let after = ui.labels_of(Role::Cell);
    assert!(after.len() > 20 && before.starts_with(&after), "{after:#?}");
    // A second failure doesn't make them younger or lose them.
    asked_again(&mut ui, "roles-older");
    assert_eq!(says(&mut ui, "roles-older"), bar);
    ui.fake.clear_faults();
    ui.click("roles-again");
    ui.until("the new answer", |w, _| w.try_find("roles-older").is_none());
    assert_eq!(looks(&mut ui), found);
}

#[gpui_kit::test]
fn a_login_that_expires_for_one_part_only_is_said(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new("getIamPolicy", FaultKind::Expired));
    ui.press("cmd-r");
    ui.until("that the refresh failed", |w, _| {
        w.try_find("refreshing").is_none()
            && ["trouble", "access-stale", "access-gaps"]
                .iter()
                .any(|id| w.try_find(*id).is_some())
    });
    assert_eq!(count(&mut ui), "26 roles, 24 accounts");
}

#[gpui_kit::test]
fn roles_that_can_not_be_read_are_said_once_with_what_is_missing(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(ROLES, FaultKind::Forbidden));
    let mut ui = Ui::start(company(&["northwind.example"]), None, fake, cx);
    loaded(&mut ui);
    let bar = says(&mut ui, "roles-missing");
    assert_eq!(bar.matches("iam.roles.get").count(), 1, "{bar}");
    // Owner, Editor and the roles made for it allow this, whether they can be read or not.
    let acting = says(&mut ui, "look-acting");
    assert!(acting.contains("at least") && !acting.ends_with(" 0"), "{acting}");
    let found = look(&mut ui, "acting");
    assert!(found.contains(&INTRUDER.to_string()), "{found:?}");
    let strip = says(&mut ui, "look-unsure");
    assert_eq!(strip.matches("iam.roles.get").count(), 1, "{strip}");
    assert!(!strip.contains("other reasons"), "{strip}");
    assert!(ui.find("roles-missing").is_none(), "the same twice");
    // In a search that finds nothing, the reason stands above and not twice.
    find(&mut ui, "nobody-here");
    assert!(ui.shows("No match in what was read"));
    assert!(!says(&mut ui, "explanation").contains("iam.roles.get"));
    ui.fake.clear_faults();
    ui.click("roles-again");
    ui.until("the roles", |w, _| w.try_find("look-unsure").is_none());
    assert_eq!(says(&mut ui, "look-acting"), "Can act as service accounts: 9");
    assert!(ui.find("roles-missing").is_none());
}

#[gpui_kit::test]
fn several_things_that_are_missing_stand_in_one_bar(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(OWN, FaultKind::Unavailable));
    ui.fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Forbidden));
    asked_again(&mut ui, "access-gaps");
    let bar = says(&mut ui, "access-gaps");
    for part in [
        "northwind.example",
        "resourcemanager.organizations.getIamPolicy",
        "project",
    ] {
        assert!(bar.contains(part), "{part}: {bar}");
    }
    for id in ["access-stale", "above-stale", "above-older", "above-missing"] {
        assert!(ui.find(id).is_none(), "{id}");
    }
    ui.fake.clear_faults();
    ui.click("access-gaps-again");
    ui.until("the new answer", |w, _| w.try_find("access-gaps").is_none());
    loaded(&mut ui);
    assert!(ui.find("access-stale").is_none() && ui.find("above-older").is_none());
}

#[gpui_kit::test]
fn a_page_that_needs_a_login_leaves_the_others_open(cx: &mut TestAppContext) {
    for (tab, id) in [("Service accounts", "accounts-error"), ("Changes", "changes-error")] {
        let mut ui = access(PROD, FakeCloud::start(), cx);
        ui.fake.fault(Fault::new("", FaultKind::Expired));
        ui.click_role(Role::Tab, tab);
        ui.until("the error of this page", |w, _| w.try_find(id).is_some());
        ui.click_role(Role::Tab, "Access");
        assert_eq!(count(&mut ui), "26 roles, 24 accounts");
    }
}

#[gpui_kit::test]
fn keys_that_were_never_read_are_not_counted_as_none(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/keys", FaultKind::Forbidden));
    let mut ui = service(PROD, fake, cx);
    assert_eq!(says(&mut ui, "accounts-count"), "8 service accounts, keys not known");
}

#[gpui_kit::test]
fn an_account_page_has_one_bar_for_all_that_is_missing(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    page_of(&mut ui, "ci-deployer");
    all_read(&mut ui);
    ui.fake.fault(Fault::new(ORGANIZATION_ACCESS, FaultKind::Unavailable));
    ui.fake.fault(Fault::new("getIamPolicy", FaultKind::Slow(300)));
    ui.press("cmd-r");
    ui.until("the reading", |w, _| w.try_find("reach-stop").is_some());
    ui.click("reach-stop");
    ui.until("the end", |w, _| w.try_find("reach-stopped").is_some());
    let bar = says(&mut ui, "reach-stopped");
    assert!(bar.contains("Stopped") && bar.contains("could not be read"), "{bar}");
    ui.click("reach-details");
    ui.until("the details", |w, _| w.try_find("unread-0").is_some());
    let named = |i| says(&mut ui, &format!("unread-{i}"));
    let places: Vec<String> = (0..3).map(named).collect();
    assert!(places.iter().any(|p| p.contains("locked-analytics")), "{places:?}");
    ui.press("escape");
    ui.until("the page again", |w, _| w.try_find("unread-0").is_none());
    for id in ["reach-gaps", "reach-stale", "reach-missing"] {
        assert!(ui.find(id).is_none(), "{id}");
    }
    ui.fake.clear_faults();
    ui.click("reach-go-on");
    all_read(&mut ui);
    for id in ["reach-stopped", "reach-gaps", "reach-stale"] {
        assert!(ui.find(id).is_none(), "{id}");
    }
}

#[gpui_kit::test]
fn the_account_keeps_the_most_room_when_the_list_is_tight(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    let size = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, size);
    let narrow = widths(&mut ui);
    assert!(narrow[1..].iter().all(|w| narrow[0] > w * 1.9), "{narrow:?}");
    // Hardly any role has a condition, so that column gives way first.
    assert!(narrow[1..4].iter().all(|w| *w > narrow[4] + 4.), "{narrow:?}");
    // The same beside an open panel.
    let size = gpui_kit::size(gpui_kit::px(1440.), gpui_kit::px(900.));
    ui.cx.simulate_window_resize(ui.window, size);
    opened(&mut ui, INTRUDER);
    let beside = widths(&mut ui);
    assert!(beside[1..].iter().all(|w| beside[0] > w * 1.9), "{beside:?}");
    // Hardly any role has a condition, so that column gives way first.
    assert!(beside[1..4].iter().all(|w| *w > beside[4] + 4.), "{beside:?}");
}

#[gpui_kit::test]
fn a_key_that_got_out_is_the_first_thing_in_the_panel(cx: &mut TestAppContext) {
    let mut ui = service(PROD, FakeCloud::start(), cx);
    let lines = account(&mut ui, "ci-deployer");
    assert_eq!(says(&mut ui, "facts-0"), "To check");
    assert!(
        lines[0].starts_with("Key ") && lines[0].contains("Found in public"),
        "{}",
        lines[0]
    );
    // Without such a key there is nothing to check here.
    account(&mut ui, "report-builder");
    assert_eq!(says(&mut ui, "facts-0"), "The account");
}

#[gpui_kit::test]
fn the_menu_of_a_row_tells_details_from_the_page_of_the_account(cx: &mut TestAppContext) {
    let mut ui = looking(&["northwind.example"], FakeCloud::start(), cx);
    find(&mut ui, "jonas.petit");
    from_menu(&mut ui, "Person", "Show details");
    ui.until("the panel", |w, _| w.try_find("iam-panel").is_some());
    from_menu(&mut ui, "Person", "Open the account");
    ui.until("the page", |w, _| w.try_find("reach-count").is_some());
}

#[gpui_kit::test]
fn who_changed_something_can_be_read_in_a_small_window(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.click_role(Role::Tab, "Changes");
    ui.until("the changes", |w, _| w.find_all_by_role(Role::Row).len() > 3);
    let size = gpui_kit::size(gpui_kit::px(1000.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, size);
    let all = widths(&mut ui);
    assert!(all[1] > all[3] * 1.4 && all[2] > all[1], "{all:?}");
}

/// A role can allow more now than when it was read, so what follows from it is not the whole truth.
#[gpui_kit::test]
fn what_follows_from_a_role_read_earlier_says_so(cx: &mut TestAppContext) {
    let mut ui = access(PROD, FakeCloud::start(), cx);
    ui.fake.fault(Fault::new(ROLES, FaultKind::Unavailable));
    asked_again(&mut ui, "roles-older");
    // A filter that finds nothing in this search is not an all-clear.
    ui.click("look-acting");
    find(&mut ui, "nobody-has-this-name");
    ui.until_text("No match in what was read");
    ui.press("cmd-a");
    ui.press("backspace");
    ui.click("look-acting");
    let (name, lines) = exported(&mut ui);
    let last = lines.last().unwrap();
    assert!(name.contains("not complete"), "{name}");
    assert!(last.contains("what they allow could not be read again"), "{last}");
    ui.click_role(Role::Tab, "Service accounts");
    ui.until("the service accounts", |w, _| w.find_all_by_role(Role::Row).len() > 3);
    let lines = account(&mut ui, "ci-deployer");
    let others = line(&lines, "Others");
    assert!(
        others.contains("Not known") && others.contains("could not be read again"),
        "{others}"
    );
}

#[gpui_kit::test]
fn keys_that_can_not_be_read_offer_the_request_and_lock_the_count(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new("/keys", FaultKind::Forbidden));
    let mut ui = service(PROD, fake, cx);
    assert_eq!(says(&mut ui, "accounts-unknown"), "Some keys unknown");
    ui.click("accounts-details");
    ui.until("the details", |w, _| w.try_find("unread-0").is_some());
    assert!(says(&mut ui, "unread-0").starts_with("Service account "));
    assert!(says(&mut ui, "unread-7").contains("@"));
    assert_eq!(says(&mut ui, "unread-role"), "roles/iam.securityReviewer");
}

#[gpui_kit::test]
fn a_log_that_can_not_be_read_offers_the_request_and_locks_the_count(cx: &mut TestAppContext) {
    let fake = FakeCloud::start();
    fake.fault(Fault::new(COMPANY_LOG, FaultKind::Forbidden));
    let mut ui = changes(PROD, fake, cx);
    assert_eq!(says(&mut ui, "changes-unknown"), "Some changes unknown");
    ui.click("logs-details");
    ui.until("the details", |w, _| w.try_find("unread-0").is_some());
    let place = says(&mut ui, "unread-0");
    assert!(place.starts_with("Organisation northwind.example"), "{place}");
    assert_eq!(says(&mut ui, "permission-0"), "logging.logEntries.list");
    assert_eq!(says(&mut ui, "unread-role"), "roles/logging.viewer");
}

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
    assert!(ui.shows("No match in what was read"));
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
    let before = widths(&mut ui);
    ui.click_label("By role");
    assert_ne!(widths(&mut ui), before);
    ui.click_label("All");
    assert_eq!(widths(&mut ui), before);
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
        text.contains("the organisation northwind.example could not be read"),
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
            .contains("the organisation northwind.example could not be read"),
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
    let size = gpui_kit::size(gpui_kit::px(700.), gpui_kit::px(700.));
    ui.cx.simulate_window_resize(ui.window, size);
    assert!(ui.find("iam-panel").is_some() && ui.find("search-access").is_some());
    assert!(rows(&mut ui).is_empty(), "the list is covered");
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
    assert!(
        row.contains('\t') && row.contains("jonas.petit@northwind.example"),
        "{row}"
    );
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
    let keys = says(&mut ui, "use-missing");
    let own = says(&mut ui, "account-use-missing");
    assert!(
        keys.contains("policyanalyzer.serviceAccountKeyLastAuthenticationActivities.query"),
        "{keys}"
    );
    assert!(
        own.contains("policyanalyzer.serviceAccountLastAuthenticationActivities.query"),
        "{own}"
    );
    ui.fake.clear_faults();
    ui.click("use-again");
    ui.until("the use", |w, _| w.try_find("use-missing").is_none());
    read(&mut ui);
    let known = cells(&mut ui, "report-builder").swap_remove(4);
    cell(&known, "3 days ago", ":");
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

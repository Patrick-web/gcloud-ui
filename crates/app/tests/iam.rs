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

//! The IAM client against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::iam::log::{Ask, Back, Track};
use cloud_core::iam::service::LastUse;
use cloud_core::iam::{Level, LevelKind};
use cloud_gcp::*;
use fakecloud::iam::{INTRUDER, ORGANIZATION};
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, PROD};
use std::sync::Arc;

const PARTNER: &str = "harbour-booking-widget-integration-eu-w1";

struct Setup {
    fake: FakeCloud,
    cloud: Cloud,
}

fn setup() -> Setup {
    let fake = FakeCloud::start();
    let cloud = Cloud::new(Endpoint::local(&fake.url()).unwrap(), Arc::new(FixedToken));
    Setup { fake, cloud }
}

#[test]
fn a_project_answers_with_its_conditions() {
    let s = setup();
    let policy = s
        .cloud
        .runtime
        .block_on(s.cloud.iam.policy(PROD, &Level::project(PROD)))
        .unwrap();
    // In an older version Google renames roles and leaves the conditions out.
    assert!(!policy.bindings.iter().any(|b| b.role.contains("_withcond_")));
    let conditions: Vec<_> = policy.bindings.iter().filter_map(|b| b.condition.as_ref()).collect();
    assert_eq!(conditions.len(), 3);
    assert_eq!(conditions[1].title, "Holiday cover");
}

/// The stand-in has no conditions above the project, so what was asked is looked at.
#[test]
fn every_level_is_asked_in_version_three() {
    let s = setup();
    s.cloud
        .runtime
        .block_on(s.cloud.iam.policy(PROD, &Level::project(PROD)))
        .unwrap();
    s.cloud.runtime.block_on(s.cloud.iam.above(PROD)).unwrap();
    let asked = s.fake.requests();
    let asked: Vec<_> = asked.iter().filter(|r| r.contains(":getIamPolicy")).collect();
    assert_eq!(asked.len(), 3, "{asked:?}");
    for kind in ["/projects/", "/folders/", "/organizations/"] {
        assert!(asked.iter().any(|r| r.contains(kind)), "{kind}");
    }
    assert!(asked.iter().all(|r| r.ends_with(" in version 3")), "{asked:?}");
}

#[test]
fn the_levels_above_come_with_their_names_from_near_to_far() {
    let s = setup();
    let above = s.cloud.runtime.block_on(s.cloud.iam.above(PROD)).unwrap();
    let names: Vec<_> = above.iter().map(|r| (r.level.kind, r.level.label())).collect();
    assert_eq!(
        names,
        [
            (LevelKind::Folder, "Products".to_string()),
            (LevelKind::Organization, "northwind.example".to_string()),
        ]
    );
    assert!(
        above
            .iter()
            .all(|r| r.policy.as_ref().is_ok_and(|p| !p.bindings.is_empty()))
    );
    // A project of a person has nothing above it.
    assert!(s.cloud.runtime.block_on(s.cloud.iam.above(EMPTY)).unwrap().is_empty());
}

#[test]
fn a_level_that_can_not_be_read_is_there_with_its_error() {
    let s = setup();
    let above = s.cloud.runtime.block_on(s.cloud.iam.above(PARTNER)).unwrap();
    assert_eq!(above.len(), 2);
    assert_eq!(above[0].level.label(), "Folder 770100200999");
    let error = above[0].policy.as_ref().unwrap_err();
    assert!(
        matches!(&error.kind, ErrorKind::PermissionDenied { permission: Some(p), .. } if p == "resourcemanager.folders.getIamPolicy"),
        "{error:?}"
    );
    assert!(above[1].policy.is_ok());
}

#[test]
fn a_name_that_can_not_be_read_does_not_hide_the_access() {
    let s = setup();
    s.fake.fault(Fault::new(
        "GET cloudresourcemanager.googleapis.com/v3/organizations/",
        FaultKind::Forbidden,
    ));
    let above = s.cloud.runtime.block_on(s.cloud.iam.above(PROD)).unwrap();
    assert_eq!(above[1].level.label(), "Organisation 480011223344");
    assert!(above[1].policy.is_ok());
}

#[test]
fn levels_that_can_not_be_found_are_an_error_and_not_none() {
    let s = setup();
    s.fake.fault(Fault::new(":getAncestry", FaultKind::Forbidden));
    assert!(s.cloud.runtime.block_on(s.cloud.iam.above(PROD)).is_err());
}

#[test]
fn roles_come_with_what_they_allow_and_a_lost_one_keeps_its_error() {
    let s = setup();
    let names = [
        "roles/owner".to_string(),
        format!("projects/{PROD}/roles/deployHelper"),
        "organizations/480011223344/roles/releaseManager".to_string(),
        "roles/not.there".to_string(),
    ];
    let roles = s.cloud.runtime.block_on(s.cloud.iam.roles(PROD, &names)).unwrap();
    assert_eq!(roles.len(), 4);
    let role = |name: &str| roles[name].as_ref().unwrap();
    assert_eq!(role("roles/owner").title, "Owner");
    assert!(role(&names[1]).acts() && !role(&names[2]).acts());
    assert!(matches!(
        roles["roles/not.there"].as_ref().unwrap_err().kind,
        ErrorKind::NotFound
    ));
}

#[test]
fn projects_come_with_their_number() {
    let s = setup();
    let all = s.cloud.runtime.block_on(s.cloud.projects.list()).unwrap();
    assert_eq!(all.iter().find(|p| p.id == PROD).unwrap().number, "100000");
}

#[test]
fn every_page_of_the_service_accounts_is_read() {
    let s = setup();
    let all = s.cloud.runtime.block_on(s.cloud.iam.accounts(PROD)).unwrap();
    assert_eq!(all.len(), 8, "the stand-in gives 5 at a time");
    let off: Vec<_> = all.iter().filter(|a| a.disabled).map(|a| a.email.as_str()).collect();
    assert_eq!(off, ["old-importer@northwind-prod-4481.iam.gserviceaccount.com"]);
    assert!(
        s.cloud
            .runtime
            .block_on(s.cloud.iam.accounts(EMPTY))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn keys_come_without_googles_own_and_a_refusal_stays_with_its_account() {
    let s = setup();
    let of = |name: &str| format!("{name}@{PROD}.iam.gserviceaccount.com");
    let emails = ["ci-deployer", "web-frontend", "backup-sync"].map(of);
    s.fake.fault(Fault::new("backup-sync", FaultKind::Forbidden));
    let keys = s.cloud.runtime.block_on(s.cloud.iam.keys(PROD, &emails)).unwrap();
    assert_eq!(keys.len(), 3);
    let deployer = keys[&emails[0]].as_ref().unwrap();
    assert_eq!(deployer.len(), 2);
    assert!(deployer.iter().all(|k| k.key_type == "USER_MANAGED"));
    assert!(deployer.iter().any(|k| k.alarm().is_some()));
    assert_eq!(keys[&emails[1]].as_ref().unwrap().len(), 0);
    assert_eq!(
        keys[&emails[2]].as_ref().unwrap_err().kind,
        ErrorKind::PermissionDenied {
            permission: Some("iam.serviceAccountKeys.list".into()),
            resource: Some(format!("projects/{PROD}")),
        }
    );
}

#[test]
fn last_use_is_found_by_key_and_by_account() {
    let s = setup();
    let (cloud, block) = (&s.cloud.iam, |e: &str| format!("{e}@{PROD}.iam.gserviceaccount.com"));
    let emails = ["ci-deployer", "legacy-export", "old-importer"].map(block);
    let keys = s.cloud.runtime.block_on(cloud.keys(PROD, &emails)).unwrap();
    let uses = s.cloud.runtime.block_on(cloud.key_uses(PROD)).unwrap();
    let of = |i: usize| uses.key(&keys[&emails[i]].as_ref().unwrap()[0]);
    assert!(matches!(of(0), LastUse::At(_)));
    assert!(matches!(of(1), LastUse::NoRecord(p) if !p.start_time.is_empty()));
    assert_eq!(of(2), LastUse::NotTold);
    let accounts = s.cloud.runtime.block_on(cloud.accounts(PROD)).unwrap();
    let uses = s.cloud.runtime.block_on(cloud.account_uses(PROD)).unwrap();
    let missing = accounts.iter().filter(|a| uses.account(a) == LastUse::Missing);
    assert_eq!(missing.count(), 1, "the one that Google does not name");
}

#[test]
fn who_can_act_as_an_account_is_asked_in_version_three() {
    let s = setup();
    let email = format!("backup-sync@{PROD}.iam.gserviceaccount.com");
    let policy = s
        .cloud
        .runtime
        .block_on(s.cloud.iam.account_policy(PROD, &email))
        .unwrap();
    assert_eq!(policy.bindings[0].role, "roles/iam.serviceAccountTokenCreator");
    let asked = s.fake.requests();
    assert!(
        asked
            .iter()
            .any(|r| r.contains(":getIamPolicy?options.requestedPolicyVersion=3")),
        "{asked:?}"
    );
}

/// Every entry of one log, read to the end.
fn searched(s: &Setup, level: Level, ask: &Ask) -> Track {
    let mut track = Track::new(level, time::OffsetDateTime::now_utc());
    while let Some(step) = track.step(ask) {
        let page = s.cloud.iam.changes(PROD, &track.level, step);
        let page = s.cloud.runtime.block_on(page).unwrap();
        track.take(ask, page);
    }
    track
}

#[test]
fn the_log_is_read_to_the_end_also_over_answers_without_entries() {
    let s = setup();
    let ask = |back, text: &str| Ask {
        back,
        about: None,
        text: text.into(),
        of: None,
        roles: vec![],
    };
    let week = searched(&s, Level::project(PROD), &ask(Back::Week, ""));
    assert_eq!(week.changes.len(), 8);
    assert!(week.changes.is_sorted_by_key(|c| std::cmp::Reverse(c.at)));
    let all = searched(&s, Level::project(PROD), &ask(Back::All, ""));
    assert_eq!(all.changes.len(), 52);
    let empty = |r: &String| r.contains("entries:list") && r.ends_with(" page entry-0");
    assert!(s.fake.requests().iter().any(empty), "an answer that only says to go on");
    let fox = searched(&s, Level::project(PROD), &ask(Back::Week, INTRUDER));
    assert_eq!(fox.changes.len(), 6, "what was done by this account, and to it");
    // The page of one account asks for that account, and can search in what it finds.
    let of = |text: &str| Ask {
        of: Some(INTRUDER.into()),
        ..ask(Back::Week, text)
    };
    assert_eq!(searched(&s, Level::project(PROD), &of("")).changes, fox.changes);
    let some = searched(&s, Level::project(PROD), &of("backup-sync")).changes.len();
    assert!(some > 0 && some < 6, "{some}");
}

#[test]
fn a_log_that_is_refused_names_the_permission_and_only_itself() {
    let s = setup();
    let organisation = Level {
        kind: LevelKind::Organization,
        id: ORGANIZATION.to_string(),
        name: None,
    };
    s.fake.fault(Fault::new("of organizations/", FaultKind::Forbidden));
    let ask = Ask::default();
    let step = || {
        Track::new(organisation.clone(), time::OffsetDateTime::now_utc())
            .step(&ask)
            .unwrap()
    };
    let refused = s.cloud.iam.changes(PROD, &organisation, step());
    let refused = s.cloud.runtime.block_on(refused).unwrap_err();
    assert!(matches!(
        refused.kind,
        ErrorKind::PermissionDenied { permission: Some(p), .. } if p == "logging.logEntries.list"
    ));
    assert_eq!(searched(&s, Level::project(PROD), &ask).changes.len(), 8);
}

//! The IAM client against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::iam::{Level, LevelKind};
use cloud_gcp::*;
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

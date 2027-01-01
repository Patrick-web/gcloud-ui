//! The Cloud Run and Monitoring clients against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::run::{Health, RunState, Value};
use cloud_gcp::*;
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, LOCKED, PROD, STAGING};
use std::sync::Arc;

struct Setup {
    fake: FakeCloud,
    cloud: Cloud,
}

fn setup() -> Setup {
    let fake = FakeCloud::start();
    let cloud = Cloud::new(Endpoint::local(&fake.url()).unwrap(), Arc::new(FixedToken));
    Setup { fake, cloud }
}

impl Setup {
    fn services(&self, project: &str) -> Result<Services, cloud_core::CloudError> {
        self.cloud.runtime.block_on(self.cloud.run.services(project))
    }

    fn service(&self, id: &str) -> cloud_core::run::Service {
        let all = self.services(PROD).unwrap();
        all.list.into_iter().find(|s| s.id == id).unwrap()
    }

    fn jobs(&self) -> Vec<cloud_core::run::Job> {
        self.cloud.runtime.block_on(self.cloud.run.jobs(PROD)).unwrap().list
    }
}

#[test]
fn the_services_of_every_location_and_page_come_together() {
    let s = setup();
    let all = s.services(PROD).unwrap();
    assert_eq!(all.list.len(), 120);
    assert!(all.missed.is_empty());
    assert!(all.list.windows(2).all(|w| w[0].id <= w[1].id));
}

#[test]
fn a_location_that_fails_is_named_beside_the_others() {
    let s = setup();
    let all = s.services(STAGING).unwrap();
    assert_eq!(all.list.len(), 2);
    assert_eq!(all.missed.len(), 1);
    assert_eq!(all.missed[0].location, "australia-southeast1");
}

#[test]
fn an_empty_project_and_a_closed_one_are_told_apart() {
    let s = setup();
    assert!(s.services(EMPTY).unwrap().list.is_empty());
    let refused = s.services(LOCKED).unwrap_err().kind;
    assert!(matches!(refused, ErrorKind::PermissionDenied { .. }));
    s.fake.fault(Fault::new("/services", FaultKind::Forbidden));
    assert!(
        s.services(PROD).is_err(),
        "all locations failing is an error, not an empty list"
    );
}

#[test]
fn a_failed_deploy_says_why_and_split_traffic_says_who_gets_what() {
    let s = setup();
    let orders = s.service("orders-api");
    assert_eq!(orders.health, Health::Failed);
    assert!(orders.reason.contains("failed to start"));
    assert!(orders.newest_is_not_ready());
    assert_eq!(s.service("search-api").health, Health::Deploying);
    let checkout = s.service("checkout-api");
    assert_eq!(
        checkout.traffic.iter().map(|t| t.percent).collect::<Vec<_>>(),
        [70, 20, 10]
    );
    assert_eq!(checkout.traffic[2].tag, "canary");
    let password = checkout
        .settings
        .iter()
        .find(|x| x.name == "DATABASE_PASSWORD")
        .unwrap();
    assert!(matches!(&password.value, Value::Secret { version, .. } if version == "4"));
    let token = checkout
        .settings
        .iter()
        .find(|x| x.name == "PAYMENTS_API_TOKEN")
        .unwrap();
    assert!(token.covered());
}

#[test]
fn all_revisions_come_newest_first() {
    let s = setup();
    let ledger = s.service("ledger-sync");
    let all = s
        .cloud
        .runtime
        .block_on(s.cloud.run.revisions(PROD, &ledger.name))
        .unwrap();
    assert_eq!(all.len(), 300);
    assert!(all[0].id.starts_with("ledger-sync-00300"));
    assert!(all[299].id.starts_with("ledger-sync-00001"));
}

#[test]
fn jobs_runs_and_tasks_keep_their_states_and_failed_tasks_come_first() {
    let s = setup();
    let jobs = s.jobs();
    assert_eq!(jobs.len(), 5);
    let never = jobs.iter().find(|j| j.id == "cleanup-temp").unwrap();
    assert!(never.last.is_none());
    let invoices = jobs.iter().find(|j| j.id == "invoice-run").unwrap();
    assert_eq!(invoices.last.as_ref().unwrap().1, RunState::Failed);
    let runs = s
        .cloud
        .runtime
        .block_on(s.cloud.run.executions(PROD, &invoices.name))
        .unwrap();
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[0].counts(), "7 of 10 succeeded, 3 failed");
    let tasks = s
        .cloud
        .runtime
        .block_on(s.cloud.run.tasks(PROD, &runs[0].name))
        .unwrap();
    assert_eq!(tasks.len(), 10);
    assert_eq!(tasks[0].state, RunState::Failed);
    assert_eq!(tasks[0].exit, Some(1));
    assert!(tasks[0].reason.contains("accounting system"));
}

#[test]
fn who_can_call_and_the_numbers_of_a_service() {
    let s = setup();
    let open = s.service("storefront-web");
    let policy = s.cloud.runtime.block_on(s.cloud.run.policy(PROD, &open.name)).unwrap();
    assert!(
        policy
            .bindings
            .iter()
            .any(|b| b.members.iter().any(|m| m == "allUsers"))
    );
    let series = |service: &str, measure| {
        let call = s.cloud.metrics.series(PROD, "europe-west1", service, measure, 60);
        s.cloud.runtime.block_on(call).unwrap()
    };
    for measure in [Measure::Requests, Measure::Errors, Measure::Latency, Measure::Instances] {
        let points = series("storefront-web", measure);
        assert_eq!(points.len(), 60, "{measure:?}");
        assert!(points.windows(2).all(|w| w[0].0 < w[1].0));
    }
    assert!(series("search-api", Measure::Requests).is_empty());
}

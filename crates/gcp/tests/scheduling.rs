//! The Scheduler and Tasks clients against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::scheduling::{Body, Outcome, State, Verb};
use cloud_gcp::*;
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, LOCKED, PROD};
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
    fn jobs(&self, project: &str) -> Result<Jobs, cloud_core::CloudError> {
        self.cloud.runtime.block_on(self.cloud.scheduler.jobs(project))
    }

    fn queues(&self, project: &str) -> Result<Queues, cloud_core::CloudError> {
        self.cloud.runtime.block_on(self.cloud.tasks.queues(project))
    }

    fn tasks(&self, queue: &str) -> Vec<cloud_core::scheduling::Task> {
        let all = self.queues(PROD).unwrap();
        let queue = all.list.iter().find(|q| q.id == queue).unwrap();
        self.cloud
            .runtime
            .block_on(self.cloud.tasks.tasks(PROD, &queue.resource))
            .unwrap()
    }
}

#[test]
fn the_jobs_of_every_location_come_together() {
    let s = setup();
    let all = s.jobs(PROD).unwrap();
    assert!(all.missed.is_empty());
    let ids: Vec<_> = all.list.iter().map(|j| j.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "expire-baskets",
            "nightly-invoice-run",
            "rebuild-search-index",
            "sync-exchange-rates",
            "weekly-report"
        ]
    );
    let nightly = &all.list[1];
    assert_eq!(nightly.outcome, Some(Outcome::Failed("Deadline exceeded".into())));
    assert_eq!(
        nightly.sends,
        "POST https://invoice-render.internal.northwind.example/run"
    );
    assert_eq!(nightly.zone, "Europe/Berlin");
    assert_eq!(all.list[0].sends, "Pub/Sub topic basket-expiry");
    // Never ran.
    assert_eq!(all.list[2].outcome, None);
    assert_eq!(all.list[2].location, "us-central1");
    assert_eq!(all.list[3].outcome, Some(Outcome::Succeeded));
    assert_eq!(all.list[4].state, State::Paused);
    assert_eq!(all.list[4].next, "");
}

#[test]
fn a_location_that_fails_is_named_and_the_jobs_of_the_others_are_shown() {
    let s = setup();
    s.fake
        .fault(Fault::new("locations/us-central1/jobs", FaultKind::Unavailable));
    let all = s.jobs(PROD).unwrap();
    assert_eq!(all.list.len(), 4);
    assert_eq!(all.missed[0].location, "us-central1");
}

#[test]
fn the_queues_come_with_what_waits_in_them() {
    let s = setup();
    let all = s.queues(PROD).unwrap();
    assert!(all.numbers_missing.is_none());
    let ids: Vec<_> = all.list.iter().map(|q| q.id.as_str()).collect();
    assert_eq!(ids, ["emails", "payment-capture", "reindex", "webhooks"]);
    let emails = &all.list[0];
    assert_eq!(emails.numbers.as_ref().unwrap().waiting, 1284);
    assert_eq!((emails.per_second, emails.at_once, emails.attempts), (50.0, 100, 5));
    assert_eq!((emails.min_backoff, emails.max_backoff), (10.0, 3600.0));
    assert_eq!(all.list[2].state, State::Paused);
    assert_eq!(all.list[2].numbers.as_ref().unwrap().oldest, "");
}

#[test]
fn queues_without_readable_numbers_are_still_listed() {
    let s = setup();
    s.fake.fault(Fault::new("/v2beta3/", FaultKind::Unavailable));
    let all = s.queues(PROD).unwrap();
    assert_eq!(all.list.len(), 4);
    assert!(all.list.iter().all(|q| q.numbers.is_none()));
    assert!(all.numbers_missing.is_some());
}

#[test]
fn every_page_of_tasks_is_read_and_the_next_comes_first() {
    let s = setup();
    let tasks = s.tasks("emails");
    assert_eq!(tasks.len(), 1284);
    assert!(tasks.windows(2).all(|w| w[0].next <= w[1].next));
    let capture = s.tasks("payment-capture");
    let first = &capture[0];
    assert_eq!(first.id, "capture-ord_77120");
    assert_eq!(first.tries, 4);
    assert_eq!(
        first.sends,
        "POST https://checkout-api.internal.northwind.example/capture"
    );
    assert!(matches!(&first.outcome, Some(Outcome::Failed(f)) if f.contains("503")));
    assert_eq!(capture[2].outcome, None);
}

#[test]
fn the_body_of_a_task_needs_its_own_permission() {
    let s = setup();
    let first = s.tasks("payment-capture")[0].resource.clone();
    let body = |s: &Setup| s.cloud.runtime.block_on(s.cloud.tasks.body(PROD, &first));
    assert!(matches!(body(&s), Ok(Body::Text(t)) if t.contains("ord_77120")));
    s.fake.fault(Fault::new("responseView=FULL", FaultKind::Forbidden));
    let error = body(&s).unwrap_err();
    assert!(
        matches!(&error.kind, ErrorKind::PermissionDenied { permission: Some(p), .. } if p == "cloudtasks.tasks.fullView"),
        "{:?}",
        error.kind
    );
}

#[test]
fn no_permission_is_an_error_and_an_empty_project_is_not() {
    let s = setup();
    assert!(matches!(
        s.jobs(LOCKED).unwrap_err().kind,
        ErrorKind::PermissionDenied { .. }
    ));
    assert!(matches!(
        s.queues(LOCKED).unwrap_err().kind,
        ErrorKind::PermissionDenied { .. }
    ));
    assert!(s.jobs(EMPTY).unwrap().list.is_empty());
    assert!(s.queues(EMPTY).unwrap().list.is_empty());
}

impl Setup {
    fn job(&self, id: &str) -> cloud_core::scheduling::Job {
        self.jobs(PROD).unwrap().list.into_iter().find(|j| j.id == id).unwrap()
    }

    fn queue(&self, id: &str) -> cloud_core::scheduling::Queue {
        self.queues(PROD)
            .unwrap()
            .list
            .into_iter()
            .find(|q| q.id == id)
            .unwrap()
    }

    fn on_job(&self, id: &str, verb: Verb) -> Result<(), cloud_core::CloudError> {
        let job = self.job(id);
        self.cloud
            .runtime
            .block_on(self.cloud.scheduler.act(PROD, &job.resource, verb))
    }

    fn on_queue_or_task(&self, name: &str, verb: Verb) -> Result<(), cloud_core::CloudError> {
        self.cloud.runtime.block_on(self.cloud.tasks.act(PROD, name, verb))
    }

    fn sent(&self, word: &str) -> usize {
        self.fake
            .requests()
            .iter()
            .filter(|l| l.starts_with("POST ") && l.contains(word))
            .count()
    }
}

#[test]
fn a_job_is_run_paused_and_resumed() {
    let s = setup();
    let before = s.job("nightly-invoice-run").last;
    s.on_job("nightly-invoice-run", Verb::Run).unwrap();
    assert!(s.job("nightly-invoice-run").last > before);
    s.on_job("nightly-invoice-run", Verb::Pause).unwrap();
    assert_eq!(s.job("nightly-invoice-run").state, State::Paused);
    s.on_job("nightly-invoice-run", Verb::Resume).unwrap();
    assert_eq!(s.job("nightly-invoice-run").state, State::Running);
}

#[test]
fn a_queue_is_paused_and_a_sent_task_is_gone() {
    let s = setup();
    let queue = s.queue("payment-capture");
    s.on_queue_or_task(&queue.resource, Verb::Pause).unwrap();
    assert_eq!(s.queue("payment-capture").state, State::Paused);
    s.on_queue_or_task(&queue.resource, Verb::Resume).unwrap();
    assert_eq!(s.queue("payment-capture").state, State::Running);

    let task = s.tasks("payment-capture").remove(0).resource;
    s.on_queue_or_task(&task, Verb::Run).unwrap();
    assert!(s.tasks("payment-capture").iter().all(|t| t.resource != task));
    let again = s.on_queue_or_task(&task, Verb::Run).unwrap_err();
    assert_eq!(again.kind, ErrorKind::NotFound);
}

#[test]
fn a_lost_answer_is_not_sent_again() {
    let s = setup();
    s.fake
        .fault(Fault::new("jobs/nightly-invoice-run:run", FaultKind::DropAfter));
    let lost = s.on_job("nightly-invoice-run", Verb::Run).unwrap_err();
    assert!(lost.may_have_happened(), "{lost:?}");
    assert_eq!(s.sent(":run"), 1);
}

#[test]
fn a_refused_change_names_its_permission() {
    let s = setup();
    s.fake.fault(Fault::new(":resume", FaultKind::Forbidden));
    let e = s.on_job("expire-baskets", Verb::Resume).unwrap_err();
    assert!(
        matches!(&e.kind, ErrorKind::PermissionDenied { permission: Some(p), .. } if p == "cloudscheduler.jobs.enable"),
        "{e:?}"
    );
    assert!(!e.may_have_happened());
}

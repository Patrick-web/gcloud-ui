//! The transport against a real server: retries, logins, paging and cancellation.

use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::*;
use fakecloud::{FakeCloud, Fault, FaultKind};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn cloud(fake: &FakeCloud) -> Cloud {
    Cloud::new(Endpoint::local(&fake.url()).unwrap(), Arc::new(FixedToken))
}

fn instances(c: &Cloud, project: &'static str) -> Result<Vec<spanner::Instance>, CloudError> {
    let api = c.spanner.clone();
    c.runtime
        .block_on(c.runtime.run(async move { api.instances(project).await }))
}

#[test]
fn every_page_of_a_list_is_read() {
    let fake = FakeCloud::start();
    let c = cloud(&fake);
    let all = c.runtime.block_on(c.projects.list()).unwrap();
    assert_eq!(all.len(), 48);
    assert_eq!(fake.count("projects:search"), 3);
    assert!(all.iter().all(|p| p.id != "gone-project-1"));
}

#[test]
fn reads_are_retried_after_429_and_503() {
    let fake = FakeCloud::start();
    let c = cloud(&fake);
    fake.fault(Fault::new("/instances", FaultKind::Quota).times(1));
    fake.fault(Fault::new("/instances", FaultKind::Unavailable).times(2));
    let started = Instant::now();
    assert_eq!(instances(&c, fakecloud::PROD).unwrap().len(), 3);
    assert_eq!(fake.count("/instances"), 3);
    assert!(started.elapsed() >= Duration::from_millis(20), "it should have waited");
}

#[test]
fn a_change_is_not_repeated_after_an_unclear_failure() {
    let fake = FakeCloud::start();
    let t = Transport::new(Endpoint::local(&fake.url()).unwrap(), Arc::new(FixedToken));
    fake.fault(Fault::new("/things", FaultKind::Unavailable));
    let rt = Runtime::new();
    let change = Request::post("spanner.googleapis.com", "/v1/things", serde_json::json!({}));
    let e = rt.block_on(t.json::<serde_json::Value>(&change)).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Server { status: 503 });
    assert_eq!(fake.count("/things"), 1);
}

#[test]
fn an_expired_token_is_replaced_without_an_error() {
    let fake = FakeCloud::start();
    let c = cloud(&fake);
    fake.fault(Fault::new("/instances", FaultKind::Expired).times(1));
    assert_eq!(instances(&c, fakecloud::PROD).unwrap().len(), 3);
    assert_eq!(fake.count("/instances"), 2);

    fake.fault(Fault::new("/instances", FaultKind::Expired));
    assert_eq!(
        instances(&c, fakecloud::PROD).unwrap_err().kind,
        ErrorKind::SessionExpired
    );
}

#[test]
fn errors_say_which_permission_or_api_and_which_project() {
    let fake = FakeCloud::start();
    let c = cloud(&fake);
    let e = instances(&c, fakecloud::LOCKED).unwrap_err();
    assert!(e.explanation().contains("spanner.instances.list in locked-analytics"));
    let e = instances(&c, fakecloud::DISABLED).unwrap_err();
    assert_eq!(e.title(), "The Spanner API is switched off");
    assert!(e.explanation().contains("fresh-start-731"));
    assert_eq!(instances(&c, fakecloud::EMPTY).unwrap(), []);
}

#[test]
fn a_dropped_call_closes_its_connection() {
    let fake = FakeCloud::start();
    let c = cloud(&fake);
    fake.fault(Fault::new("/instances", FaultKind::Slow(10_000)));
    let api = c.spanner.clone();
    let call = c.runtime.run(async move { api.instances(fakecloud::PROD).await });
    wait(|| fake.count("/instances") == 1);
    drop(call);
    wait(|| fake.abandoned().len() == 1);
}

#[test]
fn no_connection_reads_as_offline() {
    let gone = {
        let fake = FakeCloud::start();
        fake.url()
    };
    let c = Cloud::new(Endpoint::local(&gone).unwrap(), Arc::new(FixedToken));
    let e = instances(&c, fakecloud::PROD).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Offline);
    assert!(
        !e.detail.contains("127.0.0.1"),
        "the address must not leak: {}",
        e.detail
    );
}

fn wait(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(5), "took too long");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_fake_cloud_can_misbehave_in_every_way() {
    let fake = FakeCloud::start();
    let c = cloud(&fake);
    let kind = |fault| {
        fake.clear_faults();
        fake.fault(Fault::new("/instances", fault));
        instances(&c, fakecloud::PROD).map_err(|e| e.kind)
    };
    assert!(matches!(
        kind(FaultKind::Forbidden),
        Err(ErrorKind::PermissionDenied { .. })
    ));
    assert!(matches!(kind(FaultKind::Quota), Err(ErrorKind::Quota { .. })));
    assert_eq!(kind(FaultKind::Expired).unwrap_err(), ErrorKind::SessionExpired);
    assert_eq!(
        kind(FaultKind::Unavailable).unwrap_err(),
        ErrorKind::Server { status: 503 }
    );
    assert!(matches!(
        kind(FaultKind::BadGateway),
        Err(ErrorKind::Server { status: 502 })
    ));
    assert!(kind(FaultKind::DropAfter).is_err());
    assert_eq!(kind(FaultKind::Empty).unwrap().len(), 0);
    let started = Instant::now();
    assert_eq!(kind(FaultKind::Slow(200)).unwrap().len(), 3);
    assert!(started.elapsed() >= Duration::from_millis(200));
}

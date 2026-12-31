//! The Secret Manager client against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::secrets::{State, Value, Verb};
use cloud_gcp::*;
use fakecloud::{EMPTY, FLOOD, FakeCloud, Fault, FaultKind, LOCKED, PROD, STAGING};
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
    fn run<T>(&self, work: impl Future<Output = T>) -> T {
        self.cloud.runtime.block_on(work)
    }

    fn secrets(&self) -> &dyn SecretsApi {
        self.cloud.secrets.as_ref()
    }
}

const NEW: &str = "example-new-value-not-a-secret";

fn permission(error: cloud_core::CloudError) -> String {
    let ErrorKind::PermissionDenied { permission, .. } = error.kind else {
        panic!("{error:?}");
    };
    permission.unwrap()
}

#[test]
fn every_page_of_secrets_is_listed_with_its_facts() {
    let s = setup();
    let all = s.run(s.secrets().secrets(STAGING)).unwrap();
    assert_eq!(all.len(), 400);

    let prod = s.run(s.secrets().secrets(PROD)).unwrap();
    let find = |name: &str| prod.iter().find(|x| x.name == name).unwrap();
    let database = find("database-url");
    assert_eq!(database.locations, ["europe-west1", "europe-west4"]);
    assert_eq!(database.labels["team"], "orders");
    assert!(find("payments-api-key").locations.is_empty());
    assert_eq!(find("payments-api-key").aliases["stable"], 3);
    assert_eq!(find("service-config").rotates_every, Some(30));
    assert!(find("service-config").next_rotation.is_some());
    assert_eq!(find("session-signing-key").destroy_delay, Some(30));
    assert!(find("session-signing-key").expires.is_some());
    assert!(prod.windows(2).all(|w| w[0].created >= w[1].created));
    // The list alone, never the versions of each.
    assert!(s.fake.requests().iter().all(|r| !r.contains("/versions")));
}

#[test]
fn versions_come_newest_first_in_every_state() {
    let s = setup();
    let versions = s.run(s.secrets().versions(PROD, "payments-api-key")).unwrap();
    let states: Vec<_> = versions.iter().map(|v| (v.number, v.state)).collect();
    assert_eq!(
        states,
        [(3, State::Enabled), (2, State::Disabled), (1, State::Destroyed)]
    );
    assert!(s.run(s.secrets().versions(PROD, "not-yet-filled")).unwrap().is_empty());
    let waiting = s.run(s.secrets().versions(PROD, "session-signing-key")).unwrap();
    assert!(waiting[1].destroy_at.is_some());
}

#[test]
fn a_value_is_read_by_number_and_checked() {
    let s = setup();
    let value = s.run(s.secrets().value(PROD, "payments-api-key", 3)).unwrap();
    assert_eq!(value.text(), Some("example-payments-key-not-a-secret"));
    let asked = s.fake.requests();
    assert!(asked.last().unwrap().ends_with("/versions/3:access"), "{asked:?}");
    assert!(asked.iter().all(|r| !r.contains("latest")));

    let broken = s.run(s.secrets().value(STAGING, "wrong-checksum", 1)).unwrap_err();
    assert!(broken.detail.contains("checksum"), "{broken:?}");
    assert!(!format!("{broken:?}").contains("example-value"));

    let binary = s.run(s.secrets().value(PROD, "tls-keystore", 1)).unwrap();
    assert_eq!(binary.text(), None);
}

#[test]
fn a_refusal_names_the_permission() {
    let s = setup();
    assert_eq!(
        permission(s.run(s.secrets().secrets(LOCKED)).unwrap_err()),
        "secretmanager.secrets.list"
    );
    assert_eq!(s.run(s.secrets().secrets(FLOOD)).unwrap().len(), 1);
    let refused = s.run(s.secrets().value(FLOOD, "ingest-key", 1)).unwrap_err();
    assert_eq!(permission(refused), "secretmanager.versions.access");
    assert!(s.run(s.secrets().secrets(EMPTY)).unwrap().is_empty());
}

#[test]
fn a_version_is_added_switched_off_and_destroyed() {
    let s = setup();
    let api = s.secrets();
    let added = s.run(api.add(PROD, "payments-api-key", &Value::new(NEW))).unwrap();
    assert_eq!((added.number, added.state), (4, State::Enabled));
    let change = |number, verb, etag: &str| s.run(api.change(PROD, "payments-api-key", number, verb, etag));
    let off = change(4, Verb::Disable, &added.etag).unwrap();
    assert_eq!(off.state, State::Disabled);
    // On old facts.
    let stale = change(4, Verb::Enable, &added.etag).unwrap_err();
    assert!(stale.detail.contains("etag"), "{stale:?}");
    assert_eq!(change(4, Verb::Destroy, &off.etag).unwrap().state, State::Destroyed);
}

#[test]
fn a_delayed_destroy_waits_and_enabling_cancels_it() {
    let s = setup();
    let api = s.secrets();
    let versions = s.run(api.versions(PROD, "session-signing-key")).unwrap();
    let change = |verb, etag: &str| s.run(api.change(PROD, "session-signing-key", 2, verb, etag)).unwrap();
    let waiting = change(Verb::Destroy, &versions[0].etag);
    assert_eq!(waiting.state, State::Disabled);
    assert!(waiting.destroy_at.is_some());
    let back = change(Verb::Enable, &waiting.etag);
    assert_eq!((back.state, back.destroy_at), (State::Enabled, None));
}

#[test]
fn a_secret_is_created_where_it_was_asked_for() {
    let s = setup();
    let api = s.secrets();
    let made = s
        .run(api.create(PROD, "report-token", &["europe-west1".into()]))
        .unwrap();
    assert_eq!(made.locations, ["europe-west1"]);
    assert!(s.run(api.create(PROD, "auto-token", &[])).unwrap().locations.is_empty());
    assert!(s.run(api.create(PROD, "auto-token", &[])).is_err());
    assert_eq!(s.run(api.secret(PROD, "report-token")).unwrap().name, "report-token");
}

#[test]
fn the_grants_on_a_secret_are_read() {
    let s = setup();
    let policy = s.run(s.secrets().policy(PROD, "public-feature-flags")).unwrap();
    assert!(format!("{policy:?}").contains("allUsers"));
}

/// Whatever goes wrong, what was sent and what came back stay out of the error.
#[test]
fn no_error_repeats_a_value() {
    let s = setup();
    let kinds = [
        FaultKind::Forbidden,
        FaultKind::Quota,
        FaultKind::Unavailable,
        FaultKind::BadGateway,
        FaultKind::DropAfter,
        FaultKind::Expired,
        // An answer with the value in it that cannot be read.
        FaultKind::Cut,
    ];
    for kind in kinds {
        let both: &[&str] = if kind == FaultKind::Cut {
            &[":access"]
        } else {
            &[":access", ":addVersion"]
        };
        for matches in both.iter().copied() {
            s.fake.clear_faults();
            s.fake.fault(Fault::new(matches, kind.clone()));
            let error = if matches == ":access" {
                s.run(s.secrets().value(PROD, "payments-api-key", 3)).map(drop)
            } else {
                s.run(s.secrets().add(PROD, "payments-api-key", &Value::new(NEW)))
                    .map(drop)
            };
            let said = format!("{:?}", error.unwrap_err());
            for value in ["example-payments-key", NEW, "ZXhhbXBsZS"] {
                assert!(!said.contains(value), "{matches} {kind:?}: {said}");
            }
        }
    }
    assert!(
        s.fake
            .requests()
            .iter()
            .all(|r| !r.contains(NEW) && !r.contains("ZXhhbXBsZS"))
    );
}

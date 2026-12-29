//! The Artifact Registry client against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::registry::{Format, Repository};
use cloud_gcp::*;
use fakecloud::{EMPTY, FLOOD, FakeCloud, Fault, FaultKind, LOCKED, PROD};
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
    fn repositories(&self, project: &str) -> Result<Repositories, cloud_core::CloudError> {
        self.cloud.runtime.block_on(self.cloud.registry.repositories(project))
    }

    fn repository(&self, project: &str, id: &str) -> Repository {
        let all = self.repositories(project).unwrap();
        all.list.into_iter().find(|r| r.id == id).unwrap()
    }
}

#[test]
fn the_repositories_of_every_location_come_together() {
    let s = setup();
    let all = s.repositories(PROD).unwrap();
    assert!(all.missed.is_empty());
    let ids: Vec<_> = all.list.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["libs-go", "libs-npm", "services", "tooling", "web"]);
    let services = &all.list[2];
    assert_eq!(services.format, Format::Docker);
    assert_eq!(services.location, "europe-west1");
    assert_eq!(cloud_core::format::bytes(services.size.unwrap()), "48.2 GB");
    assert_eq!(services.cleanup.len(), 2);
    assert_eq!(all.list[3].location, "us-central1");
}

#[test]
fn a_location_that_fails_is_named_and_the_others_are_shown() {
    let s = setup();
    let fault = Fault::new("locations/us-central1/repositories", FaultKind::Forbidden);
    s.fake.fault(fault);
    let all = s.repositories(PROD).unwrap();
    assert_eq!(all.list.len(), 4);
    assert_eq!(all.missed.len(), 1);
    assert_eq!(all.missed[0].location, "us-central1");
    assert!(matches!(all.missed[0].error.kind, ErrorKind::PermissionDenied { .. }));
}

#[test]
fn no_permission_is_an_error_and_an_empty_project_is_not() {
    let s = setup();
    let refused = s.repositories(LOCKED).unwrap_err();
    let ErrorKind::PermissionDenied { permission, .. } = refused.kind else {
        panic!("{refused:?}");
    };
    assert_eq!(permission.as_deref(), Some("artifactregistry.repositories.list"));
    assert!(s.repositories(EMPTY).unwrap().list.is_empty());
}

#[test]
fn every_page_of_images_is_added_up() {
    let s = setup();
    let services = s.repository(PROD, "services");
    let images = s.cloud.runtime.block_on(s.cloud.registry.images(&services)).unwrap();
    assert!(images.complete);
    assert_eq!(images.packages["checkout-api"].versions, 214);
    assert_eq!(images.packages.len(), 4);
    assert_eq!(
        cloud_core::format::bytes(images.packages["checkout-api"].size),
        "18.4 GB"
    );
    let pages = s.fake.requests();
    let pages = pages.iter().filter(|r| r.contains("/dockerImages")).count();
    assert!(pages > 1, "{pages}");
}

#[test]
fn too_many_images_are_counted_as_at_least() {
    let s = setup();
    let builds = s.repository(FLOOD, "builds");
    let images = s.cloud.runtime.block_on(s.cloud.registry.images(&builds)).unwrap();
    assert!(!images.complete);
    assert_eq!(images.packages.values().map(|t| t.versions).sum::<u64>(), 2000);
}

#[test]
fn a_package_with_a_slash_in_its_name_opens_with_its_versions() {
    let s = setup();
    let npm = s.repository(PROD, "libs-npm");
    let packages = s.cloud.runtime.block_on(s.cloud.registry.packages(&npm)).unwrap();
    let ui = packages.iter().find(|p| p.name == "@northwind/ui").unwrap();
    let versions = s
        .cloud
        .runtime
        .block_on(s.cloud.registry.versions(&npm, &ui.id))
        .unwrap();
    assert_eq!(versions.len(), 57);
    assert_eq!(versions[0].tags, ["latest"]);
    assert_eq!(versions[0].size, None);
    assert!(versions.windows(2).all(|w| w[0].created >= w[1].created));
}

#[test]
fn versions_of_an_image_have_their_tags_digest_and_size() {
    let s = setup();
    let services = s.repository(PROD, "services");
    let versions = s
        .cloud
        .runtime
        .block_on(s.cloud.registry.versions(&services, "checkout-api"))
        .unwrap();
    assert_eq!(versions.len(), 214);
    assert_eq!(versions[0].tags, ["latest", "v2.41.0"]);
    assert!(versions[0].id.starts_with("sha256:9f2c41aa7b0e"));
    assert_eq!(cloud_core::format::bytes(versions[0].size.unwrap()), "88.4 MB");
    assert!(versions[3].tags.is_empty());
    assert!(
        s.fake.requests().iter().any(|r| r.contains("view=FULL")),
        "only the full view has the tags"
    );
}

#[test]
fn every_page_of_locations_repositories_and_packages_is_read() {
    let s = setup();
    let all = s.repositories(PROD).unwrap();
    assert_eq!(all.list.len(), 5);
    let services = s.repository(PROD, "services");
    let packages = s.cloud.runtime.block_on(s.cloud.registry.packages(&services)).unwrap();
    assert_eq!(packages.len(), 4);
    let requests = s.fake.requests();
    let followed = |what: &str| requests.iter().any(|r| r.contains(what) && r.contains("pageToken="));
    for what in ["/locations?", "/repositories?", "/packages?"] {
        assert!(followed(what), "{what}: {requests:?}");
    }
}

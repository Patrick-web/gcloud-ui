//! The Cloud Storage client and its file jobs against the stand-in.

use cloud_core::storage::Object;
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::storage::jobs::{self, Meter, Report, Work, beginning, everything, files_on_disk};
use cloud_gcp::storage::*;
use cloud_gcp::*;
use fakecloud::{FakeCloud, Fault, FaultKind, PROD};
use serde_json::json;
use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

const MEDIA: &str = "northwind-media-assets";
const INVOICES: &str = "northwind-invoices-eu";
const LAKE: &str = "northwind-data-lake-raw";
const LOGS: &str = "northwind-web-logs";

struct Setup {
    fake: FakeCloud,
    cloud: Cloud,
    dir: tempfile::TempDir,
}

fn setup() -> Setup {
    let fake = FakeCloud::start();
    let cloud = Cloud::new(Endpoint::local(&fake.url()).unwrap(), Arc::new(FixedToken));
    let dir = tempfile::tempdir().unwrap();
    Setup { fake, cloud, dir }
}

fn at(bucket: &str) -> At {
    At {
        project: PROD.into(),
        bucket: bucket.into(),
        pays: false,
    }
}

fn folder(prefix: &str) -> Listing {
    Listing {
        prefix: prefix.into(),
        ..Listing::default()
    }
}

impl Setup {
    fn wait<T>(&self, f: impl Future<Output = Result<T, CloudError>>) -> Result<T, CloudError> {
        self.cloud.runtime.block_on(f)
    }

    fn api(&self) -> &dyn StorageApi {
        self.cloud.storage.as_ref()
    }

    fn object(&self, bucket: &str, name: &str) -> Object {
        self.wait(self.api().object(&at(bucket), name, None)).unwrap()
    }

    fn run(&self, work: Vec<Work>, replace: bool) -> Report {
        let meter = Arc::new(Meter::default());
        self.wait(jobs::run(self.cloud.storage.clone(), work, replace, meter.clone()))
            .unwrap();
        meter.report()
    }

    fn download(&self, bucket: &str, name: &str, to: &str) -> Work {
        Work::Download {
            at: at(bucket),
            object: self.object(bucket, name),
            to: self.dir.path().join(to),
            over: None,
        }
    }

    fn upload(&self, content: &[u8], bucket: &str, name: &str) -> Work {
        let from = self.dir.path().join("from.bin");
        std::fs::write(&from, content).unwrap();
        Work::Upload {
            at: at(bucket),
            from,
            size: content.len() as u64,
            name: name.into(),
            over: None,
        }
    }

    /// Every name in the test folder, hidden ones too.
    fn on_disk(&self) -> Vec<String> {
        let mut all: Vec<_> = std::fs::read_dir(self.dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }
}

fn copy(object: Object, from: &str, bucket: &str, name: &str, and_remove: bool) -> Work {
    Work::Copy {
        at: at(from),
        object,
        to: Target {
            bucket: bucket.into(),
            name: name.into(),
            ..Target::default()
        },
        and_remove,
    }
}

#[test]
fn every_page_of_buckets_and_files_is_read() {
    let s = setup();
    let buckets = s.wait(s.api().buckets(PROD)).unwrap();
    assert!(buckets.len() > 40, "{}", buckets.len());
    let media = buckets.iter().find(|b| b.name == MEDIA).unwrap();
    assert!(media.versioning.enabled && media.location == "EU");

    let first = s.wait(s.api().page(&at(LOGS), &folder("requests/"), None)).unwrap();
    assert_eq!(
        (first.files.len(), first.files[999].name.as_str()),
        (1000, "requests/request-000999.log")
    );
    let second = s
        .wait(s.api().page(&at(LOGS), &folder("requests/"), first.next.as_deref()))
        .unwrap();
    assert_eq!(second.files[0].name, "requests/request-001000.log");
    let meter = Meter::default();
    let all = s
        .wait(everything(s.api(), &at(LAKE), "warehouse/", Show::Live, &meter))
        .unwrap();
    assert_eq!((all.len(), meter.files.load(Relaxed)), (336, 336));
}

#[test]
fn one_level_shows_its_folders_and_a_pattern_looks_below() {
    let s = setup();
    let top = s.wait(s.api().page(&at(MEDIA), &folder(""), None)).unwrap();
    assert_eq!(
        top.folders,
        ["/", "audio/", "docs/", "icons/", "odd names/", "photos/", "video/"]
    );
    assert_eq!(
        top.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["404.html", "index.html", "robots.txt"]
    );
    let what = Listing {
        prefix: "photos/".into(),
        deep: true,
        glob: Some(cloud_core::storage::place::anywhere("photos/", "pier")),
        show: Show::Live,
    };
    let found = s.wait(s.api().page(&at(MEDIA), &what, None)).unwrap();
    assert_eq!(found.files.len(), 2);
}

#[test]
fn odd_names_are_found_read_and_removed() {
    let s = setup();
    let names: Vec<_> = s
        .fake
        .names(MEDIA, "")
        .into_iter()
        .filter(|n| n.contains("odd") || n.starts_with('/'))
        .collect();
    assert_eq!(names.len(), 10);
    for name in names.iter().filter(|n| !n.ends_with('/')) {
        let o = s.object(MEDIA, name);
        assert_eq!(&o.name, name);
        let (bytes, whole) = s
            .wait(beginning(s.api(), &at(MEDIA), &o, 100, &Default::default()))
            .unwrap();
        assert_eq!(
            (bytes.as_slice(), whole),
            (&b"A note with an odd name.\n"[..], true),
            "{name}"
        );
        s.wait(s.api().delete(&at(MEDIA), name, o.generation, true)).unwrap();
    }
    assert_eq!(s.fake.names(MEDIA, "odd names/"), ["odd names/"]);
}

#[test]
fn a_refusal_names_the_permission() {
    let s = setup();
    let e = s
        .wait(s.api().page(&at("northwind-hr-restricted"), &folder(""), None))
        .unwrap_err();
    let ErrorKind::PermissionDenied { permission, .. } = &e.kind else {
        panic!("{e:?}")
    };
    assert_eq!(permission.as_deref(), Some("storage.objects.list"));
}

#[test]
fn a_bucket_that_charges_the_reader_is_told_who_pays() {
    let s = setup();
    let mut there = at("northwind-partner-exchange");
    assert_eq!(
        s.wait(s.api().page(&there, &folder(""), None)).unwrap_err().kind,
        ErrorKind::Invalid
    );
    there.pays = true;
    assert_eq!(
        s.wait(s.api().page(&there, &folder(""), None)).unwrap().folders,
        ["inbox/", "outbox/"]
    );
}

#[test]
fn a_download_arrives_whole_and_never_replaces() {
    let s = setup();
    let work = || s.download(MEDIA, "photos/pier.jpg", "deep/pier.jpg");
    assert_eq!(s.run(vec![work()], false).done, 1);
    let there = s.dir.path().join("deep/pier.jpg");
    assert_eq!(
        std::fs::read(&there).unwrap(),
        s.fake.content(MEDIA, "photos/pier.jpg").unwrap()
    );
    std::fs::write(&there, "mine").unwrap();
    let again = s.run(vec![work()], false);
    assert_eq!((again.done, again.existing.len()), (0, 1));
    assert_eq!(std::fs::read(&there).unwrap(), b"mine");
    assert_eq!(s.run(vec![work()], true).done, 1);
    assert_ne!(std::fs::read(&there).unwrap(), b"mine");
}

#[test]
fn a_download_that_is_cut_off_goes_on_where_it_stopped() {
    let s = setup();
    let work = s.download(LAKE, "models/berth-forecast.bin", "model.bin");
    s.fake.fault(Fault::new("alt=media", FaultKind::Cut).times(3));
    let report = s.run(vec![work], false);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(s.fake.count("alt=media"), 4);
    assert!(
        std::fs::read(s.dir.path().join("model.bin")).unwrap()
            == s.fake.content(LAKE, "models/berth-forecast.bin").unwrap()
    );
}

#[test]
fn a_damaged_download_is_not_kept() {
    let s = setup();
    let Work::Download {
        at,
        mut object,
        to,
        over,
    } = s.download(MEDIA, "robots.txt", "robots.txt")
    else {
        unreachable!()
    };
    object.crc32c = "AAAAAA==".into();
    let report = s.run(vec![Work::Download { at, object, to, over }], false);
    assert!(report.failed[0].1.detail.contains("damaged"));
    assert_eq!(s.on_disk(), Vec::<String>::new(), "nothing is left behind");
}

#[test]
fn a_file_that_is_stored_packed_is_saved_unpacked() {
    let s = setup();
    let report = s.run(
        vec![
            s.download(LOGS, "nginx/access-packed.log", "a.log"),
            s.download(LOGS, "nginx/empty.log", "empty.log"),
        ],
        false,
    );
    assert_eq!((report.done, report.failed.len()), (2, 0));
    assert!(
        std::fs::read_to_string(s.dir.path().join("a.log"))
            .unwrap()
            .starts_with("10.8.")
    );
    assert_eq!(std::fs::read(s.dir.path().join("empty.log")).unwrap(), b"");
    let (text, whole) = s
        .wait(beginning(
            s.api(),
            &at(LOGS),
            &s.object(LOGS, "nginx/access-packed.log"),
            4096,
            &Default::default(),
        ))
        .unwrap();
    assert!(text.starts_with(b"10.8.") && !whole);
}

#[test]
fn stopping_a_download_leaves_nothing_behind() {
    let s = setup();
    let work = s.download(LAKE, "models/berth-forecast.bin", "model.bin");
    s.fake.fault(Fault::new("alt=media", FaultKind::Drip(50)));
    let meter = Arc::new(Meter::default());
    let call = s
        .cloud
        .runtime
        .run(jobs::run(s.cloud.storage.clone(), vec![work], false, meter.clone()));
    let started = std::time::Instant::now();
    while meter.bytes_done.load(Relaxed) == 0 {
        assert!(started.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(s.on_disk().len(), 1);
    drop(call);
    while !s.on_disk().is_empty() {
        assert!(started.elapsed().as_secs() < 10, "{:?}", s.on_disk());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn an_upload_in_parts_survives_a_lost_connection() {
    let s = setup();
    let content: Vec<u8> = (0..20_000_000u32).map(|i| (i % 251) as u8).collect();
    s.fake
        .fault(Fault::new("PUT storage.googleapis.com/upload", FaultKind::Cut).times(2));
    let report = s.run(vec![s.upload(&content, LAKE, "in/big.json")], false);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert!(s.fake.content(LAKE, "in/big.json").unwrap() == content);
    assert_eq!(
        s.fake.about(LAKE, "in/big.json").unwrap()["contentType"],
        "application/json"
    );
    assert_eq!(s.run(vec![s.upload(b"", LAKE, "in/empty.txt")], false).done, 1);
    assert_eq!(s.fake.open_uploads(), 0);
}

#[test]
fn an_upload_never_replaces_unless_it_is_told_to() {
    let s = setup();
    let before = s.fake.content(MEDIA, "robots.txt");
    let report = s.run(vec![s.upload(b"new", MEDIA, "robots.txt")], false);
    assert_eq!((report.done, report.existing.len()), (0, 1));
    assert_eq!(s.fake.content(MEDIA, "robots.txt"), before);
    // Told to replace what was found, it does. A file that came meanwhile stays, and is shown.
    let told = |r: Report| r.existing.into_iter().map(|e| e.replacing()).collect::<Vec<_>>();
    let work = told(report);
    s.fake.put(MEDIA, "robots.txt", "text/plain", "written by a colleague");
    let report = s.run(work, true);
    assert_eq!((report.done, report.existing.len()), (0, 1));
    assert!(report.existing[0].changed);
    assert_eq!(report.existing[0].there.as_ref().unwrap().size, 22);
    assert_eq!(s.fake.content(MEDIA, "robots.txt").unwrap(), b"written by a colleague");
    assert_eq!(s.run(told(report), false).done, 1);
    assert_eq!(s.fake.content(MEDIA, "robots.txt").unwrap(), b"new");
}

#[test]
fn a_download_replaces_only_the_file_that_was_found() {
    let s = setup();
    let path = s.dir.path().join("mine.txt");
    std::fs::write(&path, "mine").unwrap();
    let mut report = s.run(vec![s.download(MEDIA, "robots.txt", "mine.txt")], false);
    assert_eq!(report.existing[0].here.as_ref().unwrap().size, 4);
    std::fs::write(&path, "written meanwhile").unwrap();
    report = s.run(vec![report.existing.remove(0).replacing()], false);
    assert!(report.existing[0].changed && report.done == 0);
    assert_eq!(std::fs::read(&path).unwrap(), b"written meanwhile");
    report = s.run(vec![report.existing.remove(0).replacing()], false);
    assert_eq!(report.done, 1);
    assert_eq!(
        std::fs::read(&path).unwrap(),
        s.fake.content(MEDIA, "robots.txt").unwrap()
    );
}

#[test]
fn a_copy_replaces_only_the_file_that_was_found() {
    let s = setup();
    let o = s.object(MEDIA, "robots.txt");
    let report = s.run(vec![copy(o, MEDIA, INVOICES, "readme.txt", false)], false);
    assert_eq!(report.done, 1);
    let o = s.object(MEDIA, "index.html");
    let mut report = s.run(vec![copy(o, MEDIA, INVOICES, "readme.txt", false)], false);
    s.fake.put(INVOICES, "readme.txt", "text/plain", "newer");
    report = s.run(vec![report.existing.remove(0).replacing()], false);
    assert!(report.existing[0].changed && report.done == 0);
    assert_eq!(s.fake.content(INVOICES, "readme.txt").unwrap(), b"newer");
    // Somebody deleted it: then nothing is in the way.
    s.fake.fault(Fault::new("rewriteTo", FaultKind::DropAfter).times(1));
    report = s.run(vec![report.existing.remove(0).replacing()], false);
    assert_eq!(report.done, 1, "a lost answer is no conflict: {report:?}");
}

#[test]
fn what_is_missing_is_named() {
    let s = setup();
    let o = s.object(MEDIA, "robots.txt");
    let why = |r: Report| r.failed[0].1.detail.clone();
    let lost = s.run(vec![copy(o.clone(), MEDIA, "no-such-bucket", "a", true)], false);
    assert_eq!(why(lost), "There is no bucket named no-such-bucket.");
    // In a bucket without versions, the old content is gone.
    s.fake.put(LAKE, "a.txt", "text/plain", "one");
    let old = s.object(LAKE, "a.txt");
    s.fake.put(LAKE, "a.txt", "text/plain", "two");
    let changed = s.run(vec![copy(old.clone(), LAKE, MEDIA, "a.txt", true)], false);
    assert!(why(changed).starts_with("It changed after it was counted"));
    let now = s.object(LAKE, "a.txt");
    assert_eq!(
        s.run(
            vec![Work::Delete {
                at: at(LAKE),
                object: now.clone()
            }],
            false
        )
        .done,
        1
    );
    let gone = s.run(vec![copy(now, LAKE, MEDIA, "a.txt", true)], false);
    assert!(why(gone).starts_with("It is no longer there"));
}

#[test]
fn the_last_copy_of_a_file_is_never_removed_by_trying_a_move_again() {
    let s = setup();
    let o = s.object(MEDIA, "robots.txt");
    let bytes = s.fake.content(MEDIA, "robots.txt").unwrap();
    s.fake.fault(Fault::new("DELETE", FaultKind::Forbidden).times(1));
    let mut report = s.run(vec![copy(o, MEDIA, INVOICES, "robots.txt", true)], false);
    let (left, _) = report.failed.remove(0);
    // Meanwhile someone removes the copy.
    let stray = s.object(INVOICES, "robots.txt");
    let work = Work::Delete {
        at: at(INVOICES),
        object: stray,
    };
    assert_eq!(s.run(vec![work], false).done, 1);

    let mut report = s.run(vec![left], false);
    assert_eq!(report.done, 0);
    let (left, e) = report.failed.remove(0);
    let said = format!("{} {}", e.title(), e.detail);
    assert!(said.contains("The copy is no longer there"), "{said}");
    assert_eq!(
        s.fake.content(MEDIA, "robots.txt").unwrap(),
        bytes,
        "the only copy stays"
    );
    // The next time it is a whole move again.
    assert_eq!(s.run(vec![left], false).done, 1);
    assert_eq!(s.fake.content(INVOICES, "robots.txt").unwrap(), bytes);
    assert!(s.fake.content(MEDIA, "robots.txt").is_none());
}

#[test]
fn a_move_that_stops_half_way_only_has_the_old_file_left_to_remove() {
    let s = setup();
    let o = s.object(MEDIA, "robots.txt");
    s.fake.fault(Fault::new("DELETE", FaultKind::Forbidden).times(1));
    let mut report = s.run(vec![copy(o, MEDIA, INVOICES, "robots.txt", true)], false);
    let (left, e) = report.failed.remove(0);
    assert!(matches!(e.kind, ErrorKind::PermissionDenied { .. }));
    assert!(matches!(left, Work::Finish { .. }));
    assert!(s.fake.content(INVOICES, "robots.txt").is_some());
    assert_eq!(s.run(vec![left], false).done, 1);
    assert!(s.fake.content(MEDIA, "robots.txt").is_none());
}

#[test]
fn a_large_copy_goes_in_steps_and_a_move_removes_last() {
    let s = setup();
    let big = s.object(LAKE, "models/berth-forecast.bin");
    let work = copy(big.clone(), LAKE, INVOICES, "kept/model.bin", true);
    s.fake.fault(Fault::new("rewriteTo", FaultKind::Unavailable).times(2));
    assert_eq!(s.run(vec![work], false).done, 1);
    let log = s.fake.requests();
    let last_copy = log.iter().rposition(|r| r.contains("rewriteTo")).unwrap();
    let removed = log.iter().position(|r| r.starts_with("DELETE")).unwrap();
    assert!(last_copy < removed && s.fake.count("rewriteToken") >= 2);
    assert!(s.fake.content(LAKE, "models/berth-forecast.bin").is_none());
    assert_eq!(
        s.fake.about(INVOICES, "kept/model.bin").unwrap()["crc32c"],
        big.crc32c.as_str()
    );
}

#[test]
fn a_copy_whose_answer_was_lost_is_not_a_conflict_with_itself() {
    let s = setup();
    let o = s.object(MEDIA, "robots.txt");
    s.fake.fault(Fault::new("rewriteTo", FaultKind::DropAfter).times(1));
    let report = s.run(vec![copy(o, MEDIA, MEDIA, "copy.txt", true)], false);
    assert_eq!((report.done, report.existing.len()), (1, 0), "{:?}", report.failed);
    assert!(s.fake.content(MEDIA, "copy.txt").is_some() && s.fake.content(MEDIA, "robots.txt").is_none());
}

#[test]
fn a_move_keeps_a_file_that_changed_meanwhile() {
    let s = setup();
    let old = s.object(MEDIA, "robots.txt");
    s.fake.put(MEDIA, "robots.txt", "text/plain", "written by a colleague");
    let report = s.run(vec![copy(old.clone(), MEDIA, MEDIA, "moved.txt", true)], false);
    assert_eq!(report.failed[0].1.kind, ErrorKind::Conflict);
    assert_eq!(s.fake.content(MEDIA, "robots.txt").unwrap(), b"written by a colleague");
    let taken = s.run(vec![copy(old, MEDIA, MEDIA, "index.html", true)], false);
    assert_eq!(
        (taken.existing.len(), s.fake.content(MEDIA, "robots.txt").is_some()),
        (1, true)
    );
}

#[test]
fn a_delete_takes_only_what_was_counted_and_says_what_failed() {
    let s = setup();
    let meter = Meter::default();
    let counted = s
        .wait(everything(s.api(), &at(INVOICES), "2026/01/", Show::Live, &meter))
        .unwrap();
    s.fake.put(INVOICES, "2026/01/late.pdf", "application/pdf", "late");
    s.fake.fault(Fault::new("invoice-001003", FaultKind::Forbidden));
    let work = counted
        .into_iter()
        .map(|object| Work::Delete {
            at: at(INVOICES),
            object,
        })
        .collect();
    let report = s.run(work, false);
    assert_eq!((report.done, report.failed.len()), (23, 1));
    assert_eq!(report.failed[0].0.name(), "2026/01/invoice-001003.pdf");
    assert_eq!(
        s.fake.names(INVOICES, "2026/01/"),
        ["2026/01/invoice-001003.pdf", "2026/01/late.pdf"]
    );
}

#[test]
fn a_lost_login_stops_the_rest_at_once() {
    let s = setup();
    let meter = Meter::default();
    let all = s
        .wait(everything(s.api(), &at(INVOICES), "2026/", Show::Live, &meter))
        .unwrap();
    let total = all.len();
    s.fake.fault(Fault::new("DELETE", FaultKind::Expired));
    let work = all
        .into_iter()
        .map(|object| Work::Delete {
            at: at(INVOICES),
            object,
        })
        .collect();
    let report = s.run(work, false);
    assert_eq!((report.done, report.failed.len()), (0, total));
    assert!(s.fake.count("DELETE") < 30, "{}", s.fake.count("DELETE"));
}

#[test]
fn deleted_files_come_back_from_versions_and_from_soft_delete() {
    let s = setup();
    for (bucket, name, show) in [
        (MEDIA, "robots.txt", Show::Versions),
        (INVOICES, "2026/summary.csv", Show::SoftDeleted),
    ] {
        let o = s.object(bucket, name);
        let content = s.fake.content(bucket, name);
        s.run(
            vec![Work::Delete {
                at: at(bucket),
                object: o,
            }],
            false,
        );
        assert!(s.fake.content(bucket, name).is_none());
        let old = s
            .wait(everything(s.api(), &at(bucket), name, show, &Meter::default()))
            .unwrap();
        assert!(!old[0].is_live());
        let report = s.run(
            vec![Work::Restore {
                at: at(bucket),
                object: old[0].clone(),
                over: None,
            }],
            false,
        );
        assert_eq!(report.done, 1, "{:?}", report.failed);
        assert_eq!(s.fake.content(bucket, name), content);
    }
}

#[test]
fn metadata_that_changed_meanwhile_is_not_overwritten() {
    let s = setup();
    let o = s.object(MEDIA, "robots.txt");
    let changed = s
        .wait(s.api().patch(
            &at(MEDIA),
            &o,
            json!({"cacheControl": "no-store", "metadata": {"a": "1"}}),
        ))
        .unwrap();
    assert_eq!(
        (changed.cache_control.as_str(), changed.metadata["a"].as_str()),
        ("no-store", "1")
    );
    let late = s.wait(s.api().patch(&at(MEDIA), &o, json!({"cacheControl": "public"})));
    assert_eq!(late.unwrap_err().kind, ErrorKind::Conflict);
    let gone = s
        .wait(s.api().patch(&at(MEDIA), &changed, json!({"metadata": {"a": null}})))
        .unwrap();
    assert!(gone.metadata.is_empty());
    // Another class rewrites the file and keeps the rest.
    let to = Target {
        bucket: MEDIA.into(),
        name: "robots.txt".into(),
        class: Some("NEARLINE".into()),
        over: Some(gone.generation),
    };
    s.wait(s.api().rewrite(&at(MEDIA), &gone, &to, None)).unwrap();
    // An older generation cannot be overwritten.
    assert_eq!(
        s.wait(s.api().rewrite(&at(MEDIA), &gone, &to, None)).unwrap_err().kind,
        ErrorKind::Conflict
    );
    let now = s.object(MEDIA, "robots.txt");
    assert_eq!(
        (
            now.storage_class.as_str(),
            now.cache_control.as_str(),
            now.content_type.as_str()
        ),
        ("NEARLINE", "no-store", "text/plain")
    );
}

#[test]
fn bucket_settings_access_and_signatures() {
    let s = setup();
    let b = s.wait(s.api().bucket(&at(INVOICES))).unwrap();
    let on = s
        .wait(s.api().patch_bucket(
            &at(INVOICES),
            b.metageneration,
            json!({"versioning": {"enabled": true}}),
        ))
        .unwrap();
    assert!(on.versioning.enabled && on.metageneration == b.metageneration + 1);
    let late = s.wait(
        s.api()
            .patch_bucket(&at(INVOICES), b.metageneration, json!({"labels": {"a": "b"}})),
    );
    assert_eq!(late.unwrap_err().kind, ErrorKind::Conflict);
    assert!(s.wait(s.api().policy(&at(MEDIA))).unwrap().is_public());
    let accounts = s.wait(s.api().accounts(PROD)).unwrap();
    assert_eq!(s.wait(s.api().sign(PROD, &accounts[0], "text")).unwrap().len(), 256);
    let e = s.wait(s.api().sign(PROD, &accounts[1], "text")).unwrap_err();
    assert!(
        e.explanation().contains("iam.serviceAccounts.signBlob"),
        "{}",
        e.explanation()
    );
}

#[test]
fn files_on_this_mac_keep_their_folders() {
    let s = setup();
    let root = s.dir.path().join("site");
    std::fs::create_dir_all(root.join("css/deep")).unwrap();
    for f in ["index.html", ".DS_Store", "css/a.css", "css/deep/b.css"] {
        std::fs::write(root.join(f), f).unwrap();
    }
    // Windows lets only some users make links.
    #[cfg(unix)]
    std::os::unix::fs::symlink(Path::new("/etc"), root.join("link")).unwrap();
    let names: Vec<_> = files_on_disk(&[root], "web/")
        .unwrap()
        .into_iter()
        .map(|f| f.2)
        .collect();
    assert_eq!(
        names,
        ["web/site/css/a.css", "web/site/css/deep/b.css", "web/site/index.html"]
    );
}

#[test]
fn the_stand_in_hands_out_no_address_off_this_mac() {
    let s = setup();
    let api = s.api();
    let address = s.wait(api.start_upload(&at(MEDIA), "docs/new.txt", "text/plain", 3, None));
    let address = address.unwrap();
    assert!(address.starts_with(&s.fake.url()), "{address}");
    s.wait(api.send_part(&address, 0, 3, "new".into())).unwrap();
    assert_eq!(s.object(MEDIA, "docs/new.txt").size, 3);
}

#[test]
fn an_upload_address_elsewhere_is_refused() {
    let s = setup();
    let sent = s.wait(
        s.api()
            .send_part("https://elsewhere.example.com/upload", 0, 3, "new".into()),
    );
    assert!(sent.is_err());
}

//! What is in the buckets at the start.

use super::samples::{log, packed, pdf, picture, sound};
use super::store::{Blob, Bucket, Store, Version, days_ago};
use crate::{PROD, STAGING};
use image::ImageFormat;
use serde_json::{Value, json};
use std::sync::Arc;

pub const LOGS: &str = "northwind-web-logs";

fn bucket(project: &str, name: &str, about: Value) -> Bucket {
    let mut all = json!({
        "kind": "storage#bucket", "id": name, "name": name, "metageneration": "3",
        "location": "EUROPE-WEST1", "locationType": "region", "storageClass": "STANDARD",
        "timeCreated": days_ago(700.), "updated": days_ago(21.), "labels": {"team": "platform", "env": "prod"},
        "iamConfiguration": {"publicAccessPrevention": "enforced", "uniformBucketLevelAccess": {"enabled": true}},
        "softDeletePolicy": {"retentionDurationSeconds": "604800"},
    });
    for (k, v) in about.as_object().unwrap() {
        all[k] = v.clone();
    }
    Bucket {
        project: project.into(),
        about: all,
        policy: json!({"version": 3, "etag": "CAE=", "bindings": [
            {"role": "roles/storage.admin", "members": ["group:platform@example.com"]},
            {"role": "roles/storage.objectViewer", "members": ["serviceAccount:web-frontend@northwind-prod-4481.iam.gserviceaccount.com", "user:ada@example.com"]},
            {"role": "roles/storage.legacyBucketOwner", "members": ["projectOwner:northwind-prod-4481", "projectEditor:northwind-prod-4481"]},
        ]}),
        files: Default::default(),
    }
}

fn put(b: &mut Bucket, name: &str, kind: &str, blob: &Arc<Blob>, age: f64) {
    let versions = b.files.entry(name.into()).or_default();
    // The one before stopped being the live one at that moment.
    if let Some(before) = versions.last_mut() {
        before.about["timeDeleted"] = json!(days_ago(age));
    }
    versions.push(Version::new(name, kind, blob.clone(), age));
}

fn blob(bytes: impl Into<Vec<u8>>) -> Arc<Blob> {
    Arc::new(Blob::new(bytes.into()))
}

pub fn fill(store: &mut Store) {
    media(store);
    invoices(store);
    lake(store);
    rest(store);
}

fn media(store: &mut Store) {
    let mut b = bucket(
        PROD,
        "northwind-media-assets",
        json!({
            "location": "EU", "locationType": "multi-region", "versioning": {"enabled": true},
            "iamConfiguration": {"publicAccessPrevention": "inherited", "uniformBucketLevelAccess": {"enabled": true}},
            "cors": [{"origin": ["https://northwind.example.com"], "method": ["GET", "HEAD"], "responseHeader": ["Content-Type"], "maxAgeSeconds": 3600}],
            "website": {"mainPageSuffix": "index.html", "notFoundPage": "404.html"},
            "lifecycle": {"rule": [
                {"action": {"type": "Delete"}, "condition": {"numNewerVersions": 5, "isLive": false}},
                {"action": {"type": "SetStorageClass", "storageClass": "NEARLINE"}, "condition": {"age": 90, "matchesPrefix": ["archive/"]}},
            ]},
        }),
    );
    b.policy["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"role": "roles/storage.objectViewer", "members": ["allUsers"]}));
    let picture = |w, h, t, f| blob(picture(w, h, t, f));
    put(
        &mut b,
        "photos/harbour-dawn.png",
        "image/png",
        &picture(640, 400, 0, ImageFormat::Png),
        400.,
    );
    put(
        &mut b,
        "photos/harbour-dawn.png",
        "image/png",
        &picture(640, 400, 40, ImageFormat::Png),
        90.,
    );
    put(
        &mut b,
        "photos/harbour-dawn.png",
        "image/png",
        &picture(960, 600, 90, ImageFormat::Png),
        2.,
    );
    let live = b.files.get_mut("photos/harbour-dawn.png").unwrap().last_mut().unwrap();
    live.about["cacheControl"] = json!("public, max-age=3600");
    live.about["metadata"] = json!({"photographer": "M. Okafor", "rights": "all, until 2031", "alt-text": "Boats in the harbour of Göteborg at dawn"});
    put(
        &mut b,
        "photos/pier.jpg",
        "image/jpeg",
        &picture(800, 500, 20, ImageFormat::Jpeg),
        33.,
    );
    put(
        &mut b,
        "photos/pier.webp",
        "image/webp",
        &picture(400, 250, 60, ImageFormat::WebP),
        33.,
    );
    put(
        &mut b,
        "photos/buoy.gif",
        "image/gif",
        &picture(160, 160, 80, ImageFormat::Gif),
        33.,
    );
    put(
        &mut b,
        "photos/no-type",
        "application/octet-stream",
        &blob(vec![0u8, 1, 2, 3, 250, 251]),
        33.,
    );
    put(
        &mut b,
        "photos/scan-0001.JPG",
        "application/octet-stream",
        &picture(300, 420, 10, ImageFormat::Jpeg),
        33.,
    );
    put(
        &mut b,
        "photos/broken.png",
        "image/png",
        &blob(b"this is not a picture".to_vec()),
        33.,
    );
    put(
        &mut b,
        "icons/anchor.svg",
        "image/svg+xml",
        &blob(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="240" height="240" fill="none" stroke="#1f6feb" stroke-width="2"><circle cx="12" cy="5" r="3"/><path d="M12 8v14M5 12H2a10 10 0 0 0 20 0h-3"/></svg>"##,
        ),
        210.,
    );
    put(
        &mut b,
        "video/harbour.mp4",
        "video/mp4",
        &blob(include_bytes!("../../assets/harbour.mp4").to_vec()),
        12.,
    );
    put(
        &mut b,
        "video/broken.mp4",
        "video/mp4",
        &blob(b"not a film".to_vec()),
        12.,
    );
    put(&mut b, "audio/fog-horn.wav", "audio/wav", &blob(sound(4)), 12.);
    put(
        &mut b,
        "docs/berth-prices.pdf",
        "application/pdf",
        &blob(pdf("Berth prices 2027", 3)),
        8.,
    );
    put(
        &mut b,
        "docs/damaged.pdf",
        "application/pdf",
        &blob(b"%PDF-1.4 nothing".to_vec()),
        8.,
    );
    put(
        &mut b,
        "index.html",
        "text/html",
        &blob(
            "<!doctype html>\n<html lang=\"en\">\n  <head><title>Northwind</title></head>\n  <body><h1>Berths, by the hour</h1></body>\n</html>\n",
        ),
        3.,
    );
    put(
        &mut b,
        "404.html",
        "text/html",
        &blob("<!doctype html>\n<title>Not here</title>\n"),
        300.,
    );
    put(
        &mut b,
        "robots.txt",
        "text/plain",
        &blob("User-agent: *\nDisallow: /internal/\n"),
        500.,
    );
    // Deleted yesterday, so only an older version is left.
    put(
        &mut b,
        "photos/old-logo.png",
        "image/png",
        &picture(200, 80, 0, ImageFormat::Png),
        600.,
    );
    b.files.get_mut("photos/old-logo.png").unwrap()[0].about["timeDeleted"] = json!(days_ago(1.));
    odd_names(&mut b);
    store.buckets.insert("northwind-media-assets".into(), b);
}

/// Names that break careless code.
fn odd_names(b: &mut Bucket) {
    let note = blob("A note with an odd name.\n");
    for name in [
        "odd names/",
        "odd names/with space.txt",
        "odd names/50% off?.txt",
        "odd names/a#b&c=d+e.txt",
        "odd names/año nuevo – 新年.txt",
        "odd names//double slash.txt",
        "odd names/../climbs out.txt",
        "odd names/quote's \"and\" more.txt",
        "odd names/a-very-long-name-that-goes-on-and-on-because-somebody-put-the-whole-title-of-the-booking-into-it-2026-12-24T08-15-00Z-final-version-really-final-7.txt",
        "/leading slash.txt",
    ] {
        let empty = blob(vec![]);
        put(
            b,
            name,
            "text/plain",
            if name.ends_with('/') { &empty } else { &note },
            44.,
        );
    }
}

fn invoices(store: &mut Store) {
    let mut b = bucket(
        PROD,
        "northwind-invoices-eu",
        json!({
            "labels": {"team": "finance", "env": "prod", "data": "customer"},
            "lifecycle": {"rule": [{"action": {"type": "Delete"}, "condition": {"age": 3650}}]},
        }),
    );
    let papers: Vec<_> = (0..6)
        .map(|i| blob(pdf(&format!("Invoice {}", 4400 + i), 1 + i % 2)))
        .collect();
    for month in 1..=12 {
        for n in 0..24 {
            let name = format!("2026/{month:02}/invoice-{:06}.pdf", month * 1000 + n);
            put(
                &mut b,
                &name,
                "application/pdf",
                &papers[n % 6],
                f64::from(12 - month as i32) * 30. + n as f64,
            );
        }
    }
    let rows: String = (0..400)
        .map(|i| {
            format!(
                "{},\"Harbour {}, dock {}\",{}.{:02},{}\n",
                12_000 + i,
                i % 9,
                i % 4,
                i * 37 % 900,
                i % 100,
                if i % 11 == 0 { "" } else { "PAID" }
            )
        })
        .collect();
    put(
        &mut b,
        "2026/summary.csv",
        "text/csv",
        &blob(format!("invoice,customer,total,status\n{rows}")),
        1.,
    );
    put(&mut b, "2026/export.json", "application/json", &blob(serde_json::to_vec(&json!({
        "exported": "2026-12-24T06:00:00Z", "currency": "EUR", "count": 9007199254740993u64,
        "customers": [{"name": "Göteborg Hamn", "address": {"street": "152 Harbour Street", "geo": {"lat": 57.7, "lng": 11.9}}, "tags": ["berth", "crane"], "note": null}],
    })).unwrap()), 1.);
    put(
        &mut b,
        "2026/broken.json",
        "application/json",
        &blob("{\"half\": [1, 2,"),
        1.,
    );
    store.buckets.insert("northwind-invoices-eu".into(), b);
}

/// Filled when it is first asked for: most tests never look at 100,000 files.
pub fn logs(b: &mut Bucket) {
    let pieces: Vec<_> = (0..40).map(|i| blob(log(3 + i * 7, i))).collect();
    for i in 0..100_000usize {
        let name = format!("requests/request-{i:06}.log");
        put(
            b,
            &name,
            "text/plain",
            &pieces[i * 7 % 40],
            (100_000 - i) as f64 / 4000.,
        );
    }
    put(b, "nginx/access-today.log", "text/plain", &blob(log(12_000, 5)), 0.1);
    put(
        b,
        "nginx/access-packed.log",
        "text/plain",
        &blob(packed(&log(4000, 9))),
        1.,
    );
    b.files.get_mut("nginx/access-packed.log").unwrap()[0].about["contentEncoding"] = json!("gzip");
    put(b, "nginx/empty.log", "text/plain", &blob(vec![]), 1.);
}

fn lake(store: &mut Store) {
    let mut b = bucket(
        PROD,
        "northwind-data-lake-raw",
        json!({
            "location": "US-CENTRAL1", "softDeletePolicy": {"retentionDurationSeconds": "0"},
            "hierarchicalNamespace": {"enabled": false}, "labels": {},
        }),
    );
    let part = blob(vec![7u8; 90_000]);
    for table in ["bookings", "payments", "sensor_readings"] {
        for day in 1..=28 {
            for hour in [0, 6, 12, 18] {
                let name = format!(
                    "warehouse/{table}/year=2026/month=11/day={day:02}/hour={hour:02}/part-00000-7f3a.c000.snappy.parquet"
                );
                put(&mut b, &name, "application/octet-stream", &part, f64::from(50 - day));
            }
        }
    }
    let big = blob(
        (0..24 * 1024 * 1024u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
            .collect::<Vec<_>>(),
    );
    put(
        &mut b,
        "models/berth-forecast.bin",
        "application/octet-stream",
        &big,
        5.,
    );
    put(
        &mut b,
        "models/huge-checkpoint.bin",
        "application/octet-stream",
        &Arc::new(Blob::pretend(3_400_000_000)),
        5.,
    );
    put(
        &mut b,
        "models/poster-too-large.png",
        "image/png",
        &Arc::new(Blob::pretend(88_000_000)),
        5.,
    );
    code(&mut b);
    // Photos from the phone of an inspector. The first lies on its side, with a mark that says how to turn it.
    let heic = include_bytes!("../../assets/pictures/crane.heic").to_vec();
    let avif = include_bytes!("../../assets/pictures/crane.avif").to_vec();
    let half = heic[..heic.len() / 2].to_vec();
    put(&mut b, "inspections/crane.heic", "image/heic", &blob(heic), 4.);
    // Its upload stopped half way.
    put(&mut b, "inspections/half-sent.heic", "image/heic", &blob(half), 4.);
    put(
        &mut b,
        "inspections/crane.avif",
        "application/octet-stream",
        &blob(avif),
        4.,
    );
    store.buckets.insert("northwind-data-lake-raw".into(), b);
}

/// The programs that fill the lake.
fn code(b: &mut Bucket) {
    let all: [(&str, &str, &str); 5] = [
        (
            "load_bookings.py",
            "text/x-python",
            include_str!("../../assets/code/load_bookings.py"),
        ),
        (
            "main.go",
            "application/octet-stream",
            include_str!("../../assets/code/main.go"),
        ),
        ("berths.ts", "text/plain", include_str!("../../assets/code/berths.ts")),
        (
            "deploy.sh",
            "application/x-sh",
            include_str!("../../assets/code/deploy.sh"),
        ),
        (
            "README.md",
            "text/markdown",
            include_str!("../../assets/code/README.md"),
        ),
    ];
    for (name, kind, words) in all {
        put(b, &format!("pipeline/{name}"), kind, &blob(words), 6.);
    }
}

fn rest(store: &mut Store) {
    let note = blob("Kept.\n");
    let logs = bucket(
        PROD,
        LOGS,
        json!({
            "storageClass": "NEARLINE",
            "lifecycle": {"rule": [{"action": {"type": "Delete"}, "condition": {"age": 30}}]},
        }),
    );
    store.buckets.insert(LOGS.into(), logs);
    let mut add = |project: &str, name: &str, about: Value, files: &[&str]| {
        let mut b = bucket(project, name, about);
        for f in files {
            put(&mut b, f, "text/plain", &note, 60.);
        }
        store.buckets.insert(name.into(), b);
    };
    add(
        PROD,
        "northwind-backups-archive",
        json!({
            "storageClass": "ARCHIVE", "softDeletePolicy": {"retentionDurationSeconds": "0"},
            "retentionPolicy": {"retentionPeriod": "31536000", "isLocked": true, "effectiveTime": days_ago(700.)},
        }),
        &["spanner/2026-11-30.avro", "spanner/2026-12-23.avro"],
    );
    add(PROD, "northwind-hr-restricted", json!({}), &["salaries.csv"]);
    add(
        PROD,
        "northwind-partner-exchange",
        json!({
            "billing": {"requesterPays": true},
            // Access can be given for each file.
            "iamConfiguration": {"publicAccessPrevention": "inherited", "uniformBucketLevelAccess": {"enabled": false}},
        }),
        &["inbox/manifest.txt", "outbox/manifest.txt"],
    );
    add(
        PROD,
        "northwind-new-and-empty",
        json!({"timeCreated": days_ago(0.2)}),
        &[],
    );
    for i in 1..=34 {
        add(
            PROD,
            &format!("northwind-build-cache-{i:02}"),
            json!({"labels": {}}),
            &["cache.txt"],
        );
    }
    add(
        STAGING,
        "northwind-staging-assets",
        json!({}),
        &["photos/test.txt", "readme.txt"],
    );
    let partner = store.buckets.get_mut("northwind-partner-exchange").unwrap();
    let shared = &mut partner.files.get_mut("outbox/manifest.txt").unwrap()[0];
    shared.about["acl"] = json!([{"entity": "allUsers", "role": "READER"}]);
    let archive = store.buckets.get_mut("northwind-backups-archive").unwrap();
    for versions in archive.files.values_mut() {
        versions[0].about["retentionExpirationTime"] = json!(days_ago(-300.));
        versions[0].about["storageClass"] = json!("ARCHIVE");
    }
}

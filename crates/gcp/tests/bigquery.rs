//! The BigQuery client against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::bigquery::*;
use cloud_gcp::*;
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, LOCKED, PROD};
use serde_json::json;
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

const ORDERS: &str = "SELECT * FROM `northwind-prod-4481.sales.orders`";

fn query(sql: &str) -> Query {
    Query {
        sql: sql.into(),
        maximum_bytes: DEFAULT_LIMIT,
        ..Default::default()
    }
}

impl Setup {
    fn run<T: Send>(&self, work: impl std::future::Future<Output = T>) -> T {
        self.cloud.runtime.block_on(work)
    }

    fn table(&self, dataset: &str, id: &str) -> Table {
        let name = TableRef {
            project: PROD.into(),
            dataset: dataset.into(),
            id: id.into(),
            ..Default::default()
        };
        self.run(self.cloud.bigquery.table(&name)).unwrap()
    }

    fn start(&self, sql: &str, id: &JobId) -> Result<Job, cloud_core::CloudError> {
        self.run(self.cloud.bigquery.run(PROD, &query(sql), id))
    }

    fn history(&self, everyone: bool, state: Option<JobState>, page: Option<&str>) -> JobPage {
        let filter = JobFilter { everyone, state };
        self.run(self.cloud.bigquery.jobs(PROD, filter, page)).unwrap()
    }

    /// The requests that started a job for real.
    fn started(&self) -> usize {
        let sent = self.fake.jobs_sent();
        sent.iter().filter(|b| b["configuration"]["dryRun"] != true).count()
    }
}

#[test]
fn datasets_and_their_tables_load_in_pages() {
    let s = setup();
    let datasets = s.run(s.cloud.bigquery.datasets(PROD)).unwrap();
    let ids: Vec<&str> = datasets.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, ["analytics", "archive", "frankfurt_logs", "sales"]);
    assert_eq!(datasets[2].location, "europe-west3");

    let first = s.run(s.cloud.bigquery.tables(PROD, "archive", None)).unwrap();
    assert_eq!(first.tables.len(), 1000);
    let second = s
        .run(s.cloud.bigquery.tables(PROD, "archive", first.next.as_deref()))
        .unwrap();
    assert_eq!(second.tables[0].id, "log_01000");
    let views = s.run(s.cloud.bigquery.tables(PROD, "analytics", None)).unwrap();
    assert_eq!(views.tables[0].kind, TableKind::View);
    assert!(views.next.is_none());
    assert!(s.run(s.cloud.bigquery.datasets(EMPTY)).unwrap().is_empty());
}

#[test]
fn a_table_comes_with_its_schema_and_details() {
    let s = setup();
    let orders = s.table("sales", "orders");
    assert_eq!((orders.rows, orders.bytes), (Some(2_500), Some(3 << 29)));
    assert_eq!(orders.partitioning.as_deref(), Some("By day on ordered_at"));
    assert_eq!(orders.clustering, ["country"]);
    assert_eq!(orders.location, "EU");
    assert_eq!(orders.description, "One row per order");
    assert_eq!(orders.expires, Some(1_893_456_000_000));
    assert_eq!(orders.fields[3].fields[2].fields[0].name, "city");
    assert_eq!(orders.name.kind, TableKind::Table);
    let view = s.table("analytics", "daily_revenue");
    assert!(view.view.unwrap().starts_with("SELECT DATE"));
    assert_eq!(view.rows, None);
}

#[test]
fn a_preview_reads_rows_in_pages_without_a_job() {
    let s = setup();
    let orders = s.table("sales", "orders");
    let first = s.run(s.cloud.bigquery.preview(&orders, None)).unwrap();
    assert_eq!((first.rows.len(), first.total), (500, Some(2_500)));
    let row = &first.rows[0];
    assert_eq!(row[0], json!("9007199254740993"));
    assert_eq!(row[1], json!("2026-11-02T00:00:00Z"));
    assert_eq!(row[3]["address"]["city"], "Utrecht");
    assert_eq!(row[7], json!("12345678901234567890.123456789"));
    assert!(first.rows[4][3].is_null());
    assert_eq!(first.rows[1][6], json!(""));
    assert_eq!(first.rows[2][4][1]["sku"], "SKU-1");
    let next = s.run(s.cloud.bigquery.preview(&orders, first.next.as_deref())).unwrap();
    assert_eq!(next.rows[0][0], json!("9007199254741493"));
    assert!(s.fake.jobs_sent().is_empty());
}

#[test]
fn a_view_has_no_preview_and_is_not_asked_for_one() {
    let s = setup();
    let view = s.table("analytics", "daily_revenue");
    let error = s.run(s.cloud.bigquery.preview(&view, None)).unwrap_err();
    assert!(error.detail.contains("view"), "{error:?}");
    assert_eq!(s.fake.count("/daily_revenue/data"), 0);
}

#[test]
fn a_dry_run_says_what_a_query_reads_and_starts_nothing() {
    let s = setup();
    let estimate = s.run(s.cloud.bigquery.dry_run(PROD, &query(ORDERS))).unwrap();
    assert_eq!((estimate.bytes, estimate.accuracy), (Some(3 << 29), Accuracy::AtMost));
    assert_eq!(
        (estimate.statement.as_str(), estimate.location.as_deref()),
        ("SELECT", Some("EU"))
    );
    assert_eq!(estimate.fields[0].name, "order_id");
    assert_eq!(s.started(), 0);
    let sent = &s.fake.jobs_sent()[0]["configuration"];
    assert_eq!(sent["query"]["useLegacySql"], false);
    assert_eq!(sent["query"]["maximumBytesBilled"], i64::MAX.to_string());

    let error = s.run(s.cloud.bigquery.dry_run(PROD, &query("SELEC 1"))).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Invalid);
    assert_eq!(error_position(&error.detail), Some((1, 1)));
}

#[test]
fn parameters_are_sent_with_their_types() {
    let s = setup();
    let mut asked = query("SELECT * FROM sales.orders WHERE country = @country AND note = @note");
    asked.params = vec![
        Param {
            name: "country".into(),
            kind: "STRING".into(),
            value: Some("NL".into()),
        },
        Param {
            name: "note".into(),
            kind: "STRING".into(),
            value: None,
        },
    ];
    s.run(s.cloud.bigquery.dry_run(PROD, &asked)).unwrap();
    let sent = &s.fake.jobs_sent()[0]["configuration"]["query"];
    assert_eq!(sent["parameterMode"], "NAMED");
    assert_eq!(
        sent["queryParameters"],
        json!([
            {"name": "country", "parameterType": {"type": "STRING"}, "parameterValue": {"value": "NL"}},
            {"name": "note", "parameterType": {"type": "STRING"}, "parameterValue": {}},
        ])
    );
}

#[test]
fn anything_but_a_select_is_never_started() {
    let s = setup();
    for sql in [
        "DELETE FROM sales.orders WHERE true",
        "UPDATE sales.orders SET note = '' WHERE true",
        "CREATE TABLE sales.copy AS SELECT 1",
        "DROP TABLE sales.orders",
        "EXPORT DATA OPTIONS() AS SELECT 1",
        "SELECT 1; DELETE FROM sales.orders WHERE true",
    ] {
        let error = s.start(sql, &JobId::new()).unwrap_err();
        assert!(
            error.detail.starts_with("Only SELECT queries run here."),
            "{sql}: {error:?}"
        );
    }
    assert_eq!(s.started(), 0);
}

#[test]
fn a_run_carries_its_limit_and_its_id() {
    let s = setup();
    let id = JobId::new();
    let job = s.start(ORDERS, &id).unwrap();
    assert_eq!(
        (job.name.id.as_str(), job.name.location.as_deref()),
        (id.as_str(), Some("EU"))
    );
    assert_eq!(job.outcome(), Outcome::Succeeded);
    assert_eq!(job.bytes_billed, Some(3 << 29));
    let sent = s.fake.jobs_sent().pop().unwrap();
    assert_eq!(
        sent["configuration"]["query"]["maximumBytesBilled"],
        DEFAULT_LIMIT.to_string()
    );
    assert_eq!(sent["jobReference"]["jobId"], id.as_str());
    assert_ne!(JobId::new().as_str(), id.as_str());
    assert!(
        id.as_str()
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
    );

    // A limit of nothing must not reach Google as no limit at all.
    let mut none = query(ORDERS);
    none.maximum_bytes = 0;
    let job = s.run(s.cloud.bigquery.run(PROD, &none, &JobId::new())).unwrap();
    assert_eq!(job.error.unwrap().reason, "bytesBilledLimitExceeded");
}

#[test]
fn a_query_above_the_limit_fails_without_being_billed() {
    let s = setup();
    let job = s.start("SELECT * FROM analytics.events", &JobId::new()).unwrap();
    assert_eq!(job.outcome(), Outcome::Failed);
    assert_eq!(job.bytes_billed, Some(0));
    let error = s.run(s.cloud.bigquery.results(&job.name, None)).unwrap_err();
    assert!(error.detail.contains("limit for bytes billed"), "{error:?}");
}

#[test]
fn results_read_further_in_pages_without_running_again() {
    let s = setup();
    let job = s.start(ORDERS, &JobId::new()).unwrap();
    let first = s.run(s.cloud.bigquery.results(&job.name, None)).unwrap();
    assert!(first.complete && !first.cache_hit);
    assert_eq!((first.page.rows.len(), first.page.total), (500, Some(2_500)));
    assert_eq!(first.fields[0].name, "order_id");
    assert_eq!(first.page.rows[0][1], json!("2026-11-02T00:00:00Z"));
    assert_eq!(first.bytes_processed, Some(3 << 29));
    let next = s
        .run(s.cloud.bigquery.results(&job.name, first.page.next.as_deref()))
        .unwrap();
    assert_eq!(next.page.rows[0][0], json!("9007199254741493"));
    assert_eq!(s.started(), 1);
}

#[test]
fn a_running_query_can_be_stopped() {
    let s = setup();
    s.fake.hold_jobs();
    let job = s.start("SELECT * FROM frankfurt_logs.requests", &JobId::new()).unwrap();
    assert_eq!(job.outcome(), Outcome::Running);
    // Outside US and EU a job is found only with its location.
    assert_eq!(job.name.location.as_deref(), Some("europe-west3"));
    assert!(!s.run(s.cloud.bigquery.results(&job.name, None)).unwrap().complete);
    let stopped = s.run(s.cloud.bigquery.cancel(&job.name)).unwrap();
    assert_eq!(stopped.outcome(), Outcome::Cancelled);
    assert_eq!(
        s.run(s.cloud.bigquery.job(&job.name)).unwrap().outcome(),
        Outcome::Cancelled
    );
}

#[test]
fn a_lost_answer_does_not_start_a_second_job() {
    let s = setup();
    // The dry run goes first and is left alone.
    let mut fault = Fault::new("POST bigquery.googleapis.com", FaultKind::DropAfter).times(1);
    fault.skip = 1;
    s.fake.fault(fault);
    let id = JobId::new();
    let job = s.start(ORDERS, &id).unwrap();
    assert_eq!(job.name.id, id.as_str());
    assert_eq!(s.started(), 2, "the job was sent twice");
    assert_eq!(
        s.history(false, None, None)
            .jobs
            .iter()
            .filter(|j| j.name.id == id.as_str())
            .count(),
        1
    );
    // The same id again finds the job, and never takes it for another query.
    assert_eq!(s.start(ORDERS, &id).unwrap().name.id, id.as_str());
    let error = s.start("SELECT 1", &id).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Exists);
}

#[test]
fn the_history_says_whose_jobs_it_shows() {
    let s = setup();
    let all = s.history(true, None, None);
    assert!(all.everyone);
    assert!(
        all.jobs
            .iter()
            .any(|j| j.user.as_deref() == Some("ana@northwind.example"))
    );
    // Loads and the like are not queries.
    assert_eq!(all.jobs.len(), 49);
    let more = s.history(true, None, all.next.as_deref());
    assert_eq!(more.jobs.len(), 20);
    assert!(more.next.is_none());
    let mine = s.history(false, None, None);
    assert!(!mine.everyone);
    assert!(
        mine.jobs
            .iter()
            .all(|j| j.user.as_deref() == Some("dev@northwind.example"))
    );

    let running = s.history(true, Some(JobState::Running), None);
    assert_eq!(running.jobs.len(), 1);
    assert_eq!(running.jobs[0].outcome(), Outcome::Running);
    assert!(running.jobs[0].sql.starts_with("SELECT country"));
    let done = s.history(true, Some(JobState::Done), None);
    assert!(
        done.jobs
            .iter()
            .any(|j| j.outcome() == Outcome::Failed && j.duration_ms().is_some())
    );

    s.fake.fault(Fault::new("allUsers=true", FaultKind::Forbidden));
    let refused = s.history(true, None, None);
    assert!(!refused.everyone);
    assert_eq!(refused.jobs.len(), mine.jobs.len());
}

#[test]
fn a_missing_permission_is_named() {
    let s = setup();
    let error = s.run(s.cloud.bigquery.datasets(LOCKED)).unwrap_err();
    let ErrorKind::PermissionDenied { permission, .. } = &error.kind else {
        panic!("{error:?}")
    };
    assert_eq!(permission.as_deref(), Some("bigquery.datasets.get"));
    s.fake.fault(Fault::new("/orders/data", FaultKind::Forbidden));
    let orders = s.table("sales", "orders");
    let error = s.run(s.cloud.bigquery.preview(&orders, None)).unwrap_err();
    assert!(error.explanation().contains("bigquery.tables.getData"), "{error:?}");
}

#[test]
fn names_from_the_server_cannot_change_the_path() {
    let s = setup();
    for bad in ["..", ".", ""] {
        let job = JobRef {
            project: PROD.into(),
            id: bad.into(),
            location: None,
        };
        assert_eq!(
            s.run(s.cloud.bigquery.cancel(&job)).unwrap_err().kind,
            ErrorKind::Unexpected
        );
        assert!(s.run(s.cloud.bigquery.tables(PROD, bad, None)).is_err());
    }
    assert!(s.fake.requests().is_empty());
    let job = JobRef {
        project: PROD.into(),
        id: "a/../b?x=1#%41".into(),
        location: None,
    };
    assert_eq!(s.run(s.cloud.bigquery.job(&job)).unwrap_err().kind, ErrorKind::NotFound);
    assert!(
        s.fake.requests()[0].contains("/jobs/a%2F..%2Fb%3Fx%3D1%23%2541"),
        "{:?}",
        s.fake.requests()
    );
}

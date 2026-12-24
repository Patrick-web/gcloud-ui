//! The Spanner client against Google's own emulator: does real Spanner SQL agree with what the app writes?
//! Runs only through `scripts/emulator-test.sh`, which starts and removes its own container.

use cloud_core::spanner::export::insert;
use cloud_core::spanner::filter::{Filter, Op};
use cloud_core::spanner::page::{self, View};
use cloud_core::spanner::schema::Schema;
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::spanner::*;
use cloud_gcp::*;
use serde_json::{Value, json};
use std::future::Future;
use std::sync::Arc;

const DB: &str = "projects/test-project/instances/local/databases/shop";

struct Setup(Cloud);

/// Nothing when the emulator was not asked for.
fn setup() -> Option<Setup> {
    let url = std::env::var("GCLOUD_UI_SPANNER_EMULATOR").ok()?;
    let end = Endpoint::emulator(&url).unwrap();
    Some(Setup(Cloud::new(end, Arc::new(FixedToken))))
}

impl Setup {
    fn wait<T>(&self, f: impl Future<Output = Result<T, CloudError>>) -> Result<T, CloudError> {
        self.0.runtime.block_on(f)
    }

    fn api(&self) -> &dyn SpannerApi {
        self.0.spanner.as_ref()
    }

    fn read(&self, q: Query) -> Result<Answer, CloudError> {
        self.wait(read_all(self.api(), DB, q, usize::MAX))
    }

    fn change(&self, sql: &str) {
        let t = self.wait(self.api().begin(DB)).unwrap();
        self.wait(self.api().run_in(&t, Query::new(sql), 1, 0)).unwrap();
        self.wait(self.api().commit(&t)).unwrap();
    }

    fn schema(&self) -> Schema {
        self.wait(self.api().schema(DB)).unwrap()
    }
}

fn bound(b: cloud_core::spanner::filter::Bound) -> Query {
    Query {
        sql: b.sql,
        params: b.params,
        ..Default::default()
    }
}

/// One after the other: they share a database.
#[test]
#[ignore = "needs the emulator: scripts/emulator-test.sh"]
fn real_spanner_agrees() {
    let s = setup().expect("GCLOUD_UI_SPANNER_EMULATOR names the emulator");
    the_schema_is_read(&s);
    rows_are_written_and_seen_after_the_commit(&s);
    every_page_follows_the_last(&s);
    filters_are_understood(&s);
    a_copied_insert_runs(&s);
    a_mistake_is_the_mistake_of_the_text(&s);
    a_partitioned_change_says_at_least(&s);
    the_schema_is_changed(&s);
}

fn the_schema_is_read(s: &Setup) {
    let schema = s.schema();
    let t = schema.table("Orders").expect("Orders");
    let key: Vec<_> = t.key.iter().map(|k| (k.column.as_str(), k.descending)).collect();
    assert_eq!(key, [("Region", false), ("Id", true)]);
    assert_eq!(t.column("Name").unwrap().written, "STRING(80)");
    assert!(!t.column("Name").unwrap().nullable && t.column("Note").unwrap().nullable);
    assert!(t.column("Upper").unwrap().generated.is_some());
    assert!(t.indexes.iter().any(|i| i.name == "OrdersByName"));
    assert_eq!(schema.table("Lines").unwrap().parent.as_deref(), Some("Orders"));
    assert!(!s.wait(s.api().ddl(DB)).unwrap().statements.is_empty());
}

fn rows_are_written_and_seen_after_the_commit(s: &Setup) {
    let api = s.api();
    let count = || s.read(Query::new("SELECT COUNT(*) FROM Orders")).unwrap().rows[0][0].clone();
    let sql = "INSERT INTO Orders (Region, Id, Name, Note, Total, Tags, Info, `At`) \
        SELECT IF(MOD(n, 3) = 0, NULL, CONCAT('r', CAST(MOD(n, 3) AS STRING))), n, CONCAT('Name ', CAST(n AS STRING)), \
        IF(MOD(n, 2) = 0, NULL, IF(n = 1, 'NULL', '')), CAST(n AS NUMERIC) / 4, ['a', NULL], \
        JSON '{\"deep\": {\"er\": 5}}', TIMESTAMP '2026-12-24T10:00:00.123456789Z' \
        FROM UNNEST(GENERATE_ARRAY(1, 100)) AS n";
    let t = s.wait(api.begin(DB)).unwrap();
    let a = s.wait(api.run_in(&t, Query::new(sql), 1, 0)).unwrap();
    assert_eq!(a.changed(), Some(100));
    s.wait(api.rollback(&t)).unwrap();
    assert_eq!(count(), json!("0"));
    let t = s.wait(api.begin(DB)).unwrap();
    s.wait(api.run_in(&t, Query::new(sql), 1, 0)).unwrap();
    let returned = "UPDATE Orders SET Note = 'seen' WHERE Id = 7 THEN RETURN Id, Note";
    let a = s.wait(api.run_in(&t, Query::new(returned), 2, 10)).unwrap();
    assert_eq!((a.changed(), a.rows), (Some(1), vec![vec![json!("7"), json!("seen")]]));
    assert!(!s.wait(api.commit(&t)).unwrap().at.is_empty());
    assert_eq!(count(), json!("100"));
}

fn every_page_follows_the_last(s: &Setup) {
    let schema = s.schema();
    let t = schema.table("Orders").unwrap();
    // By the key, whose first part may be NULL and whose second goes down, and by a column with NULLs.
    for (column, descending) in [
        (None, false),
        (Some("Note"), false),
        (Some("Note"), true),
        (Some("Region"), true),
    ] {
        let view = View {
            sort: column.map(|c| page::Sort {
                column: c.into(),
                descending,
            }),
            page_size: 7,
            ..View::default()
        };
        let (mut seen, mut last) = (vec![], None::<Vec<Value>>);
        for _ in 0..40 {
            let a = s.read(bound(page::query(t, &view, last.as_deref()).unwrap())).unwrap();
            let id = a.fields.iter().position(|f| f.0 == "Id").unwrap();
            seen.extend(a.rows.iter().map(|r| r[id].to_string()));
            if a.rows.len() < 7 {
                break;
            }
            last = a.rows.last().cloned();
        }
        assert_eq!(seen.len(), 100, "{column:?} {descending}: every row, once");
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 100, "{column:?} {descending}: no row twice");
    }
}

fn filters_are_understood(s: &Setup) {
    let schema = s.schema();
    let t = schema.table("Orders").unwrap();
    let count = |column: &str, path: &[&str], op, value: &str| -> i64 {
        let filters = vec![Filter {
            column: column.into(),
            path: path.iter().map(|p| p.to_string()).collect(),
            op,
            value: value.into(),
            on: true,
        }];
        let view = View {
            filters,
            ..View::default()
        };
        let a = s.read(bound(page::count(t, &view).unwrap()));
        let a = a.unwrap_or_else(|e| panic!("{column} {op:?} {value}: {e:?}"));
        a.rows[0][0].as_str().unwrap().parse().unwrap()
    };
    assert_eq!(count("Note", &[], Op::Is, "NULL"), 1, "the word");
    assert_eq!(count("Note", &[], Op::Null, ""), 50, "nothing");
    assert_eq!(count("Name", &[], Op::Is, "Name 12"), 1);
    assert_eq!(count("Name", &[], Op::Contains, "NAME 1"), 12, "capitals do not matter");
    assert_eq!(count("Total", &[], Op::Is, "0.25"), 1);
    assert_eq!(count("Info", &["deep", "er"], Op::Is, "5"), 100);
}

fn a_copied_insert_runs(s: &Setup) {
    let a = s.read(Query::new(
        "SELECT Region, Id, Name, Note, Total, Tags, Info, `At` FROM Orders WHERE Id = 1",
    ));
    let a = a.unwrap();
    let mut row = a.rows[0].clone();
    row[1] = json!("5000");
    row[2] = json!("it's \"quoted\" \\ and\nbroken");
    s.change(insert("Orders", &a.fields, &row).trim_end().trim_end_matches(';'));
    let again = s.read(Query::new(
        "SELECT Region, Id, Name, Note, Total, Tags, Info, `At` FROM Orders WHERE Id = 5000",
    ));
    assert_eq!(again.unwrap().rows, [row]);
}

/// The emulator leaves the words out over REST, so those are in docs/VERIFY_WITH_REAL_GCP.md.
fn a_mistake_is_the_mistake_of_the_text(s: &Setup) {
    let e = s.read(Query::new("SELECT\n  Nmae FROM Orders")).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Invalid);
}

fn a_partitioned_change_says_at_least(s: &Setup) {
    let sql = Query::new("DELETE FROM Orders WHERE Id > 90 AND Id < 1000");
    assert_eq!(s.wait(s.api().partitioned(DB, sql)).unwrap(), 10);
}

fn the_schema_is_changed(s: &Setup) {
    let sql = vec!["ALTER TABLE Orders ADD COLUMN Extra BOOL".to_string()];
    let op = s.wait(s.api().change_schema(DB, sql)).unwrap();
    assert_eq!(op.kind, OperationKind::Schema);
    let op = s.wait(s.api().operation(&op.name)).unwrap();
    assert!(op.done && op.error.is_none(), "{op:?}");
    assert!(s.schema().table("Orders").unwrap().column("Extra").is_some());
}

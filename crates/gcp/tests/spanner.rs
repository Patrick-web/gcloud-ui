//! The Spanner client against the stand-in: streaming, sessions, transactions, administration.

use cloud_core::spanner::export::insert;
use cloud_core::spanner::filter::{Filter, Op};
use cloud_core::spanner::page::{self, View};
use cloud_core::spanner::proto::Types;
use cloud_core::spanner::schema::{Schema, TableKind};
use cloud_core::spanner::value::Type;
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::spanner::*;
use cloud_gcp::*;
use fakecloud::{FakeCloud, Fault, FaultKind};
use serde_json::{Value, json};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

const DB: &str = "projects/northwind-prod-4481/instances/commerce-main/databases/orders";
const INSTANCE: &str = "projects/northwind-prod-4481/instances/commerce-main";

struct Setup {
    fake: FakeCloud,
    cloud: Cloud,
}

fn setup() -> Setup {
    let fake = FakeCloud::start();
    let cloud = Cloud::new(Endpoint::local(&fake.url()).unwrap(), Arc::new(FixedToken));
    Setup { fake, cloud }
}

type Rows = Vec<Vec<Value>>;

impl Setup {
    fn wait<T>(&self, f: impl Future<Output = Result<T, CloudError>>) -> Result<T, CloudError> {
        self.cloud.runtime.block_on(f)
    }

    fn api(&self) -> &dyn SpannerApi {
        self.cloud.spanner.as_ref()
    }

    /// Everything that arrived, and how it ended.
    fn query(&self, q: Query) -> (Vec<(String, Type)>, Rows, Result<Value, CloudError>) {
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        let api = self.cloud.spanner.clone();
        let call = self.cloud.runtime.run(async move { api.query(DB, q, tx).await });
        self.cloud.runtime.block_on(async move {
            let (mut fields, mut rows) = (vec![], vec![]);
            while let Some(part) = rx.recv().await {
                match part {
                    Part::Fields(f) => fields = f,
                    Part::Rows(r) => rows.extend(r),
                }
            }
            (fields, rows, call.await)
        })
    }

    fn rows(&self, sql: &str) -> Rows {
        let (_, rows, end) = self.query(Query::new(sql));
        end.unwrap();
        rows
    }

    fn schema(&self) -> Schema {
        self.wait(self.api().schema(DB)).unwrap()
    }
}

#[test]
fn values_keep_their_types_and_every_digit() {
    let s = setup();
    let (fields, rows, end) = s.query(Query::new(
        "SELECT CustomerId, Balance, Vip, Tags, Address, Photo, CreatedAt FROM Customers WHERE Balance > 1000000",
    ));
    end.unwrap();
    let types: Vec<String> = fields.iter().map(|(_, t)| t.name()).collect();
    assert_eq!(
        types,
        [
            "STRING",
            "NUMERIC",
            "BOOL",
            "ARRAY<STRING>",
            "JSON",
            "BYTES",
            "TIMESTAMP"
        ]
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0][1], json!("99999999999999999999999999999.999999999"));
}

#[test]
fn a_long_answer_arrives_whole_although_values_are_split() {
    let s = setup();
    let rows = s.rows("SELECT EventId, Kind FROM Events ORDER BY EventId LIMIT 5000");
    assert_eq!(rows.len(), 5000);
    let kinds = [
        "page.view",
        "cart.add",
        "cart.remove",
        "checkout.start",
        "checkout.done",
        "error",
    ];
    assert!(
        rows.iter()
            .enumerate()
            .all(|(i, r)| { r[0] == json!((i + 1).to_string()) && kinds.contains(&r[1].as_str().unwrap()) })
    );
}

#[test]
fn a_cut_connection_keeps_the_rows_that_came_and_says_so() {
    let s = setup();
    s.rows("SELECT 1");
    s.fake.fault(Fault::new("executeStreamingSql", FaultKind::Cut));
    let (_, rows, end) = s.query(Query::new("SELECT EventId FROM Events ORDER BY EventId LIMIT 1000"));
    assert!((100..1000).contains(&rows.len()), "{}", rows.len());
    assert_eq!(end.unwrap_err().kind, ErrorKind::Offline);
}

#[test]
fn a_forgotten_session_is_replaced_silently() {
    let s = setup();
    s.rows("SELECT 1");
    s.fake
        .fault(Fault::new("executeStreamingSql", FaultKind::SessionsLost).times(1));
    assert_eq!(s.rows("SELECT 2 AS n"), [[json!("2")]]);
}

#[test]
fn stopping_a_query_closes_its_connection() {
    let s = setup();
    s.rows("SELECT 1");
    s.fake.fault(Fault::new("executeStreamingSql", FaultKind::Slow(10_000)));
    let (tx, _rx) = tokio::sync::mpsc::channel(4);
    let api = s.cloud.spanner.clone();
    let call = s
        .cloud
        .runtime
        .run(async move { api.query(DB, Query::new("SELECT 1"), tx).await });
    std::thread::sleep(Duration::from_millis(100));
    drop(call);
    std::thread::sleep(Duration::from_millis(200));
    assert!(s.fake.abandoned().iter().any(|l| l.contains("executeStreamingSql")));
}

#[test]
fn an_sql_mistake_names_its_place() {
    let s = setup();
    let error = |sql: &str| s.query(Query::new(sql)).2.unwrap_err();
    let e = error("SELECT *\nFROM Oders");
    assert_eq!(
        (e.kind.clone(), e.detail.as_str()),
        (ErrorKind::Invalid, "Table not found: Oders [at 2:6]")
    );
    assert_eq!(
        error("SELECT Nme FROM Customers").detail,
        "Unrecognized name: Nme [at 1:8]"
    );
    assert!(error("SELECT FROM").detail.starts_with("Syntax error"));
}

#[test]
fn the_schema_is_complete() {
    let s = setup();
    let schema = s.schema();
    let of = |k| schema.tables.iter().filter(|t| t.kind == k).count();
    assert_eq!(
        (of(TableKind::Table), of(TableKind::View), of(TableKind::System)),
        (11, 1, 9)
    );
    let orders = schema.table("Orders").unwrap();
    assert_eq!(orders.key[0].column, "OrderId");
    assert_eq!(orders.indexes.len(), 2);
    assert_eq!(orders.indexes[0].stored, ["Status", "Total"]);
    assert_eq!(
        orders.column("Detail").unwrap().kind,
        Type::Proto("shop.v1.OrderDetail".into())
    );
    assert_eq!(
        orders.column("State").unwrap().kind,
        Type::Enum("shop.v1.OrderState".into())
    );
    assert_eq!(orders.checks.len(), 1);
    let customers = schema.table("Customers").unwrap();
    let by_email = customers.indexes.iter().find(|i| i.name == "CustomersByEmail").unwrap();
    assert!(by_email.unique && by_email.null_filtered);
    assert_eq!(
        schema.points_to("Orders", "CustomerId").unwrap().to_columns,
        ["CustomerId"]
    );
    assert_eq!(schema.depth(schema.table("OrderLineSerials").unwrap()), 2);
    assert!(schema.table("sales.Invoices").is_some());
    assert_eq!(schema.table("OpenOrders").unwrap().columns.len(), 4);
}

/// Every row once, whatever the order: NULLs in the key, descending keys, ties.
#[test]
fn paging_by_key_meets_every_row_exactly_once() {
    let s = setup();
    let schema = s.schema();
    for (table, sort, descending) in [
        ("SensorReadings", None, false),
        ("SensorReadings", Some("Sequence"), false),
        ("SensorReadings", Some("Region"), true),
        ("SensorReadings", Some("Reading"), true),
        ("Customers", Some("Email"), false),
        ("Customers", Some("Country"), true),
        ("OrderLineSerials", None, false),
    ] {
        let t = schema.table(table).unwrap();
        let view = View {
            sort: sort.map(|c| page::Sort {
                column: c.into(),
                descending,
            }),
            page_size: 37,
            ..View::default()
        };
        let total: usize = s.rows(&page::count(t, &view).unwrap().sql)[0][0]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        let mut seen: Vec<String> = vec![];
        let mut last: Option<Vec<Value>> = None;
        loop {
            let b = page::query(t, &view, last.as_deref()).unwrap();
            let (_, rows, end) = s.query(Query {
                sql: b.sql,
                params: b.params,
                ..Default::default()
            });
            end.unwrap();
            let Some(r) = rows.last() else { break };
            last = Some(r.clone());
            seen.extend(rows.iter().map(|r| format!("{r:?}")));
            assert!(seen.len() <= total, "{table} by {sort:?} repeats rows");
        }
        let unique: std::collections::HashSet<_> = seen.iter().collect();
        assert_eq!((seen.len(), unique.len()), (total, total), "{table} by {sort:?}");
    }
}

#[test]
fn filters_find_the_rows_they_describe() {
    let s = setup();
    let schema = s.schema();
    let count = |table: &str, column: &str, path: &str, op, value: &str| -> i64 {
        let t = schema.table(table).unwrap();
        let path = cloud_core::spanner::filter::parse_path(path);
        let filters = vec![Filter {
            column: column.into(),
            path,
            op,
            value: value.into(),
            on: true,
        }];
        let b = page::count(
            t,
            &View {
                filters,
                ..View::default()
            },
        )
        .unwrap();
        let (_, rows, end) = s.query(Query {
            sql: b.sql,
            params: b.params,
            ..Default::default()
        });
        end.unwrap();
        rows[0][0].as_str().unwrap().parse().unwrap()
    };
    let all = 5000;
    assert_eq!(
        count("Orders", "Note", "", Op::Is, "NULL"),
        714,
        "the text, not nothing"
    );
    assert_eq!(
        count("Orders", "Note", "", Op::Null, "") + count("Orders", "Note", "", Op::NotNull, ""),
        all
    );
    assert_eq!(count("Orders", "Meta", "experiments[0].variant", Op::Is, "a"), 2391);
    assert_eq!(count("Orders", "Meta", "\"risk score\"", Op::Less, "0.05"), 239);
    let paid = count("Orders", "Detail", "state", Op::Is, "PAID");
    assert!(paid > 500 && paid < 2500, "{paid}");
    assert_eq!(count("Orders", "Detail", "ship_to.city", Op::Contains, "köln"), 474);
    assert_eq!(
        count("Orders", "Status", "", Op::OneOf, "NEW, LATE")
            + count("Orders", "Status", "", Op::OneOf, "PAID, SHIPPED, DELIVERED, CANCELLED"),
        all
    );
    assert_eq!(count("Customers", "Tags", "", Op::Contains, "newsletter"), 250);
    assert_eq!(
        count("Orders", "State", "", Op::Is, "2") + count("Orders", "State", "", Op::IsNot, "2"),
        all
    );
}

#[test]
fn protobuf_columns_decode_with_the_descriptors_of_the_database() {
    let s = setup();
    let ddl = s.wait(s.api().ddl(DB)).unwrap();
    let types = Types::read(&ddl.protos.unwrap()).unwrap();
    let row = &s.rows("SELECT Detail, State FROM Orders WHERE Detail IS NOT NULL AND State IS NOT NULL LIMIT 1")[0];
    let detail = types.decode("shop.v1.OrderDetail", &row[0]).unwrap();
    assert!(detail["ship_to"]["city"].is_string(), "{detail}");
    assert!(types.enum_name("shop.v1.OrderState", &row[1]).is_some());
}

#[test]
fn a_transaction_sees_its_changes_and_nobody_else_does_before_commit() {
    let s = setup();
    let count = "SELECT COUNT(*) AS n FROM LateRefunds";
    let api = s.api();
    let t = s.wait(api.begin(DB)).unwrap();
    let sql = "INSERT INTO LateRefunds (RefundId, OrderId, Amount, RequestedAt) VALUES ('r1', 'ORD-1', 5.5, CURRENT_TIMESTAMP()) THEN RETURN *";
    let a = s.wait(api.run_in(&t, Query::new(sql), 1, 100)).unwrap();
    assert_eq!(
        (a.changed(), a.rows.len(), a.fields[2].1.clone()),
        (Some(1), 1, Type::Numeric)
    );
    assert_eq!(
        s.wait(api.run_in(&t, Query::new(count), 2, 100)).unwrap().rows,
        [[json!("1")]]
    );
    assert_eq!(s.rows(count), [[json!("0")]]);
    let done = s.wait(api.commit(&t)).unwrap();
    assert!(!done.at.is_empty() && done.mutations.is_some());
    assert_eq!(s.rows(count), [[json!("1")]]);

    let t = s.wait(api.begin(DB)).unwrap();
    s.wait(api.run_in(&t, Query::new("DELETE FROM LateRefunds WHERE true"), 1, 0))
        .unwrap();
    s.wait(api.rollback(&t)).unwrap();
    assert_eq!(s.rows(count), [[json!("1")]]);
    assert_eq!(s.fake.open_transactions(), 0);
}

#[test]
fn an_aborted_transaction_and_a_lost_answer_are_told_apart() {
    let s = setup();
    let api = s.api();
    s.fake.fault(Fault::new(":commit", FaultKind::Aborted).times(1));
    let t = s.wait(api.begin(DB)).unwrap();
    assert_eq!(s.wait(api.commit(&t)).unwrap_err().kind, ErrorKind::Aborted);

    s.fake.fault(Fault::new(":commit", FaultKind::DropAfter));
    let t = s.wait(api.begin(DB)).unwrap();
    assert_eq!(s.wait(api.commit(&t)).unwrap_err().kind, ErrorKind::Offline);
    assert_eq!(s.fake.count(":commit"), 2, "a commit is never sent twice");
}

#[test]
fn a_partitioned_change_reports_the_least_number_of_rows() {
    let s = setup();
    let n = s
        .wait(
            s.api()
                .partitioned(DB, Query::new("DELETE FROM Events WHERE EventId <= 1000")),
        )
        .unwrap();
    assert_eq!(n, 1000);
    assert_eq!(s.fake.open_transactions(), 0);
}

#[test]
fn a_schema_change_runs_as_an_operation() {
    let s = setup();
    let api = s.api();
    let sql = vec!["CREATE TABLE Couriers (Id INT64 NOT NULL, Name STRING(MAX)) PRIMARY KEY(Id)".to_string()];
    let op = s.wait(api.change_schema(DB, sql)).unwrap();
    assert_eq!((op.kind, op.done), (OperationKind::Schema, false));
    std::thread::sleep(Duration::from_millis(500));
    assert!(s.wait(api.operation(&op.name)).unwrap().done);
    assert!(s.schema().table("Couriers").is_some());
    let e = s
        .wait(api.change_schema(DB, vec!["DROP TABLE Orders".into()]))
        .unwrap_err();
    assert!(e.detail.contains("interleaved"), "{e:?}");
}

#[test]
fn backups_are_made_restored_and_deleted() {
    let s = setup();
    let api = s.api();
    assert_eq!(s.wait(api.backups(INSTANCE)).unwrap().len(), 4);
    let op = s
        .wait(api.create_backup(DB, "by-hand", "2027-01-20T00:00:00Z"))
        .unwrap();
    assert_eq!(op.kind, OperationKind::Backup);
    let all = s.wait(api.backups(INSTANCE)).unwrap();
    assert_eq!(all.last().unwrap().state, "CREATING");
    s.wait(api.cancel_operation(&op.name)).unwrap();
    let ops = s.wait(api.operations(INSTANCE)).unwrap();
    assert!(ops[0].cancelled && ops[0].name == op.name, "newest first");
    let e = s
        .wait(api.create_backup(DB, "by-hand", "2027-01-20T00:00:00Z"))
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::Exists);

    let backup = format!("{INSTANCE}/backups/nightly-2026-12-23");
    let op = s.wait(api.restore(&backup, INSTANCE, "orders-copy")).unwrap();
    assert_eq!(op.target, format!("{INSTANCE}/databases/orders-copy"));
    assert_eq!(s.wait(api.databases(INSTANCE)).unwrap().len(), 5);
    s.wait(api.delete_backup(&backup)).unwrap();
    assert_eq!(s.wait(api.backups(INSTANCE)).unwrap().len(), 4);
}

#[test]
fn a_plan_runs_nothing() {
    let s = setup();
    let q = |mode| Query {
        mode,
        ..Query::new("SELECT * FROM Orders WHERE Status = 'NEW'")
    };
    let (_, rows, end) = s.query(q(Mode::Plan));
    let plan = cloud_core::spanner::plan::read(&end.unwrap());
    assert!(rows.is_empty() && !plan.profiled());
    assert!(plan.steps.iter().any(|x| x.warning.is_some()));
    let (_, rows, end) = s.query(q(Mode::Profile));
    assert!(!rows.is_empty() && cloud_core::spanner::plan::read(&end.unwrap()).profiled());
}

#[test]
fn a_copied_insert_statement_runs() {
    let s = setup();
    let (fields, rows, _) = s.query(Query::new(
        "SELECT * FROM Orders WHERE Note LIKE '%dog%' AND Detail IS NOT NULL AND Meta IS NOT NULL LIMIT 1",
    ));
    let mut row = rows[0].clone();
    row[0] = json!("ORD-COPY");
    // The stand-in has no protobuf casts.
    let keep: Vec<usize> = (0..fields.len())
        .filter(|i| !matches!(fields[*i].1, Type::Proto(_) | Type::Enum(_)))
        .collect();
    let fields: Vec<_> = keep.iter().map(|i| fields[*i].clone()).collect();
    let row: Vec<_> = keep.iter().map(|i| row[*i].clone()).collect();
    let api = s.api();
    let t = s.wait(api.begin(DB)).unwrap();
    s.wait(api.run_in(&t, Query::new(insert("Orders", &fields, &row)), 1, 0))
        .unwrap();
    s.wait(api.commit(&t)).unwrap();
    let names: Vec<&str> = fields.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(
        s.rows(&format!(
            "SELECT {} FROM Orders WHERE OrderId = 'ORD-COPY'",
            names.join(", ")
        )),
        [row]
    );
}

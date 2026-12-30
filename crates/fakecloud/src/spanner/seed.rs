//! Invented data that looks like real work.
//!
//! Filling a database takes a second or two, so the result is kept in the temporary folder and
//! copied for each server. Its name holds a fingerprint of the code that made it.

use super::model::Model;
use super::store::Database;
use prost_reflect::prost::Message as _;
use prost_reflect::prost_types::field_descriptor_proto::{Label, Type as Field};
use prost_reflect::prost_types::{
    DescriptorProto, EnumDescriptorProto, EnumValueDescriptorProto, FieldDescriptorProto, FileDescriptorProto,
    FileDescriptorSet,
};
use prost_reflect::{DescriptorPool, DynamicMessage};
use serde_json::{Value, json};
use std::hash::{Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const ORDERS_DDL: &str = r#"
CREATE PROTO BUNDLE (shop.v1.OrderDetail, shop.v1.OrderState, shop.v1.Money, shop.v1.Address);
CREATE TABLE Customers (
  CustomerId STRING(36) NOT NULL,
  Name STRING(MAX) NOT NULL,
  Email STRING(320),
  Country STRING(2) NOT NULL,
  Address JSON,
  Tags ARRAY<STRING(50)>,
  Balance NUMERIC NOT NULL DEFAULT (NUMERIC '0'),
  Vip BOOL,
  Photo BYTES(MAX),
  CreatedAt TIMESTAMP NOT NULL OPTIONS (allow_commit_timestamp=true),
) PRIMARY KEY(CustomerId);
CREATE UNIQUE NULL_FILTERED INDEX CustomersByEmail ON Customers(Email);
CREATE INDEX CustomersByCountry ON Customers(Country, CreatedAt DESC) STORING (Name);
CREATE TABLE Orders (
  OrderId STRING(20) NOT NULL,
  CustomerId STRING(36) NOT NULL,
  Status STRING(20) NOT NULL DEFAULT ('NEW'),
  Total NUMERIC NOT NULL,
  Currency STRING(3) NOT NULL,
  State shop.v1.OrderState,
  Detail shop.v1.OrderDetail,
  Meta JSON,
  Note STRING(MAX),
  DeliverOn DATE,
  PlacedAt TIMESTAMP NOT NULL,
  CONSTRAINT FK_OrderCustomer FOREIGN KEY(CustomerId) REFERENCES Customers(CustomerId),
  CONSTRAINT CK_OrderTotal CHECK(Total >= 0),
) PRIMARY KEY(OrderId);
CREATE INDEX OrdersByCustomer ON Orders(CustomerId, PlacedAt DESC) STORING (Status, Total);
CREATE INDEX OrdersByStatus ON Orders(Status);
CREATE TABLE OrderLines (
  OrderId STRING(20) NOT NULL,
  LineNumber INT64 NOT NULL,
  Sku STRING(40) NOT NULL,
  Description STRING(MAX),
  Quantity INT64 NOT NULL,
  UnitPrice NUMERIC NOT NULL,
  Discount FLOAT64,
) PRIMARY KEY(OrderId, LineNumber), INTERLEAVE IN PARENT Orders ON DELETE CASCADE;
CREATE TABLE OrderLineSerials (
  OrderId STRING(20) NOT NULL,
  LineNumber INT64 NOT NULL,
  SerialNumber STRING(64) NOT NULL,
) PRIMARY KEY(OrderId, LineNumber, SerialNumber), INTERLEAVE IN PARENT OrderLines ON DELETE CASCADE;
CREATE TABLE Payments (
  OrderId STRING(20) NOT NULL,
  PaymentId STRING(36) NOT NULL,
  Method STRING(20) NOT NULL,
  Amount NUMERIC NOT NULL,
  PaidAt TIMESTAMP,
) PRIMARY KEY(OrderId, PaymentId), INTERLEAVE IN PARENT Orders ON DELETE NO ACTION;
CREATE TABLE Events (
  EventId INT64 NOT NULL,
  Kind STRING(40) NOT NULL,
  Subject STRING(MAX),
  Value FLOAT64,
  Payload JSON,
  OccurredAt TIMESTAMP NOT NULL,
) PRIMARY KEY(EventId), ROW DELETION POLICY (OLDER_THAN(OccurredAt, INTERVAL 90 DAY));
CREATE TABLE SensorReadings (
  Region STRING(20),
  Sequence INT64,
  Reading FLOAT64,
  ReadAt TIMESTAMP,
) PRIMARY KEY(Region, Sequence DESC);
CREATE TABLE LateRefunds (
  RefundId STRING(36) NOT NULL,
  OrderId STRING(20) NOT NULL,
  Amount NUMERIC NOT NULL,
  RequestedAt TIMESTAMP NOT NULL,
) PRIMARY KEY(RefundId);
CREATE TABLE `Group` (
  GroupId INT64 NOT NULL,
  `Order` INT64,
  Name STRING(MAX),
) PRIMARY KEY(GroupId);
CREATE TABLE RawMessages (
  MessageId INT64 NOT NULL,
  Topic STRING(100) NOT NULL,
  Body BYTES(MAX),
) PRIMARY KEY(MessageId);
CREATE TABLE sales.Invoices (
  InvoiceId INT64 NOT NULL,
  OrderId STRING(20),
  DueOn DATE,
) PRIMARY KEY(InvoiceId);
CREATE VIEW OpenOrders SQL SECURITY INVOKER AS SELECT o.OrderId, o.CustomerId, o.Status, o.Total FROM Orders AS o WHERE o.Status != 'DELIVERED'
"#;

pub const EARLIEST: &str = "2026-12-21T08:00:00Z";

/// A fresh copy of a seeded database.
pub fn copy(id: &str, path: PathBuf, folder: &Path) -> Database {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut print = std::hash::DefaultHasher::new();
    [
        include_str!("seed.rs"),
        include_str!("store.rs"),
        include_str!("model.rs"),
        include_str!("rewrite.rs"),
        include_str!("information.rs"),
    ]
    .hash(&mut print);
    own_folder(folder).expect("a folder for the seeds");
    let kept = folder.join(format!("{id}-{:016x}.db", print.finish()));
    if !kept.exists() {
        let making = folder.join(format!("{id}-{}.making", std::process::id()));
        let mut db = Database::create(making.clone());
        fill(id, &mut db);
        db.write_information_schema().expect("write the information schema");
        let c = super::store::open(&making).expect("open the seed");
        // Everything from the log into the one file, which is then complete.
        c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .expect("checkpoint");
        drop(c);
        std::fs::rename(&making, &kept).expect("keep the seed");
    }
    std::fs::copy(&kept, &path).expect("copy the seed");
    let mut db = Database {
        path,
        model: Model::default(),
        protos: None,
        filled: true,
    };
    fill(id, &mut db);
    db.filled = false;
    db
}

fn own_folder(folder: &Path) -> std::io::Result<()> {
    let mut make = std::fs::DirBuilder::new();
    make.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(folder)
}

fn fill(id: &str, db: &mut Database) {
    match id {
        "orders" => {
            db.protos = Some(descriptors());
            orders(db)
        }
        "warehouse" => warehouse(db),
        "web-events" => events(db),
        _ => Ok(()),
    }
    .unwrap_or_else(|e| panic!("seed {id}: {e}"));
}

/// Numbers that look random and are the same every time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn pick<'a>(&mut self, list: &[&'a str]) -> &'a str {
        list[self.below(list.len() as u64) as usize]
    }
}

pub fn descriptors() -> Vec<u8> {
    let field = |name: &str, number, t: Field, type_name: Option<&str>, list: bool| FieldDescriptorProto {
        name: Some(name.into()),
        number: Some(number),
        label: Some(if list { Label::Repeated } else { Label::Optional } as i32),
        r#type: Some(t as i32),
        type_name: type_name.map(Into::into),
        ..Default::default()
    };
    let message = |name: &str, field: Vec<FieldDescriptorProto>| DescriptorProto {
        name: Some(name.into()),
        field,
        ..Default::default()
    };
    let states = [
        "ORDER_STATE_UNSPECIFIED",
        "PLACED",
        "PAID",
        "SHIPPED",
        "DELIVERED",
        "CANCELLED",
    ];
    FileDescriptorSet {
        file: vec![FileDescriptorProto {
            name: Some("shop/v1/order.proto".into()),
            package: Some("shop.v1".into()),
            syntax: Some("proto3".into()),
            message_type: vec![
                message(
                    "Money",
                    vec![
                        field("currency", 1, Field::String, None, false),
                        field("units", 2, Field::Int64, None, false),
                        field("nanos", 3, Field::Int32, None, false),
                    ],
                ),
                message(
                    "Address",
                    vec![
                        field("street", 1, Field::String, None, false),
                        field("city", 2, Field::String, None, false),
                        field("country", 3, Field::String, None, false),
                    ],
                ),
                message(
                    "OrderDetail",
                    vec![
                        field("state", 1, Field::Enum, Some(".shop.v1.OrderState"), false),
                        field("total", 2, Field::Message, Some(".shop.v1.Money"), false),
                        field("ship_to", 3, Field::Message, Some(".shop.v1.Address"), false),
                        field("coupon_codes", 4, Field::String, None, true),
                        field("gift", 5, Field::Bool, None, false),
                    ],
                ),
            ],
            enum_type: vec![EnumDescriptorProto {
                name: Some("OrderState".into()),
                value: states
                    .iter()
                    .zip(0..)
                    .map(|(n, i)| EnumValueDescriptorProto {
                        name: Some(n.to_string()),
                        number: Some(i),
                        options: None,
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }],
    }
    .encode_to_vec()
}

pub fn pool() -> DescriptorPool {
    static POOL: std::sync::OnceLock<DescriptorPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| DescriptorPool::decode(descriptors().as_slice()).expect("valid descriptors"))
        .clone()
}

fn encode(name: &str, value: Value) -> Vec<u8> {
    let message = pool().get_message_by_name(name).expect("known message");
    DynamicMessage::deserialize(message, value)
        .expect("fits the message")
        .encode_to_vec()
}

fn time(minutes_ago: u64) -> String {
    // Counted back from a fixed moment, so that pictures stay the same.
    let base = time::macros::datetime!(2026-12-24 08:00 UTC);
    let t = base - time::Duration::minutes(minutes_ago as i64);
    t.format(&time::format_description::well_known::Rfc3339).unwrap()
}

fn date(days: i64) -> String {
    (time::macros::date!(2026 - 12 - 24) + time::Duration::days(days)).to_string()
}

pub fn uuid(n: u64) -> String {
    let mut d = Dice(n.wrapping_mul(7919).wrapping_add(17));
    let (a, b, c) = (d.next(), d.next(), d.next());
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        a as u32,
        b as u16,
        c & 0xfff,
        (b >> 16) & 0xfff,
        a ^ (c << 16)
    )
}

pub const EVENTS: usize = 100_000;

pub fn orders(db: &mut Database) -> Result<(), String> {
    for s in cloud_core::spanner::sql::statements(ORDERS_DDL) {
        db.apply_ddl(&ORDERS_DDL[s])?;
    }
    let mut d = Dice(42);
    let first = [
        "Ada", "Björn", "Chloé", "Dmitri", "Emeka", "Fatima", "Güneş", "Hana", "Íñigo", "Jürgen", "小林", "Zoë",
    ];
    let last = [
        "Lindqvist",
        "O'Neill",
        "Nakamura",
        "Okafor",
        "Müller",
        "Silva",
        "van der Berg",
        "Þórsdóttir",
        "Κωνσταντίνου",
        "陈",
    ];
    let countries = ["SE", "IE", "JP", "NG", "DE", "BR", "NL", "IS", "GR", "TW"];
    let cities = [
        "Göteborg",
        "Cork",
        "京都",
        "Lagos",
        "Köln",
        "São Paulo",
        "Den Haag",
        "Akureyri",
        "Θεσσαλονίκη",
        "臺北",
    ];
    let mut rows = vec![];
    for i in 0..500u64 {
        let n = d.below(10) as usize;
        let name = format!("{} {}", d.pick(&first), last[n]);
        rows.push(vec![
            json!(uuid(i)),
            json!(name),
            if i % 11 == 0 { Value::Null } else { json!(format!("customer{i}@example.com")) },
            json!(countries[n]),
            if i % 13 == 0 {
                Value::Null
            } else {
                json!(json!({"street": format!("{} Harbour Street", i + 1), "city": cities[n], "geo": {"lat": 57.7 + n as f64, "lng": 11.9},
                    "history": [{"city": "Oslo", "until": "2024-05-01"}, {"city": cities[(n + 3) % 10], "until": null}]}).to_string())
            },
            match i % 4 {
                0 => Value::Null,
                1 => json!([]),
                _ => json!(["newsletter", d.pick(&["b2b", "early adopter", "räksmörgås"])]),
            },
            json!(match i {
                3 => "99999999999999999999999999999.999999999".to_string(),
                _ => format!("{}.{:02}", d.below(5000), d.below(100)),
            }),
            [json!(true), json!(false), Value::Null][(i % 3) as usize].clone(),
            if i % 5 == 0 { json!("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==") } else { Value::Null },
            json!(time(i * 1440 + d.below(900))),
        ]);
    }
    db.insert("Customers", &rows)?;

    let states = ["NEW", "PAID", "SHIPPED", "DELIVERED", "CANCELLED", "LATE"];
    let (mut orders, mut lines, mut serials, mut payments) = (vec![], vec![], vec![], vec![]);
    for i in 0..5000u64 {
        let id = format!("ORD-{:07}", 1_000_000 + i * 37 % 5000);
        let s = d.below(6) as usize;
        let total = format!("{}.{:02}", d.below(900) + 5, d.below(100));
        let currency = d.pick(&["EUR", "SEK", "JPY", "BRL"]);
        let detail = json!({
            "state": (s % 5 + 1), "gift": i % 9 == 0,
            "total": {"currency": currency, "units": total.split('.').next().unwrap(), "nanos": 500_000_000},
            "ship_to": {"street": format!("{} Harbour Street", i % 300), "city": cities[(i % 10) as usize], "country": countries[(i % 10) as usize]},
            "coupon_codes": if i % 6 == 0 { json!(["WINTER26", "FREESHIP"]) } else { json!([]) }
        });
        let meta = json!({"channel": d.pick(&["web", "app", "phone"]), "device": {"os": d.pick(&["iOS", "Android", "macOS"]), "version": i % 20},
            "experiments": [{"name": "checkout-v3", "variant": if i % 2 == 0 { "a" } else { "b" }}], "risk score": (i % 100) as f64 / 100.0});
        orders.push(vec![
            json!(id),
            json!(uuid(i % 500)),
            json!(states[s]),
            json!(total),
            json!(currency),
            if i % 17 == 0 { Value::Null } else { json!((s % 5 + 1).to_string()) },
            if i % 19 == 0 { Value::Null } else { Value::String(super::store::base64(&encode("shop.v1.OrderDetail", detail))) },
            if i % 23 == 0 { Value::Null } else { json!(meta.to_string()) },
            match i % 7 {
                0 => json!(""),
                1 => json!("Leave at the back door.\nThe dog is friendly 🐕, the cat is not.\nCall first: the bell has been broken since spring, and the neighbours at number 14 take parcels only before noon."),
                2 => json!("NULL"),
                3 => json!("=SUM(A1:A9)"),
                _ => Value::Null,
            },
            if s == 4 { Value::Null } else { json!(date(i as i64 % 30 - 10)) },
            json!(time(i * 97 + d.below(60))),
        ]);
        for n in 0..1 + d.below(3) {
            lines.push(vec![
                json!(id),
                json!((n + 1).to_string()),
                json!(format!("SKU-{:05}", d.below(99999))),
                json!(d.pick(&[
                    "Wool blanket, 130 × 170 cm",
                    "Kaffeemühle „Morgenrot“",
                    "Desk lamp",
                    "抹茶茶碗"
                ])),
                json!((1 + d.below(12)).to_string()),
                json!(format!("{}.{:02}", d.below(200), d.below(100))),
                match d.below(5) {
                    0 => json!(0.1),
                    1 => json!("NaN"),
                    _ => Value::Null,
                },
            ]);
            if i < 200 {
                serials.push(vec![json!(id), json!((n + 1).to_string()), json!(uuid(i * 10 + n))]);
            }
        }
        if s != 0 {
            payments.push(vec![
                json!(id),
                json!(uuid(i + 9000)),
                json!(d.pick(&["card", "invoice", "swish"])),
                json!(total),
                if s == 5 { Value::Null } else { json!(time(i * 97)) },
            ]);
        }
    }
    db.insert("Orders", &orders)?;
    db.insert("OrderLines", &lines)?;
    db.insert("OrderLineSerials", &serials)?;
    db.insert("Payments", &payments)?;

    let kinds = [
        "page.view",
        "cart.add",
        "cart.remove",
        "checkout.start",
        "checkout.done",
        "error",
    ];
    let events: Vec<Vec<Value>> = (0..EVENTS as u64)
        .map(|i| {
            vec![
                json!((i + 1).to_string()),
                json!(d.pick(&kinds)),
                if i % 10 == 0 {
                    Value::Null
                } else {
                    json!(format!("session/{:06x}", d.below(1 << 24)))
                },
                json!(d.below(100_000) as f64 / 100.0),
                if i % 3 == 0 {
                    json!(format!("{{\"path\":\"/p/{}\",\"ms\":{}}}", i % 977, d.below(2000)))
                } else {
                    Value::Null
                },
                json!(time(i / 2)),
            ]
        })
        .collect();
    db.insert("Events", &events)?;

    // A key may hold NULL, in each of its parts.
    let mut readings = vec![];
    for region in [None, Some(""), Some("north"), Some("south")] {
        for n in 0..90u64 {
            let sequence = if n == 0 { Value::Null } else { json!(n.to_string()) };
            readings.push(vec![
                json!(region),
                sequence,
                json!(d.below(1000) as f64 / 10.0),
                json!(time(n)),
            ]);
        }
    }
    db.insert("SensorReadings", &readings)?;
    db.insert(
        "Group",
        &(0..12u64)
            .map(|i| {
                vec![
                    json!(i.to_string()),
                    json!((12 - i).to_string()),
                    json!(format!("Group {i}")),
                ]
            })
            .collect::<Vec<_>>(),
    )?;
    let messages: Vec<Vec<Value>> = (0..40u64)
        .map(|i| {
            let body = match i % 4 {
                0 => vec![0xff, 0xff, 0xff, 0x00, 0x07],
                _ => encode(
                    "shop.v1.Money",
                    json!({"currency": "EUR", "units": i.to_string(), "nanos": 5}),
                ),
            };
            vec![
                json!(i.to_string()),
                json!("shop.payments"),
                Value::String(super::store::base64(&body)),
            ]
        })
        .collect();
    db.insert("RawMessages", &messages)?;
    db.insert(
        "sales.Invoices",
        &(1..=60u64)
            .map(|i| {
                vec![
                    json!(i.to_string()),
                    json!(format!("ORD-{:07}", 1_000_000 + i)),
                    json!(date(i as i64)),
                ]
            })
            .collect::<Vec<_>>(),
    )?;
    Ok(())
}

/// 312 tables with the long names that generated schemas have.
pub fn warehouse(db: &mut Database) -> Result<(), String> {
    let areas = [
        "Inventory",
        "Fulfilment",
        "Procurement",
        "Returns",
        "Carrier",
        "Customs",
        "Forecast",
        "Quality",
    ];
    let things = [
        "Allocation",
        "Adjustment",
        "Movement",
        "Snapshot",
        "Reservation",
        "Discrepancy",
        "Schedule",
        "Assignment",
        "Inspection",
        "Manifest",
        "Threshold",
        "Correction",
        "Exception",
    ];
    let ends = ["", "History", "ByWarehouse"];
    // Every table points at another one, as in a database that has grown for years. Areas after the
    // fourth stand alone.
    let points_at = |a: usize, t: usize, end: &str| match (a, t, end) {
        (_, _, "") if t > 0 => Some(format!("{}{}", areas[a], things[(t - 1) / 3])),
        (1..=3, 0, "") => Some(format!("{}{}", areas[0], things[0])),
        (_, _, "") => None,
        _ => Some(format!("{}{}", areas[a], things[t])),
    };
    for (a, area) in areas.iter().enumerate() {
        for (t, thing) in things.iter().enumerate() {
            for end in ends {
                let name = format!("{area}{thing}{end}");
                let (column, key) = match points_at(a, t, end) {
                    Some(to) => (
                        format!("  {to}Id STRING(36),\n"),
                        format!("  CONSTRAINT FK_{name} FOREIGN KEY ({to}Id) REFERENCES {to} ({to}Id),\n"),
                    ),
                    None => Default::default(),
                };
                db.apply_ddl(&format!(
                    "CREATE TABLE {name} (\n  {name}Id STRING(36) NOT NULL,\n  WarehouseCode STRING(12) NOT NULL,\n  Quantity INT64,\n  Payload JSON,\n  UpdatedAt TIMESTAMP NOT NULL,\n{column}{key}) PRIMARY KEY({name}Id)"
                ))?;
            }
        }
    }
    for table in [
        "InventoryAllocation",
        "InventoryAllocationHistory",
        "CustomsManifestByWarehouse",
    ] {
        let rows: Vec<Vec<Value>> = (0..250u64)
            .map(|i| {
                vec![
                    json!(uuid(i)),
                    json!(format!("WH-{:03}", i % 40)),
                    json!(i.to_string()),
                    Value::Null,
                    json!(time(i * 60)),
                ]
                .into_iter()
                .chain((table != "InventoryAllocation").then_some(Value::Null))
                .collect()
            })
            .collect();
        db.insert(table, &rows)?;
    }
    let columns: String = (1..=80)
        .map(|i| format!("  MeasurementOfStation{i:02}InMicrometres FLOAT64,\n"))
        .collect();
    db.apply_ddl(&format!(
        "CREATE TABLE QualityMeasurementWide (\n  RunId INT64 NOT NULL,\n{columns}) PRIMARY KEY(RunId)"
    ))?;
    let rows: Vec<Vec<Value>> = (0..60u64)
        .map(|i| {
            std::iter::once(json!(i.to_string()))
                .chain((0..80).map(|n| json!((i * n) as f64 / 7.0)))
                .collect()
        })
        .collect();
    db.insert("QualityMeasurementWide", &rows)
}

pub fn events(db: &mut Database) -> Result<(), String> {
    db.apply_ddl("CREATE TABLE PageViews (\n  Day DATE NOT NULL,\n  Path STRING(MAX) NOT NULL,\n  Views INT64 NOT NULL,\n) PRIMARY KEY(Day DESC, Path)")?;
    let rows: Vec<Vec<Value>> = (0..900i64)
        .map(|i| {
            vec![
                json!(date(-(i / 30))),
                json!(format!("/products/{}", i % 30)),
                json!((i * 13 % 997).to_string()),
            ]
        })
        .collect();
    db.insert("PageViews", &rows)?;
    // Messages in a database that does not bring their types.
    db.apply_ddl(
        "CREATE TABLE BeaconFrames (\n  FrameId INT64 NOT NULL,\n  Frame BYTES(MAX),\n) PRIMARY KEY(FrameId)",
    )?;
    let frames: Vec<Vec<Value>> = (0..20u64)
        .map(|i| {
            let money = json!({"currency": "SEK", "units": i.to_string(), "nanos": 0});
            vec![
                json!(i.to_string()),
                Value::String(super::store::base64(&encode("shop.v1.Money", money))),
            ]
        })
        .collect();
    db.insert("BeaconFrames", &frames)
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    #[test]
    fn the_folder_of_the_seeds_is_for_this_user_alone() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("data").join("seeds");
        super::own_folder(&folder).unwrap();
        let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}

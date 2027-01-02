//! The invented datasets of a shop. Rows are made from their number, so that large tables cost nothing.

use serde_json::{Value, json};

pub(super) struct Table {
    pub dataset: &'static str,
    pub id: String,
    pub kind: &'static str,
    pub rows: u64,
    pub bytes: u64,
    pub clustered: bool,
}

pub(super) const DATASETS: [(&str, &str); 4] = [
    ("analytics", "EU"),
    ("archive", "EU"),
    ("frankfurt_logs", "europe-west3"),
    ("sales", "EU"),
];

const ARCHIVED: u32 = 2_400;
pub(super) const VIEW_SQL: &str =
    "SELECT DATE(ordered_at) AS day, SUM(total) AS revenue\nFROM `sales.orders`\nGROUP BY day";
/// 2 November 2026, in microseconds.
const START: i64 = 1_793_577_600_000_000;

pub(super) fn location(dataset: &str) -> Option<&'static str> {
    DATASETS.iter().find(|(id, _)| *id == dataset).map(|(_, l)| *l)
}

fn table(dataset: &'static str, id: &str, kind: &'static str, rows: u64, bytes: u64) -> Table {
    let clustered = id == "orders";
    Table {
        dataset,
        id: id.to_string(),
        kind,
        rows,
        bytes,
        clustered,
    }
}

pub(super) fn tables(dataset: &str) -> Vec<Table> {
    match dataset {
        "sales" => vec![
            table("sales", "customers", "TABLE", 40, 12 << 10),
            table("sales", "orders", "TABLE", 2_500, 3 << 29),
        ],
        "analytics" => vec![
            table("analytics", "daily_revenue", "VIEW", 0, 0),
            table("analytics", "events", "TABLE", 4_200_000_000, 412 << 30),
        ],
        "archive" => (0..ARCHIVED)
            .map(|n| table("archive", &format!("log_{n:05}"), "TABLE", 10, 2 << 10))
            .collect(),
        "frankfurt_logs" => vec![
            // A reserved word as a name, which SQL only takes in backticks.
            table("frankfurt_logs", "order", "TABLE", 7, 1 << 10),
            table("frankfurt_logs", "requests", "TABLE", 120, 80 << 10),
        ],
        _ => vec![],
    }
}

pub(super) fn find(dataset: &str, id: &str) -> Option<Table> {
    tables(dataset).into_iter().find(|t| t.id == id)
}

fn field(name: &str, kind: &str) -> Value {
    json!({"name": name, "type": kind, "mode": "NULLABLE"})
}

fn record(name: &str, mode: &str, fields: Vec<Value>) -> Value {
    json!({"name": name, "type": "RECORD", "mode": mode, "fields": fields})
}

pub(super) fn schema(table: &Table) -> Value {
    let fields = match table.id.as_str() {
        "orders" => vec![
            json!({"name": "order_id", "type": "INTEGER", "mode": "REQUIRED", "description": "Number of the order"}),
            field("ordered_at", "TIMESTAMP"),
            field("country", "STRING"),
            record(
                "customer",
                "NULLABLE",
                vec![
                    field("email", "STRING"),
                    field("name", "STRING"),
                    record("address", "NULLABLE", vec![field("city", "STRING")]),
                ],
            ),
            json!({"name": "items", "type": "RECORD", "mode": "REPEATED", "description": "One line per product",
                "fields": [field("sku", "STRING"), field("quantity", "INTEGER"), field("price", "NUMERIC")]}),
            json!({"name": "tags", "type": "STRING", "mode": "REPEATED"}),
            field("note", "STRING"),
            field("total", "NUMERIC"),
            field("delivered_to", "GEOGRAPHY"),
        ],
        "daily_revenue" => vec![field("day", "DATE"), field("revenue", "NUMERIC")],
        "events" => vec![field("name", "STRING"), field("hits", "INTEGER")],
        _ => vec![field("id", "INTEGER"), field("name", "STRING")],
    };
    json!({"fields": fields})
}

fn v(value: impl Into<Value>) -> Value {
    json!({"v": value.into()})
}

/// One row as it travels. `micros` is whether timestamps were asked for as whole microseconds.
pub(super) fn row(table: &Table, n: u64, micros: bool) -> Value {
    let cells = match table.id.as_str() {
        "orders" => order(n, micros),
        "daily_revenue" => vec![v(format!("2026-11-{:02}", n % 28 + 1)), v(format!("{}.50", 1000 + n))],
        "events" => vec![v(format!("event_{n}")), v((n * 7 + 3).to_string())],
        _ => vec![v(n.to_string()), v(format!("Name {n}"))],
    };
    json!({"f": cells})
}

fn order(n: u64, micros: bool) -> Vec<Value> {
    let at = START + n as i64 * 61_000_123;
    let at = if micros {
        at.to_string()
    } else {
        format!("{:E}", at as f64 / 1e6)
    };
    let address = json!({"f": [v("Utrecht")]});
    // Every fifth order was placed without an account.
    let customer = match n % 5 {
        4 => Value::Null,
        _ => json!({"f": [v(format!("buyer{n}@example.com")), v(format!("Buyer {n}")), v(address)]}),
    };
    let item = |sku: u64| v(json!({"f": [v(format!("SKU-{sku}")), v("2"), v("19.95")]}));
    let items: Vec<Value> = (0..n % 3).map(item).collect();
    let note = match n % 3 {
        0 => Value::Null,
        1 => json!(""),
        _ => json!("Leave at the door"),
    };
    // The first number is larger than a float can hold exactly.
    vec![
        v((9_007_199_254_740_993 + n).to_string()),
        v(at),
        v(if n.is_multiple_of(2) { "NL" } else { "BE" }),
        v(customer),
        v(items),
        v(vec![v("web")]),
        v(note),
        v("12345678901234567890.123456789"),
        v("POINT(5.12 52.09)"),
    ]
}

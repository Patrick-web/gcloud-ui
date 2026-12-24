//! A believable execution plan. SQLite has its own, which would say nothing about Spanner's.

use super::model::Model;
use cloud_core::spanner::sql::{TokenKind, tables_used, tokens};
use serde_json::{Value, json};
use std::time::Duration;

pub fn of(sql: &str, model: &Model, ran: Option<(usize, Duration)>) -> Value {
    let words: Vec<String> = tokens(sql)
        .iter()
        .filter(|t| t.kind == TokenKind::Word)
        .map(|t| t.text(sql).to_uppercase())
        .collect();
    let has = |w: &str| words.iter().any(|x| x == w);
    let mut nodes: Vec<Value> = vec![];
    let mut add = |name: &str, metadata: Value, share: f64| {
        let i = nodes.len();
        let mut n = json!({"index": i, "kind": "RELATIONAL", "displayName": name, "metadata": metadata});
        if let Some((rows, time)) = ran {
            let ms = (time.as_secs_f64() * 1000.).max(0.4) * share;
            n["executionStats"] = json!({
                "rows": {"total": rows.to_string(), "unit": "rows"},
                "latency": {"total": format!("{ms:.2}"), "unit": "msecs"},
                "cpu_time": {"total": format!("{:.2}", ms * 0.7), "unit": "msecs"},
                "execution_summary": {"num_executions": "1"}
            });
        }
        if let Some(before) = i.checked_sub(1) {
            nodes[before]["childLinks"] = json!([{"childIndex": i}]);
        }
        nodes.push(n);
    };
    add("Distributed Union", json!({"subquery_cluster_node": "1"}), 1.);
    add("Serialize Result", json!({}), 0.95);
    if has("GROUP") || has("COUNT") {
        add("Aggregate", json!({"iterator_type": "Hash"}), 0.9);
    }
    if has("ORDER") {
        add(
            if has("LIMIT") { "Sort Limit" } else { "Sort" },
            json!({"call_type": "Global"}),
            0.85,
        );
    }
    let used = tables_used(sql);
    if used.len() > 1 {
        add("Distributed Cross Apply", json!({}), 0.8);
    }
    if has("WHERE") {
        add("Filter Scan", json!({}), 0.6);
    }
    let table = used.first().and_then(|(t, _)| model.table(t));
    let keyed = table.is_some_and(|t| has("WHERE") && t.key.first().is_some_and(|k| has(&k.0.to_uppercase())));
    if let Some((name, _)) = used.first() {
        let mut m = json!({"scan_type": "TableScan", "scan_target": name});
        if !keyed {
            m["Full scan"] = json!("true");
        }
        add("Scan", m, 0.5);
    } else {
        add("Unit Relation", json!({}), 0.1);
    }
    let mut out = json!({"queryPlan": {"planNodes": nodes}});
    if let Some((rows, time)) = ran {
        out["queryStats"] = json!({
            "elapsed_time": format!("{:.2} msecs", time.as_secs_f64() * 1000.),
            "cpu_time": format!("{:.2} msecs", time.as_secs_f64() * 700.),
            "rows_returned": rows.to_string(), "rows_scanned": (rows * 4).to_string(), "optimizer_version": "8"
        });
    }
    out
}

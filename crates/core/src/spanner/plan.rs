//! A query plan as a tree to read, from the flat list Google sends.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Step {
    pub depth: usize,
    pub title: String,
    /// What it works on, and its conditions, in words.
    pub details: Vec<String>,
    /// Worth a look, with the reason.
    pub warning: Option<&'static str>,
    /// Only from a profiled run. Missing stays missing.
    pub rows: Option<f64>,
    pub latency_ms: Option<f64>,
    pub cpu_ms: Option<f64>,
    pub executions: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub steps: Vec<Step>,
    /// Totals such as "CPU time" and "Rows scanned".
    pub totals: Vec<(String, String)>,
    /// Indexes that Google suggests, with their statements.
    pub advice: Vec<String>,
}

impl Plan {
    pub fn profiled(&self) -> bool {
        self.steps.iter().any(|s| s.latency_ms.is_some() || s.rows.is_some())
    }

    /// The slowest step's time, to draw the others against.
    pub fn slowest(&self) -> Option<f64> {
        self.steps.iter().filter_map(|s| s.latency_ms).max_by(f64::total_cmp)
    }
}

pub fn read(stats: &Value) -> Plan {
    let nodes = stats["queryPlan"]["planNodes"].as_array().cloned().unwrap_or_default();
    let mut steps = vec![];
    if !nodes.is_empty() {
        walk(&nodes, 0, 0, "", &mut steps);
    }
    Plan {
        steps,
        totals: totals(&stats["queryStats"]),
        advice: stats["queryPlan"]["queryAdvice"]["indexAdvice"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|a| a["ddl"].as_array().cloned().unwrap_or_default())
            .filter_map(|d| d.as_str().map(str::to_string))
            .collect(),
    }
}

fn walk(nodes: &[Value], at: usize, depth: usize, link: &str, out: &mut Vec<Step>) {
    // A plan that points at itself must not hang the app.
    let Some(node) = nodes.get(at).filter(|_| out.len() <= nodes.len() && depth < 200) else {
        return;
    };
    let meta = &node["metadata"];
    let text = |k: &str| meta[k].as_str().unwrap_or_default();
    let mut title = node["displayName"].as_str().unwrap_or("Step").to_string();
    for (k, before) in [("iterator_type", true), ("scan_type", false)] {
        let word = text(k).trim_end_matches("Scan");
        if !word.is_empty() && before {
            title = format!("{word} {title}");
        }
    }
    if !link.is_empty() && link != "Input" {
        title = format!("{title} ({})", link.to_lowercase());
    }
    let mut details = vec![];
    if !text("scan_target").is_empty() {
        let kind = match text("scan_type") {
            "IndexScan" => "Index",
            "TableScan" => "Table",
            _ => "Reads",
        };
        details.push(format!("{kind} {}", text("scan_target")));
    }
    let links = node["childLinks"].as_array().cloned().unwrap_or_default();
    for l in &links {
        let child = &nodes[(l["childIndex"].as_u64().unwrap_or(0) as usize).min(nodes.len() - 1)];
        let about = l["type"].as_str().unwrap_or_default();
        if child["kind"] == "SCALAR" && !about.is_empty() {
            let words = child["shortRepresentation"]["description"].as_str().unwrap_or_default();
            details.push(format!("{about}: {words}"));
        }
    }
    let name = title.to_lowercase();
    let warning = if text("Full scan") == "true" || meta["Full scan"] == Value::Bool(true) {
        Some("Reads the whole table")
    } else if name.contains("sort") && !name.contains("limit") {
        Some("Sorts everything before the first row")
    } else if name.contains("cross apply") && name.contains("distributed") {
        Some("Goes back to other servers for every batch")
    } else {
        None
    };
    let stats = &node["executionStats"];
    out.push(Step {
        depth,
        title,
        details,
        warning,
        rows: number(&stats["rows"]["total"]),
        latency_ms: time_ms(&stats["latency"]),
        cpu_ms: time_ms(&stats["cpu_time"]),
        executions: number(&stats["execution_summary"]["num_executions"]),
    });
    for l in &links {
        let i = l["childIndex"].as_u64().unwrap_or(0) as usize;
        if i > at && nodes.get(i).is_some_and(|c| c["kind"] != "SCALAR") {
            walk(nodes, i, depth + 1, l["type"].as_str().unwrap_or_default(), out);
        }
    }
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

fn time_ms(v: &Value) -> Option<f64> {
    let n = number(&v["total"])?;
    Some(match v["unit"].as_str().unwrap_or("msecs") {
        "secs" => n * 1000.,
        "usecs" => n / 1000.,
        _ => n,
    })
}

fn totals(stats: &Value) -> Vec<(String, String)> {
    let known = [
        ("elapsed_time", "Time"),
        ("cpu_time", "CPU time"),
        ("rows_returned", "Rows returned"),
        ("rows_scanned", "Rows scanned"),
        ("bytes_returned", "Bytes returned"),
        ("optimizer_version", "Optimizer version"),
    ];
    known
        .iter()
        .filter_map(|(k, label)| {
            let text = match &stats[*k] {
                Value::Null => return None,
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            Some((label.to_string(), text))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stats() -> Value {
        json!({"queryPlan": {"planNodes": [
            {"index": 0, "kind": "RELATIONAL", "displayName": "Serialize Result", "childLinks": [{"childIndex": 1}]},
            {"index": 1, "kind": "RELATIONAL", "displayName": "Sort", "childLinks": [{"childIndex": 2}, {"childIndex": 3, "type": "Key"}],
             "executionStats": {"rows": {"total": "12", "unit": "rows"}, "latency": {"total": "1.5", "unit": "secs"},
                "execution_summary": {"num_executions": "1"}}},
            {"index": 2, "kind": "RELATIONAL", "displayName": "Scan",
             "metadata": {"scan_type": "TableScan", "scan_target": "Orders", "Full scan": "true"}},
            {"index": 3, "kind": "SCALAR", "displayName": "Reference", "shortRepresentation": {"description": "$Status"}}
        ]}, "queryStats": {"cpu_time": "3 msecs", "rows_scanned": "90"}})
    }

    #[test]
    fn a_plan_reads_as_a_tree_with_its_expensive_steps_marked() {
        let p = read(&stats());
        let titles: Vec<_> = p
            .steps
            .iter()
            .map(|s| (s.depth, s.title.as_str(), s.warning.is_some()))
            .collect();
        assert_eq!(
            titles,
            [(0, "Serialize Result", false), (1, "Sort", true), (2, "Scan", true)]
        );
        assert_eq!(p.steps[1].details, ["Key: $Status"]);
        assert_eq!(p.steps[2].details, ["Table Orders"]);
        assert_eq!(
            p.totals,
            [
                ("CPU time".into(), "3 msecs".into()),
                ("Rows scanned".into(), "90".into())
            ]
        );
    }

    #[test]
    fn missing_statistics_stay_missing() {
        let p = read(&stats());
        assert_eq!(p.steps[1].latency_ms, Some(1500.));
        assert_eq!(p.steps[1].rows, Some(12.));
        assert_eq!(
            (p.steps[2].rows, p.steps[2].latency_ms, p.steps[2].executions),
            (None, None, None)
        );
        assert!(p.profiled());
        assert_eq!(read(&json!({})), Plan::default());
    }

    #[test]
    fn a_broken_plan_does_not_hang() {
        let node =
            json!({"kind": "RELATIONAL", "displayName": "A", "childLinks": [{"childIndex": 0}, {"childIndex": 9}]});
        assert_eq!(read(&json!({"queryPlan": {"planNodes": [node]}})).steps.len(), 1);
    }
}

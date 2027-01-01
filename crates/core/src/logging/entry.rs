//! One line of a log, as Google sends it, and what a list shows of it.

use crate::format::{duration_ms, parse_time};
use serde_json::Value;
use time::OffsetDateTime;

/// How bad a line is. The order is Google's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Severity {
    #[default]
    Default,
    Debug,
    Info,
    Notice,
    Warning,
    Error,
    Critical,
    Alert,
    Emergency,
}

impl Severity {
    pub const ALL: [Self; 9] = [
        Self::Default,
        Self::Debug,
        Self::Info,
        Self::Notice,
        Self::Warning,
        Self::Error,
        Self::Critical,
        Self::Alert,
        Self::Emergency,
    ];

    /// Google sends the name, or its number.
    pub fn read(value: &Value) -> Self {
        let number = value
            .as_u64()
            .or_else(|| super::query::severity(value.as_str()?).map(u64::from));
        Self::ALL[(number.unwrap_or(0) / 100).min(8) as usize]
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Debug => "Debug",
            Self::Info => "Info",
            Self::Notice => "Notice",
            Self::Warning => "Warning",
            Self::Error => "Error",
            Self::Critical => "Critical",
            Self::Alert => "Alert",
            Self::Emergency => "Emergency",
        }
    }
}

/// The labels of a resource that name what wrote the line, the first that is there.
const SOURCES: [&str; 9] = [
    "service_name",
    "job_name",
    "function_name",
    "container_name",
    "url_map_name",
    "instance_id",
    "bucket_name",
    "email_id",
    "module_id",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Tells it from every other line that was read.
    pub key: String,
    pub time: Option<OffsetDateTime>,
    pub severity: Severity,
    /// The service, function, job or resource that wrote it.
    pub source: String,
    /// The first line of what it says, never changed.
    pub message: String,
    /// The lines of the message after the first.
    pub more: usize,
    /// As Google sent it.
    pub raw: Value,
}

impl Line {
    pub fn read(raw: Value) -> Self {
        let stamp = raw["timestamp"].as_str().unwrap_or_default();
        let whole = said(&raw);
        let mut lines = whole.lines();
        Self {
            key: format!("{stamp} {}", raw["insertId"].as_str().unwrap_or_default()),
            time: parse_time(stamp),
            severity: Severity::read(&raw["severity"]),
            source: source(&raw),
            message: lines.next().unwrap_or_default().to_string(),
            more: lines.count(),
            raw,
        }
    }

    /// A word of the app among the lines, where Google left some out. It is no line of the log.
    pub fn note(key: String, at: OffsetDateTime, message: String) -> Self {
        Self {
            key,
            time: Some(at),
            severity: Severity::Warning,
            source: String::new(),
            message,
            more: 0,
            raw: Value::Null,
        }
    }

    pub fn is_note(&self) -> bool {
        self.raw.is_null()
    }

    /// The time as Google sent it.
    pub fn stamp(&self) -> &str {
        self.raw["timestamp"].as_str().unwrap_or_default()
    }

    /// The condition that finds the lines of the same source: a field and its value.
    pub fn origin(&self) -> Option<(String, &str)> {
        origin(&self.raw)
    }

    /// Everything it says, with its further lines.
    pub fn whole(&self) -> String {
        said(&self.raw)
    }
}

/// True for a field that names what wrote a line: `resource.labels.service_name` and the like.
pub fn names_source(field: &str) -> bool {
    field
        .strip_prefix("resource.labels.")
        .is_some_and(|l| SOURCES.contains(&l))
}

/// The field that names what wrote the line, as Google's query language writes it, and its value.
fn origin(raw: &Value) -> Option<(String, &str)> {
    let labels = &raw["resource"]["labels"];
    fn filled(v: &Value) -> Option<&str> {
        v.as_str().filter(|s| !s.is_empty())
    }
    let named = SOURCES
        .iter()
        .find_map(|l| Some((format!("resource.labels.{l}"), filled(&labels[*l])?)));
    let kind = || Some(("resource.type".to_string(), filled(&raw["resource"]["type"])?));
    let log = || Some(("logName".to_string(), filled(&raw["logName"])?));
    named.or_else(kind).or_else(log)
}

/// The name of a log without its project. Cloud Logging writes a "/" inside it as "%2F".
pub fn log_id(name: &str) -> String {
    name.rsplit('/').next().unwrap_or_default().replace("%2F", "/")
}

fn source(raw: &Value) -> String {
    match origin(raw) {
        // A log is named with its project before it.
        Some((field, value)) if field == "logName" => log_id(value),
        Some((_, value)) => value.to_string(),
        None => String::new(),
    }
}

/// What the line says. Without a message, its most telling fields.
fn said(raw: &Value) -> String {
    let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let json = &raw["jsonPayload"];
    if let Some(text) = text(&raw["textPayload"])
        .or_else(|| text(&json["message"]))
        .or_else(|| text(&json["msg"]))
    {
        return text;
    }
    if raw["protoPayload"].is_object() {
        return audit(&raw["protoPayload"]);
    }
    if raw["httpRequest"].is_object() {
        return request(&raw["httpRequest"]);
    }
    match json {
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Who did what, and on what.
fn audit(payload: &Value) -> String {
    let who = payload["authenticationInfo"]["principalEmail"]
        .as_str()
        .unwrap_or("Somebody unknown");
    let what = payload["methodName"].as_str().unwrap_or("something");
    match payload["resourceName"].as_str().filter(|s| !s.is_empty()) {
        Some(on) => format!("{who} called {what} on {on}"),
        None => format!("{who} called {what}"),
    }
}

/// Method, status, path and the time taken.
fn request(http: &Value) -> String {
    let url = http["requestUrl"].as_str().unwrap_or_default();
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |at| &rest[at..]),
        None => url,
    };
    let status = http["status"].as_u64().map(|s| s.to_string());
    let seconds = http["latency"]
        .as_str()
        .and_then(|l| l.trim_end_matches('s').parse::<f64>().ok());
    let took = seconds.map(|s| duration_ms((s * 1000.).round() as u64));
    let parts = [
        http["requestMethod"].as_str().map(str::to_string),
        status,
        Some(path.to_string()),
        took,
    ];
    parts
        .into_iter()
        .flatten()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_line_shows_its_first_line_and_counts_the_rest() {
        let line = Line::read(json!({
            "insertId": "a1",
            "timestamp": "2026-12-28T10:00:00.123Z",
            "severity": "ERROR",
            "resource": {"type": "cloud_run_revision", "labels": {"service_name": "checkout-api"}},
            "textPayload": "Traceback (most recent call last):\n  File \"pay.py\"\nDeadlineExceeded",
        }));
        assert_eq!(line.message, "Traceback (most recent call last):");
        assert_eq!(
            (line.more, line.severity, line.source.as_str()),
            (2, Severity::Error, "checkout-api")
        );
        assert_eq!(line.whole().lines().count(), 3);
        assert_eq!(line.key, "2026-12-28T10:00:00.123Z a1");
        assert!(line.time.is_some());
    }

    #[test]
    fn a_line_without_a_message_shows_its_most_telling_fields() {
        let asked = Line::read(json!({
            "resource": {"type": "http_load_balancer", "labels": {"url_map_name": "shop-front"}},
            "httpRequest": {"requestMethod": "GET", "status": 502, "latency": "1.204s",
                "requestUrl": "https://shop.northwind.example/cart?id=7"},
        }));
        assert_eq!(asked.message, "GET 502 /cart?id=7 1.2 s");
        assert_eq!(asked.source, "shop-front");
        let done = Line::read(json!({
            "resource": {"type": "service_account", "labels": {}},
            "protoPayload": {"methodName": "SetIamPolicy", "resourceName": "projects/northwind-prod-4481",
                "authenticationInfo": {"principalEmail": "mara.lindqvist@northwind.example"}},
        }));
        assert_eq!(
            done.message,
            "mara.lindqvist@northwind.example called SetIamPolicy on projects/northwind-prod-4481"
        );
        assert_eq!(done.source, "service_account");
        let fields = Line::read(json!({"jsonPayload": {"order": 7}, "logName": "projects/p/logs/stdout"}));
        assert_eq!(
            (fields.message.as_str(), fields.source.as_str()),
            ("{\"order\":7}", "stdout")
        );
        assert_eq!(Line::read(json!({})).message, "");
    }

    #[test]
    fn the_severity_is_read_as_a_name_or_a_number() {
        assert_eq!(Severity::read(&json!("warning")), Severity::Warning);
        assert_eq!(Severity::read(&json!(500)), Severity::Error);
        assert_eq!(Severity::read(&json!("EMERGENCY")), Severity::Emergency);
        assert_eq!(Severity::read(&json!(null)), Severity::Default);
        assert!(Severity::Critical > Severity::Error);
    }
}

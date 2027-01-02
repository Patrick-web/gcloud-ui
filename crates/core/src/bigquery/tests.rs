use super::*;
use serde_json::json;

fn orders() -> Vec<Field> {
    Field::list(&json!({"fields": [
        {"name": "id", "type": "INTEGER", "mode": "REQUIRED", "description": "Number"},
        {"name": "customer", "type": "RECORD", "fields": [
            {"name": "email", "type": "STRING"}, {"name": "vip", "type": "BOOLEAN"}]},
        {"name": "items", "type": "RECORD", "mode": "REPEATED", "fields": [
            {"name": "sku", "type": "STRING"}, {"name": "price", "type": "NUMERIC"}]},
        {"name": "tags", "type": "STRING", "mode": "REPEATED"},
        {"name": "at", "type": "TIMESTAMP"},
    ]}))
}

#[test]
fn a_schema_keeps_nesting_and_uses_the_sql_names_of_types() {
    let fields = orders();
    let kinds: Vec<&str> = fields.iter().map(|f| f.kind.as_str()).collect();
    assert_eq!(kinds, ["INT64", "STRUCT", "STRUCT", "STRING", "TIMESTAMP"]);
    assert_eq!(fields[0].mode, Mode::Required);
    assert_eq!(fields[0].description, "Number");
    assert_eq!(fields[2].mode, Mode::Repeated);
    assert_eq!(fields[2].fields[1].kind, "NUMERIC");
    let floats = Field::list(&json!({"fields": [{"name": "a", "type": "FLOAT"}, {"name": "b", "type": "BOOL"}]}));
    assert_eq!((floats[0].kind.as_str(), floats[1].kind.as_str()), ("FLOAT64", "BOOL"));
}

#[test]
fn rows_keep_their_structure_and_every_digit() {
    let wire = json!([{"f": [
        {"v": "9223372036854775807"},
        {"v": {"f": [{"v": "ana@example.com"}, {"v": "true"}]}},
        {"v": [{"v": {"f": [{"v": "SKU-1"}, {"v": "12345678901234567890.123456789"}]}}]},
        {"v": []},
        {"v": "1767182400123456"},
    ]}]);
    let read = rows(&orders(), &wire);
    assert_eq!(
        read,
        vec![vec![
            json!("9223372036854775807"),
            json!({"email": "ana@example.com", "vip": true}),
            json!([{"sku": "SKU-1", "price": "12345678901234567890.123456789"}]),
            json!([]),
            json!("2025-12-31T12:00:00.123456Z"),
        ]]
    );
}

#[test]
fn null_empty_text_and_a_null_record_differ() {
    let wire = json!([{"f": [{"v": null}, {"v": null}, {"v": []}, {"v": [{"v": ""}]}, {"v": null}]}]);
    let row = &rows(&orders(), &wire)[0];
    assert!(row[0].is_null() && row[1].is_null() && row[4].is_null());
    assert_eq!(row[3], json!([""]));
}

#[test]
fn a_row_of_an_unexpected_shape_is_kept_as_it_came() {
    let wire = json!([{"f": [{"v": "1"}, {"v": "not a record"}]}]);
    let row = &rows(&orders(), &wire)[0];
    assert_eq!(row[1], json!("not a record"));
    assert_eq!(row.len(), 5);
}

#[test]
fn a_timestamp_is_read_from_microseconds() {
    assert_eq!(timestamp("0").as_deref(), Some("1970-01-01T00:00:00Z"));
    assert_eq!(timestamp("-1").as_deref(), Some("1969-12-31T23:59:59.999999Z"));
    assert_eq!(timestamp("1.6E9"), None);
}

#[test]
fn an_estimate_says_how_sure_it_is_and_never_reads_unknown_as_zero() {
    let estimate = |bytes, accuracy| Estimate {
        bytes,
        accuracy: Accuracy::from_wire(accuracy),
        ..Default::default()
    };
    let gb = Some(3 << 29);
    assert_eq!(estimate(gb, "PRECISE").words(), "Reads 1.5 GB");
    assert_eq!(estimate(gb, "UPPER_BOUND").words(), "Reads at most 1.5 GB");
    assert_eq!(estimate(gb, "LOWER_BOUND").words(), "Reads at least 1.5 GB");
    assert_eq!(estimate(gb, "UNKNOWN").words(), "How much it reads is not known");
    assert_eq!(estimate(None, "PRECISE").words(), "How much it reads is not known");
    assert_eq!(estimate(Some(0), "PRECISE").words(), "Reads 0 B");
}

#[test]
fn run_asks_only_above_the_limit() {
    let reads = |bytes| Estimate {
        bytes,
        accuracy: Accuracy::AtMost,
        ..Default::default()
    };
    assert!(reads(Some(DEFAULT_LIMIT + 1)).over(DEFAULT_LIMIT));
    assert!(!reads(Some(DEFAULT_LIMIT)).over(DEFAULT_LIMIT));
    // Google still enforces the limit on what nothing is known about.
    assert!(!reads(None).over(DEFAULT_LIMIT));
}

#[test]
fn a_confirmed_limit_is_the_estimate_up_to_the_next_gigabyte() {
    assert_eq!(confirmed_limit((412 << 30) + 1), 413 << 30);
    assert_eq!(confirmed_limit(412 << 30), 413 << 30);
}

#[test]
fn only_a_select_passes() {
    assert_eq!(not_a_select("SELECT"), None);
    assert_eq!(
        not_a_select("UPDATE").unwrap(),
        "Only SELECT queries run here. This is an UPDATE."
    );
    assert_eq!(
        not_a_select("SCRIPT").unwrap(),
        "Only SELECT queries run here. This is a script of several statements: run one at a time."
    );
    assert_eq!(
        not_a_select("CREATE_TABLE_AS_SELECT").unwrap(),
        "Only SELECT queries run here. This is a CREATE TABLE AS SELECT."
    );
    assert_eq!(
        not_a_select("").unwrap(),
        "Only SELECT queries run here. BigQuery did not say what this is."
    );
}

#[test]
fn an_error_points_at_its_place() {
    assert_eq!(
        error_position("Syntax error: Unexpected identifier at [3:12]"),
        Some((3, 12))
    );
    assert_eq!(
        error_position("Unrecognized name: emial; Did you mean email? at [1:8]"),
        Some((1, 8))
    );
    assert_eq!(error_position("Not found: Table a:b.c"), None);
    assert_eq!(error_position("at [x:1]"), None);
}

#[test]
fn a_job_says_how_it_ended() {
    let mut job = Job {
        state: JobState::Running,
        started: Some(1_000),
        ..Default::default()
    };
    assert_eq!(job.outcome(), Outcome::Running);
    assert_eq!(job.duration_ms(), None);
    job.state = JobState::Done;
    job.ended = Some(3_500);
    assert_eq!(job.outcome(), Outcome::Succeeded);
    assert_eq!(job.duration_ms(), Some(2_500));
    job.error = Some(JobError {
        reason: "invalidQuery".into(),
        ..Default::default()
    });
    assert_eq!(job.outcome(), Outcome::Failed);
    job.error = Some(JobError {
        reason: "stopped".into(),
        ..Default::default()
    });
    assert_eq!(job.outcome(), Outcome::Cancelled);
}

#[test]
fn a_table_name_is_quoted_as_sql_accepts_it() {
    let table = |dataset: &str, id: &str| TableRef {
        project: "northwind-prod-4481".into(),
        dataset: dataset.into(),
        id: id.into(),
        ..Default::default()
    };
    assert_eq!(
        quoted_name(&table("sales", "orders")),
        "`northwind-prod-4481.sales.orders`"
    );
    assert_eq!(
        quoted_name(&table("sales", "a`b\\c")),
        "`northwind-prod-4481.sales.a\\`b\\\\c`"
    );
}

#[test]
fn a_parameter_of_the_wrong_type_is_caught_before_it_is_sent() {
    use super::job::param_value;
    assert_eq!(param_value("INT64", " 12 ", false), Ok(Some("12".into())));
    assert_eq!(param_value("BOOL", "TRUE", false), Ok(Some("true".into())));
    assert_eq!(param_value("STRING", "", false), Ok(Some(String::new())));
    assert_eq!(param_value("INT64", "nonsense", true), Ok(None));
    assert!(param_value("INT64", "1.5", false).is_err());
    assert!(param_value("FLOAT64", "a", false).is_err());
}

#[test]
fn an_insert_writes_every_value_in_the_form_of_its_type() {
    let field = |name: &str, kind: &str, mode, fields| Field {
        name: name.into(),
        kind: kind.into(),
        mode,
        description: String::new(),
        fields,
    };
    let fields = vec![
        field("id", "INT64", Mode::Required, vec![]),
        field("note", "STRING", Mode::Nullable, vec![]),
        field(
            "lines",
            "STRUCT",
            Mode::Repeated,
            vec![field("price", "NUMERIC", Mode::Nullable, vec![])],
        ),
    ];
    let row = vec![
        json!("7"),
        json!("it's\\\n"),
        json!([{"price": "1.5"}, {"price": null}]),
    ];
    let written = insert("`p.d.t`", &fields, &[&row], &[0, 1, 2]);
    assert_eq!(
        written,
        "INSERT INTO `p.d.t` (id, note, lines) VALUES\n  (7, 'it\\'s\\\\\\n', [STRUCT(NUMERIC '1.5' AS price), STRUCT(NULL AS price)]);"
    );
}

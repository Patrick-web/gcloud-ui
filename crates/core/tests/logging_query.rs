//! The reader of Google's query language for logs, against the 321 sample queries of Google's own
//! documents (`docs/tools/logging-research/google-reference.md`, section 7). What each sample finds
//! in 101 invented lines was written down by the reader of the prototype, which the user tried.

use cloud_core::logging::query::{self, Entry, Tree, chips, parse, pick, picked, text};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Sample {
    id: String,
    query: String,
    hits: Option<Vec<usize>>,
    chips: Option<usize>,
    error: Option<String>,
    at: Option<usize>,
}

fn samples() -> Vec<Sample> {
    serde_json::from_str(include_str!("data/logging/queries.json")).unwrap()
}

fn entries() -> Vec<Value> {
    serde_json::from_str(include_str!("data/logging/entries.json")).unwrap()
}

fn hits(tree: &Tree, entries: &[Value]) -> Vec<usize> {
    let run = query::compile(tree).unwrap();
    let found = entries.iter().enumerate().filter(|(_, e)| run.matches(&Entry::new(e)));
    found.map(|(i, _)| i).collect()
}

#[test]
fn the_samples_of_google_are_read_run_and_written_back() {
    let (samples, entries) = (samples(), entries());
    assert_eq!(samples.len(), 321);
    let mut wrong = vec![];
    let mut read = 0;
    for s in samples.iter().filter(|s| s.error.is_none()) {
        let tree = match query::parse(&s.query) {
            Ok(tree) => tree,
            Err(e) => {
                wrong.push(format!("{}: {} at {}", s.id, e.message, e.at));
                continue;
            }
        };
        read += 1;
        let found = hits(&tree, &entries);
        if Some(&found) != s.hits.as_ref() {
            wrong.push(format!("{}: finds {found:?}, not {:?}", s.id, s.hits));
        }
        let text = query::text(&tree);
        match query::parse(&text) {
            Ok(again) if again == tree => {}
            Ok(_) => wrong.push(format!("{}: reads differently when written back: {text}", s.id)),
            Err(e) => wrong.push(format!(
                "{}: written back, it can't be read: {} in {text}",
                s.id, e.message
            )),
        }
        if query::chips(&tree).map(|c| c.len()) != s.chips {
            wrong.push(format!("{}: chips are not {:?}", s.id, s.chips));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(read, 317);
}

#[test]
fn the_four_samples_that_are_no_queries_say_where_and_why() {
    let bad: Vec<_> = samples().into_iter().filter(|s| s.error.is_some()).collect();
    assert_eq!(
        bad.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["N1", "N3", "N4", "B131"]
    );
    for s in bad {
        let e = query::parse(&s.query).unwrap_err();
        assert_eq!((Some(e.message), Some(e.at)), (s.error, s.at), "{}", s.id);
    }
}

#[test]
fn some_samples_find_lines() {
    let found = samples()
        .iter()
        .filter(|s| s.hits.as_ref().is_some_and(|h| !h.is_empty()))
        .count();
    assert_eq!(found, 24);
}

fn line() -> Value {
    serde_json::json!({
        "insertId": "a1",
        "timestamp": "2026-12-27T11:32:10.217865Z",
        "receiveTimestamp": "2026-12-27T00:30:00+01:00",
        "severity": "ERROR",
        "logName": "projects/northwind-prod-4481/logs/run.googleapis.com%2Fstderr",
        "resource": {"type": "cloud_run_revision", "labels": {"service_name": "checkout-api"}},
        "labels": {"compute.googleapis.com/resource_name": "node-7"},
        "httpRequest": {"status": 503, "latency": "1.5s", "remoteIp": "10.4.7.9"},
        "jsonPayload": {"message": "Deadline_Exceeded while calling payments", "tries": [{"n": 1}, {"n": 2}], "ok": false},
    })
}

fn finds(text: &str) -> bool {
    let tree = query::parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    query::compile(&tree).unwrap().matches(&Entry::new(&line()))
}

#[test]
fn a_bare_word_finds_text_anywhere_in_any_case() {
    assert!(finds("deadline"));
    assert!(finds("\"exceeded WHILE\""));
    assert!(!finds("timeout"));
    assert!(finds("-timeout"));
    assert!(finds("deadline payments"));
    assert!(!finds("deadline timeout"));
    assert!(finds("timeout OR payments"));
}

#[test]
fn fields_are_compared_as_google_does() {
    for yes in [
        "severity>=WARNING",
        "severity=error",
        "severity=(ERROR OR CRITICAL)",
        "resource.labels.service_name=\"Checkout-API\"",
        "resource.labels.service_name:checkout",
        "labels.\"compute.googleapis.com/resource_name\"=node-7",
        "httpRequest.status>=500",
        "httpRequest.latency>1200ms",
        "jsonPayload.tries.n=2",
        "jsonPayload.ok=false",
        "jsonPayload.missing!=1",
        "jsonPayload.message=~\"^Deadline_\\w+ while\"",
        "jsonPayload.message !~ \"timeout\"",
        "jsonPayload.message =\n ~ \"payments$\"",
        "jsonPayload:*",
        "timestamp>=\"2026-12-27T11:00:00Z\" timestamp<\"2026-12-27T13:00:00+01:00\"",
        "timestamp>=\"2026-12-27\"",
        "log_id(\"run.googleapis.com/stderr\")",
        "ip_in_net(httpRequest.remoteIp, \"10.4.0.0/16\")",
        "SEARCH(jsonPayload.message, \"payments\")",
        "NOT severity<ERROR -- a note\n-- another\nresource.type=cloud_run_revision",
    ] {
        assert!(finds(yes), "{yes}");
    }
    for no in [
        "severity>ERROR",
        "severity<=INFO",
        "resource.labels.service_name=checkout",
        "httpRequest.status<500",
        "httpRequest.latency<1s",
        "jsonPayload.tries.n=3",
        "jsonPayload.missing=1",
        "jsonPayload.missing:*",
        "timestamp<\"2026-12-27T11:00:00Z\"",
        // Half past midnight in Paris is still the day before.
        "receiveTimestamp>=\"2026-12-27\"",
        "log_id(\"run.googleapis.com/stdout\")",
        "ip_in_net(httpRequest.remoteIp, \"10.5.0.0/16\")",
    ] {
        assert!(!finds(no), "{no}");
    }
}

#[test]
fn a_mistake_is_named_with_its_place() {
    for (text, message, at) in [
        ("severity>=", "A value must follow severity>=", 10),
        ("a=1 AND", "Something must follow AND.", 7),
        ("a=1 OR", "Something must follow OR.", 6),
        ("(a=1", "This bracket is never closed.", 0),
        ("a=1)", "This bracket closes nothing.", 3),
        ("=1", "A field name must stand before \"=\".", 0),
        ("a=\"b", "A quote is opened here and never closed.", 2),
        ("NOT", "Something must follow NOT.", 3),
        ("a=(", "A value must stand here.", 3),
    ] {
        let e = query::parse(text).unwrap_err();
        assert_eq!((e.message.as_str(), e.at), (message, at), "{text}");
    }
    let tree = query::parse("message=~\"(\"").unwrap();
    assert_eq!(
        query::compile(&tree).unwrap_err().message,
        "The pattern \"(\" is not valid."
    );
    let deep = "(".repeat(100_000);
    assert_eq!(
        query::parse(&deep).unwrap_err().message,
        "Too many brackets inside each other."
    );
}

#[test]
fn what_is_written_back_reads_the_same() {
    for text in [
        "NOT 5xx",
        "-\"a \\\"quoted\\\" \\\\ word\"",
        "a=\"line\\nbreak\"",
        "NOT (a=1 OR b=2)",
        "(a=1 b=2) OR c",
        "severity=(ERROR OR NOT INFO)",
        "cast(a, INT64)>3 log_id(\"x\")",
        "path=\"C:\\\\new\"",
        "a=b--c",
    ] {
        let tree = query::parse(text).unwrap();
        let written = query::text(&tree);
        assert_eq!(query::parse(&written).as_ref(), Ok(&tree), "{text} became {written}");
    }
    assert_eq!(query::text(&query::parse("a=1 AND b:c  -x").unwrap()), "a=1\nb:c\n-x");
    assert_eq!(query::text(&query::parse("").unwrap()), "");
    // Two minus signs inside a word are no comment, and a line break in a value stays on one line.
    assert_eq!(query::text(&query::parse("a=b--c").unwrap()), "a=b--c");
    // A minus and a comment also count straight after a quote or a bracket. A number keeps its minus.
    assert_eq!(query::parse("\"x\"-y"), query::parse("\"x\" -y"));
    assert_eq!(query::parse("(a=1)--b\nc"), query::parse("(a=1) c"));
    assert_eq!(query::text(&query::parse("-5").unwrap()), "-5");
    assert_eq!(query::text(&query::parse("a=\"x\\ny\"").unwrap()), "a=\"x\\ny\"");
}

#[test]
fn simple_queries_become_chips_and_others_stay_text() {
    let chips = query::chips(&query::parse("severity>=ERROR deadline -a=b (x OR y)").unwrap()).unwrap();
    let texts: Vec<_> = chips.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(texts, ["severity>=ERROR", "deadline", "-a=b", "(x OR y)"]);
    assert_eq!(query::chips(&query::parse("").unwrap()).unwrap().len(), 0);
    assert!(query::chips(&query::parse("a=1 OR (b=2 c=3)").unwrap()).is_none());
    assert_eq!(query::text(&Tree::is("severity", ">=", "ERROR")), "severity>=ERROR");
    assert_eq!(
        query::text(&Tree::is("resource.labels.service_name", "=", "checkout-api")),
        "resource.labels.service_name=\"checkout-api\""
    );
    assert_eq!(query::quote("a b"), "\"a b\"");
    assert_eq!(query::quote("checkout-api"), "checkout-api");
}

/// The buttons of the toolbar change the text of the search, so text in, text out.
fn edit(text: &str, change: impl FnOnce(Tree) -> Tree) -> String {
    query::text(&change(query::parse(text).unwrap())).replace('\n', " AND ")
}

#[test]
fn the_least_severity_is_set_changed_and_taken_away_without_touching_the_rest() {
    let floor = |text: &str| query::floor(&query::parse(text).unwrap());
    assert_eq!(floor("severity>=error timeout").as_deref(), Some("ERROR"));
    assert_eq!(floor("severity>=WARNING").as_deref(), Some("WARNING"));
    assert_eq!(floor("timeout"), None);
    assert_eq!(floor(""), None);
    assert_eq!(
        floor("severity=ERROR"),
        None,
        "only this level is not this level and worse"
    );
    assert_eq!(
        floor("severity>=ERROR OR timeout"),
        None,
        "it does not hold for every line"
    );
    let set = |text: &str, level| edit(text, |t| query::with_floor(t, level));
    assert_eq!(set("", Some("ERROR")), "severity>=ERROR");
    assert_eq!(set("timeout", Some("ERROR")), "severity>=ERROR AND timeout");
    assert_eq!(
        set("timeout severity>=INFO", Some("WARNING")),
        "severity>=WARNING AND timeout"
    );
    assert_eq!(set("severity>=INFO", None), "");
    assert_eq!(set("severity>=INFO \"a b\"", None), "\"a b\"");
    assert_eq!(set("a OR b", Some("INFO")), "severity>=INFO AND a OR b");
    assert_eq!(
        floor(&set("a OR b", Some("INFO"))).as_deref(),
        Some("INFO"),
        "it reads back"
    );
}

#[test]
fn one_value_of_a_field_is_kept_alone_hidden_and_set_free() {
    use query::Keep::{Hidden, Only};
    let field = "resource.labels.service_name";
    let kept = |text: &str| query::kept(&query::parse(text).unwrap(), field, "checkout-api");
    let set = |text: &str, way| edit(text, |t| query::keep(t, field, "checkout-api", way));
    let only = set("severity>=ERROR", Some(Only));
    assert_eq!(
        only,
        "severity>=ERROR AND resource.labels.service_name=\"checkout-api\""
    );
    assert_eq!(kept(&only), Some(Only));
    let hidden = set(&only, Some(Hidden));
    assert_eq!(
        hidden,
        "severity>=ERROR AND -resource.labels.service_name=\"checkout-api\""
    );
    assert_eq!(kept(&hidden), Some(Hidden));
    assert_eq!(set(&hidden, None), "severity>=ERROR");
    assert_eq!(
        kept("resource.labels.service_name=\"shop-front\""),
        None,
        "another value"
    );
    assert_eq!(set("", Some(Only)), "resource.labels.service_name=\"checkout-api\"");
    assert_eq!(set(&set("", Some(Only)), None), "");
}

#[test]
fn a_pasted_sentence_stays_text_and_is_not_cut_into_a_wall_of_chips() {
    let chips = |text: &str| query::chips(&query::parse(text).unwrap()).map(|c| c.len());
    assert_eq!(chips("no such words anywhere"), Some(4));
    assert_eq!(chips("the payment provider did not answer"), None);
}

#[test]
fn a_pasted_message_with_a_colon_or_an_apostrophe_is_searched_as_text() {
    let asked = |search: &str| query::text(&query::parse(search).unwrap()).replace('\n', " ");
    assert_eq!(asked("DeadlineExceeded: the"), "\"DeadlineExceeded:\" the");
    assert_eq!(asked("it's here"), "\"it's\" here");
    assert_eq!(asked("couldn't"), "\"couldn't\"");
    // A field stays a field, with or without a space after the colon.
    assert_eq!(asked("severity: ERROR"), "severity:ERROR");
    assert_eq!(asked("jsonPayload.user: ada"), "jsonPayload.user:ada");
    assert_eq!(asked("custom:ada"), "custom:ada");
    // A quote at the start of a word still opens a quoted text.
    assert!(query::parse("'open").is_err());
}

#[test]
fn tick_boxes_write_the_search_and_read_it_back() {
    let method = |m: &str| Tree::is("httpRequest.requestMethod", "=", m);
    let class = |from: u32, to: u32| {
        let both = vec![
            Tree::number("httpRequest.status", ">=", from),
            Tree::number("httpRequest.status", "<", to),
        ];
        Tree::Group(Box::new(Tree::And(both)))
    };
    let methods = [method("GET"), method("POST")];
    let classes = [class(200, 300), class(500, 600)];
    let read = |search: &str, options: &[Tree]| picked(&parse(search).unwrap(), options);
    let after = |search: &str, options: &[Tree], on: &[bool]| {
        let written = text(&pick(parse(search).unwrap(), options, on)).replace('\n', " ");
        assert_eq!(read(&written, options), on, "{written} is read back");
        written
    };

    assert_eq!(
        after("timeout", &methods, &[true, false]),
        "timeout httpRequest.requestMethod=GET"
    );
    assert_eq!(
        after("httpRequest.requestMethod=\"GET\" timeout", &methods, &[true, true]),
        "timeout (httpRequest.requestMethod=GET OR httpRequest.requestMethod=POST)"
    );
    assert_eq!(
        after("(httpRequest.requestMethod=\"GET\")", &methods, &[false, false]),
        ""
    );
    assert_eq!(
        after("", &classes, &[false, true]),
        "(httpRequest.status>=500 AND httpRequest.status<600)"
    );
    assert_eq!(
        after("", &classes, &[true, true]),
        "((httpRequest.status>=200 AND httpRequest.status<300) OR (httpRequest.status>=500 AND httpRequest.status<600))"
    );
    // Each is shown as one chip, so it can be taken off again.
    for search in [after("", &classes, &[false, true]), after("", &classes, &[true, true])] {
        assert_eq!(chips(&parse(&search).unwrap()).map(|c| c.len()), Some(1), "{search}");
    }
    // A condition that says more than its tick boxes is not theirs to take away.
    let mixed = "httpRequest.requestMethod=\"GET\" OR severity>=ERROR";
    assert_eq!(read(mixed, &methods), [false, false]);
    assert_eq!(after(mixed, &methods, &[false, false]), mixed);
}

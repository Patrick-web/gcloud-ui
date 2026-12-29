//! The client for logs against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::logging::entry::Severity;
use cloud_core::logging::read::{Ask, PAGE, Page, Reading, Span, Step, Time};
use cloud_gcp::*;
use fakecloud::logging::{CHECKOUT, DEADLINE, ERRORS};
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, PROD, STAGING};
use std::sync::Arc;
use time::OffsetDateTime;

struct Setup {
    fake: FakeCloud,
    cloud: Cloud,
}

fn setup() -> Setup {
    let fake = FakeCloud::start();
    let cloud = Cloud::new(Endpoint::local(&fake.url()).unwrap(), Arc::new(FixedToken));
    Setup { fake, cloud }
}

fn first(query: &str, span: Span) -> Step {
    let ask = Ask {
        query: query.into(),
        time: Time::Span(span),
    };
    Reading::new(ask, OffsetDateTime::now_utc()).step().unwrap()
}

impl Setup {
    fn read(&self, project: &str, step: Step) -> Result<Page, cloud_core::CloudError> {
        self.cloud.runtime.block_on(self.cloud.logging.lines(project, step))
    }
}

#[test]
fn the_newest_lines_come_first_in_pages_of_a_thousand() {
    let s = setup();
    let step = first("", Span::Hour1);
    let page = s.read(PROD, step.clone()).unwrap();
    assert_eq!(page.lines.len(), PAGE);
    assert!(page.lines.windows(2).all(|pair| pair[0].time >= pair[1].time));
    let token = page.next.clone().expect("more than a thousand lines in the last hour");
    let older = s
        .read(
            PROD,
            Step {
                token: Some(token),
                ..step
            },
        )
        .unwrap();
    assert!(older.lines[0].time <= page.lines[PAGE - 1].time);
    assert_ne!(older.lines[0].key, page.lines[PAGE - 1].key);
}

#[test]
fn a_search_in_the_language_of_google_finds_its_lines() {
    let s = setup();
    let query = format!("severity>=ERROR AND resource.labels.service_name=\"{CHECKOUT}\"");
    let page = s.read(PROD, first(&query, Span::Hour1)).unwrap();
    assert_eq!((page.lines.len(), page.next), (ERRORS, None));
    let line = &page.lines[0];
    assert_eq!(
        (line.severity, line.source.as_str(), line.message.as_str()),
        (Severity::Error, CHECKOUT, DEADLINE)
    );
    assert_eq!(line.more, 3);
    // A shorter time holds none of them: the payments failed a quarter of an hour ago.
    assert!(s.read(PROD, first(&query, Span::Min5)).unwrap().lines.is_empty());
    // Other projects have their own lines, or none.
    assert!(s.read(STAGING, first(&query, Span::Day7)).unwrap().lines.is_empty());
    assert!(!s.read(STAGING, first("", Span::Day7)).unwrap().lines.is_empty());
    assert!(s.read(EMPTY, first("", Span::Day7)).unwrap().lines.is_empty());
}

#[test]
fn a_refusal_names_the_permission_and_a_mistake_is_not_an_empty_answer() {
    let s = setup();
    s.fake.fault(Fault::new("entries:list", FaultKind::Forbidden).times(1));
    let refused = s.read(PROD, first("", Span::Hour1)).unwrap_err();
    assert!(
        matches!(&refused.kind, ErrorKind::PermissionDenied { permission: Some(p), .. } if p == "logging.logEntries.list"),
        "{refused:?}"
    );
    let step = Step {
        filter: "severity>=(".into(),
        token: None,
        oldest_first: false,
    };
    assert_eq!(s.read(PROD, step).unwrap_err().kind, ErrorKind::Invalid);
    // A page with nothing in it and the word that there is more.
    s.fake.fault(Fault::new("entries:list", FaultKind::NotYet).times(1));
    let page = s.read(PROD, first("", Span::Hour1)).unwrap();
    assert!(page.lines.is_empty() && page.next.is_some());
}

#[test]
fn the_oldest_lines_come_first_when_that_is_asked() {
    let s = setup();
    let step = Step {
        oldest_first: true,
        ..first("", Span::Hour1)
    };
    let page = s.read(PROD, step).unwrap();
    assert_eq!(page.lines.len(), PAGE);
    assert!(page.lines.windows(2).all(|pair| pair[0].time <= pair[1].time));
    assert!(page.lines[0].time < page.lines[PAGE - 1].time);
}

#[test]
fn new_lines_come_as_they_are_written_with_what_was_left_out_until_the_stream_is_refused_or_cut() {
    use cloud_core::logging::live::{Heard, Why};
    let s = setup();
    let (out, mut heard) = cloud_gcp::mpsc::channel::<Heard>(8);
    let api = s.cloud.logging.clone();
    let call = s
        .cloud
        .runtime
        .run(async move { api.tail(PROD, "severity>=ERROR".into(), out).await });
    while s.fake.count("entries:tail") == 0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    // Only what the search wants, and only of this project.
    s.fake.write_log(PROD, "INFO", "shop-front", "GET 200 /cart 12 ms");
    s.fake.write_log(STAGING, "ERROR", "checkout-api", "elsewhere");
    s.fake.write_log(PROD, "ERROR", "checkout-api", "The card was refused");
    let first = heard.blocking_recv().unwrap();
    assert_eq!(first.lines.len(), 1);
    assert_eq!(first.lines[0].message, "The card was refused");
    assert_eq!(first.lines[0].source, "checkout-api");
    s.fake.leave_out(PROD, 120);
    let second = heard.blocking_recv().unwrap();
    assert_eq!((second.left_out[0].why, second.left_out[0].lines), (Why::TooMany, 120));
    // The line can be read like every other.
    let page = s.read(PROD, first_step("\"The card was refused\"")).unwrap();
    assert_eq!(page.lines.len(), 1);
    drop(call);

    // Refused: the reason comes back, and nothing is heard.
    s.fake.fault(Fault::new("entries:tail", FaultKind::Forbidden).times(1));
    let (out, _heard) = cloud_gcp::mpsc::channel::<Heard>(8);
    let refused = s.cloud.runtime.block_on(s.cloud.logging.tail(PROD, String::new(), out));
    assert!(matches!(refused.unwrap_err().kind, ErrorKind::PermissionDenied { .. }));

    // A mistake in the search is said, and not taken for silence.
    let (out, _heard) = cloud_gcp::mpsc::channel::<Heard>(8);
    let wrong = s
        .cloud
        .runtime
        .block_on(s.cloud.logging.tail(PROD, "severity>=(".into(), out));
    assert_eq!(wrong.unwrap_err().kind, ErrorKind::Invalid);

    // Cut after its first part: that is a failure, so that the app can read in another way.
    s.fake.fault(Fault::new("entries:tail", FaultKind::Cut).times(1));
    s.fake.fault(Fault::new("entries:tail", FaultKind::LeftOut(7)).times(1));
    let (out, mut heard) = cloud_gcp::mpsc::channel::<Heard>(8);
    let api = s.cloud.logging.clone();
    let call = s
        .cloud
        .runtime
        .run(async move { api.tail(PROD, String::new(), out).await });
    assert_eq!(heard.blocking_recv().unwrap().left_out[0].lines, 7);
    let ended = s.cloud.runtime.block_on(call);
    assert_eq!(ended.unwrap_err().kind, ErrorKind::Offline);
}

fn first_step(query: &str) -> Step {
    first(query, Span::Hour1)
}

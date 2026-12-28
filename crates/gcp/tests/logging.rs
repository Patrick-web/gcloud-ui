//! The client for logs against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::logging::entry::Severity;
use cloud_core::logging::read::{Ask, PAGE, Page, Reading, Span, Step};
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
        span,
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
    };
    assert_eq!(s.read(PROD, step).unwrap_err().kind, ErrorKind::Invalid);
    // A page with nothing in it and the word that there is more.
    s.fake.fault(Fault::new("entries:list", FaultKind::NotYet).times(1));
    let page = s.read(PROD, first("", Span::Hour1)).unwrap();
    assert!(page.lines.is_empty() && page.next.is_some());
}

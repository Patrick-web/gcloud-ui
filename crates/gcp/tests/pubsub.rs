//! The Pub/Sub client against the stand-in.

use cloud_core::ErrorKind;
use cloud_core::pubsub::*;
use cloud_gcp::*;
use fakecloud::{EMPTY, FakeCloud, Fault, FaultKind, LOCKED, PROD};
use std::sync::Arc;
use std::time::Duration;

struct Setup {
    fake: FakeCloud,
    cloud: Cloud,
}

fn setup() -> Setup {
    let fake = FakeCloud::start();
    let cloud = Cloud::new(Endpoint::local(&fake.url()).unwrap(), Arc::new(FixedToken));
    Setup { fake, cloud }
}

impl Setup {
    fn run<T>(&self, work: impl std::future::Future<Output = T>) -> T
    where
        T: Send,
    {
        self.cloud.runtime.block_on(work)
    }

    fn subs(&self) -> Vec<Subscription> {
        self.run(self.cloud.pubsub.subscriptions(PROD)).unwrap()
    }

    fn sub(&self, id: &str) -> Subscription {
        let found = self.subs().into_iter().find(|s| s.id == id);
        found.unwrap_or_else(|| panic!("no subscription {id}"))
    }

    fn peek(&self, sub: &Subscription) -> Peek {
        self.run(self.cloud.pubsub.peek(PROD, sub, 10)).unwrap()
    }

    fn waiting(&self, id: &str) -> u64 {
        let all = self.run(self.cloud.pubsub.backlogs(PROD)).unwrap();
        all[id].waiting.unwrap().value
    }

    /// The dead letters, and where each goes back to.
    fn picks(&self, peek: &Peek) -> Vec<Pick> {
        let subs = self.subs();
        let dead = self.sub("orders-failed").topic;
        let pick = |m: &Message| Pick {
            id: m.id.clone(),
            topic: original_topic(m, &dead, &subs).unwrap(),
        };
        peek.messages.iter().map(pick).collect()
    }

    fn replay(&self, picks: &[Pick]) -> Replay {
        let sub = self.sub("orders-failed");
        self.run(self.cloud.pubsub.replay(PROD, &sub, picks)).unwrap()
    }
}

#[test]
fn topics_and_subscriptions_come_from_every_page() {
    let s = setup();
    let topics = s.run(s.cloud.pubsub.topics(PROD)).unwrap();
    let subs = s.subs();
    assert_eq!((topics.len(), subs.len()), (60, 140));
    assert!(s.fake.count("pageToken") > 0);
    assert!(subscribers(&format!("projects/{PROD}/topics/cart-abandoned"), &subs).is_empty());
    assert!(s.run(s.cloud.pubsub.topics(EMPTY)).unwrap().is_empty());
}

#[test]
fn subscriptions_are_read_with_their_settings() {
    let s = setup();
    let billing = s.sub("billing-orders");
    assert_eq!(billing.topic_id(), "orders");
    assert_eq!(billing.delivery, Delivery::Pull);
    assert_eq!(billing.dead_letter.as_ref().unwrap().attempts, 5);
    assert!(s.sub("shipment-tracker").ordering);
    assert!(s.sub("payments-ledger").exactly_once);
    assert!(matches!(s.sub("crm-signups").delivery, Delivery::Push(_)));
    assert!(matches!(s.sub("audit-to-bigquery").delivery, Delivery::BigQuery(_)));
    assert!(matches!(s.sub("audit-to-bucket").delivery, Delivery::CloudStorage(_)));
    assert!(s.sub("old-reports").topic_deleted());
}

#[test]
fn a_topic_names_its_subscriptions_and_who_may_do_what() {
    let s = setup();
    let topic = format!("projects/{PROD}/topics/orders");
    let subs = s.run(s.cloud.pubsub.topic_subscriptions(PROD, &topic)).unwrap();
    assert_eq!(subs.len(), 2);
    let policy = s.run(s.cloud.pubsub.policy(PROD, &topic)).unwrap();
    assert!(!policy.bindings.is_empty());
}

#[test]
fn the_backlog_of_every_subscription_is_read_in_two_requests() {
    let s = setup();
    let all = s.run(s.cloud.pubsub.backlogs(PROD)).unwrap();
    assert_eq!(s.fake.count("timeSeries"), 2);
    assert_eq!(all["click-archive"].waiting.unwrap().value, 2_000_000);
    assert!(all["mail-signups"].oldest.unwrap().value > 3 * 86_400);
    assert_eq!(all["idle-reader"].waiting.unwrap().value, 0);
    // Nothing was measured: unknown, not 0.
    assert!(!all.contains_key("new-reader"));
    let line = s
        .run(s.cloud.pubsub.history(PROD, "click-archive", Number::Waiting, 60))
        .unwrap();
    assert!(line.len() > 50 && line.windows(2).all(|p| p[0].0 < p[1].0));
}

#[test]
fn a_peek_never_acknowledges_and_hands_everything_back() {
    let s = setup();
    let sub = s.sub("warehouse-orders");
    let before = s.waiting("warehouse-orders");
    let first = s.peek(&sub);
    assert!(!first.messages.is_empty() && first.held.is_empty());
    assert_eq!(first.messages[0].deliveries, None);
    let again = s.peek(&sub);
    let ids = |p: &Peek| p.messages.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&first), ids(&again));
    assert_eq!(s.fake.count(":acknowledge"), 0);
    assert_eq!(s.fake.count(":modifyAckDeadline"), 2);
    assert_eq!(s.waiting("warehouse-orders"), before);
}

#[test]
fn a_peek_of_a_push_subscription_is_refused_before_anything_is_sent() {
    let s = setup();
    let sub = s.sub("crm-signups");
    let refused = s.run(s.cloud.pubsub.peek(PROD, &sub, 10)).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Invalid);
    assert_eq!(s.fake.count(":pull"), 0);
}

#[test]
fn a_peek_that_is_given_up_still_hands_back() {
    let s = setup();
    let sub = s.sub("warehouse-orders");
    s.fake.fault(Fault::new(":pull", FaultKind::Slow(300)).times(1));
    let (pubsub, asked) = (s.cloud.pubsub.clone(), sub.clone());
    let call = s.cloud.runtime.run(async move { pubsub.peek(PROD, &asked, 10).await });
    std::thread::sleep(Duration::from_millis(100));
    drop(call);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(s.fake.count(":modifyAckDeadline"), 1);
}

#[test]
fn enough_looks_move_a_message_to_the_dead_letter_topic() {
    let s = setup();
    let sub = s.sub("billing-orders");
    let before = s.waiting("orders-failed");
    let first = s.peek(&sub);
    assert_eq!(first.messages[0].deliveries, Some(1));
    for _ in 0..4 {
        s.peek(&sub);
    }
    assert!(s.peek(&sub).messages.is_empty());
    assert_eq!(s.waiting("orders-failed"), before + first.messages.len() as u64);
}

#[test]
fn a_hand_back_that_fails_says_what_is_still_held() {
    let s = setup();
    let sub = s.sub("warehouse-orders");
    s.fake.fault(Fault::new(":modifyAckDeadline", FaultKind::Forbidden));
    let peek = s.peek(&sub);
    assert_eq!(peek.held.len(), peek.messages.len());
    assert_eq!(peek.hold_secs, sub.ack_deadline);
    assert!(peek.hand_back.is_some());
    // Held means that nobody gets them until the deadline has passed.
    s.fake.clear_faults();
    assert!(s.peek(&sub).messages.is_empty());
}

#[test]
fn with_exactly_once_each_message_is_handed_back_alone_when_all_together_are_refused() {
    let s = setup();
    let sub = s.sub("payments-ledger");
    // The batch and the second single one are refused.
    let refuse = |skip| Fault {
        skip,
        ..Fault::new(":modifyAckDeadline", FaultKind::Aborted).times(1)
    };
    s.fake.fault(refuse(0));
    s.fake.fault(refuse(2));
    let peek = s.peek(&sub);
    assert!(peek.messages.len() > 2);
    assert_eq!(peek.held, [peek.messages[1].id.clone()]);
}

/// A server decodes a path, so a name sent as it is written can arrive as the name of another.
#[test]
fn a_name_with_a_percent_sign_reaches_that_resource_and_no_other() {
    let s = setup();
    s.fake.add_pull_subscription(PROD, "ord%65rs+1~", "billing%2Dorders");
    s.fake.add_pull_subscription(PROD, "ord%65rs", "ord%65rs-worker");
    let added = s.sub("ord%65rs-worker");

    let message = Outgoing {
        data: b"paid".to_vec(),
        ..Outgoing::default()
    };
    s.run(s.cloud.pubsub.publish(PROD, &added.topic, &message)).unwrap();
    let seen = s.peek(&added);
    assert_eq!(seen.messages.len(), 1);
    assert!(seen.held.is_empty());

    let picks: Vec<Pick> = seen
        .messages
        .iter()
        .map(|m| Pick {
            id: m.id.clone(),
            topic: added.topic.clone(),
        })
        .collect();
    let done = s.run(s.cloud.pubsub.replay(PROD, &added, &picks)).unwrap();
    assert_eq!((done.counts.sent, done.counts.kept), (1, 0));
    assert!(done.stopped.is_none());

    let topic = s.sub("billing%2Dorders").topic;
    let of = s.run(s.cloud.pubsub.topic_subscriptions(PROD, &topic)).unwrap();
    assert_eq!(of, [format!("projects/{PROD}/subscriptions/billing%2Dorders")]);
    s.run(s.cloud.pubsub.policy(PROD, &added.resource)).unwrap();
    assert_eq!(s.fake.count("ord%2565rs-worker:getIamPolicy"), 1);
}

#[test]
fn publishing_reaches_every_subscription_and_checks_limits_first() {
    let s = setup();
    let topic = format!("projects/{PROD}/topics/orders");
    let message = Outgoing {
        data: b"{\"order\":1}".to_vec(),
        attributes: [("kind".to_string(), "test".to_string())].into(),
        ordering_key: "k".into(),
    };
    let (billing, warehouse) = (s.waiting("billing-orders"), s.waiting("warehouse-orders"));
    let id = s.run(s.cloud.pubsub.publish(PROD, &topic, &message)).unwrap();
    assert!(!id.is_empty());
    assert_eq!(s.waiting("billing-orders"), billing + 1);
    assert_eq!(s.waiting("warehouse-orders"), warehouse + 1);
    let sent = s.fake.count(":publish");
    let refused = s.run(s.cloud.pubsub.publish(PROD, &topic, &Outgoing::default()));
    assert_eq!(refused.unwrap_err().kind, ErrorKind::Invalid);
    assert_eq!(s.fake.count(":publish"), sent);
}

#[test]
fn a_lost_answer_to_a_publish_is_not_sent_again() {
    let s = setup();
    let topic = format!("projects/{PROD}/topics/orders");
    s.fake.fault(Fault::new(":publish", FaultKind::DropAfter));
    let message = Outgoing {
        data: b"x".to_vec(),
        ..Default::default()
    };
    assert!(s.run(s.cloud.pubsub.publish(PROD, &topic, &message)).is_err());
    assert_eq!(s.fake.count(":publish"), 1);
}

#[test]
fn replay_publishes_then_acknowledges_and_hands_the_rest_back() {
    let s = setup();
    let sub = s.sub("orders-failed");
    let peek = s.peek(&sub);
    let picks = s.picks(&peek);
    let before = s.waiting("orders-failed");
    let done = s.replay(&picks[..2]);
    assert_eq!(
        (done.counts.sent, done.counts.remaining, done.counts.not_found),
        (2, 0, 0)
    );
    assert!(done.stopped.is_none());
    assert_eq!(s.waiting("orders-failed"), before - 2);
    let asked = s.fake.requests();
    let at = |part: &str| asked.iter().position(|r| r.contains(part)).unwrap();
    assert!(at(":publish") < at(":acknowledge"));
    // The others can be received at once.
    assert_eq!(s.peek(&sub).messages.len() as u64, before - 2);
}

#[test]
fn a_replayed_message_has_lost_what_google_added() {
    let s = setup();
    let peek = s.peek(&s.sub("orders-failed"));
    s.replay(&s.picks(&peek)[..1]);
    let billing = s.peek(&s.sub("billing-orders"));
    let sent = billing
        .messages
        .iter()
        .find(|m| m.data == peek.messages[0].data)
        .unwrap();
    assert!(sent.attributes.keys().all(|k| !k.starts_with("CloudPubSub")));
    assert!(!sent.attributes.is_empty());
}

#[test]
fn replay_stops_at_the_first_failure_and_counts() {
    let s = setup();
    let sub = s.sub("orders-failed");
    let picks = s.picks(&s.peek(&sub));
    let before = s.waiting("orders-failed");
    s.fake.fault(Fault {
        skip: 1,
        ..Fault::new(":publish", FaultKind::Unavailable)
    });
    let done = s.replay(&picks[..3]);
    assert_eq!((done.counts.sent, done.counts.remaining), (1, 2));
    assert!(done.stopped.is_some());
    assert_eq!(s.fake.count(":publish"), 2);
    assert_eq!(s.waiting("orders-failed"), before - 1);
    assert_eq!(s.peek(&sub).messages.len() as u64, before - 1);
}

#[test]
fn an_acknowledge_that_fails_keeps_the_message_and_says_so() {
    let s = setup();
    let picks = s.picks(&s.peek(&s.sub("orders-failed")));
    s.fake.fault(Fault::new(":acknowledge", FaultKind::Forbidden));
    let done = s.replay(&picks[..2]);
    assert_eq!((done.counts.sent, done.counts.kept, done.counts.remaining), (1, 1, 1));
    assert!(done.stopped.is_some());
}

#[test]
fn a_pick_that_is_not_received_again_is_counted_and_not_sent() {
    let s = setup();
    let gone = Pick {
        id: "404".into(),
        topic: format!("projects/{PROD}/topics/orders"),
    };
    let done = s.replay(&[gone]);
    assert_eq!((done.counts.sent, done.counts.not_found), (0, 1));
    assert_eq!(s.fake.count(":publish"), 0);
}

#[test]
fn more_than_a_hundred_picks_are_refused() {
    let s = setup();
    let pick = Pick {
        id: "1".into(),
        topic: "t".into(),
    };
    let sub = s.sub("orders-failed");
    let refused = s.run(s.cloud.pubsub.replay(PROD, &sub, &vec![pick; 101]));
    assert_eq!(refused.unwrap_err().kind, ErrorKind::Invalid);
    assert_eq!(s.fake.count(":pull"), 0);
}

#[test]
fn a_refusal_names_the_permission() {
    let s = setup();
    let denied = |error: cloud_core::CloudError| match error.kind {
        ErrorKind::PermissionDenied { permission, .. } => permission.unwrap(),
        other => panic!("{other:?}"),
    };
    let listing = s.run(s.cloud.pubsub.subscriptions(LOCKED)).unwrap_err();
    assert_eq!(denied(listing), "pubsub.subscriptions.list");
    let sub = s.sub("warehouse-orders");
    s.fake.fault(Fault::new(":pull", FaultKind::Forbidden));
    let pull = s.run(s.cloud.pubsub.peek(PROD, &sub, 10)).unwrap_err();
    assert_eq!(denied(pull), "pubsub.subscriptions.consume");
    s.fake.fault(Fault::new(":publish", FaultKind::Forbidden));
    let message = Outgoing {
        data: b"x".to_vec(),
        ..Default::default()
    };
    let publish = s.run(s.cloud.pubsub.publish(PROD, &sub.topic, &message)).unwrap_err();
    assert_eq!(denied(publish), "pubsub.topics.publish");
}

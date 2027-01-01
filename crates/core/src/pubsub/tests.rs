use super::*;
use std::collections::BTreeMap;

fn sub(id: &str, topic: &str) -> Subscription {
    Subscription {
        resource: format!("projects/p/subscriptions/{id}"),
        id: id.into(),
        topic: format!("projects/p/topics/{topic}"),
        ack_deadline: 10,
        retention: 7 * 86_400,
        ..Default::default()
    }
}

fn dead(mut s: Subscription, to: &str) -> Subscription {
    s.dead_letter = Some(DeadLetter {
        topic: format!("projects/p/topics/{to}"),
        attempts: 5,
    });
    s
}

fn letter(attributes: &[(&str, &str)]) -> Message {
    Message {
        id: "1".into(),
        data: b"{}".to_vec(),
        attributes: attributes.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        ordering_key: "order-7".into(),
        ..Default::default()
    }
}

#[test]
fn a_length_of_time_is_said_in_words() {
    assert_eq!(length(0), "0 seconds");
    assert_eq!(length(1), "1 second");
    assert_eq!(length(600), "10 minutes");
    assert_eq!(length(5_400), "1 hour 30 minutes");
    assert_eq!(length(7 * 86_400), "7 days");
    assert_eq!(length(90_061), "1 day 1 hour");
}

#[test]
fn settings_are_said_in_words() {
    let mut s = dead(sub("billing", "orders"), "orders-dead");
    s.filter = "attributes.kind = \"paid\"".into();
    s.retry = Some((10, 600));
    s.ordering = true;
    let said: BTreeMap<_, _> = s.settings().into_iter().collect();
    assert_eq!(said["Delivery"], "Pull");
    assert_eq!(said["Acknowledgement deadline"], "10 seconds");
    assert_eq!(said["Keeps unread messages"], "7 days");
    assert_eq!(said["Ordering"], "By ordering key");
    assert_eq!(said["Exactly once"], "Off");
    assert_eq!(said["Filter"], "attributes.kind = \"paid\"");
    assert_eq!(said["Dead letters"], "To orders-dead after about 5 tries");
    assert_eq!(said["Retry"], "After 10 seconds, up to 10 minutes");
    assert_eq!(said["Expires"], "Never");
}

#[test]
fn a_push_or_export_subscription_says_where_it_delivers_and_cannot_be_peeked() {
    let mut s = sub("hook", "orders");
    for (delivery, said) in [
        (
            Delivery::Push("https://a.example/x".into()),
            "Push to https://a.example/x",
        ),
        (Delivery::BigQuery("p.d.t".into()), "BigQuery table p.d.t"),
        (Delivery::CloudStorage("b".into()), "Cloud Storage bucket b"),
        (Delivery::Bigtable("t".into()), "Bigtable table t"),
    ] {
        s.delivery = delivery;
        assert_eq!(s.settings()[0].1, said);
        assert!(matches!(s.peek_plan(), PeekPlan::Off(_)));
    }
}

#[test]
fn a_deleted_topic_is_said() {
    let mut s = sub("a", "x");
    s.topic = DELETED_TOPIC.into();
    assert!(s.topic_deleted());
    assert_eq!(s.topic_id(), "Topic deleted");
    assert_eq!(sub("a", "x").topic_id(), "x");
}

#[test]
fn a_peek_asks_once_unless_it_can_do_harm() {
    let asks = |s: &Subscription| match s.peek_plan() {
        PeekPlan::Ask { ask, warnings } => (ask, warnings.join(" ")),
        PeekPlan::Off(why) => panic!("{why}"),
    };
    let plain = sub("a", "t");
    assert_eq!(
        asks(&plain),
        (Ask::OncePerSession, "The real reader gets these messages again.".into())
    );
    let (ask, said) = asks(&dead(plain.clone(), "d"));
    assert_eq!(ask, Ask::EveryTime);
    assert!(said.contains("about 5") && said.contains("dead-letter"), "{said}");
    let mut ordered = plain.clone();
    ordered.ordering = true;
    let (ask, said) = asks(&ordered);
    assert_eq!(ask, Ask::EveryTime);
    assert!(said.contains("ordering key"), "{said}");
    let mut once = plain;
    once.exactly_once = true;
    let (ask, said) = asks(&once);
    assert_eq!(ask, Ask::OncePerSession);
    assert!(said.contains("refused"), "{said}");
}

#[test]
fn the_furthest_behind_come_first_and_unknown_numbers_last() {
    let backlog = |w: Option<u64>| Backlog {
        waiting: w.map(|value| Point { value, at: 0 }),
        oldest: None,
    };
    let rows = [
        ("none", None),
        ("few", Some(3)),
        ("many", Some(2_000_000)),
        ("zero", Some(0)),
    ];
    let order = |descending| {
        let mut all = rows.to_vec();
        all.sort_by(|a, b| by_backlog(&backlog(a.1), &backlog(b.1), Number::Waiting, descending).then(a.0.cmp(b.0)));
        all.into_iter().map(|r| r.0).collect::<Vec<_>>()
    };
    assert_eq!(order(true), ["many", "few", "zero", "none"]);
    assert_eq!(order(false), ["zero", "few", "many", "none"]);
}

#[test]
fn a_body_is_json_text_or_not_text() {
    assert_eq!(Body::of(b"{\"a\":1}"), Body::Json("{\n  \"a\": 1\n}".into()));
    assert_eq!(Body::of("héllo".as_bytes()), Body::Text("héllo".into()));
    assert_eq!(Body::of(&[0xff, 0x00, 0x01]), Body::Binary(3));
    // Bytes that happen to be text but are mostly control codes.
    assert_eq!(Body::of(&[0, 1, 2]), Body::Binary(3));
}

#[test]
fn a_long_text_is_cut_between_letters_and_says_how_much_is_left() {
    assert_eq!(cut("abc", 10), ("abc", 0));
    assert_eq!(cut("abé", 3), ("ab", 2));
}

#[test]
fn a_message_never_prints_what_it_holds() {
    let mut m = letter(&[("who", "secret-person")]);
    m.data = b"secret-body".to_vec();
    let shown = format!("{m:?} {:?}", m.outgoing());
    assert!(!shown.contains("secret"), "{shown}");
}

#[test]
fn a_message_over_a_limit_is_refused_with_the_limit() {
    let ok = Outgoing {
        data: b"x".to_vec(),
        ..Default::default()
    };
    assert_eq!(ok.check(), Ok(()));
    let with = |k: &str, v: &str| Outgoing {
        attributes: [(k.to_string(), v.to_string())].into(),
        ..ok.clone()
    };
    let refused = |m: Outgoing, part: &str| {
        let why = m.check().unwrap_err();
        assert!(why.contains(part), "{why}");
    };
    refused(Outgoing::default(), "data or an attribute");
    refused(with("", "v"), "name");
    refused(with("googkey", "v"), "goog");
    refused(with(&"k".repeat(257), "v"), "256");
    refused(with("k", &"v".repeat(1025)), "1,024");
    let many = (0..101).map(|i| (format!("k{i}"), String::new())).collect();
    refused(
        Outgoing {
            attributes: many,
            ..ok.clone()
        },
        "100",
    );
    refused(
        Outgoing {
            data: vec![0; MAX_BYTES + 1],
            ..ok.clone()
        },
        "10 MB",
    );
    refused(
        Outgoing {
            ordering_key: "k".repeat(1025),
            ..ok.clone()
        },
        "1,024",
    );
}

#[test]
fn a_replayed_message_loses_only_what_google_added() {
    let m = letter(&[
        ("CloudPubSubDeadLetterSourceDeliveryCount", "5"),
        ("CloudPubSubDeadLetterSourceSubscription", "billing"),
        ("googclient_schemaname", "x"),
        ("kind", "paid"),
    ]);
    let out = m.outgoing();
    assert_eq!(out.attributes.keys().collect::<Vec<_>>(), ["kind"]);
    assert_eq!(out.ordering_key, "order-7");
    assert_eq!(out.data, b"{}");
}

#[test]
fn the_original_topic_is_that_of_the_source_subscription() {
    let subs = [
        dead(sub("billing", "orders"), "failed"),
        dead(sub("mail", "signups"), "failed"),
        sub("triage", "failed"),
    ];
    let from = |name: &str| {
        letter(&[
            ("CloudPubSubDeadLetterSourceSubscription", name),
            ("CloudPubSubDeadLetterSourceSubscriptionProject", "p"),
        ])
    };
    let dead_topic = "projects/p/topics/failed";
    assert_eq!(
        original_topic(&from("mail"), dead_topic, &subs).unwrap(),
        "projects/p/topics/signups"
    );
    // Nothing tells them apart, and two topics send their dead letters here.
    assert!(original_topic(&from("gone"), dead_topic, &subs).is_err());
    assert_eq!(
        original_topic(&from("gone"), dead_topic, &subs[..1]).unwrap(),
        "projects/p/topics/orders"
    );
    let mut deleted = subs[0].clone();
    deleted.topic = DELETED_TOPIC.into();
    assert!(original_topic(&from("billing"), dead_topic, &[deleted]).is_err());
}

#[test]
fn only_a_subscription_of_a_dead_letter_topic_offers_replay() {
    let subs = [dead(sub("billing", "orders"), "failed"), sub("triage", "failed")];
    assert!(receives_dead_letters(&subs[1], &subs));
    assert!(!receives_dead_letters(&subs[0], &subs));
    assert_eq!(
        subscribers("projects/p/topics/orders", &subs),
        ["projects/p/subscriptions/billing"]
    );
}

#[test]
fn a_replay_says_how_far_it_came() {
    let whole = Replayed {
        sent: 3,
        ..Default::default()
    };
    assert_eq!(whole.words(), "3 messages sent again.");
    let half = Replayed {
        sent: 1,
        remaining: 2,
        not_found: 1,
        ..Default::default()
    };
    assert_eq!(
        half.words(),
        "1 message sent again. 2 remain. 1 could not be received again."
    );
}

#[test]
fn a_forged_source_attribute_cannot_choose_the_topic() {
    let dead_topic = "projects/p/topics/failed";
    let subs = [
        dead(sub("billing", "orders"), "failed"),
        sub("payout", "payments"),
        dead(sub("mail", "signups"), "elsewhere"),
    ];
    // Anyone who can publish can write these attributes.
    for forged in ["payout", "mail"] {
        let m = letter(&[
            ("CloudPubSubDeadLetterSourceSubscription", forged),
            ("CloudPubSubDeadLetterSourceSubscriptionProject", "p"),
        ]);
        let said = original_topic(&m, dead_topic, &subs);
        assert!(said.is_err(), "{forged}: {said:?}");
    }
}

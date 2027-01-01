//! Pub/Sub: what topics, subscriptions and messages are, the words for their settings, what a
//! look at messages costs, and how failed messages go back to where they came from.

mod message;
mod replay;
#[cfg(test)]
mod tests;

pub use message::{Body, MAX_BYTES, Message, Outgoing, cut};
pub use replay::{Pick, REPLAY_LIMIT, Replayed, original_topic, receives_dead_letters, subscribers};

use crate::format::{plural, short_name};
use std::cmp::Ordering;

/// What Google puts in place of the topic of a subscription whose topic was deleted.
pub const DELETED_TOPIC: &str = "_deleted-topic_";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Topic {
    pub resource: String,
    pub id: String,
    /// Seconds that published messages are kept on the topic itself.
    pub retention: Option<u64>,
    pub schema: Option<String>,
    pub labels: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Delivery {
    #[default]
    Pull,
    Push(String),
    BigQuery(String),
    CloudStorage(String),
    Bigtable(String),
}

impl Delivery {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Pull => "Pull",
            Self::Push(_) => "Push",
            Self::BigQuery(_) => "BigQuery",
            Self::CloudStorage(_) => "Cloud Storage",
            Self::Bigtable(_) => "Bigtable",
        }
    }

    fn words(&self) -> String {
        match self {
            Self::Pull => "Pull".into(),
            Self::Push(to) => format!("Push to {to}"),
            Self::BigQuery(table) => format!("BigQuery table {table}"),
            Self::CloudStorage(bucket) => format!("Cloud Storage bucket {bucket}"),
            Self::Bigtable(table) => format!("Bigtable table {table}"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeadLetter {
    /// The full name of the topic that failed messages move to.
    pub topic: String,
    pub attempts: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Subscription {
    pub resource: String,
    pub id: String,
    /// The full name of the topic, or [`DELETED_TOPIC`].
    pub topic: String,
    pub delivery: Delivery,
    pub ack_deadline: u64,
    /// Seconds that an unacknowledged message is kept.
    pub retention: u64,
    pub keeps_acknowledged: bool,
    pub ordering: bool,
    pub exactly_once: bool,
    pub filter: String,
    pub dead_letter: Option<DeadLetter>,
    /// The shortest and longest wait before a message is delivered again. None is at once.
    pub retry: Option<(u64, u64)>,
    /// Seconds without use after which Google deletes it. None is never.
    pub expires_after: Option<u64>,
    pub detached: bool,
    /// Google reports that delivery is failing because of a resource.
    pub broken: bool,
    pub labels: Vec<(String, String)>,
}

/// Seconds in words, at most the two largest units.
pub fn length(seconds: u64) -> String {
    const UNITS: [(u64, &str, &str); 4] = [
        (86_400, "day", "days"),
        (3_600, "hour", "hours"),
        (60, "minute", "minutes"),
        (1, "second", "seconds"),
    ];
    let Some(first) = UNITS.iter().position(|u| seconds >= u.0) else {
        return "0 seconds".into();
    };
    let mut left = seconds;
    let mut said = vec![];
    for (size, one, many) in UNITS.iter().skip(first).take(2) {
        let n = left / size;
        left %= size;
        if n > 0 {
            said.push(plural(n, one, many));
        }
    }
    said.join(" ")
}

/// Whether a look at messages may go ahead, and what has to be said first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeekPlan {
    /// Not possible, with the reason.
    Off(String),
    Ask {
        ask: Ask,
        warnings: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    OncePerSession,
    EveryTime,
}

impl Subscription {
    pub fn topic_deleted(&self) -> bool {
        self.topic == DELETED_TOPIC
    }

    /// The short name of the topic, or that it is gone.
    pub fn topic_id(&self) -> &str {
        if self.topic_deleted() {
            "Topic deleted"
        } else {
            short_name(&self.topic)
        }
    }

    /// Every setting as a name and words.
    pub fn settings(&self) -> Vec<(&'static str, String)> {
        let on = |on: bool, yes: &str| if on { yes.to_string() } else { "Off".into() };
        let dead = self.dead_letter.as_ref().map_or_else(
            || "Off".into(),
            |d| format!("To {} after about {} tries", short_name(&d.topic), d.attempts),
        );
        let retry = self.retry.map_or_else(
            || "At once".into(),
            |(low, high)| format!("After {}, up to {}", length(low), length(high)),
        );
        let filter = if self.filter.is_empty() { "None" } else { &self.filter };
        vec![
            ("Delivery", self.delivery.words()),
            ("Acknowledgement deadline", length(self.ack_deadline)),
            ("Keeps unread messages", length(self.retention)),
            ("Keeps read messages", on(self.keeps_acknowledged, "On")),
            ("Ordering", on(self.ordering, "By ordering key")),
            ("Exactly once", on(self.exactly_once, "On")),
            ("Filter", filter.to_string()),
            ("Dead letters", dead),
            ("Retry", retry),
            (
                "Expires",
                self.expires_after
                    .map_or_else(|| "Never".into(), |s| format!("After {} unused", length(s))),
            ),
        ]
    }

    pub fn peek_plan(&self) -> PeekPlan {
        if self.delivery != Delivery::Pull {
            return PeekPlan::Off(format!(
                "{} delivery: Pub/Sub sends the messages on, so they can't be received here.",
                self.delivery.word()
            ));
        }
        if self.detached {
            return PeekPlan::Off("This subscription is detached from its topic.".into());
        }
        let mut warnings = vec![];
        let mut ask = Ask::OncePerSession;
        if let Some(dead) = &self.dead_letter {
            ask = Ask::EveryTime;
            warnings.push(format!(
                "Each look counts as a delivery. After about {} deliveries, a message moves to the dead-letter topic {}.",
                dead.attempts,
                short_name(&dead.topic)
            ));
        }
        if self.ordering {
            ask = Ask::EveryTime;
            warnings.push("Later messages with the same ordering key are delivered again.".into());
        }
        if self.exactly_once {
            warnings.push("A late hand-back can be refused. The message then stays hidden until its deadline.".into());
        }
        if self.dead_letter.is_none() && !self.ordering {
            warnings.insert(0, "The real reader gets these messages again.".into());
        }
        PeekPlan::Ask { ask, warnings }
    }
}

/// One measured number and when it was measured, in seconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub value: u64,
    pub at: i64,
}

/// How far behind a subscription is. A number nobody measured is unknown, not 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Backlog {
    pub waiting: Option<Point>,
    /// The age of the oldest waiting message in seconds.
    pub oldest: Option<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Number {
    Waiting,
    Oldest,
}

impl Backlog {
    pub fn number(&self, which: Number) -> Option<Point> {
        match which {
            Number::Waiting => self.waiting,
            Number::Oldest => self.oldest,
        }
    }
}

/// The order of two rows by one number. Unknown stands last in both directions.
pub fn by_backlog(a: &Backlog, b: &Backlog, which: Number, descending: bool) -> Ordering {
    match (a.number(which), b.number(which)) {
        (Some(a), Some(b)) if descending => b.value.cmp(&a.value),
        (Some(a), Some(b)) => a.value.cmp(&b.value),
        (a, b) => b.is_some().cmp(&a.is_some()),
    }
}

const OWNERS: [&str; 3] = [
    // Who can change the access above can give themselves anything.
    "resourcemanager.projects.setIamPolicy",
    "resourcemanager.folders.setIamPolicy",
    "resourcemanager.organizations.setIamPolicy",
];

fn let_do(permissions: &[String], each: &[(&'static str, &[&str])]) -> Vec<&'static str> {
    let holds = |permission: &&str| permissions.iter().any(|p| p == permission);
    let owner = OWNERS.iter().any(holds);
    let found = each
        .iter()
        .filter(|(word, any)| any.iter().any(holds) || (*word == "Change" && owner));
    found.map(|(word, _)| *word).collect()
}

/// What a role lets somebody do with a topic. Reading about it is not counted.
pub fn may_topic(permissions: &[String]) -> Vec<&'static str> {
    let change: &[&str] = &[
        "pubsub.topics.setIamPolicy",
        "pubsub.topics.update",
        "pubsub.topics.delete",
    ];
    let each: [(&str, &[&str]); 3] = [
        ("Publish", &["pubsub.topics.publish"]),
        ("Subscribe", &["pubsub.topics.attachSubscription"]),
        ("Change", change),
    ];
    let_do(permissions, &each)
}

/// What a role lets somebody do with a subscription. Reading about it is not counted.
pub fn may_subscription(permissions: &[String]) -> Vec<&'static str> {
    let change: &[&str] = &[
        "pubsub.subscriptions.setIamPolicy",
        "pubsub.subscriptions.update",
        "pubsub.subscriptions.delete",
    ];
    let each: [(&str, &[&str]); 2] = [("Read messages", &["pubsub.subscriptions.consume"]), ("Change", change)];
    let_do(permissions, &each)
}

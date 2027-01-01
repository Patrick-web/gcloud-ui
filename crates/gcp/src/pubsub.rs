//! Pub/Sub over REST, and the backlog that Monitoring keeps of it.
//!
//! Messages are looked at by receiving them and handing them straight back. Only [`PubSubApi::replay`]
//! ever acknowledges, and only after Google accepted the copy. Work that holds messages runs on its
//! own, so that they are handed back even when nobody waits for the answer any more.

use crate::locations::last;
use crate::run::{Series, time_series};
use crate::transport::{Request, Transport};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cloud_core::console::encode_keeping;
use cloud_core::iam::Policy;
use cloud_core::pubsub::*;
use cloud_core::{CloudError, ErrorKind};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

const HOST: &str = "pubsub.googleapis.com";
/// How long replay keeps the picked messages to itself: the longest there is.
const HOLD_SECS: u64 = 600;
/// How often replay asks for more before it gives the rest up as not there.
const PULLS: usize = 20;

/// What a look at messages brought back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Peek {
    pub messages: Vec<Message>,
    /// The messages that could not be handed back, by id.
    pub held: Vec<String>,
    /// For how many seconds at most those stay hidden from the reader.
    pub hold_secs: u64,
    /// Why handing back failed.
    pub hand_back: Option<CloudError>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Replay {
    pub counts: Replayed,
    /// Why it stopped before the end.
    pub stopped: Option<CloudError>,
}

#[async_trait]
pub trait PubSubApi: Send + Sync {
    /// The topics of a project, by name.
    async fn topics(&self, project: &str) -> Result<Vec<Topic>, CloudError>;
    /// The subscriptions of a project, by name.
    async fn subscriptions(&self, project: &str) -> Result<Vec<Subscription>, CloudError>;
    /// The subscriptions of a topic in every project, by full name.
    async fn topic_subscriptions(&self, project: &str, topic: &str) -> Result<Vec<String>, CloudError>;
    /// Who has which role on a topic or a subscription, by its full name.
    async fn policy(&self, project: &str, resource: &str) -> Result<Policy, CloudError>;
    /// The newest backlog of every subscription that was measured, by short name.
    async fn backlogs(&self, project: &str) -> Result<HashMap<String, Backlog>, CloudError>;
    /// One number of one subscription over the last so many minutes, the oldest first.
    async fn history(
        &self,
        project: &str,
        subscription: &str,
        which: Number,
        minutes: u32,
    ) -> Result<Vec<(i64, f64)>, CloudError>;
    /// Publishes one message and answers with its id. Sent once: a lost answer is not tried again.
    async fn publish(&self, project: &str, topic: &str, message: &Outgoing) -> Result<String, CloudError>;
    /// Receives up to so many messages and hands them straight back.
    async fn peek(&self, project: &str, sub: &Subscription, most: u32) -> Result<Peek, CloudError>;
    /// Publishes picked dead letters to where they came from, and removes each one from here after
    /// Google accepted it. Stops at the first failure.
    async fn replay(&self, project: &str, sub: &Subscription, picks: &[Pick]) -> Result<Replay, CloudError>;
}

#[derive(Clone)]
pub struct RestPubSub(Arc<Transport>);

/// The path of a request about a topic or a subscription. Their names may hold `%` and `+`,
/// which a server would decode into the name of another one.
fn named(resource: &str, what: &str) -> String {
    format!("/v1/{}{what}", encode_keeping(resource, "/"))
}

impl RestPubSub {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self(transport)
    }

    async fn all<T: serde::de::DeserializeOwned>(
        &self,
        project: &str,
        path: String,
        key: &str,
    ) -> Result<Vec<T>, CloudError> {
        let request = Request::get(HOST, path).project(project).query("pageSize", "1000");
        self.0.list::<T>(request, key).await
    }

    async fn pull(&self, project: &str, sub: &str, most: u32) -> Result<Vec<Received>, CloudError> {
        let path = named(sub, ":pull");
        let request = Request::post(HOST, path, json!({"maxMessages": most}))
            .project(project)
            .timeout(Duration::from_secs(30));
        Ok(self.0.json::<Pulled>(&request).await?.received_messages)
    }

    /// Says how long the messages stay hidden. 0 hands them back.
    async fn hide(&self, project: &str, sub: &str, ids: &[&str], seconds: u64) -> Result<(), CloudError> {
        if ids.is_empty() {
            return Ok(());
        }
        let path = named(sub, ":modifyAckDeadline");
        let body = json!({"ackIds": ids, "ackDeadlineSeconds": seconds});
        let request = Request::post(HOST, path, body).project(project).repeatable();
        self.0.json::<Value>(&request).await.map(drop)
    }

    async fn look(&self, project: &str, sub: &Subscription, most: u32) -> Result<Peek, CloudError> {
        let received = self.pull(project, &sub.resource, most).await?;
        let ids: Vec<&str> = received.iter().map(|r| r.ack_id.as_str()).collect();
        let mut held = vec![];
        let mut hand_back = None;
        if let Err(error) = self.hide(project, &sub.resource, &ids, 0).await {
            // With exactly-once one late message refuses them all, so each is tried alone.
            if matches!(error.kind, ErrorKind::Invalid | ErrorKind::Aborted) && ids.len() > 1 {
                for (id, r) in ids.iter().zip(&received) {
                    if let Err(error) = self.hide(project, &sub.resource, &[id], 0).await {
                        held.push(r.message.message_id.clone());
                        hand_back = Some(error);
                    }
                }
            } else {
                held = received.iter().map(|r| r.message.message_id.clone()).collect();
                hand_back = Some(error);
            }
        }
        Ok(Peek {
            messages: received.into_iter().map(Received::message).collect(),
            held,
            hold_secs: sub.ack_deadline,
            hand_back,
        })
    }

    async fn send_again(&self, project: &str, sub: &str, picks: &[Pick]) -> Result<Replay, CloudError> {
        let wanted: HashSet<&str> = picks.iter().map(|p| p.id.as_str()).collect();
        let mut found: HashMap<String, Received> = HashMap::new();
        let mut others: HashMap<String, Received> = HashMap::new();
        let mut failed = None;
        for _ in 0..PULLS {
            if found.len() == wanted.len() {
                break;
            }
            match self.pull(project, sub, 1000).await {
                Ok(received) if received.is_empty() => break,
                Ok(received) => {
                    for r in received {
                        let id = r.message.message_id.clone();
                        let into = if wanted.contains(id.as_str()) {
                            &mut found
                        } else {
                            &mut others
                        };
                        into.insert(id, r);
                    }
                }
                Err(error) => {
                    failed = Some(error);
                    break;
                }
            }
        }
        let mut done = Replay::default();
        done.counts.not_found = wanted.len() - found.len();
        if failed.is_none() {
            let ids: Vec<&str> = found.values().map(|r| r.ack_id.as_str()).collect();
            // Publishing many takes longer than a short deadline. A refusal shows at the acknowledge.
            let _ = self.hide(project, sub, &ids, HOLD_SECS).await;
            for pick in picks {
                let Some(r) = found.get(&pick.id) else { continue };
                let message = r.clone().message().outgoing();
                if let Err(error) = self.publish(project, &pick.topic, &message).await {
                    done.stopped = Some(error);
                    break;
                }
                done.counts.sent += 1;
                let path = named(sub, ":acknowledge");
                let request = Request::post(HOST, path, json!({"ackIds": [r.ack_id]}))
                    .project(project)
                    .repeatable();
                let acknowledged = self.0.json::<Value>(&request).await;
                let r = found.remove(&pick.id);
                if let Err(error) = acknowledged {
                    done.counts.kept += 1;
                    done.stopped = Some(error);
                    others.extend(r.map(|r| (pick.id.clone(), r)));
                    break;
                }
            }
        }
        // What was kept although sent counts as sent, not as remaining.
        done.counts.remaining = found.len();
        let rest: Vec<&str> = found
            .values()
            .chain(others.values())
            .map(|r| r.ack_id.as_str())
            .collect();
        // They come back by themselves at their deadline if this fails.
        let _ = self.hide(project, sub, &rest, 0).await;
        match failed {
            Some(error) => Err(error),
            None => Ok(done),
        }
    }
}

/// Runs to its end even when the one who asked stops waiting.
async fn to_the_end<T: Send + 'static>(
    work: impl Future<Output = Result<T, CloudError>> + Send + 'static,
) -> Result<T, CloudError> {
    let ran = tokio::spawn(work).await;
    ran.map_err(|_| CloudError::unexpected("The work with the messages was interrupted."))?
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Pulled {
    received_messages: Vec<Received>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct Received {
    ack_id: String,
    message: RawMessage,
    delivery_attempt: Option<u32>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct RawMessage {
    data: String,
    attributes: BTreeMap<String, String>,
    message_id: String,
    publish_time: String,
    ordering_key: String,
}

impl Received {
    fn message(self) -> Message {
        Message {
            id: self.message.message_id,
            data: STANDARD.decode(self.message.data).unwrap_or_default(),
            attributes: self.message.attributes,
            published: self.message.publish_time,
            ordering_key: self.message.ordering_key,
            deliveries: self.delivery_attempt,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawSchema {
    schema: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawTopic {
    name: String,
    message_retention_duration: Option<String>,
    schema_settings: Option<RawSchema>,
    labels: BTreeMap<String, String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawTarget {
    push_endpoint: String,
    table: String,
    bucket: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawDead {
    dead_letter_topic: String,
    max_delivery_attempts: Option<u32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawRetry {
    minimum_backoff: Option<String>,
    maximum_backoff: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawExpiry {
    ttl: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawSubscription {
    name: String,
    topic: String,
    push_config: RawTarget,
    bigquery_config: Option<RawTarget>,
    cloud_storage_config: Option<RawTarget>,
    bigtable_config: Option<RawTarget>,
    ack_deadline_seconds: u64,
    message_retention_duration: Option<String>,
    retain_acked_messages: bool,
    enable_message_ordering: bool,
    enable_exactly_once_delivery: bool,
    filter: String,
    dead_letter_policy: Option<RawDead>,
    retry_policy: Option<RawRetry>,
    expiration_policy: Option<RawExpiry>,
    detached: bool,
    state: String,
    labels: BTreeMap<String, String>,
}

/// Durations come as seconds, such as "3600s".
fn seconds(duration: &str) -> u64 {
    let number = duration.strip_suffix('s').and_then(|s| s.parse::<f64>().ok());
    number.unwrap_or_default() as u64
}

fn topic(raw: RawTopic) -> Topic {
    Topic {
        id: last(&raw.name).to_string(),
        resource: raw.name,
        retention: raw.message_retention_duration.as_deref().map(seconds),
        schema: raw.schema_settings.map(|s| last(&s.schema).to_string()),
        labels: raw.labels.into_iter().collect(),
    }
}

fn subscription(raw: RawSubscription) -> Subscription {
    let delivery = if let Some(to) = raw.bigquery_config.filter(|c| !c.table.is_empty()) {
        Delivery::BigQuery(to.table)
    } else if let Some(to) = raw.cloud_storage_config.filter(|c| !c.bucket.is_empty()) {
        Delivery::CloudStorage(to.bucket)
    } else if let Some(to) = raw.bigtable_config.filter(|c| !c.table.is_empty()) {
        Delivery::Bigtable(to.table)
    } else if !raw.push_config.push_endpoint.is_empty() {
        Delivery::Push(raw.push_config.push_endpoint)
    } else {
        Delivery::Pull
    };
    let or = |duration: Option<String>, usual: u64| duration.as_deref().map_or(usual, seconds);
    Subscription {
        id: last(&raw.name).to_string(),
        resource: raw.name,
        topic: raw.topic,
        delivery,
        ack_deadline: match raw.ack_deadline_seconds {
            0 => 10,
            n => n,
        },
        retention: or(raw.message_retention_duration, 7 * 86_400),
        keeps_acknowledged: raw.retain_acked_messages,
        ordering: raw.enable_message_ordering,
        exactly_once: raw.enable_exactly_once_delivery,
        filter: raw.filter,
        dead_letter: raw.dead_letter_policy.map(|d| DeadLetter {
            topic: d.dead_letter_topic,
            attempts: d.max_delivery_attempts.unwrap_or(5),
        }),
        retry: raw
            .retry_policy
            .map(|r| (or(r.minimum_backoff, 10), or(r.maximum_backoff, 600))),
        // A policy without a time means never. No policy is Google's usual 31 days.
        expires_after: match raw.expiration_policy {
            Some(policy) => policy.ttl.as_deref().map(seconds),
            None => Some(31 * 86_400),
        },
        detached: raw.detached,
        broken: raw.state == "RESOURCE_ERROR",
        labels: raw.labels.into_iter().collect(),
    }
}

fn metric(which: Number) -> (&'static str, &'static str) {
    match which {
        Number::Waiting => (
            "pubsub.googleapis.com/subscription/num_unacked_messages_by_region",
            "REDUCE_SUM",
        ),
        Number::Oldest => (
            "pubsub.googleapis.com/subscription/oldest_unacked_message_age_by_region",
            "REDUCE_MAX",
        ),
    }
}

#[async_trait]
impl PubSubApi for RestPubSub {
    async fn topics(&self, project: &str) -> Result<Vec<Topic>, CloudError> {
        let path = format!("/v1/projects/{project}/topics");
        let mut all: Vec<_> = self
            .all(project, path, "topics")
            .await?
            .into_iter()
            .map(topic)
            .collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(all)
    }

    async fn subscriptions(&self, project: &str) -> Result<Vec<Subscription>, CloudError> {
        let path = format!("/v1/projects/{project}/subscriptions");
        let list = self.all(project, path, "subscriptions").await?;
        let mut all: Vec<_> = list.into_iter().map(subscription).collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(all)
    }

    async fn topic_subscriptions(&self, project: &str, topic: &str) -> Result<Vec<String>, CloudError> {
        self.all(project, named(topic, "/subscriptions"), "subscriptions").await
    }

    async fn policy(&self, project: &str, resource: &str) -> Result<Policy, CloudError> {
        let request = Request::get(HOST, named(resource, ":getIamPolicy"))
            .query("options.requestedPolicyVersion", "3")
            .project(project);
        self.0.json(&request).await
    }

    async fn backlogs(&self, project: &str) -> Result<HashMap<String, Backlog>, CloudError> {
        let mut all: HashMap<String, Backlog> = HashMap::new();
        for which in [Number::Waiting, Number::Oldest] {
            let (name, reduce) = metric(which);
            let filter = format!("metric.type=\"{name}\"");
            let by = Some("resource.labels.subscription_id");
            let found = time_series(&self.0, project, filter, ("ALIGN_NEXT_OLDER", reduce), by, 10).await?;
            for series in found {
                let Some(id) = series.label("subscription_id").map(str::to_string) else {
                    continue;
                };
                let newest = series.points().into_iter().max_by_key(|p| p.0);
                let point = newest.map(|(at, value)| Point {
                    value: value.max(0.0) as u64,
                    at,
                });
                let backlog = all.entry(id).or_default();
                match which {
                    Number::Waiting => backlog.waiting = point,
                    Number::Oldest => backlog.oldest = point,
                }
            }
        }
        Ok(all)
    }

    async fn history(
        &self,
        project: &str,
        subscription: &str,
        which: Number,
        minutes: u32,
    ) -> Result<Vec<(i64, f64)>, CloudError> {
        let (name, reduce) = metric(which);
        let filter = format!("metric.type=\"{name}\" AND resource.labels.subscription_id=\"{subscription}\"");
        let found = time_series(&self.0, project, filter, ("ALIGN_MAX", reduce), None, minutes).await?;
        let mut points: Vec<_> = found.into_iter().flat_map(Series::points).collect();
        points.sort_by_key(|p| p.0);
        Ok(points)
    }

    async fn publish(&self, project: &str, topic: &str, message: &Outgoing) -> Result<String, CloudError> {
        message.check().map_err(CloudError::invalid)?;
        let mut sent = json!({
            "data": STANDARD.encode(&message.data),
            "attributes": message.attributes,
        });
        if !message.ordering_key.is_empty() {
            sent["orderingKey"] = json!(message.ordering_key);
        }
        let request = Request::post(HOST, named(topic, ":publish"), json!({"messages": [sent]})).project(project);
        let answer: Value = self.0.json(&request).await?;
        let id = answer["messageIds"][0].as_str();
        id.map(str::to_string)
            .ok_or_else(|| CloudError::unexpected("Google answered without a message id."))
    }

    async fn peek(&self, project: &str, sub: &Subscription, most: u32) -> Result<Peek, CloudError> {
        if let PeekPlan::Off(why) = sub.peek_plan() {
            return Err(CloudError::invalid(why));
        }
        let (client, project, sub) = (self.clone(), project.to_string(), sub.clone());
        to_the_end(async move { client.look(&project, &sub, most).await }).await
    }

    async fn replay(&self, project: &str, sub: &Subscription, picks: &[Pick]) -> Result<Replay, CloudError> {
        if picks.len() > REPLAY_LIMIT {
            return Err(CloudError::invalid("At most 100 messages can be sent again at once."));
        }
        let (client, project) = (self.clone(), project.to_string());
        let (sub, picks) = (sub.resource.clone(), picks.to_vec());
        to_the_end(async move { client.send_again(&project, &sub, &picks).await }).await
    }
}

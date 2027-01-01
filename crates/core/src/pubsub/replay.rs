use super::{Message, Outgoing, Subscription};
use crate::format::{plural, short_name};

/// The most messages that one replay sends.
pub const REPLAY_LIMIT: usize = 100;

/// What Google adds to a message that it moves to a dead-letter topic.
const DEAD: &str = "CloudPubSubDeadLetter";

impl Message {
    /// The message as it is published again: without what Google added.
    pub fn outgoing(&self) -> Outgoing {
        let mut attributes = self.attributes.clone();
        // Google also refuses to take back names that start with "goog".
        attributes.retain(|key, _| !key.starts_with(DEAD) && !key.starts_with("goog"));
        Outgoing {
            data: self.data.clone(),
            attributes,
            ordering_key: self.ordering_key.clone(),
        }
    }
}

/// One picked dead letter, and the topic it goes back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub id: String,
    pub topic: String,
}

/// The topic that a dead letter was first published to. Google names only the subscription that
/// gave up on it.
pub fn original_topic(message: &Message, dead_topic: &str, subs: &[Subscription]) -> Result<String, String> {
    let attribute = |name: &str| message.attributes.get(&format!("{DEAD}{name}"));
    if let (Some(name), Some(project)) = (attribute("SourceSubscription"), attribute("SourceSubscriptionProject")) {
        let resource = format!("projects/{project}/subscriptions/{}", short_name(name));
        if let Some(source) = subs.iter().find(|s| s.resource == resource) {
            // Anyone who can publish can write the attribute, so the rule has to agree.
            if source.dead_letter.as_ref().is_none_or(|d| d.topic != dead_topic) {
                return Err("It names a subscription that does not send its failed messages here.".into());
            }
            if source.topic_deleted() {
                return Err("The topic it came from was deleted.".into());
            }
            return Ok(source.topic.clone());
        }
    }
    let mut topics: Vec<&str> = subs
        .iter()
        .filter(|s| s.dead_letter.as_ref().is_some_and(|d| d.topic == dead_topic))
        .filter(|s| !s.topic_deleted())
        .map(|s| s.topic.as_str())
        .collect();
    topics.sort_unstable();
    topics.dedup();
    match topics[..] {
        [one] => Ok(one.to_string()),
        [] => Err("Nothing says which topic it came from.".into()),
        _ => Err("It could have come from more than one topic.".into()),
    }
}

/// Whether the topic of this subscription is where some other subscription puts failed messages.
pub fn receives_dead_letters(sub: &Subscription, all: &[Subscription]) -> bool {
    all.iter()
        .any(|s| s.dead_letter.as_ref().is_some_and(|d| d.topic == sub.topic))
}

/// The subscriptions of a topic, by full name.
pub fn subscribers<'a>(topic: &str, subs: &'a [Subscription]) -> Vec<&'a str> {
    let of = subs.iter().filter(|s| s.topic == topic);
    of.map(|s| s.resource.as_str()).collect()
}

/// How far a replay came.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Replayed {
    pub sent: usize,
    /// Picked, found and not sent.
    pub remaining: usize,
    /// Picked, but not received again.
    pub not_found: usize,
    /// Sent but not removed here, so it can be sent twice.
    pub kept: usize,
}

impl Replayed {
    pub fn words(&self) -> String {
        let mut said = format!("{} sent again.", plural(self.sent as u64, "message", "messages"));
        if self.remaining > 0 {
            said += &format!(" {} remain.", self.remaining);
        }
        if self.not_found > 0 {
            said += &format!(" {} could not be received again.", self.not_found);
        }
        if self.kept > 0 {
            said += &format!(" {} sent but still here: sending again would send it twice.", self.kept);
        }
        said
    }
}

#[cfg(test)]
mod again {
    use super::*;

    #[test]
    fn a_message_sent_again_keeps_its_ordering_key() {
        let message = Message {
            ordering_key: "parcel-900".into(),
            ..Message::default()
        };
        assert_eq!(message.outgoing().ordering_key, "parcel-900");
    }
}

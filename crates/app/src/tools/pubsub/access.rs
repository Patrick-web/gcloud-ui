//! Who can do what with one topic or subscription.

use super::publish::Publisher;
use crate::ui::who_can::{Subject, WhoCan};
use cloud_core::CloudError;
use cloud_core::iam::Policy;
use cloud_core::pubsub::{may_subscription, may_topic};
use cloud_gcp::Cloud;
use futures::future::BoxFuture;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Empty, Entity};

pub type TopicWhoCan = WhoCan<Resource<true>>;
pub type SubscriptionWhoCan = WhoCan<Resource<false>>;

/// A topic when `TOPIC`, else a subscription.
pub struct Resource<const TOPIC: bool> {
    pub project: String,
    pub name: String,
    /// The publish button of a topic.
    pub publish: Option<Entity<Publisher>>,
}

impl<const TOPIC: bool> Subject for Resource<TOPIC> {
    const KEYS: &'static str = "PubSub";
    const LIST: &'static str = "Access";
    const THIS: &'static str = if TOPIC { "This topic" } else { "This subscription" };
    const ROLE_PREFIX: &'static str = "Pub/Sub ";
    const ID: &'static str = "pubsub-access";
    const SEARCH: &'static str = "search-access";
    const LEFT_OUT: &'static str = "Group members and deny rules are not shown";
    const NOBODY: &'static str = if TOPIC {
        "No role that was read lets anybody publish to, subscribe to or change this topic."
    } else {
        "No role that was read lets anybody read or change this subscription."
    };

    fn project(&self) -> &str {
        &self.project
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn policy(&self, cloud: Cloud) -> BoxFuture<'static, Result<Policy, CloudError>> {
        let kind = if TOPIC { "topics" } else { "subscriptions" };
        let project = self.project.clone();
        let resource = format!("projects/{project}/{kind}/{}", self.name);
        Box::pin(async move { cloud.pubsub.policy(&project, &resource).await })
    }

    fn may(permissions: &[String]) -> Vec<&'static str> {
        if TOPIC {
            may_topic(permissions)
        } else {
            may_subscription(permissions)
        }
    }

    fn main(&self) -> AnyElement {
        match &self.publish {
            Some(publish) => publish.clone().into_any_element(),
            None => Empty.into_any_element(),
        }
    }
}

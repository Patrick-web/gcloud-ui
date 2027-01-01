//! The topics, the subscriptions and their numbers of one project, which every page of the tool
//! starts from.

use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::pubsub::{Backlog, Subscription, Topic};
use gpui_kit::Context;
use std::collections::HashMap;

pub struct Catalog {
    project: String,
    pub topics: Load<Vec<Topic>>,
    pub subscriptions: Load<Vec<Subscription>>,
    /// By the short name of the subscription. One that is missing is unknown, never empty.
    pub backlogs: Load<HashMap<String, Backlog>>,
    /// Of a topic that nothing here listens to, by its full name: what listens from elsewhere.
    pub elsewhere: Load<HashMap<String, Vec<String>>>,
}

impl Catalog {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            topics: Load::default(),
            subscriptions: Load::default(),
            backlogs: Load::default(),
            elsewhere: Load::default(),
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        self.load_topics(cx);
        self.load_subscriptions(cx);
        self.load_backlogs(cx);
    }

    pub fn load_topics(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move { cloud.pubsub.topics(&project).await };
        let place = load::place(|c: &mut Self| &mut c.topics);
        load::start_with(self, cx, place, work, |_, found, cx| {
            Self::ask_later(cx);
            found
        });
    }

    pub fn load_subscriptions(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move { cloud.pubsub.subscriptions(&project).await };
        let place = load::place(|c: &mut Self| &mut c.subscriptions);
        load::start_with(self, cx, place, work, |_, found, cx| {
            Self::ask_later(cx);
            found
        });
    }

    pub fn load_backlogs(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move { cloud.pubsub.backlogs(&project).await };
        load::start(self, cx, load::place(|c: &mut Self| &mut c.backlogs), work);
    }

    /// Once what is being kept right now is in its place.
    fn ask_later(cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            this.update(cx, |c, cx| c.ask_elsewhere(cx)).ok();
        });
    }

    fn ask_elsewhere(&mut self, cx: &mut Context<Self>) {
        let (Some(topics), Some(subscriptions)) = (self.topics.get(), self.subscriptions.get()) else {
            return;
        };
        let alone: Vec<String> = topics
            .iter()
            .filter(|t| !subscriptions.iter().any(|s| s.topic == t.resource))
            .map(|t| t.resource.clone())
            .collect();
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move {
            let asked = alone.iter().map(|t| cloud.pubsub.topic_subscriptions(&project, t));
            let found = futures::future::join_all(asked).await;
            // A topic that was not answered stays unknown.
            let pairs = alone.into_iter().zip(found);
            Ok(pairs.filter_map(|(t, found)| Some((t, found.ok()?))).collect())
        };
        load::start(self, cx, load::place(|c: &mut Self| &mut c.elsewhere), work);
    }

    pub fn subscription(&self, id: &str) -> Option<&Subscription> {
        self.subscriptions.get()?.iter().find(|s| s.id == id)
    }

    pub fn topic(&self, id: &str) -> Option<&Topic> {
        self.topics.get()?.iter().find(|t| t.id == id)
    }

    pub fn busy(&self) -> bool {
        self.topics.value.is_busy() || self.subscriptions.value.is_busy() || self.backlogs.value.is_busy()
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.topics.cancel();
        self.subscriptions.cancel();
        self.backlogs.cancel();
        self.elsewhere.cancel();
        cx.notify();
    }
}

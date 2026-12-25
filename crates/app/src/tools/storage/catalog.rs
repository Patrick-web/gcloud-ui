//! The buckets of a project, and what is known about each. Shared by every part of the screen.

use super::reads::paying;
use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::storage::{Bucket, Policy};
use cloud_gcp::StorageApi;
use cloud_gcp::storage::At;
use gpui_kit::{App, Context};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub struct Catalog {
    project: String,
    pub buckets: Load<Vec<Bucket>>,
    /// Asked for one by one: newer than the list, or of another project.
    about: HashMap<String, Load<Bucket>>,
    access: HashMap<String, Load<Policy>>,
    /// Buckets that said the one who asks has to pay, before the list told it.
    pays: HashSet<String>,
}

pub fn api(cx: &App) -> Arc<dyn StorageApi> {
    AppState::cloud(cx).storage.clone()
}

impl Catalog {
    pub fn new(project: &str, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project: project.into(),
            buckets: Load::default(),
            about: HashMap::new(),
            access: HashMap::new(),
            pays: HashSet::new(),
        };
        this.load_buckets(cx);
        this
    }

    pub fn load_buckets(&mut self, cx: &mut Context<Self>) {
        let (api, project) = (api(cx), self.project.clone());
        load::start(self, cx, |v| &mut v.buckets, async move { api.buckets(&project).await });
    }

    pub fn list(&self) -> &[Bucket] {
        self.buckets.get().map_or(&[], |b| b)
    }

    pub fn bucket(&self, name: &str) -> Option<&Bucket> {
        let one = self.about.get(name).and_then(Load::get);
        one.or_else(|| self.list().iter().find(|b| b.name == name))
    }

    pub fn at(&self, bucket: &str) -> At {
        At {
            project: self.project.clone(),
            bucket: bucket.into(),
            pays: self.pays.contains(bucket) || self.bucket(bucket).is_some_and(|b| b.billing.requester_pays),
        }
    }

    pub fn it_pays(&mut self, bucket: &str) {
        self.pays.insert(bucket.into());
    }

    pub fn about(&self, bucket: &str) -> Option<&Load<Bucket>> {
        self.about.get(bucket)
    }

    pub fn load_about(&mut self, bucket: &str, cx: &mut Context<Self>) {
        let (api, at, key) = (api(cx), self.at(bucket), bucket.to_string());
        let place = load::place(move |v: &mut Self| v.about.entry(key.clone()).or_default());
        load::start(self, cx, place, async move {
            let ask = |at| {
                let api = api.clone();
                async move { api.bucket(&at).await }
            };
            paying(at, ask).await
        });
    }

    /// After a change, whose answer is the newest there is.
    pub fn put(&mut self, bucket: Bucket, cx: &mut Context<Self>) {
        let load = self.about.entry(bucket.name.clone()).or_default();
        load.cancel();
        load.value.begin();
        load.value.finish(Ok(bucket));
        cx.notify();
    }

    pub fn access(&self, bucket: &str) -> Option<&Load<Policy>> {
        self.access.get(bucket)
    }

    pub fn load_access(&mut self, bucket: &str, cx: &mut Context<Self>) {
        let (api, at, key) = (api(cx), self.at(bucket), bucket.to_string());
        let place = load::place(move |v: &mut Self| v.access.entry(key.clone()).or_default());
        load::start(self, cx, place, async move {
            let ask = |at| {
                let api = api.clone();
                async move { api.policy(&at).await }
            };
            paying(at, ask).await
        });
    }

    pub fn need_access(&mut self, bucket: &str, cx: &mut Context<Self>) {
        if self.access.get(bucket).is_none_or(|a| a.value.is_idle()) {
            self.load_access(bucket, cx);
        }
    }

    /// Anybody on the internet can read it. Unknown counts as no.
    pub fn is_public(&self, bucket: &str) -> bool {
        let policy = self.access.get(bucket).and_then(Load::get);
        policy.is_some_and(Policy::is_public)
    }

    pub fn is_busy(&self) -> bool {
        self.buckets.value.is_busy()
            || self.about.values().any(|a| a.value.is_busy())
            || self.access.values().any(|a| a.value.is_busy())
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.buckets.cancel();
        self.about.values_mut().for_each(Load::cancel);
        self.access.values_mut().for_each(Load::cancel);
        cx.notify();
    }
}

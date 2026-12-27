//! The buckets of a project, and what is known about each. Shared by every part of the screen.

use super::reads::paying;
use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::fuzzy;
use cloud_core::iam::Policy;
use cloud_core::storage::Bucket;
use cloud_gcp::StorageApi;
use cloud_gcp::storage::At;
use futures::StreamExt as _;
use gpui_kit::{App, Context, Task};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use time::OffsetDateTime;

pub struct Catalog {
    project: String,
    pub buckets: Load<Vec<Bucket>>,
    /// Asked for one by one: newer than the list, or of another project.
    about: HashMap<String, Load<Bucket>>,
    access: HashMap<String, Load<Policy>>,
    /// Buckets whose access was looked up for the list, so that nobody has to open them to know.
    checked: HashSet<String>,
    checks: Vec<Task<()>>,
    /// Buckets that said the one who asks has to pay, before the list told it.
    pays: HashSet<String>,
}

/// It doesn't prevent public access.
fn is_open(b: &Bucket) -> bool {
    b.iam_configuration.public_access_prevention != "enforced"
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
            checked: HashSet::new(),
            checks: vec![],
            pays: HashSet::new(),
        };
        this.load_buckets(cx);
        this
    }

    pub fn load_buckets(&mut self, cx: &mut Context<Self>) {
        self.checked.clear();
        self.checks.clear();
        let (api, project) = (api(cx), self.project.clone());
        load::start(self, cx, |v| &mut v.buckets, async move { api.buckets(&project).await });
    }

    pub fn list(&self) -> &[Bucket] {
        self.buckets.get().map_or(&[], |b| b)
    }

    /// The buckets that fit the search, the best match first. All of them without one.
    pub fn matching(&self, query: &str) -> Vec<&Bucket> {
        fuzzy::rank(self.list(), query, usize::MAX, |b| b.name.clone())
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

    /// Whether anybody on the internet can read it, or nothing while that is not known.
    pub fn reach(&self, b: &Bucket) -> Option<bool> {
        let policy = self.access.get(&b.name).and_then(Load::get);
        policy.map(Policy::is_public).or((!is_open(b)).then_some(false))
    }

    /// Looks up who can read these buckets, a few at a time and without a word: a failure is told
    /// on the page about access. One that prevents public access is never public.
    pub fn check(&mut self, buckets: &[String], cx: &mut Context<Self>) {
        const SIDE_BY_SIDE: usize = 4;
        let new: Vec<At> = buckets
            .iter()
            .filter(|b| !self.checked.contains(*b) && self.bucket(b).is_some_and(is_open))
            .map(|b| self.at(b))
            .collect();
        if new.is_empty() {
            return;
        }
        self.checked.extend(new.iter().map(|at| at.bucket.clone()));
        let api = api(cx);
        let call = AppState::cloud(cx).runtime.run(async move {
            let ask = |at: At| {
                let api = api.clone();
                async move { (at.bucket.clone(), api.policy(&at).await) }
            };
            let answers = futures::stream::iter(new).map(ask).buffer_unordered(SIDE_BY_SIDE);
            Ok(answers.collect::<Vec<_>>().await)
        });
        self.checks.push(cx.spawn(async move |this, cx| {
            let answers = call.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                for (bucket, answer) in answers {
                    let load = this.access.entry(bucket).or_default();
                    // The page about access asks for itself, and its answer is the better one.
                    if let (Ok(policy), false) = (answer, load.value.is_busy()) {
                        load.value.finish(Ok(policy));
                        load.at = OffsetDateTime::now_utc();
                    }
                }
                cx.notify();
            })
            .ok();
        }));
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

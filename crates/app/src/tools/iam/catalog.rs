//! What was read about access: the roles given on the project, those given above it, and what each
//! role is.

use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::iam::access::{self, Grant, Reading, Roles};
use cloud_core::iam::{Level, Policy};
use cloud_core::{CloudError, ErrorKind, Remote};
use gpui_kit::Context;
use std::collections::BTreeSet;

pub struct Catalog {
    project: String,
    pub own: Load<Policy>,
    pub above: Load<Vec<Reading>>,
    pub roles: Load<Roles>,
    /// Names of roles that still have to be read.
    wanted: BTreeSet<String>,
}

impl Catalog {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            own: Load::default(),
            above: Load::default(),
            roles: Load::default(),
            wanted: BTreeSet::new(),
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        // What a role allows can have changed as well.
        self.wanted = access::named(&self.readings()).into_iter().collect();
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let work = async move { api.policy(&project, &Level::project(&project)).await };
        let place = load::place(|c: &mut Self| &mut c.own);
        load::start_with(self, cx, place, work, |c, policy, cx| {
            c.want(&[c.own_reading(policy.clone())], cx);
            policy
        });
        self.load_above(cx);
    }

    pub fn load_above(&mut self, cx: &mut Context<Self>) {
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let work = async move { api.above(&project).await };
        let place = load::place(|c: &mut Self| &mut c.above);
        load::start_with(self, cx, place, work, |c, readings, cx| {
            c.want(&readings, cx);
            readings
        });
    }

    /// Reads the roles named here that are not known yet.
    fn want(&mut self, readings: &[Reading], cx: &mut Context<Self>) {
        let known = |name: &String| self.roles.get().is_some_and(|r| matches!(r.get(name), Some(Ok(_))));
        let new: Vec<String> = access::named(readings).into_iter().filter(|n| !known(n)).collect();
        self.wanted.extend(new);
        if self.wanted.is_empty() {
            return;
        }
        // Takes the place of a request that is still running, so it asks for those names as well.
        let names: Vec<String> = self.wanted.iter().cloned().collect();
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let work = async move { api.roles(&project, &names).await };
        let place = load::place(|c: &mut Self| &mut c.roles);
        load::start_with(self, cx, place, work, |c, roles, _| {
            c.wanted.retain(|name| !roles.contains_key(name));
            let mut all = c.roles.get().cloned().unwrap_or_default();
            all.extend(roles);
            all
        });
    }

    pub fn busy(&self) -> bool {
        self.own.value.is_busy() || self.above.value.is_busy() || self.roles.value.is_busy()
    }

    /// Stops everything and keeps what is there. False when nothing was running.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let busy = self.busy();
        if busy {
            self.own.cancel();
            self.above.cancel();
            self.roles.cancel();
            cx.notify();
        }
        busy
    }

    fn own_reading(&self, policy: Policy) -> Reading {
        Reading {
            level: Level::project(&self.project),
            policy: Ok(policy),
        }
    }

    /// Every level that was asked, the project first.
    fn readings(&self) -> Vec<Reading> {
        let own = self.own.get().map(|p| self.own_reading(p.clone()));
        let above = self.above.get().into_iter().flatten().cloned();
        own.into_iter().chain(above).collect()
    }

    pub fn grants(&self) -> Vec<Grant> {
        access::grants(&self.readings())
    }

    /// Every level was read, so nothing is missing from the list.
    pub fn whole(&self) -> bool {
        self.above
            .get()
            .is_some_and(|readings| access::missing(readings).is_empty())
    }

    /// What the list does not have, in words. `None` when it is whole, or still being read.
    pub fn gap(&self) -> Option<String> {
        match &self.above.value {
            Remote::Loading => None,
            Remote::Idle => Some(
                "The folders and the organisation above this project were not read. Roles that are given there are missing here."
                    .into(),
            ),
            Remote::Failed(e, None) => Some(format!(
                "What is above this project could not be found out. Roles that are given there are missing here. {}",
                need(e)
            )),
            value => {
                let missing = access::missing(value.value()?);
                let said = missing.iter().map(|(level, e)| {
                    let level = level.phrase();
                    format!("Roles from {level} could not be read. {}", need(e))
                });
                let said: Vec<String> = said.collect();
                (!said.is_empty()).then(|| said.join(" "))
            }
        }
    }
}

/// Why, in one short sentence.
fn need(e: &CloudError) -> String {
    match &e.kind {
        ErrorKind::PermissionDenied {
            permission: Some(p), ..
        } => format!("You need {p}."),
        _ => format!("{}.", e.title()),
    }
}

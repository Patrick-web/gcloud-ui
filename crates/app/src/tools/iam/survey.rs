//! The roles given on every project that can be opened, and on what is above each. Read a few at a
//! time, once for all accounts. Nothing here draws.

use super::catalog::{Catalog, unread_level};
use super::older::{Older, keep, older};
use super::state::need;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::access::permission;
use cloud_core::denied::{Sort, Unread};
use cloud_core::iam::access::Reading;
use cloud_core::iam::{Level, Policy};
use cloud_core::{CloudError, Remote};
use gpui_kit::{App, Context, Entity, Subscription};
use time::OffsetDateTime;

/// So many are read at the same time. More would use up the quota of everybody in the project.
const AT_ONCE: usize = 6;

/// What was read about one project. One of the two can be refused alone.
pub struct Own {
    policy: Result<Policy, CloudError>,
    /// What is above it, from near to far.
    above: Result<Vec<Level>, CloudError>,
    /// What of the two is from an earlier time.
    older: [Option<Older>; 2],
}

impl Own {
    /// Keeps what was known before of that which was refused now.
    fn renewed(self, before: &Load<Own>) -> Self {
        let was = before.get();
        let [policy, above] = was.map_or([None, None], |w| [w.older[0].as_ref(), w.older[1].as_ref()]);
        let (policy, old_policy) = keep(self.policy, was.map(|w| &w.policy), policy, before.at);
        let (above, old_above) = keep(self.above, was.map(|w| &w.above), above, before.at);
        Self {
            policy,
            above,
            older: [old_policy, old_above],
        }
    }
}

/// One thing to read, and whether it still has to be.
struct Part<T> {
    load: Load<T>,
    due: bool,
}

impl<T> Part<T> {
    fn new() -> Self {
        Self {
            load: Load::default(),
            due: true,
        }
    }

    fn open(&self) -> bool {
        self.due || self.load.value.is_busy()
    }

    /// Stops the request, which is asked again when the reading goes on.
    fn stop(&mut self) {
        if self.load.value.is_busy() {
            self.load.cancel();
            self.due = true;
        }
    }
}

pub struct Stand {
    pub id: String,
    part: Part<Own>,
}

struct Above {
    level: Level,
    part: Part<Reading>,
    older: Option<Older>,
}

impl Above {
    fn earlier(&self) -> Option<Older> {
        self.older.clone().or_else(|| older(&self.part.load))
    }
}

pub struct Survey {
    /// The project whose quota is used, and the first to be read.
    project: String,
    projects: Vec<Stand>,
    /// Folders and organisations, each once.
    above: Vec<Above>,
    stopped: bool,
    _subscriptions: [Subscription; 2],
}

impl Survey {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            projects: vec![],
            above: vec![],
            project,
            stopped: false,
            _subscriptions: [
                cx.observe_self(|this, cx| this.go(cx)),
                // The list of the projects can come later.
                cx.observe_global::<AppState>(|this, cx| {
                    if this.extend(cx) {
                        cx.notify();
                    }
                }),
            ],
        };
        this.extend(cx);
        cx.notify();
        this
    }

    /// Adds the projects that are not here yet, and lets go of those that can't be opened any more.
    fn extend(&mut self, cx: &App) -> bool {
        let mut ids = vec![self.project.clone()];
        let all = AppState::projects(cx).unwrap_or_default();
        ids.extend(all.iter().map(|p| p.id.clone()).filter(|id| *id != self.project));
        if ids.iter().eq(self.projects.iter().map(|p| &p.id)) {
            return false;
        }
        let mut old = std::mem::take(&mut self.projects);
        let stand = |id: String| match old.iter().position(|p| p.id == id) {
            Some(i) => old.swap_remove(i),
            None => Stand { id, part: Part::new() },
        };
        self.projects = ids.into_iter().map(stand).collect();
        // A request finds its place by the number of the project, which can be another one now.
        for p in &mut self.projects {
            p.part.stop();
        }
        true
    }

    /// Takes over what the page Access read of the open project. It is read here again, and stays
    /// when that fails.
    pub fn lend(&mut self, from: &Entity<Catalog>, cx: &mut Context<Self>) {
        let from = from.read(cx);
        let Some(policy) = from.own.get() else { return };
        let above = match (from.above.get(), from.above.value.error()) {
            (Some(all), _) => Ok(all),
            (None, Some(e)) => Err(e.clone()),
            (None, None) => return,
        };
        let own = self.projects.iter_mut().find(|p| p.id == self.project);
        if let Some(own) = own.filter(|p| p.part.load.value.is_idle()) {
            let known = Own {
                policy: Ok(policy.clone()),
                above: above.clone().map(|all| all.iter().map(|r| r.level.clone()).collect()),
                older: [older(&from.own), older(&from.above)],
            };
            own.part.load = Load::known(known, from.own.at.min(from.above.at));
        }
        for reading in above.into_iter().flatten().filter(|r| r.policy.is_ok()) {
            if self.above.iter().any(|a| a.level.same(&reading.level)) {
                continue;
            }
            let load = Load::known(reading.clone(), from.above.at);
            self.above.push(Above {
                level: reading.level.clone(),
                part: Part { load, due: true },
                older: from.older_level(&reading.level),
            });
        }
        cx.notify();
    }

    /// Starts what is next, as long as there is room.
    fn go(&mut self, cx: &mut Context<Self>) {
        // Without a login every other project would be refused as well.
        self.stopped |= self.expired();
        while !self.stopped && self.running() < AT_ONCE {
            // The levels first: each says something about many projects.
            if let Some(i) = self.above.iter().position(|a| a.part.due) {
                self.read_level(i, cx);
            } else if let Some(i) = self.projects.iter().position(|p| p.part.due) {
                self.read_project(i, cx);
            } else {
                break;
            }
        }
    }

    fn expired(&self) -> bool {
        self.projects.iter().any(|p| !p.part.due && signed_out(&p.part.load))
            || self.above.iter().any(|a| !a.part.due && signed_out(&a.part.load))
    }

    fn running(&self) -> usize {
        let projects = self.projects.iter().filter(|p| p.part.load.value.is_busy()).count();
        projects + self.above.iter().filter(|a| a.part.load.value.is_busy()).count()
    }

    fn read_level(&mut self, i: usize, cx: &mut Context<Self>) {
        self.above[i].part.due = false;
        let (api, quota) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let level = self.above[i].level.clone();
        let work = async move {
            let reading = api.level(&quota, &level).await;
            match &reading.policy {
                Err(e) if e.is_login() => Err(e.clone()),
                _ => Ok(reading),
            }
        };
        let place = load::place(move |s: &mut Self| &mut s.above[i].part.load);
        load::start_with(self, cx, place, work, move |s, new: Reading, _| {
            let above = &mut s.above[i];
            let (was, at) = (above.part.load.get(), above.part.load.at);
            let (policy, older) = keep(new.policy, was.map(|r| &r.policy), above.older.as_ref(), at);
            // The name can be refused together with the roles.
            let level = match (&older, was) {
                (Some(_), Some(was)) => was.level.clone(),
                _ => new.level,
            };
            above.older = older;
            Reading { level, policy }
        });
    }

    fn read_project(&mut self, i: usize, cx: &mut Context<Self>) {
        self.projects[i].part.due = false;
        let (api, quota) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let id = self.projects[i].id.clone();
        let work = async move {
            let level = Level::project(&id);
            let (policy, above) = futures::join!(api.policy(&quota, &level), api.levels(&quota, &id));
            match (policy, above) {
                (Err(e), Err(_)) => Err(e),
                (Err(e), _) | (_, Err(e)) if e.is_login() => Err(e),
                (policy, above) => Ok(Own {
                    policy,
                    above,
                    older: [None, None],
                }),
            }
        };
        let place = load::place(move |s: &mut Self| &mut s.projects[i].part.load);
        load::start_with(self, cx, place, work, move |s, own: Own, _| {
            let own = own.renewed(&s.projects[i].part.load);
            for level in own.above.iter().flatten() {
                if !s.above.iter().any(|a| a.level.same(level)) {
                    s.above.push(Above {
                        level: level.clone(),
                        part: Part::new(),
                        older: None,
                    });
                }
            }
            own
        });
    }

    /// Reads everything again. What was read before stays until then.
    pub fn load(&mut self, cx: &mut Context<Self>) {
        self.projects.iter_mut().for_each(|p| p.part.due = true);
        self.above.iter_mut().for_each(|a| a.part.due = true);
        self.go_on(cx);
    }

    /// Reads only that again which could not be read.
    pub fn again(&mut self, cx: &mut Context<Self>) {
        for p in &mut self.projects {
            p.part.due |= refused(&p.part.load).is_some() || from_before(&p.part.load).is_some();
        }
        for a in &mut self.above {
            a.part.due |= unread(&a.part.load).is_some() || a.earlier().is_some();
        }
        self.go_on(cx);
    }

    pub fn go_on(&mut self, cx: &mut Context<Self>) {
        self.stopped = false;
        let projects = self.projects.iter_mut().filter(|p| signed_out(&p.part.load));
        projects.for_each(|p| p.part.due = true);
        let above = self.above.iter_mut().filter(|a| signed_out(&a.part.load));
        above.for_each(|a| a.part.due = true);
        cx.notify();
    }

    /// Stops and keeps what is there. False when nothing was being read.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let busy = self.busy();
        if busy {
            self.projects.iter_mut().for_each(|p| p.part.stop());
            self.above.iter_mut().for_each(|a| a.part.stop());
            self.stopped = true;
            cx.notify();
        }
        busy
    }

    pub fn busy(&self) -> bool {
        !self.stopped && self.open()
    }

    /// Stopped before the end.
    pub fn halted(&self) -> bool {
        self.stopped && self.open()
    }

    fn open(&self) -> bool {
        self.projects.iter().any(|p| p.part.open()) || self.above.iter().any(|a| a.part.open())
    }

    pub fn projects(&self) -> &[Stand] {
        &self.projects
    }

    /// How many projects were read, also those where something else was refused.
    pub fn read(&self) -> usize {
        let read = |p: &&Stand| !p.part.open() && refused(&p.part.load).is_none();
        self.projects.iter().filter(read).count()
    }

    /// The roles given on a project and above it, as far as they were read.
    pub fn readings(&self, of: &Stand) -> Vec<Reading> {
        let Some(own) = of.part.load.get() else { return vec![] };
        let itself = Reading {
            level: Level::project(&of.id),
            policy: own.policy.clone(),
        };
        let above = own.above.iter().flatten();
        let above = above.filter_map(|level| self.above.iter().find(|a| a.level.same(level))?.part.load.get());
        std::iter::once(itself).chain(above.cloned()).collect()
    }

    /// The projects that could not be read, or not whole, and why.
    pub fn refused(&self) -> Vec<(&str, String)> {
        let all = self.projects.iter();
        all.filter_map(|p| Some((p.id.as_str(), refused(&p.part.load)?)))
            .collect()
    }

    /// The levels above that could not be read, how many of the projects are below each, and why.
    pub fn refused_above(&self) -> Vec<(Level, usize, String)> {
        let below = |level: &Level| {
            let own = self.projects.iter().filter_map(|p| p.part.load.get());
            let levels = own.filter_map(|own| own.above.as_ref().ok());
            levels.filter(|all| all.iter().any(|l| l.same(level))).count()
        };
        let all = self.above.iter().filter_map(|a| {
            let why = unread(&a.part.load)?;
            // With the name, when that could be read.
            let level = a.part.load.get().map_or(&a.level, |r| &r.level);
            Some((level.clone(), below(level), why))
        });
        all.collect()
    }

    /// Every place that could not be read, projects first, for the panel and the message.
    pub fn places(&self) -> Vec<Unread> {
        let projects = self.projects.iter().filter_map(|p| {
            let why = refused(&p.part.load)?;
            let e = match &p.part.load.value {
                Remote::Failed(e, None) => Some(e),
                value => value
                    .value()
                    .and_then(|own| own.policy.as_ref().err().or(own.above.as_ref().err())),
            };
            Some(Unread {
                sort: Sort::Project,
                name: p.id.clone(),
                id: format!("projects/{}", p.id),
                permission: e.and_then(permission).map(str::to_string),
                why,
            })
        });
        let above = self.above.iter().filter_map(|a| {
            let e = match &a.part.load.value {
                Remote::Failed(e, None) => e,
                value => value.value()?.policy.as_ref().err()?,
            };
            let level = a.part.load.get().map_or(&a.level, |r| &r.level);
            Some(unread_level(level, e))
        });
        projects.chain(above).collect()
    }

    /// When the oldest was read of what is here.
    pub fn read_at(&self) -> Option<OffsetDateTime> {
        let projects = self
            .projects
            .iter()
            .map(|p| (from_before(&p.part.load), p.part.load.read_at()));
        let above = self.above.iter().map(|a| (a.earlier(), a.part.load.read_at()));
        projects
            .chain(above)
            .filter_map(|(old, at)| old.map(|o| o.at).or(at))
            .min()
    }

    /// The projects that are from an earlier time.
    pub fn older(&self) -> Vec<(&str, Older)> {
        let all = self.projects.iter();
        all.filter_map(|p| Some((p.id.as_str(), from_before(&p.part.load)?)))
            .collect()
    }

    /// The levels above that are from an earlier time.
    pub fn older_above(&self) -> Vec<(Level, Older)> {
        let all = self.above.iter();
        all.filter_map(|a| Some((a.part.load.get()?.level.clone(), a.earlier()?)))
            .collect()
    }

    /// Every project and every level has an answer, now or from an earlier time.
    pub fn known(&self) -> bool {
        !self.open() && self.refused().is_empty() && self.refused_above().is_empty()
    }

    /// Nothing is missing that could have been read.
    pub fn whole(&self) -> bool {
        self.known() && self.older().is_empty() && self.older_above().is_empty()
    }
}

fn signed_out<T>(load: &Load<T>) -> bool {
    load.value.error().is_some_and(|e| e.is_login())
}

/// Why nothing is known of a project, or of what is above it.
fn refused(load: &Load<Own>) -> Option<String> {
    match &load.value {
        Remote::Failed(e, None) => Some(need(e)),
        value => match value.value()? {
            Own { policy: Err(e), .. } => Some(need(e)),
            Own { above: Err(e), .. } => Some(format!("What is above it could not be found out. {}", need(e))),
            _ => None,
        },
    }
}

fn unread(load: &Load<Reading>) -> Option<String> {
    match &load.value {
        Remote::Failed(e, None) => Some(need(e)),
        value => value.value()?.policy.as_ref().err().map(need),
    }
}

/// The older of the two parts, when something of the project could not be read again.
fn from_before(load: &Load<Own>) -> Option<Older> {
    let parts = load
        .get()
        .into_iter()
        .flat_map(|own| own.older.iter().flatten().cloned());
    parts.chain(older(load)).min_by_key(|o| o.at)
}

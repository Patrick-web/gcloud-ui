//! The roles given on every project that can be opened, and on what is above each. Read a few at a
//! time, once for all accounts. Nothing here draws.

use super::state::need;
use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::iam::access::Reading;
use cloud_core::iam::{Level, Policy};
use cloud_core::{CloudError, Remote};
use gpui_kit::{App, Context, Subscription};

/// So many are read at the same time. More would use up the quota of everybody in the project.
const AT_ONCE: usize = 6;

/// What was read about one project. One of the two can be refused alone.
pub struct Own {
    policy: Result<Policy, CloudError>,
    /// What is above it, from near to far.
    above: Result<Vec<Level>, CloudError>,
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
        this.go(cx);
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
        load::start(
            self,
            cx,
            load::place(move |s: &mut Self| &mut s.above[i].part.load),
            work,
        );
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
                (policy, above) => Ok(Own { policy, above }),
            }
        };
        let place = load::place(move |s: &mut Self| &mut s.projects[i].part.load);
        load::start_with(self, cx, place, work, |s, own, _| {
            for level in own.above.iter().flatten() {
                if !s.above.iter().any(|a| same(&a.level, level)) {
                    s.above.push(Above {
                        level: level.clone(),
                        part: Part::new(),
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
            p.part.due |= refused(&p.part.load).is_some();
        }
        for a in &mut self.above {
            a.part.due |= unread(&a.part.load).is_some();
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
        let above = above.filter_map(|level| self.above.iter().find(|a| same(&a.level, level))?.part.load.get());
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
            levels.filter(|all| all.iter().any(|l| same(l, level))).count()
        };
        let all = self.above.iter().filter_map(|a| {
            let why = unread(&a.part.load)?;
            // With the name, when that could be read.
            let level = a.part.load.get().map_or(&a.level, |r| &r.level);
            Some((level.clone(), below(level), why))
        });
        all.collect()
    }

    /// Nothing is missing that could have been read.
    pub fn whole(&self) -> bool {
        !self.open() && self.refused().is_empty() && self.refused_above().is_empty()
    }
}

fn signed_out<T>(load: &Load<T>) -> bool {
    load.value.error().is_some_and(|e| e.is_login())
}

fn same(a: &Level, b: &Level) -> bool {
    (a.kind, &a.id) == (b.kind, &b.id)
}

/// Why a project was not read, or what of it.
fn refused(load: &Load<Own>) -> Option<String> {
    match &load.value {
        Remote::Failed(e, _) => Some(need(e)),
        value => match value.value()? {
            Own { policy: Err(e), .. } => Some(need(e)),
            Own { above: Err(e), .. } => Some(format!("What is above it could not be found out. {}", need(e))),
            _ => None,
        },
    }
}

fn unread(load: &Load<Reading>) -> Option<String> {
    match &load.value {
        Remote::Failed(e, _) => Some(need(e)),
        value => value.value()?.policy.as_ref().err().map(need),
    }
}

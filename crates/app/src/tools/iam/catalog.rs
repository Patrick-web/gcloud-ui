//! What was read about access: the roles given on the project, those given above it, and what each
//! role is.

use super::older::{self, Older, keep};
use super::state::{Alarms, Clock, Eye, need};
use crate::clock;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::access::{Report, permission};
use cloud_core::denied::{self, Sort, Unread};
use cloud_core::format::count;
use cloud_core::iam::Role;
use cloud_core::iam::access::{self, Grant, Known, Reading, Roles};
use cloud_core::iam::member::Homes;
use cloud_core::iam::{Level, LevelKind, Policy};
use cloud_core::{CloudError, ErrorKind, Remote};
use gpui_kit::{App, Context, Subscription};
use std::collections::{BTreeMap, BTreeSet};
use time::OffsetDateTime;

const STILL: &str = "The folders and the organisation above are still being read.";

pub struct Catalog {
    project: String,
    pub own: Load<Policy>,
    pub above: Load<Vec<Reading>>,
    /// The levels above whose roles are from an earlier time.
    older: Vec<(Level, Older)>,
    pub roles: Load<Roles>,
    /// When each role was read.
    roles_at: BTreeMap<String, OffsetDateTime>,
    /// The roles that could not be read again.
    older_roles: BTreeMap<String, Older>,
    /// Names of roles that still have to be read.
    wanted: BTreeSet<String>,
    /// Every role that was given, as far as it was read.
    pub grants: Vec<Grant>,
    pub known: Known,
    /// What Google warns about, once the service accounts were read.
    alarms: Alarms,
    _subscriptions: [Subscription; 2],
}

impl Catalog {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            own: Load::default(),
            above: Load::default(),
            older: vec![],
            roles: Load::default(),
            roles_at: BTreeMap::new(),
            older_roles: BTreeMap::new(),
            wanted: BTreeSet::new(),
            grants: vec![],
            known: Known::default(),
            alarms: Alarms::new(),
            _subscriptions: [
                // Before anybody else hears of the change.
                cx.observe_self(|this, cx| {
                    this.grants = access::grants(&this.readings());
                    this.judge(cx);
                }),
                cx.observe_global::<AppState>(|this, cx| {
                    if this.judge(cx) {
                        cx.notify();
                    }
                }),
            ],
        };
        this.load(cx);
        this
    }

    /// Works out who is outside and what lets somebody act as an account. Says whether the own
    /// domains, the projects or the roles are others than before.
    fn judge(&mut self, cx: &App) -> bool {
        let above = self.levels_above();
        let projects = AppState::projects(cx).map(|all| Homes::new(&self.project, &above, all));
        let known = Known::new(AppState::own_domains(cx), projects, self.roles());
        let changed = self.known != known;
        self.known = known;
        changed
    }

    fn roles(&self) -> &Roles {
        static NONE: Roles = Roles::new();
        self.roles.get().unwrap_or(&NONE)
    }

    pub fn eye(&self) -> Eye<'_> {
        Eye {
            roles: self.roles(),
            known: &self.known,
            alarms: &self.alarms,
            clock: Clock::here(),
        }
    }

    /// The keys under Service accounts were read, or read again.
    pub fn warn(&mut self, alarms: Alarms, cx: &mut Context<Self>) {
        if self.alarms != alarms {
            self.alarms = alarms;
            cx.notify();
        }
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
            let readings = c.renewed(readings);
            c.want(&readings, cx);
            readings
        });
    }

    /// Keeps the roles that were known before of a level that is refused now.
    fn renewed(&mut self, new: Vec<Reading>) -> Vec<Reading> {
        let same = |a: &Level, b: &Level| (a.kind, &a.id) == (b.kind, &b.id);
        let was = std::mem::take(&mut self.older);
        let known = self.above.get().map_or(&[][..], Vec::as_slice);
        let mut all = vec![];
        for r in new {
            let before = known.iter().find(|k| same(&k.level, &r.level));
            let old = was.iter().find(|(level, _)| same(level, &r.level)).map(|(_, o)| o);
            let (policy, older) = keep(r.policy, before.map(|b| &b.policy), old, self.above.at);
            // The name can be refused together with the roles.
            let level = match (&older, before) {
                (Some(_), Some(before)) => before.level.clone(),
                _ => r.level,
            };
            self.older.extend(older.map(|o| (level.clone(), o)));
            all.push(Reading { level, policy });
        }
        all
    }

    /// Reads the roles named here that are not known yet.
    pub fn want(&mut self, readings: &[Reading], cx: &mut Context<Self>) {
        self.want_roles(access::named(readings), cx);
    }

    /// The same, by their names.
    pub fn want_roles(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        let known = |name: &String| self.roles.get().is_some_and(|r| matches!(r.get(name), Some(Ok(_))));
        let new: Vec<String> = names.into_iter().filter(|n| !known(n)).collect();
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
            for (name, role) in roles {
                let role = c.kept(&name, role, all.get(&name));
                all.insert(name, role);
            }
            all
        });
    }

    /// What was known before of a role that is refused now. One that is gone is really gone.
    fn kept(
        &mut self,
        name: &str,
        new: Result<Role, CloudError>,
        before: Option<&Result<Role, CloudError>>,
    ) -> Result<Role, CloudError> {
        self.older_roles.remove(name);
        let read = self.roles_at.get(name).copied();
        let before = before.filter(|_| !matches!(&new, Err(e) if e.kind == ErrorKind::NotFound));
        let (role, older) = keep(new, before, None, read.unwrap_or_else(clock::now));
        match older {
            Some(older) => _ = self.older_roles.insert(name.into(), older),
            None => _ = self.roles_at.insert(name.into(), clock::now()),
        }
        role
    }

    /// Reads only those roles again which could not be read.
    pub fn roles_again(&mut self, cx: &mut Context<Self>) {
        let unread = self.unread_roles().into_iter().map(|(name, _)| name);
        let names: Vec<String> = unread.chain(self.older_roles.keys()).cloned().collect();
        self.wanted.extend(names);
        self.want_roles(vec![], cx);
    }

    /// The roles of which nothing is known, and why. One that does not exist is not among them.
    fn unread_roles(&self) -> Vec<(&String, &CloudError)> {
        let refused = self
            .roles()
            .iter()
            .filter_map(|(name, r)| Some((name, r.as_ref().err()?)));
        refused.filter(|(_, e)| e.kind != ErrorKind::NotFound).collect()
    }

    /// Why roles have no name here, and why it is not known what they allow.
    pub fn roles_gap(&self) -> Option<String> {
        let unread = self.unread_roles();
        let what = match unread.as_slice() {
            [] => return None,
            [(name, _)] => format!("The name of {name} and what it allows"),
            all => format!("The names of {} roles and what they allow", count(all.len() as i128)),
        };
        let why: BTreeSet<String> = unread.iter().map(|(_, e)| need(e)).collect();
        Some(format!(
            "{what} could not be read. {}",
            why.into_iter().collect::<Vec<_>>().join(" ")
        ))
    }

    /// Which roles are described as they were at an earlier time.
    pub fn roles_older(&self) -> Option<String> {
        older::say(&self.earlier_roles())
    }

    fn earlier_roles(&self) -> Vec<(String, Older)> {
        let name = match self.older_roles.len() {
            1 => "the name of one role and what it allows".to_string(),
            n => format!("the names of {} roles and what they allow", count(n as i128)),
        };
        self.older_roles.values().map(|o| (name.clone(), o.clone())).collect()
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

    /// The folders and the organisation, also those whose roles could not be read.
    pub fn levels_above(&self) -> Vec<Level> {
        let above = self.above.get().into_iter().flatten();
        above.map(|r| r.level.clone()).collect()
    }

    /// Every level was read, so nothing is missing from the list.
    pub fn whole(&self) -> bool {
        self.above
            .get()
            .is_some_and(|readings| access::missing(readings).is_empty())
    }

    /// Why roles can be missing, also while they are still being read.
    pub fn open(&self) -> Option<String> {
        let gap = match self.above.value {
            Remote::Loading => Some(STILL.into()),
            _ => self.gap(),
        };
        let said = [self.older_gap(), gap];
        let said: Vec<String> = said.into_iter().flatten().collect();
        (!said.is_empty()).then(|| said.join(" "))
    }

    /// Why the roles on this level above are from an earlier time.
    pub fn older_level(&self, level: &Level) -> Option<Older> {
        let found = self.older.iter().find(|(l, _)| l.same(level));
        found.map(|(_, o)| o.clone()).or_else(|| older::older(&self.above))
    }

    /// When the oldest was read of what is here.
    pub fn read_at(&self) -> Option<OffsetDateTime> {
        let roles = self.older_roles.values().map(|o| o.at);
        let older = self.older.iter().map(|(_, o)| o.at).chain(roles);
        let own = self.own.read_at()?;
        older.chain(self.above.read_at()).chain([own]).min()
    }

    /// Which parts are from an earlier time: the roles of the project, all from above it, those of
    /// single levels above it, and what the roles allow.
    pub fn old_parts(&self) -> [bool; 4] {
        [
            older::older(&self.own).is_some(),
            older::older(&self.above).is_some(),
            !self.older.is_empty(),
            !self.older_roles.is_empty(),
        ]
    }

    fn levels(&self) -> Vec<(String, Older)> {
        let name = |(level, o): &(Level, Older)| (format!("the roles from {}", level.phrase()), o.clone());
        self.older.iter().map(name).collect()
    }

    /// Everything that is from an earlier time.
    fn older_gap(&self) -> Option<String> {
        older::say(&self.earlier())
    }

    /// The same with the roles themselves, for the one bar that says everything.
    pub fn all_older(&self) -> Vec<(String, Older)> {
        self.earlier().into_iter().chain(self.earlier_roles()).collect()
    }

    fn earlier(&self) -> Vec<(String, Older)> {
        let own = older::older(&self.own).map(|o| ("the roles of this project".into(), o));
        let above = older::older(&self.above).map(|o| ("the roles from above this project".into(), o));
        let mut all: Vec<_> = own.into_iter().chain(above).collect();
        all.extend(self.levels());
        all
    }

    /// The roles of the project and those from above are from before, and for the same reason.
    pub fn old_for_one_reason(&self) -> bool {
        let Some(own) = older::older(&self.own) else {
            return false;
        };
        let above = older::older(&self.above);
        let mut above = self.older.iter().map(|(_, o)| o).chain(&above).peekable();
        above.peek().is_some() && above.all(|o| o.why.kind == own.why.kind)
    }

    /// The folders and the organisation above that could not be read.
    fn unread(&self) -> Vec<(&Level, &CloudError)> {
        self.above.value.value().map(|v| access::missing(v)).unwrap_or_default()
    }

    /// The same, for the panel about it and the message for an admin.
    pub fn report(&self) -> Report {
        let places = self.unread().into_iter().map(|(level, e)| unread_level(level, e));
        Report {
            what: "who has access",
            places: places.collect(),
        }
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
            _ => {
                let unread = self.unread();
                let which = match unread.as_slice() {
                    [] => return None,
                    [one] => format!("the {}", one.0.phrase().trim_start_matches("the ")),
                    _ => denied::counted(&self.report().places),
                };
                let mut reasons: Vec<String> = unread.iter().map(|(_, e)| need(e)).collect();
                reasons.dedup();
                // Permissions of several places are in the details.
                let named = match reasons.as_slice() {
                    [why] if unread.len() == 1 || unread.iter().all(|(_, e)| permission(e).is_none()) => {
                        format!(" {why}")
                    }
                    _ => String::new(),
                };
                Some(format!("Roles inherited from {which} are not shown.{named}"))
            }
        }
    }
}

/// A level above a project that could not be read, as the shared pieces take it.
pub(super) fn unread_level(level: &Level, e: &CloudError) -> Unread {
    let sort = match level.kind {
        LevelKind::Project => Sort::Project,
        LevelKind::Folder => Sort::Folder,
        LevelKind::Organization => Sort::Organization,
    };
    Unread {
        sort,
        name: level.name.clone().unwrap_or_else(|| level.id.clone()),
        id: format!("{}/{}", level.kind.path(), level.id),
        permission: permission(e).map(str::to_string),
        why: need(e),
    }
}

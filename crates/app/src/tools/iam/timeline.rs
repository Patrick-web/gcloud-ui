//! The search in the logs of the project and of what is above it. Nothing here draws.

use super::catalog::Catalog;
use super::older::{self, Older};
use super::state::need;
use crate::clock;
use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::format::{at_time, plural};
use cloud_core::iam::file::exact;
use cloud_core::iam::log::{About, Ask, Back, Change, Track};
use cloud_core::iam::{Level, LevelKind};
use cloud_core::{CloudError, Remote};
use gpui_kit::{Context, Entity, Subscription, Task};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::time::Duration;
use time::{OffsetDateTime, UtcOffset};

/// So many changes are looked for without being asked, more than a screen has.
const ENOUGH: usize = 40;
/// Google allows sixty questions a minute, so not every letter is one.
const PAUSE: Duration = Duration::from_millis(450);

struct Log {
    track: Track,
    load: Load<()>,
}

impl Log {
    /// How far back is certain. `None` when nothing is.
    fn reached(&self, ask: &Ask) -> Option<OffsetDateTime> {
        self.track.reached(ask)
    }
}

/// One search in all logs, from its beginning.
struct Search {
    began: OffsetDateTime,
    logs: Vec<Log>,
}

pub struct Timeline {
    project: String,
    catalog: Entity<Catalog>,
    pub ask: Ask,
    search: Search,
    /// Shown while a refresh has no answer yet.
    old: Option<Search>,
    /// Why the last refresh failed. What is shown is from before it.
    stale: Option<CloudError>,
    /// So many changes are wanted.
    goal: usize,
    stopped: bool,
    /// What somebody is still writing to search for.
    typing: Option<(String, Task<()>)>,
    _subscriptions: [Subscription; 2],
}

impl Timeline {
    pub fn new(project: String, ask: Ask, catalog: Entity<Catalog>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            search: Search {
                began: clock::now(),
                logs: vec![],
            },
            project,
            old: None,
            stale: None,
            ask,
            goal: ENOUGH,
            stopped: false,
            typing: None,
            _subscriptions: [
                cx.observe_self(|this, cx| {
                    this.settle(cx);
                    this.advance(cx);
                }),
                // What is above the project is found out there.
                cx.observe(&catalog, |_, _, cx| cx.notify()),
            ],
            catalog,
        };
        this.begin(cx);
        this
    }

    /// Searches from the beginning.
    fn begin(&mut self, cx: &mut Context<Self>) {
        self.search = Search {
            began: clock::now(),
            logs: vec![],
        };
        (self.goal, self.stopped, self.stale) = (ENOUGH, false, None);
        self.advance(cx);
        cx.notify();
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        // A search that found nothing out yet is not worth keeping.
        if self.old.is_none() && self.begun() {
            for log in &mut self.search.logs {
                log.load.cancel();
            }
            let empty = Search {
                began: self.search.began,
                logs: vec![],
            };
            self.old = Some(std::mem::replace(&mut self.search, empty));
        }
        self.begin(cx);
    }

    fn look_for(&mut self, ask: Ask, cx: &mut Context<Self>) {
        self.typing = None;
        if self.ask != ask {
            (self.ask, self.old) = (ask, None);
            self.begin(cx);
        }
        cx.notify();
    }

    pub fn look_back(&mut self, back: Back, cx: &mut Context<Self>) {
        self.look_for(Ask { back, ..self.wanted() }, cx);
    }

    pub fn look_at(&mut self, about: Option<About>, cx: &mut Context<Self>) {
        self.look_for(Ask { about, ..self.wanted() }, cx);
    }

    /// What is asked for, with what is still being written.
    fn wanted(&self) -> Ask {
        let mut ask = self.ask.clone();
        if let Some((text, _)) = &self.typing {
            ask.text = text.clone();
        }
        ask
    }

    /// Waits until the writing stops. An empty search needs no waiting.
    pub fn write(&mut self, text: String, cx: &mut Context<Self>) {
        let ask = Ask {
            text: text.clone(),
            ..self.ask.clone()
        };
        if ask == self.ask || text.is_empty() {
            return self.look_for(ask, cx);
        }
        let pause = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            this.update(cx, |this, cx| this.look_for(this.wanted(), cx)).ok();
        });
        self.typing = Some((text, pause));
        cx.notify();
    }

    /// Ends a refresh: with the new search, or back to the old one when it failed.
    fn settle(&mut self, cx: &mut Context<Self>) {
        if self.old.is_none() {
            return;
        }
        let own = self.search.logs.first();
        let failed = own
            .filter(|l| l.reached(&self.ask).is_none())
            .and_then(|l| l.load.value.error());
        if let Some(e) = failed.cloned() {
            (self.search, self.stale, self.stopped) = (self.old.take().unwrap(), Some(e), true);
            cx.notify();
        } else if !self.busy() {
            self.old = None;
            cx.notify();
        }
    }

    /// Reads on, where it is needed: every log from its beginning, and then those that are the least
    /// far, until there are enough changes.
    fn advance(&mut self, cx: &mut Context<Self>) {
        if self.stopped {
            return;
        }
        let levels = self.catalog.read(cx).levels_above();
        for level in std::iter::once(Level::project(&self.project)).chain(levels) {
            let same = |l: &&mut Log| (l.track.level.kind, &l.track.level.id) == (level.kind, &level.id);
            match self.search.logs.iter_mut().find(same) {
                // A name that is known stays, also when it could not be read again.
                Some(log) if level.name.is_some() => log.track.level = level,
                Some(_) => {}
                None => self.search.logs.push(Log {
                    track: Track::new(level, self.search.began),
                    load: Load::default(),
                }),
            }
        }
        let far = self.search.horizon(&self.ask);
        let enough = self.search.visible(&self.ask).len() >= self.goal;
        for i in 0..self.search.logs.len() {
            let log = &self.search.logs[i];
            let reached = log.reached(&self.ask);
            let needed = reached.is_none() || (!enough && reached == far);
            if needed && !log.load.value.is_busy() && log.load.value.error().is_none() {
                self.read(i, cx);
            }
        }
    }

    fn read(&mut self, i: usize, cx: &mut Context<Self>) {
        let track = &self.search.logs[i].track;
        let Some(step) = track.step(&self.ask) else { return };
        let (api, project, level) = (
            AppState::cloud(cx).iam.clone(),
            self.project.clone(),
            track.level.clone(),
        );
        let work = async move { api.changes(&project, &level, step).await };
        let place = load::place(move |t: &mut Self| &mut t.search.logs[i].load);
        load::start_with(self, cx, place, work, move |t, page, cx| {
            let roles = page.changes.iter().flat_map(|c| &c.deltas).map(|d| d.role.clone());
            let roles: Vec<String> = roles.filter(|r| !r.is_empty()).collect();
            t.catalog.update(cx, |c, cx| c.want_roles(roles, cx));
            t.search.logs[i].track.take(&t.ask, page);
        });
    }

    /// Asks again for what failed or was stopped.
    pub fn again(&mut self, cx: &mut Context<Self>) {
        if self.stale.is_some() {
            return self.refresh(cx);
        }
        for log in &mut self.search.logs {
            if log.load.value.error().is_some() {
                log.load = Load::default();
            }
        }
        self.stopped = false;
        self.catalog.update(cx, |c, cx| {
            if !c.above.value.is_busy() && (c.above.get().is_none() || c.above.value.error().is_some()) {
                c.load_above(cx);
            }
        });
        cx.notify();
    }

    /// Reads on, further back.
    pub fn more(&mut self, cx: &mut Context<Self>) {
        self.goal = self.search.visible(&self.ask).len() + ENOUGH;
        self.stopped = false;
        cx.notify();
    }

    /// There is more to read, and nothing stands in the way.
    pub fn can_go_on(&self) -> bool {
        let shown = self.shown();
        let open = |l: &Log| !l.track.done() && l.reached(&self.ask).is_some();
        !self.busy()
            && self.stale.is_none()
            && shown.logs.iter().any(open)
            && !shown.logs.iter().any(|l| open(l) && l.load.value.error().is_some())
    }

    pub fn busy(&self) -> bool {
        self.typing.is_some() || self.search.logs.iter().any(|l| l.load.value.is_busy())
    }

    /// Stops the search and keeps what was found. False when nothing was running.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let busy = self.busy();
        if busy {
            self.typing = None;
            self.stopped = true;
            for log in &mut self.search.logs {
                log.load.cancel();
            }
            if let Some(old) = self.old.take() {
                self.search = old;
            }
            cx.notify();
        }
        busy
    }

    /// Stopped by hand, so only a hand starts it again.
    pub fn halted(&self) -> bool {
        self.stopped
    }

    /// Every level whose log is searched, the project first.
    pub fn levels(&self) -> Vec<Level> {
        self.shown().logs.iter().map(|l| l.track.level.clone()).collect()
    }

    fn shown(&self) -> &Search {
        self.old.as_ref().unwrap_or(&self.search)
    }

    /// When the search began that is shown. Later changes are not in it.
    pub fn read_at(&self) -> Option<OffsetDateTime> {
        self.begun().then(|| self.shown().began)
    }

    /// Something is certain.
    pub fn begun(&self) -> bool {
        self.shown().logs.iter().any(|l| l.reached(&self.ask).is_some())
    }

    /// The newest first, without those that others could still come before.
    pub fn changes(&self) -> Vec<&Change> {
        self.shown().visible(&self.ask)
    }

    pub fn change(&self, id: &str) -> Option<&Change> {
        let mut all = self.shown().logs.iter().flat_map(|l| &l.track.changes);
        all.find(|c| c.id == id)
    }

    /// The change behind a row, and which of its roles the row is about.
    pub fn line(&self, row: &str) -> Option<(&Change, usize)> {
        let (id, place) = row.rsplit_once('#')?;
        Some((self.change(id)?, place.parse().ok()?))
    }

    /// Every reason why the list can lack something.
    pub fn open(&self, cx: &gpui_kit::App) -> [Option<String>; 4] {
        let stale = self.stale.clone().map(|why| {
            let at = self.search.began;
            ("the changes".to_string(), Older { why, at })
        });
        let unread = self.unread(cx);
        let unread = (!unread.is_empty()).then(|| format!("Still being read: {}.", unread.join(", ")));
        let far = self.reached().filter(|_| !self.searched_all());
        [
            older::say(stale.as_slice()),
            self.gap(cx),
            unread,
            far.map(|t| format!("Searched back to {}.", exact(t))),
        ]
    }

    /// The log of the project was refused before anything was found.
    pub fn error(&self) -> Option<&CloudError> {
        let own = self.shown().logs.first()?;
        own.load.value.error().filter(|_| own.reached(&self.ask).is_none())
    }

    pub fn stale(&self) -> Option<(&CloudError, OffsetDateTime)> {
        self.stale.as_ref().map(|e| (e, self.search.began))
    }

    /// Everything in the chosen time was searched, in every log.
    pub fn whole(&self, cx: &gpui_kit::App) -> bool {
        self.gap(cx).is_none() && self.unread(cx).is_empty() && self.searched_all()
    }

    fn searched_all(&self) -> bool {
        self.shown().logs.iter().all(|l| l.track.done())
    }

    fn above<'a>(&self, cx: &'a gpui_kit::App) -> &'a Remote<Vec<cloud_core::iam::access::Reading>> {
        &self.catalog.read(cx).above.value
    }

    /// What is still being read, in words.
    pub fn unread(&self, cx: &gpui_kit::App) -> Vec<String> {
        let busy = self.shown().logs.iter().filter(|l| l.load.value.is_busy());
        let mut all: Vec<String> = busy
            .map(|l| format!("the log of {}", self.phrase(&l.track.level)))
            .collect();
        if matches!(self.above(cx), Remote::Loading) {
            all.push("what is above this project".into());
        }
        all
    }

    /// What was not read, and why.
    pub fn gap(&self, cx: &gpui_kit::App) -> Option<String> {
        let mut said = vec![];
        let zone = crate::ui::local_offset();
        for log in &self.shown().logs {
            let of = self.phrase(&log.track.level);
            let error = log.load.value.error();
            match (log.reached(&self.ask), error) {
                (None, Some(e)) => said.push(format!("The log of {of} could not be read. {}", need(e))),
                (None, None) if !log.load.value.is_busy() => said.push(format!("The log of {of} was not read.")),
                (Some(t), Some(e)) => {
                    let t = at_time(t, zone);
                    said.push(format!(
                        "The log of {of} could not be read further back than {t}. {}",
                        need(e)
                    ));
                }
                _ => {}
            }
        }
        match self.above(cx) {
            Remote::Idle => said.push("What is above this project was not read, so its logs are missing.".into()),
            Remote::Failed(e, None) => said.push(format!(
                "What is above this project could not be found out, so its logs are missing. {}",
                need(e)
            )),
            _ => {}
        }
        (!said.is_empty()).then(|| said.join(" "))
    }

    fn phrase(&self, level: &Level) -> String {
        match level.kind {
            LevelKind::Project => "this project".into(),
            _ => level.phrase(),
        }
    }

    /// Which logs were searched: "this project, the folder A and the organisation B".
    pub fn searched(&self) -> String {
        let all: Vec<String> = self.shown().logs.iter().map(|l| self.phrase(&l.track.level)).collect();
        match all.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, before)) => format!("{} and {last}", before.join(", ")),
            None => String::new(),
        }
    }

    /// How many there are, and how far that goes.
    pub fn total(&self, zone: UtcOffset, cx: &gpui_kit::App) -> String {
        let found = self.changes().len();
        let all = plural(found as i128, "change", "changes");
        let time = format!("in the last {}", self.ask.back.label());
        if self.whole(cx) {
            return match found {
                0 => format!("No changes {time}"),
                _ => format!("{all} {time}"),
            };
        }
        let time = match self.shown().horizon(&self.ask) {
            Some(t) => format!(", searched back to {}", at_time(t, zone)),
            None => format!(" {time}"),
        };
        match found {
            0 => format!("Nothing yet{time}"),
            _ => format!("At least {all}{time}"),
        }
    }

    pub fn reached(&self) -> Option<OffsetDateTime> {
        self.shown().horizon(&self.ask)
    }

    /// The whole question, for the console.
    pub fn filter(&self) -> String {
        let from = self.search.began - time::Duration::days(self.ask.back.days());
        self.ask.filter(from, None)
    }
}

impl Search {
    /// Everything newer than this was found, in all logs that could be read. `None` when they were
    /// read to the end.
    fn horizon(&self, ask: &Ask) -> Option<OffsetDateTime> {
        let open = self.logs.iter().filter(|l| !l.track.done());
        open.filter_map(|l| l.reached(ask)).max()
    }

    fn visible(&self, ask: &Ask) -> Vec<&Change> {
        let far = self.horizon(ask);
        let certain = |c: &&Change| match (c.at, far) {
            (Some(at), Some(far)) => at >= far,
            _ => true,
        };
        let mut ids = HashSet::new();
        let all = self.logs.iter().flat_map(|l| &l.track.changes);
        let mut all: Vec<&Change> = all.filter(certain).filter(|c| ids.insert(&c.id)).collect();
        // One without a time stands first, where it is seen.
        all.sort_by_key(|c| (c.at.is_some(), Reverse(c.at)));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cloud_core::iam::log::Page;
    use time::macros::datetime;

    fn log(level: Level, ids: &[(&str, &str)], ask: &Ask, now: OffsetDateTime, pages: usize) -> Log {
        let entry = |(id, at): &(&str, &str)| Change::read(serde_json::json!({"insertId": id, "timestamp": at}));
        let mut track = Track::new(level, now);
        for i in 0..pages {
            let changes = if i == 0 {
                ids.iter().map(entry).collect()
            } else {
                vec![]
            };
            track.take(ask, Page { changes, next: None });
        }
        Log {
            track,
            load: Load::default(),
        }
    }

    #[test]
    fn what_others_could_still_come_before_waits() {
        let now = datetime!(2026-12-27 12:00 UTC);
        let ask = Ask {
            back: Back::All,
            ..Ask::default()
        };
        // The project was read further back than the folder.
        let folder = Level {
            kind: LevelKind::Folder,
            id: "1".into(),
            name: None,
        };
        let project = Level::project("p");
        let of_project = [("new", "2026-12-27T10:00:00Z"), ("old", "2026-12-17T10:00:00Z")];
        let of_folder = [("between", "2026-12-27T11:00:00Z")];
        let ids = |s: &Search| {
            s.visible(&ask)
                .iter()
                .map(|c| c.id.split('|').nth(1).unwrap().to_string())
                .collect::<Vec<_>>()
        };
        let first = log(project, &of_project, &ask, now, 2);
        let mut search = Search {
            began: now,
            logs: vec![first, log(folder.clone(), &of_folder, &ask, now, 1)],
        };
        assert_eq!(
            ids(&search),
            ["between", "new"],
            "the folder could still have some before the old one"
        );
        search.logs[1] = log(folder, &of_folder, &ask, now, 2);
        assert_eq!(ids(&search), ["between", "new", "old"]);
    }
}

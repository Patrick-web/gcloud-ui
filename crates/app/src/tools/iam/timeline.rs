//! The search in the logs of the project and of what is above it. Nothing here draws.

use super::catalog::Catalog;
use super::catalog::unread_level;
use super::known::{Known, Pasts};
use super::older::{self, Older};
use super::state::need;
use crate::clock;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::access::Report;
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
/// So many names of roles go into one question at most. Google takes no question of any length.
const NAMED: usize = 100;
/// Google allows sixty questions a minute, so not every letter is one.
const PAUSE: Duration = Duration::from_millis(450);

struct Log {
    track: Track,
    load: Load<()>,
    /// What earlier searches found, while this one has no answer or when it could not be finished.
    known: Option<Known>,
    /// It was looked for before the first answer.
    looked: bool,
}

impl Log {
    /// How far back is certain. `None` when nothing is.
    fn reached(&self, ask: &Ask) -> Option<OffsetDateTime> {
        let known = self.known.as_ref().and_then(|k| k.reached);
        known.or_else(|| self.track.reached(ask))
    }

    fn done(&self) -> bool {
        self.track.done() || self.known.as_ref().is_some_and(|k| k.done)
    }

    fn earlier(&self) -> &[Change] {
        self.known.as_ref().map_or(&[], |k| &k.changes)
    }
}

fn and(all: &[String]) -> String {
    older::and(&all.iter().map(String::as_str).collect::<Vec<_>>())
}

/// "log of this project", "logs of this project and the folder A".
fn logs(all: &[String]) -> String {
    let word = if all.len() == 1 { "log" } else { "logs" };
    format!("{word} of {}", and(all))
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
    /// What was read before, for when it can't be read again.
    pasts: Pasts,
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
            pasts: Pasts::default(),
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
                // And the titles of roles, by which somebody searches.
                cx.observe(&catalog, |this, _, cx| {
                    if this.typing.is_none() {
                        this.look_for(this.ask.clone(), cx);
                    }
                    cx.notify();
                }),
            ],
            catalog,
        };
        this.ask.roles = this.named(&this.ask.text, cx);
        this.begin(cx);
        this
    }

    /// Searches from the beginning.
    fn begin(&mut self, cx: &mut Context<Self>) {
        self.search = Search {
            began: clock::now(),
            logs: vec![],
        };
        (self.goal, self.stopped) = (ENOUGH, false);
        self.advance(cx);
        cx.notify();
    }

    /// Before a search gives way to another one.
    fn remember(&mut self) {
        for log in &self.search.logs {
            self.pasts.note(&self.ask, self.search.began, &log.track);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.remember();
        // A search that found nothing out yet is not worth keeping.
        if self.old.is_none() && (self.begun() || !self.changes().is_empty()) {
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

    /// The roles whose titles hold every word of this text, the shortest titles first. A role
    /// whose name holds them as well is found without this.
    fn named(&self, text: &str, cx: &gpui_kit::App) -> Vec<String> {
        let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return vec![];
        }
        let holds = |text: &str| words.iter().all(|w| text.to_lowercase().contains(w));
        let roles = self.catalog.read(cx).eye().roles.iter();
        let mut found: Vec<(usize, &String)> = roles
            .filter_map(|(name, role)| role.as_ref().ok().map(|role| (name, &role.title)))
            .filter(|(name, title)| holds(title) && !holds(name))
            .map(|(name, title)| (title.len(), name))
            .collect();
        found.sort();
        found.into_iter().take(NAMED).map(|(_, name)| name.clone()).collect()
    }

    fn look_for(&mut self, mut ask: Ask, cx: &mut Context<Self>) {
        self.typing = None;
        ask.roles = self.named(&ask.text, cx);
        if self.ask != ask {
            self.remember();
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

    /// Ends a refresh, and fills up what could not be read, or not yet, with what is known of it.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let mut found = false;
        for log in &mut self.search.logs {
            let (busy, nothing) = (log.load.value.is_busy(), log.track.reached(&self.ask).is_none());
            let broken = !busy && (log.load.value.error().is_some() || (self.stopped && nothing));
            // A refresh still shows what was there.
            let early = busy && nothing && !log.looked && self.old.is_none();
            log.looked |= early;
            if (broken || early) && log.known.is_none() {
                log.known = self.pasts.of(&self.ask, self.search.began, &log.track);
                found |= log.known.is_some();
            }
        }
        if (self.old.is_some() && !self.busy() && self.old.take().is_some()) || found {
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
                    known: None,
                    looked: false,
                }),
            }
        }
        let far = self.search.horizon(&self.ask);
        let enough = self.search.visible(&self.ask).len() >= self.goal;
        for i in 0..self.search.logs.len() {
            let log = &self.search.logs[i];
            // What is known from before is no reason not to ask.
            let reached = log.track.reached(&self.ask);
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
            let log = &mut t.search.logs[i];
            log.track.take(&t.ask, page);
            if log.track.reached(&t.ask).is_some() {
                // What was known only stood in for this.
                log.known = None;
            }
        });
    }

    /// Asks again for what failed or was stopped.
    pub fn again(&mut self, cx: &mut Context<Self>) {
        // What is known stays on screen until there is an answer.
        if self.search.logs.iter().any(|l| l.known.is_some()) {
            self.refresh(cx);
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
        let open = |l: &Log| !l.done() && l.reached(&self.ask).is_some();
        !self.busy()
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
            self.remember();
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

    /// When the oldest part was read of what is shown. Later changes are not in it.
    pub fn read_at(&self) -> Option<OffsetDateTime> {
        let shown = self.shown();
        let known = shown.logs.iter().filter_map(|l| Some(l.known.as_ref()?.at));
        let oldest = known.chain([shown.began]).min();
        oldest.filter(|_| self.begun())
    }

    /// Something is certain, or known from before.
    pub fn begun(&self) -> bool {
        let logs = &self.shown().logs;
        logs.iter().any(|l| l.known.is_some() || l.reached(&self.ask).is_some())
    }

    /// The newest first, without those that others could still come before.
    pub fn changes(&self) -> Vec<&Change> {
        self.shown().visible(&self.ask)
    }

    pub fn change(&self, id: &str) -> Option<&Change> {
        let mut all = self
            .shown()
            .logs
            .iter()
            .flat_map(|l| l.track.changes.iter().chain(l.earlier()));
        all.find(|c| c.id == id)
    }

    /// The change behind a row, and which of its roles the row is about.
    pub fn line(&self, row: &str) -> Option<(&Change, usize)> {
        let (id, place) = row.rsplit_once('#')?;
        Some((self.change(id)?, place.parse().ok()?))
    }

    /// Every reason why the list can lack something.
    pub fn open(&self, cx: &gpui_kit::App) -> [Option<String>; 4] {
        let unread = self.unread(cx);
        let unread = (!unread.is_empty()).then(|| format!("Still being read: {}.", unread.join(", ")));
        let unread = unread
            .into_iter()
            .chain(self.meanwhile())
            .reduce(|a, b| format!("{a} {b}"));
        let far = self.reached().filter(|_| !self.searched_all());
        [
            older::say(&self.older()),
            self.gap(cx),
            unread,
            far.map(|t| format!("Searched back to {}.", exact(t))),
        ]
    }

    /// The log of the project was refused, and nothing was ever read of any.
    pub fn error(&self) -> Option<&CloudError> {
        let own = self.shown().logs.first()?;
        own.load.value.error().filter(|_| !self.begun() && !self.pasts.any())
    }

    /// What is on screen while the logs are asked, when it is from before.
    pub fn meanwhile(&self) -> Option<String> {
        let busy = self.shown().logs.iter().filter(|l| l.load.value.is_busy());
        let known = busy.filter_map(|l| l.known.as_ref()).filter(|k| !k.changes.is_empty());
        let at = known.map(|k| k.at).min()?;
        let at = at_time(at, crate::ui::local_offset());
        Some(format!(
            "Until then you see what was read before, at the latest on {at}."
        ))
    }

    /// The logs that could not be read again. What is shown of them is from before.
    pub fn older(&self) -> Vec<(String, Older)> {
        let logs = &self.shown().logs;
        let older = |l: &Log| {
            let known = l.known.as_ref().filter(|k| k.reached.is_some())?;
            let why = l.load.value.error()?.clone();
            let name = format!("the changes in the log of {}", self.phrase(&l.track.level));
            Some((name, Older { why, at: known.at }))
        };
        let mut all: Vec<_> = logs.iter().filter_map(older).collect();
        if all.len() > 1 && all.len() == logs.len() {
            all.iter_mut().for_each(|(name, _)| *name = "the changes".into());
        }
        all
    }

    /// Everything in the chosen time was searched, in every log.
    pub fn whole(&self, cx: &gpui_kit::App) -> bool {
        self.gap(cx).is_none() && self.unread(cx).is_empty() && self.searched_all()
    }

    fn searched_all(&self) -> bool {
        self.shown().logs.iter().all(Log::done)
    }

    fn above<'a>(&self, cx: &'a gpui_kit::App) -> &'a Remote<Vec<cloud_core::iam::access::Reading>> {
        &self.catalog.read(cx).above.value
    }

    /// The logs that no search could open, for the panel and the message for an admin.
    pub fn report(&self) -> Report {
        let logs = self.shown().logs.iter();
        let places = logs.filter_map(|log| {
            let e = log.load.value.error().filter(|_| log.reached(&self.ask).is_none())?;
            Some(unread_level(&log.track.level, e))
        });
        Report {
            what: "the changes",
            places: places.collect(),
        }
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
        // Several logs mostly fail for one reason, which is said once.
        let mut refused: Vec<(String, Vec<String>)> = vec![];
        let mut before: Vec<(String, OffsetDateTime)> = vec![];
        let zone = crate::ui::local_offset();
        for log in &self.shown().logs {
            let of = self.phrase(&log.track.level);
            let error = log.load.value.error();
            let known = log.known.as_ref().filter(|_| !log.load.value.is_busy());
            if known.is_some() && log.done() && error.is_some() {
                // It is only older, and that is said as such.
                continue;
            }
            if let Some(known) = known.filter(|k| k.reached.is_none() || error.is_none()) {
                before.push((of.clone(), known.at));
            }
            match (log.reached(&self.ask), error) {
                (None, Some(e)) => match refused.iter_mut().find(|(why, _)| *why == need(e)) {
                    Some((_, all)) => all.push(of),
                    None => refused.push((need(e), vec![of])),
                },
                (Some(t), Some(_)) if known.is_some_and(|k| k.reached.is_some()) => said.push(format!(
                    "The log of {of} was read no further back than {}.",
                    at_time(t, zone)
                )),
                (Some(t), Some(e)) => {
                    let t = at_time(t, zone);
                    said.push(format!(
                        "The log of {of} could not be read further back than {t}. {}",
                        need(e)
                    ));
                }
                (_, None) if !log.load.value.is_busy() && (known.is_some() || log.reached(&self.ask).is_none()) => {
                    said.push(format!("The log of {of} was not read."));
                }
                _ => {}
            }
        }
        let refused = refused.iter();
        said.extend(refused.map(|(why, all)| format!("The {} could not be read. {why}", logs(all))));
        if let Some(at) = before.iter().map(|(_, at)| *at).min() {
            let all: Vec<String> = before.into_iter().map(|(of, _)| of).collect();
            said.push(format!(
                "What is shown of the {} is from {}, and more may match.",
                logs(&all),
                at_time(at, zone)
            ));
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
        and(&all)
    }

    /// How many there are, and how far that goes.
    pub fn total(&self, zone: UtcOffset, cx: &gpui_kit::App) -> String {
        // What the list shows: an entry of the log that gave two roles is two changes.
        let found: usize = self.changes().iter().map(|c| c.lines()).sum();
        // A search never looks like all there is.
        let (one, more) = match self.ask.narrow() {
            true => ("matching change", "matching changes"),
            false => ("change", "changes"),
        };
        let all = plural(found as i128, one, more);
        let time = format!("in the last {}", self.ask.back.label());
        if self.whole(cx) {
            return match found {
                0 if !self.older().is_empty() => format!("No {more} in what was read"),
                0 => format!("No {more} {time}"),
                _ => format!("{all} {time}"),
            };
        }
        let time = match self.shown().horizon(&self.ask) {
            Some(t) => format!(", searched back to {}", at_time(t, zone)),
            None => format!(" {time}"),
        };
        match found {
            // "Yet" would promise more, beside what says that there is none.
            0 if self.gap(cx).is_some() => format!("No {more} in what was read"),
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
        let open = self.logs.iter().filter(|l| !l.done());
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
        // What was on screen before stays, wherever the search is.
        let known = self.logs.iter().flat_map(Log::earlier);
        let all = all.filter(certain).chain(known);
        let mut all: Vec<&Change> = all.filter(|c| ids.insert(&c.id)).collect();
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
            known: None,
            looked: false,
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

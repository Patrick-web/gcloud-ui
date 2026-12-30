//! Every upload, download, copy, move and delete of one project, and the strip that shows them.
//! They go on while other folders, tools and projects are looked at.

use super::ask::typed_for;
use super::catalog::{Catalog, api};
use super::jobs::{Numbers, Outcome, Speed, Stage, Verb, grouped, is_folder, is_left, keep_both, there_now};
use super::undo::Undo;
use super::upload::file_line;
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::facts::Fact;
use crate::ui::files::{FileLine, Stills};
use crate::ui::prompt::Confirm;
use crate::ui::text::{TEXT, measure, middle};
use crate::ui::tokens::{TextStyle as _, height, space};
use crate::ui::{self, notice};
use cloud_core::CloudError;
use cloud_core::format::{bytes, plural};
use cloud_core::storage::place::{leaf, together};
use cloud_core::storage::{Object, kind, words};
use cloud_gcp::storage::jobs::{Existing, Here, Meter, Work, run};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Context, Entity, EventEmitter, Rems, Role, SharedString, Task, TestSupportExt as _, Window,
    div, rems,
};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const BAR: Rems = rems(8.);
/// The file in a line that says why it failed.
const NAME: Rems = rems(28.5);
/// Those lines start where the name above them does, after its icon.
const BELOW_THE_NAME: Rems = rems(2.75);
/// More of them scroll.
const SOME_LINES: Rems = rems(8.);

pub enum TransfersEvent {
    /// Files of these buckets may be other ones now.
    Changed {
        buckets: Vec<String>,
        /// The selected files went, or have these names now.
        gone: Option<Vec<String>>,
    },
}

type Prepare = Pin<Box<dyn Future<Output = Result<Vec<Work>, CloudError>> + Send>>;

/// What is asked of a new job.
pub struct Order {
    pub verb: Verb,
    /// "invoices", or "3 files".
    pub what: String,
    /// Lists the files first, counting them in the meter.
    pub prepare: Box<dyn FnOnce(Arc<Meter>) -> Prepare>,
    pub buckets: Vec<String>,
    /// The new names of renamed rows.
    pub becomes: Vec<String>,
    /// Shown in the Finder, or opened, when all of it worked.
    pub folder: Option<PathBuf>,
}

struct Job {
    id: u64,
    verb: Verb,
    what: String,
    buckets: Vec<String>,
    becomes: Vec<String>,
    folder: Option<PathBuf>,
    stage: Stage,
    meter: Arc<Meter>,
    counted: Arc<AtomicBool>,
    speed: Speed,
    began: Instant,
    outcome: Outcome,
    /// When its first file can have gone.
    since: OffsetDateTime,
    undo: Option<Rc<Undo>>,
    /// The files that need a decision are listed.
    open: bool,
    activity: Option<u64>,
    task: Option<Task<()>>,
}

impl Job {
    fn title(&self) -> String {
        let verb = match self.stage.is_over() {
            true => self.verb.done(),
            false => self.verb.doing(),
        };
        match (
            self.stage.is_over(),
            self.outcome.is_clean() && self.stage == Stage::Ended,
        ) {
            (true, false) => format!("{} {}", self.verb.plain(), self.what),
            _ => format!("{verb} {}", self.what),
        }
    }

    fn numbers(&self) -> Numbers {
        Numbers::of(&self.meter)
    }

    fn undo(&self) -> Option<&Rc<Undo>> {
        self.undo.as_ref().filter(|u| self.stage.is_over() && u.is_open())
    }

    fn text(&self) -> String {
        let said = self.result();
        match self.undo() {
            // The title says it already.
            Some(undo) if said == "Done" => undo.text(),
            Some(undo) => format!("{said}. {}", undo.text()),
            None => said,
        }
    }

    fn result(&self) -> String {
        let n = self.numbers();
        if !self.stage.is_over() && self.meter.held.load(Relaxed) {
            return "Waits for your answer".into();
        }
        match self.stage {
            Stage::Counting if n.files == 0 => "Looking for the files".into(),
            Stage::Counting => format!("{} found so far", plural(n.files, "file", "files")),
            Stage::Running => n.progress(self.speed.now()),
            Stage::Stopped => self.outcome.summary(self.verb, true),
            Stage::Ended if self.outcome.is_clean() => self.outcome.amount(&self.what),
            Stage::Ended => self.outcome.summary(self.verb, false),
        }
    }
}

pub struct Transfers {
    project: String,
    jobs: Vec<Job>,
    next: u64,
    catalog: Entity<Catalog>,
    window: AnyWindowHandle,
    ticking: Option<Task<()>>,
}

impl EventEmitter<TransfersEvent> for Transfers {}

impl Transfers {
    pub fn new(project: String, catalog: Entity<Catalog>, window: &Window) -> Self {
        Self {
            project,
            jobs: vec![],
            next: 1,
            catalog,
            window: window.window_handle(),
            ticking: None,
        }
    }

    pub(super) fn project(&self) -> &str {
        &self.project
    }

    /// It is being restored, so nothing of it is left to bring back.
    pub(super) fn forget(&mut self, undo: &Rc<Undo>) {
        let same = |j: &&mut Job| j.undo.as_ref().is_some_and(|u| Rc::ptr_eq(u, undo));
        if let Some(job) = self.jobs.iter_mut().find(same) {
            job.undo = None;
            job.outcome.removed.clear();
        }
    }

    /// What a job deleted can come back, as far as the bucket keeps it.
    fn may_undo(&mut self, id: u64, cx: &mut Context<Self>) {
        let about = self.about(id, cx);
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return;
        };
        let removed = &job.outcome.removed;
        let name = removed.first().map(|(at, _)| at.bucket.clone()).unwrap_or_default();
        let whole = job.stage == Stage::Ended && job.outcome.is_clean() && job.outcome.done == removed.len();
        let what = whole.then_some(job.what.as_str());
        job.undo = Undo::of(removed, what, self.catalog.read(cx).bucket(&name), job.since, about);
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }

    fn going(&self) -> impl Iterator<Item = &Job> {
        self.jobs.iter().filter(|j| !j.stage.is_over())
    }

    /// One line for each job that would be stopped by quitting.
    pub fn running(&self) -> Vec<String> {
        self.going().map(|j| format!("{}: {}", j.title(), j.text())).collect()
    }

    /// The same for jobs that change something in a bucket.
    pub fn changing(&self) -> Vec<String> {
        let all = self.going().filter(|j| j.verb.changes());
        all.map(|j| match j.numbers().files {
            0 => j.title(),
            n => format!("{}: {}", j.title(), plural(n, "file", "files")),
        })
        .collect()
    }

    /// Begins no other file until it is let go again. The few that are being changed now go through.
    pub fn hold_changes(&mut self, hold: bool, cx: &mut Context<Self>) {
        let all = self.going().filter(|j| j.verb.changes());
        all.for_each(|j| j.meter.held.store(hold, Relaxed));
        cx.notify();
    }

    pub fn start(&mut self, order: Order, cx: &mut Context<Self>) {
        // What went well has been seen.
        self.jobs.retain(|j| !(j.stage == Stage::Ended && j.outcome.is_clean()));
        let id = self.next;
        self.next += 1;
        self.jobs.push(Job {
            id,
            verb: order.verb,
            what: order.what,
            buckets: order.buckets,
            becomes: order.becomes,
            folder: order.folder,
            stage: Stage::Counting,
            meter: Arc::default(),
            counted: Arc::default(),
            speed: Speed::default(),
            began: Instant::now(),
            outcome: Outcome::default(),
            since: OffsetDateTime::now_utc(),
            undo: None,
            open: false,
            activity: None,
            task: None,
        });
        self.go(id, order.prepare, false, cx);
    }

    /// `replace` is about files on this Mac.
    fn go(&mut self, id: u64, prepare: Box<dyn FnOnce(Arc<Meter>) -> Prepare>, replace: bool, cx: &mut Context<Self>) {
        let api = api(cx);
        let home = (self.project.clone(), super::ID);
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return;
        };
        let meter: Arc<Meter> = Arc::default();
        let counted: Arc<AtomicBool> = Arc::default();
        (job.meter, job.counted) = (meter.clone(), counted.clone());
        (job.stage, job.began, job.speed) = (Stage::Counting, Instant::now(), Speed::default());
        job.activity = Some(AppState::start_activity(cx, job.title(), Some(home)));
        let files = prepare(meter.clone());
        let call = AppState::cloud(cx).runtime.run(async move {
            let work = files.await?;
            counted.store(true, Relaxed);
            run(api, work, replace, meter).await
        });
        job.task = Some(cx.spawn(async move |this, cx| {
            let result = call.await;
            this.update(cx, |this, cx| this.ended(id, result.err(), cx)).ok();
        }));
        self.tick(cx);
        cx.notify();
    }

    /// Moves the numbers on screen while something runs.
    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.ticking.is_some() {
            return;
        }
        self.ticking = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                let more = this.update(cx, |this, cx| {
                    let more = this.look(cx);
                    if !more {
                        this.ticking = None;
                    }
                    more
                });
                if !more.unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    fn look(&mut self, cx: &mut Context<Self>) -> bool {
        let mut any = false;
        for job in self.jobs.iter_mut().filter(|j| !j.stage.is_over()) {
            any = true;
            if job.counted.load(Relaxed) {
                if job.stage == Stage::Counting {
                    (job.stage, job.began) = (Stage::Running, Instant::now());
                }
                let n = job.numbers();
                job.speed.add(job.began.elapsed(), n.measured());
                if let Some(a) = job.activity {
                    AppState::set_activity_progress(cx, a, n.part());
                }
            }
        }
        cx.notify();
        any
    }

    fn ended(&mut self, id: u64, error: Option<CloudError>, cx: &mut Context<Self>) {
        let on_screen = AppState::is_on_screen(cx, &self.project, super::ID);
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return;
        };
        let n = job.numbers();
        job.stage = Stage::Ended;
        job.task = None;
        job.outcome.add(job.meter.report(), n.bytes_done);
        job.outcome.error = error;
        self.may_undo(id, cx);
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return;
        };
        job.open = !job.outcome.is_clean() && job.outcome.error.is_none();
        if let Some(a) = job.activity.take() {
            AppState::end_activity(cx, a);
        }
        if let Some(e) = job.outcome.trouble().cloned() {
            AppState::report::<()>(cx, &Err(e));
        }
        let clean = job.outcome.is_clean();
        if job.verb == Verb::Open && clean {
            if let Some(path) = &job.folder {
                cx.open_with_system(path);
            }
            self.jobs.retain(|j| j.id != id);
        } else if !on_screen {
            // Nobody sees the strip.
            let undo = job.undo().cloned();
            let text = match (clean, &undo) {
                (true, None) => job.title(),
                (true, Some(undo)) => format!("{}. {}", job.title(), undo.text()),
                (false, _) => format!("{}: {}", job.title(), job.text()),
            };
            let text = match AppState::settings(cx).last_project.as_ref() == Some(&self.project) {
                true => text,
                false => format!("{text}. In {}", self.project),
            };
            let (window, about, view) = (self.window, self.about(id, cx), cx.entity());
            cx.defer(move |cx| {
                window
                    .update(cx, |_, window, cx| match (undo, clean) {
                        (Some(undo), _) => {
                            let tone = if clean { Tone::Good } else { Tone::Warning };
                            let run = move |window: &mut Window, cx: &mut App| {
                                view.update(cx, |this, cx| this.undo(undo.clone(), window, cx));
                            };
                            notice::offer(about, (tone, text), ("Restore", run), window, cx);
                        }
                        (None, true) => notice::done(text, window, cx),
                        (None, false) => notice::important_about(about, text, window, cx),
                    })
                    .ok();
            });
        }
        self.tell(id, cx);
        cx.notify();
    }

    /// By which the message about a job is found again.
    fn about(&self, id: u64, cx: &mut Context<Self>) -> SharedString {
        format!("job-{}-{id}", cx.entity_id()).into()
    }

    fn tell(&self, id: u64, cx: &mut Context<Self>) {
        let job = self.jobs.iter().find(|j| j.id == id && j.verb.changes());
        if let Some(job) = job {
            // After a rename that was refused, the file still has its old name and stays selected.
            let gone = matches!(job.verb, Verb::Delete | Verb::Move | Verb::Rename) && job.outcome.done > 0;
            cx.emit(TransfersEvent::Changed {
                buckets: job.buckets.clone(),
                gone: gone.then(|| job.becomes.clone()),
            });
        }
    }

    /// Dropping the work closes its connections and removes half files.
    fn stop(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id && !j.stage.is_over()) {
            job.task = None;
            job.stage = Stage::Stopped;
            let mut report = job.meter.report();
            // Files that were in the middle do not count.
            report.failed.clear();
            job.outcome.add(report, 0);
            if let Some(a) = job.activity.take() {
                AppState::end_activity(cx, a);
            }
        }
        self.may_undo(id, cx);
        self.tell(id, cx);
        cx.notify();
    }

    pub fn stop_all(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self.going().map(|j| j.id).collect();
        ids.into_iter().for_each(|id| self.stop(id, cx));
    }

    /// False when nothing was left to stop.
    pub fn stop_changes(&mut self, cx: &mut Context<Self>) -> bool {
        let ids: Vec<u64> = self.going().filter(|j| j.verb.changes()).map(|j| j.id).collect();
        ids.iter().for_each(|id| self.stop(*id, cx));
        !ids.is_empty()
    }

    /// Goes on with a part of the files: the ones that failed, or whose names exist.
    fn again(&mut self, id: u64, work: Vec<Work>, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            job.open = false;
        }
        // What it said about the last try is over.
        let (window, about) = (self.window, self.about(id, cx));
        cx.defer(move |cx| {
            window
                .update(cx, |_, window, cx| notice::settled(about, window, cx))
                .ok();
        });
        self.go(id, Box::new(move |_| Box::pin(async move { Ok(work) })), false, cx);
    }

    /// True when this job may go on now. It only began while editing was on.
    fn may_go_on(
        &self,
        id: u64,
        again: impl Fn(&mut Self, u64, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.jobs.iter().any(|j| j.id == id && j.verb.changes()) {
            return true;
        }
        let view = cx.weak_entity();
        let again = move |window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| again(this, id, window, cx)).ok();
        };
        questions::may_change(&self.project, again, window, cx)
    }

    fn ask_replace(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if !self.may_go_on(id, Self::ask_replace, window, cx) {
            return;
        }
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return;
        };
        // Exactly what the question shows may go, also when it is another file than at first.
        for e in &mut job.outcome.existing {
            e.here = e.work.on_this_mac().and_then(Here::at);
        }
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else {
            return;
        };
        let there: Vec<&Existing> = job.outcome.existing.iter().filter(|e| e.there.is_some()).collect();
        let mine: Vec<&Path> = job
            .outcome
            .existing
            .iter()
            .filter(|e| !is_folder(e))
            .filter_map(|e| e.work.on_this_mac())
            .collect();
        if !mine.is_empty() {
            return self.ask_replace_here(id, &mine, window, cx);
        }
        // None is known for those that went away meanwhile.
        let Some(bucket) = there.first().and_then(|e| e.work.into_bucket()) else {
            self.existing(id, true, cx);
            return;
        };
        let known = self.catalog.read(cx).bucket(bucket);
        let after = words::after_replace(known, there.len());
        let lost = there_now(there.iter().filter_map(|e| e.there.as_ref()), ui::local_offset());
        let names: Vec<String> = there.iter().map(|e| e.work.goes_to()).collect();
        let files = there.iter().zip(&names);
        let lines = files.map(|(e, name)| (name.clone(), e.there.as_ref().map(|o| o.size)));
        let (what, place, lines) = about(lines.collect());
        let is_final = words::is_final(known);
        let production = AppState::settings(cx).is_production(&self.project);
        let mut question = Confirm::new(format!("Replace {what}?"), "Replace")
            .fact("In", place)
            .files(lines, there.len());
        question = match is_final {
            true => question.danger().warning(after),
            false => question.text(after),
        };
        question = lost.into_iter().fold(question, |q, lost| q.fact("There now", lost));
        if is_final && production {
            question = question.typed(typed_for(bucket, &names));
        }
        let view = cx.weak_entity();
        let done = move |_: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| this.existing(id, true, cx)).ok();
        };
        question.ask(done, window, cx);
    }

    /// Files on this Mac have no older versions.
    fn ask_replace_here(&self, id: u64, files: &[&Path], window: &mut Window, cx: &mut Context<Self>) {
        let there: Vec<Object> = files.iter().filter_map(|path| on_disk(path)).collect();
        let sizes = there.iter().map(|o| Some(o.size));
        let names = files.iter().map(|path| path.display().to_string());
        let (what, place, lines) = about(names.zip(sizes).collect());
        let after = match files.len() {
            1 => cloud_core::platform::on_mac(
                "The file on this Mac goes for good.",
                "The file on this computer goes for good.",
            ),
            _ => cloud_core::platform::on_mac(
                "The files on this Mac go for good.",
                "The files on this computer go for good.",
            ),
        };
        let question = Confirm::new(format!("Replace {what} on {}?", cloud_core::platform::HERE), "Replace")
            .danger()
            .warning(after)
            .fact("In", place)
            .files(lines, files.len());
        let lost = there_now(there.iter(), ui::local_offset());
        let question = lost.into_iter().fold(question, |q, lost| q.fact("There now", lost));
        let view = cx.weak_entity();
        let done = move |_: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| this.existing(id, true, cx)).ok();
        };
        question.ask(done, window, cx);
    }

    fn ask_again(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        // Switching editing on says nothing about these files: then they are named once more.
        if !self.may_go_on(id, Self::ask_once_more, window, cx) {
            return;
        }
        // Time has passed since the move was asked about, and now a file goes for good.
        let job = self.jobs.iter().find(|j| j.id == id);
        let removes = job.is_some_and(|j| j.outcome.repeatable().any(|(w, _)| is_left(w)));
        match removes && AppState::settings(cx).is_production(&self.project) {
            true => self.ask_once_more(id, window, cx),
            false => self.try_failed(id, cx),
        }
    }

    fn ask_once_more(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.jobs.iter().find(|j| j.id == id) else {
            return;
        };
        let failed: Vec<&Work> = job.outcome.repeatable().map(|(w, _)| w).collect();
        let verb = job.verb.plain();
        let action = verb.split(' ').next().unwrap_or(verb);
        let ends: Vec<String> = failed.iter().map(|w| w.goes_to()).collect();
        let starts: Vec<String> = failed
            .iter()
            .zip(&ends)
            .map(|(w, end)| match w {
                Work::Copy { at, object, .. } | Work::Download { at, object, .. } => {
                    format!("gs://{}/{}", at.bucket, object.name)
                }
                Work::Upload { from, .. } => from.display().to_string(),
                Work::Finish { .. } | Work::Delete { .. } | Work::Restore { .. } => end.clone(),
            })
            .collect();
        let sizes = failed.iter().map(|w| match w {
            Work::Upload { size, .. } => Some(*size),
            _ => w.object().map(|o| o.size),
        });
        let size = sizes.clone().flatten().sum::<u64>();
        let (what, from, lines) = about(starts.iter().cloned().zip(sizes).collect());
        // The second half of a move: the copies are there.
        let left = failed.iter().filter(|w| is_left(w)).count();
        let mut question = match left == failed.len() {
            true => {
                let (what, text) = match left {
                    1 => (
                        format!("the old {what}"),
                        "The copy is made already. Only the old file is removed.",
                    ),
                    n => (
                        plural(n as i128, "old file", "old files"),
                        "The copies are made already. Only the old files are removed.",
                    ),
                };
                Confirm::new(format!("Remove {what}?"), "Remove").danger().text(text)
            }
            false => Confirm::new(format!("{verb} {what}?"), action),
        };
        if left > 0 && left < failed.len() {
            question = question.text(format!(
                "{} copied already: there only the old file is removed.",
                match left {
                    1 => "1 is".to_string(),
                    n => format!("{n} are"),
                }
            ));
        }
        question = question.fact("From", from);
        let class = failed.iter().find_map(|w| match w {
            Work::Copy { to, .. } => to.class.as_deref(),
            _ => None,
        });
        if let Some(class) = class {
            question = question.fact("New class", words::class(class));
        } else if starts != ends {
            question = question.fact("To", place(together(ends.iter().map(String::as_str))));
            if let ([start], [end]) = (&starts[..], &ends[..])
                && leaf(start) != leaf(end)
            {
                question = question.fact("New name", leaf(end).to_string());
            }
        }
        question = question.fact("Size", bytes(size)).files(lines, failed.len());
        if job.verb == Verb::Delete {
            let bucket = job.buckets.first().map_or("", String::as_str);
            let live = failed.iter().filter_map(|w| w.object()).all(Object::is_live);
            let known = self.catalog.read(cx).bucket(bucket);
            let undo = known.and_then(if live { words::undo } else { words::undo_version });
            question = match (undo, known) {
                (Some(undo), _) => question.fact("Undo", undo),
                (None, Some(_)) if live => question.warning(words::GONE),
                (None, Some(_)) => question.warning("This cannot be undone."),
                (None, None) => question.warning(words::UNKNOWN),
            }
            .danger();
            if AppState::settings(cx).is_production(&self.project) {
                question = question.typed(typed_for(bucket, &ends));
            }
        }
        let view = cx.weak_entity();
        let done = move |_: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| this.try_failed(id, cx)).ok();
        };
        question.ask(done, window, cx);
    }

    fn try_failed(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            let work = job.outcome.take_repeatable();
            self.again(id, work, cx);
        }
    }

    fn existing(&mut self, id: u64, replace: bool, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            let found = std::mem::take(&mut job.outcome.existing);
            let work = match replace {
                true => {
                    let (folders, files) = found.into_iter().partition(is_folder);
                    job.outcome.existing = folders;
                    files.into_iter().map(Existing::replacing).collect()
                }
                false => keep_both(found.into_iter().map(|e| e.work).collect()),
            };
            self.again(id, work, cx);
        }
    }

    fn skip(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            job.outcome.existing.clear();
            job.open = !job.outcome.failed.is_empty();
            if job.outcome.is_clean() && job.outcome.done == 0 {
                self.jobs.retain(|j| j.id != id);
            }
        }
        cx.notify();
    }

    fn clear(&mut self, id: u64, cx: &mut Context<Self>) {
        self.jobs.retain(|j| j.id != id);
        cx.notify();
    }

    pub fn clear_finished(&mut self, cx: &mut Context<Self>) {
        self.jobs.retain(|j| !j.stage.is_over());
        cx.notify();
    }

    pub fn has_finished(&self) -> bool {
        self.jobs.iter().any(|j| j.stage.is_over())
    }

    // Drawing

    fn button(
        &self,
        name: &str,
        job: &Job,
        label: &'static str,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, u64, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        let id = job.id;
        Button::new(ui::id(format!("{name}-{id}")))
            .fitted()
            .outline()
            .label(label)
            .on_click(cx.listener(move |this, _, window, cx| run(this, id, window, cx)))
    }

    fn render_job(&self, job: &Job, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let over = job.stage.is_over();
        let (icon, colour) = match (job.stage, job.outcome.is_clean()) {
            (Stage::Ended, true) => (Some(IconName::CircleCheck), theme.success),
            (Stage::Ended, false) => (Some(IconName::TriangleAlert), theme.warning),
            (Stage::Stopped, _) => (Some(IconName::CircleX), muted),
            _ => (None, muted),
        };
        let text = job.text();
        let title = job.title();
        let short = {
            let mut wide = measure(&theme.font_family, TEXT, cx);
            let mut buffer = [0; 4];
            // Measured a little narrow: the title is bolder.
            middle(&title, 32., |c| wide(c.encode_utf8(&mut buffer)) * 1.06)
        };
        let label = format!("{title}: {text}");
        let line = h_flex()
            .id(ui::id(format!("transfer-{}", job.id)))
            .test_support()
            .role(Role::Status)
            .aria_label(label)
            .min_h(height::row())
            .px(space::MD)
            .py(space::XS)
            .gap(space::MD)
            .text_body()
            .child(match icon {
                Some(icon) => Icon::new(icon)
                    .small()
                    .flex_none()
                    .text_color(colour)
                    .into_any_element(),
                None => Spinner::new().small().into_any_element(),
            })
            .child(
                // Below each other where there is no room beside each other.
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .gap_x(space::MD)
                    .child(div().max_w_full().truncate().text_label().child(short))
                    .when(job.stage == Stage::Running, |row| {
                        let part = job.numbers().part() * 100.;
                        row.child(
                            Progress::new(ui::id(format!("transfer-bar-{}", job.id)))
                                .w(BAR)
                                .flex_none()
                                .value(part),
                        )
                    })
                    .child(
                        div()
                            .max_w_full()
                            .font_features(ui::tabular())
                            .text_color(muted)
                            .child(text),
                    ),
            );
        let line = if !over {
            line.child(self.button("stop-transfer", job, "Cancel", cx, |t, id, _, cx| t.stop(id, cx)))
        } else {
            let o = &job.outcome;
            line.when_some(job.undo().cloned(), |row, undo| {
                row.child(self.button("undo", job, "Restore", cx, move |t, _, window, cx| {
                    t.undo(undo.clone(), window, cx)
                }))
            })
            .when(!o.existing.is_empty(), |row| {
                row.when(!o.existing.iter().all(is_folder), |row| {
                    row.child(self.button("replace", job, "Replace", cx, Self::ask_replace))
                })
                .when(job.verb == Verb::Download, |row| {
                    row.child(self.button("keep-both", job, "Keep both", cx, |t, id, _, cx| {
                        t.existing(id, false, cx)
                    }))
                })
                .child(self.button("skip", job, "Skip", cx, |t, id, _, cx| t.skip(id, cx)))
            })
            .when(o.repeatable().next().is_some(), |row| {
                let label = match o.repeatable().count() {
                    1 => "Try again",
                    _ => "Try these again",
                };
                row.child(self.button("try-failed", job, label, cx, Self::ask_again))
            })
            .when(!o.failed.is_empty() || !o.existing.is_empty(), |row| {
                let (label, icon) = match job.open {
                    true => ("Hide the files", IconName::ChevronDown),
                    false => ("Show the files", IconName::ChevronUp),
                };
                let id = job.id;
                row.child(
                    Button::new(ui::id(format!("transfer-files-{id}")))
                        .fitted()
                        .ghost()
                        .icon(icon)
                        .accessibility_label(label)
                        .tooltip(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(j) = this.jobs.iter_mut().find(|j| j.id == id) {
                                j.open = !j.open;
                            }
                            cx.notify();
                        })),
                )
            })
            .when_some(job.folder.clone().filter(|_| o.done > 0), |row, path| {
                row.child(
                    Button::new(ui::id(format!("reveal-{}", job.id)))
                        .fitted()
                        .outline()
                        .label(cloud_core::platform::REVEAL)
                        .on_click(move |_, _, cx| cx.reveal_path(&path)),
                )
            })
            .child(
                Button::new(ui::id(format!("clear-{}", job.id)))
                    .fitted()
                    .ghost()
                    .icon(IconName::X)
                    .accessibility_label(format!("Clear {title}"))
                    .tooltip("Clear")
                    .on_click({
                        let id = job.id;
                        cx.listener(move |this, _, _, cx| this.clear(id, cx))
                    }),
            )
        };
        v_flex()
            .border_t_1()
            .border_color(border)
            .child(line)
            .when(job.open && over, |col| col.child(self.render_files(job, cx)))
    }

    fn render_files(&self, job: &Job, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        const MOST: usize = 100;
        let muted = cx.theme().muted_foreground;
        let all = job.outcome.lines();
        let more = all.len().saturating_sub(MOST);
        let whole: String = all.iter().map(|(n, why)| format!("{n}\t{why}\n")).collect();
        let mut wide = measure(&cx.theme().font_family, TEXT, cx);
        let mut fits = |name: &str| {
            let mut buffer = [0; 4];
            middle(name, 28., |c| wide(c.encode_utf8(&mut buffer)))
        };
        let mut row = |i: usize, name: String, why: String| {
            h_flex()
                .id(ui::id(format!("transfer-file-{i}")))
                .test_support()
                .role(Role::ListItem)
                .aria_label(match why.is_empty() {
                    true => name.clone(),
                    false => format!("{name}: {why}"),
                })
                .items_start()
                .gap(space::MD)
                .child(
                    div()
                        .min_w_0()
                        .flex_shrink_0()
                        .max_w(NAME)
                        .truncate()
                        .child(fits(&name)),
                )
                .child(div().flex_1().min_w_0().text_color(muted).child(why))
        };
        let mut rows = vec![];
        let shown = all.into_iter().take(MOST).collect();
        for group in grouped(shown) {
            if let Some(why) = group.shared {
                let n = group.files.len();
                let text = format!("{}: {why}", plural(n as i128, "file", "files"));
                let line = div()
                    .id(ui::id(format!("transfer-why-{}", rows.len())))
                    .test_support()
                    .role(Role::Paragraph)
                    .aria_label(text.clone())
                    .text_color(muted)
                    .child(text);
                rows.push(line.into_any_element());
            }
            for (name, why) in group.files {
                rows.push(row(rows.len(), name, why).into_any_element());
            }
        }
        h_flex()
            .items_start()
            .pl(BELOW_THE_NAME)
            .pr(space::MD)
            .pb(space::SM)
            .gap(space::MD)
            .text_body()
            .child(
                v_flex()
                    .id(ui::id(format!("transfer-list-{}", job.id)))
                    .flex_1()
                    .min_w_0()
                    .max_h(SOME_LINES)
                    .overflow_y_scroll()
                    .gap(space::XS)
                    .children(rows)
                    .when(more > 0, |col| {
                        let text: SharedString = format!("And {more} more. Copy the list to see all of them.").into();
                        col.child(div().text_color(muted).child(text))
                    }),
            )
            .child(
                Button::new(ui::id(format!("copy-files-{}", job.id)))
                    .fitted()
                    .ghost()
                    .icon(IconName::Copy)
                    .accessibility_label("Copy this list")
                    .tooltip("Copy this list")
                    .on_click(move |_, _, cx: &mut App| ui::copy("File list", whole.clone(), cx)),
            )
    }
}

/// What is known of a file on this Mac, in the words of a bucket.
/// A folder in a bucket, or on this Mac.
fn place(folder: &str) -> Fact {
    match folder.starts_with("gs://") {
        true => Fact::Place(folder.to_string().into()),
        false => Fact::Folder(folder.trim_end_matches('/').to_string().into()),
    }
}

/// What to call these files, the folder that holds them, and the first of them.
fn about(files: Vec<(String, Option<u64>)>) -> (String, Fact, Vec<FileLine>) {
    let folder = together(files.iter().map(|(name, _)| name.as_str()));
    let what = match &files[..] {
        [(one, _)] => leaf(one).to_string(),
        all => plural(all.len() as i128, "file", "files"),
    };
    let line = |(name, size): &(String, Option<u64>)| {
        let mut line = file_line(name, folder, kind::content_type(name), size.unwrap_or_default());
        if size.is_none() {
            line.detail = "".into();
        }
        line
    };
    let lines = files.iter().take(Stills::most()).map(line).collect();
    (what, place(folder), lines)
}

fn on_disk(path: &Path) -> Option<Object> {
    let known = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    let changed = OffsetDateTime::from(known.modified().ok()?);
    Some(Object {
        size: known.len(),
        updated: changed.format(&Rfc3339).ok()?,
        ..Object::default()
    })
}

impl Render for Transfers {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The files stay the larger part, also in a small window with large text.
        let most = (window.rem_size() * 15.).min(window.viewport_size().height * 0.3);
        let over = self.jobs.iter().filter(|j| j.stage.is_over()).count();
        let rows: Vec<_> = self.jobs.iter().rev().map(|j| self.render_job(j, cx)).collect();
        v_flex()
            .id("transfers")
            .test_support()
            .key_context("Transfers")
            .flex_none()
            .bg(cx.theme().background)
            .child(
                v_flex()
                    .id("transfers-list")
                    .max_h(most)
                    .overflow_y_scroll()
                    .children(rows),
            )
            .when(over > 1, |col| {
                col.child(
                    h_flex().px(space::MD).pb(space::XS).justify_end().child(
                        Button::new("clear-finished")
                            .fitted()
                            .ghost()
                            .label("Clear the finished ones")
                            .on_click(cx.listener(|this, _, _, cx| this.clear_finished(cx))),
                    ),
                )
            })
    }
}

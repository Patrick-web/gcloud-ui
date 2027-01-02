//! What a query tab runs and what came back. Draws nothing.

use super::Common;
use super::catalog::api;
use super::grid::Grid;
use super::transaction::{self, Change, Ended, Need, Open, Why};
use crate::state::AppState;
use crate::ui::notice;
use cloud_core::format::plural;
use cloud_core::settings::HistoryEntry;
use cloud_core::spanner::page::key_condition;
use cloud_core::spanner::plan::{self, Plan};
use cloud_core::spanner::request::explain;
use cloud_core::spanner::sql::{Kind, columns_set, quote_name, statements, with_returned_rows};
use cloud_core::spanner::value::Type;
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::Call;
use cloud_gcp::mpsc::{self, Receiver};
use cloud_gcp::spanner::{Answer, Committed, Mode, Operation, Part, Query, Transaction};
use gpui_kit::prelude::*;
use gpui_kit::{App, AsyncWindowContext, Context, Entity, EventEmitter, Task, WeakEntity, Window};
use serde_json::Value;
use std::ops::Range;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// So many rows are held at first, and more only when asked.
pub const ROWS_AT_ONCE: usize = 10_000;

/// The way a statement runs, besides what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum How {
    /// A read by itself, a change in a transaction.
    #[default]
    Normal,
    /// A change in pieces that are saved one by one.
    Pieces,
}

/// One statement that is to run.
#[derive(Debug, Clone)]
pub struct Job {
    pub sql: String,
    /// Where it stood in the editor.
    pub range: Range<usize>,
    pub kind: Kind,
    pub params: Vec<(String, Type, Value)>,
    pub mode: Mode,
    pub how: How,
}

pub enum Phase {
    Waiting,
    Running,
    /// Has more rows than are held. The answer waits to be read further.
    Held,
    Done,
    Failed(CloudError),
    Stopped,
    /// A statement before it failed or was stopped.
    NotRun,
}

pub struct Outcome {
    pub job: Job,
    pub database: String,
    pub phase: Phase,
    started: Instant,
    took: Duration,
    pub at: OffsetDateTime,
    /// Once the columns are known.
    pub grid: Option<Entity<Grid>>,
    pub held: usize,
    limit: usize,
    /// Arrived, but above the limit.
    spare: Vec<Vec<Value>>,
    reader: Option<Reader>,
    pub plan: Option<Plan>,
    /// Rows that it changed. For a change in pieces it is the least number.
    pub changed: Option<i64>,
    /// Rows that came, also those that are not held.
    pub total: usize,
    /// A schema change on the server.
    pub work: Option<Operation>,
    /// Its transaction ended without saving.
    pub undone: bool,
    /// It failed without a login, and there is one now.
    pub signed_in_since: bool,
}

type Reader = (Receiver<Part>, Call<Value>);

impl Outcome {
    fn new(job: Job, database: String) -> Self {
        Self {
            job,
            database,
            phase: Phase::Waiting,
            started: Instant::now(),
            took: Duration::ZERO,
            at: OffsetDateTime::now_utc(),
            grid: None,
            held: 0,
            limit: ROWS_AT_ONCE,
            spare: vec![],
            reader: None,
            plan: None,
            changed: None,
            total: 0,
            work: None,
            undone: false,
            signed_in_since: false,
        }
    }

    /// A change that worked and was not undone since.
    fn in_place(&self) -> bool {
        let ran = self.job.kind.is_change() && self.job.mode != Mode::Plan && matches!(self.phase, Phase::Done);
        ran && !self.undone && self.changed != Some(0)
    }

    pub fn elapsed_ms(&self) -> u64 {
        let took = match self.phase {
            Phase::Running => self.started.elapsed(),
            _ => self.took,
        };
        took.as_millis() as u64
    }

    pub fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running | Phase::Waiting)
    }

    /// Rows came, but the end of the answer did not.
    pub fn is_incomplete(&self) -> bool {
        self.held > 0 && matches!(self.phase, Phase::Failed(_) | Phase::Stopped)
    }

    pub fn is_schema(&self) -> bool {
        matches!(self.job.kind, Kind::Ddl { .. })
    }

    /// In a few words, for the tabs and the history.
    pub fn words(&self) -> String {
        let rows = plural(self.held as i128, "row", "rows");
        match &self.phase {
            Phase::Waiting => "waiting".into(),
            Phase::Running => "running".into(),
            Phase::Held => format!("first {rows}"),
            Phase::Done if self.job.mode == Mode::Plan => "plan".into(),
            Phase::Done if self.is_schema() => "schema changed".into(),
            Phase::Done => match self.changed {
                Some(n) if self.job.how == How::Pieces => format!("at least {} changed", some_rows(n)),
                Some(n) if self.undone => format!("{}, undone", some_rows(n)),
                Some(n) => format!("{} changed", some_rows(n)),
                None if self.total > self.held => format!("first {rows}"),
                None => rows,
            },
            Phase::Failed(_) => "failed".into(),
            Phase::Stopped => "stopped".into(),
            Phase::NotRun => "not run".into(),
        }
    }
}

pub enum SessionEvent {
    /// The statement at this place did not work.
    Failed(usize),
    /// A transaction was opened or ended.
    Transaction,
    /// Rows of this database were changed for good.
    Saved(String),
    SchemaChanged(String),
}

fn some_rows(n: i64) -> String {
    plural(n as i128, "row", "rows")
}

/// The road a statement takes to the server.
enum Way {
    Read,
    Inside,
    PlanOfChange,
    Pieces,
    Schema,
}

pub struct Session {
    common: Common,
    pub outcomes: Vec<Outcome>,
    pub shown: usize,
    /// The rows of the run before, until the new ones are there.
    pub old: Option<Entity<Grid>>,
    /// The statement that these rows came from.
    pub old_sql: String,
    task: Option<Task<()>>,
    more: Option<Task<()>>,
    clock: Option<Task<()>>,
    pub open: Option<Open>,
    pub ended: Option<Ended>,
    /// Reads the changed rows again, one statement for each change.
    checks: Vec<String>,
    /// Somebody signed in again since the last run.
    pub signed_in: bool,
    /// Transactions that the server may still hold, because the login had ended.
    owed: Arc<Mutex<Vec<Transaction>>>,
    keeper: Option<Task<()>>,
    ping: Option<Task<()>>,
    commit: Option<Task<()>>,
}

impl EventEmitter<SessionEvent> for Session {}

impl Session {
    pub fn new(common: Common, cx: &mut Context<Self>) -> Self {
        // Whatever way the tab goes, its locks go too.
        cx.on_release(|s, cx| {
            s.let_go(cx);
        })
        .detach();
        Self {
            common,
            outcomes: vec![],
            shown: 0,
            old: None,
            old_sql: String::new(),
            task: None,
            more: None,
            clock: None,
            open: None,
            ended: None,
            checks: vec![],
            signed_in: false,
            owed: Arc::default(),
            keeper: None,
            ping: None,
            commit: None,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.outcomes.iter().any(Outcome::is_running)
    }

    pub fn current(&self) -> Option<&Outcome> {
        self.outcomes.get(self.shown)
    }

    /// The rows on screen: those of the shown statement, or of the run before while it is on its way.
    pub fn grid(&self) -> Option<&Entity<Grid>> {
        let current = self.current()?;
        match (&current.grid, &current.phase) {
            (Some(g), _) => Some(g),
            (None, Phase::Waiting | Phase::Running | Phase::Stopped) => self.old.as_ref(),
            // The text may be fine, and the rows of before still help.
            (None, Phase::Failed(e)) if e.kind != ErrorKind::Invalid && !current.job.kind.is_change() => {
                self.old.as_ref()
            }
            _ => None,
        }
    }

    pub fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        self.shown = index.min(self.outcomes.len().saturating_sub(1));
        cx.notify();
    }

    /// Runs the statements in order. The first failure stops the others.
    pub fn run(&mut self, jobs: Vec<Job>, database: &str, window: &mut Window, cx: &mut Context<Self>) {
        if jobs.is_empty() {
            return;
        }
        self.task = None;
        self.more = None;
        self.old = self.grid().cloned();
        // Rows that stay through a second failure still belong to the statement they came from.
        if let Some(o) = self.current().filter(|o| o.grid.is_some()) {
            self.old_sql = o.job.sql.clone();
        }
        self.outcomes = jobs
            .into_iter()
            .map(|j| Outcome::new(j, database.to_string()))
            .collect();
        self.launch(0, window, cx);
    }

    /// The statement at which the list stopped, when changes before it are in place. Those must not
    /// run a second time.
    pub fn stopped_at(&self) -> Option<usize> {
        let done = |o: &Outcome| matches!(o.phase, Phase::Done | Phase::Held) && !o.undone;
        let at = self.outcomes.iter().position(|o| !done(o))?;
        self.outcomes[..at].iter().any(Outcome::in_place).then_some(at)
    }

    /// A change of this list waits in the open transaction.
    pub fn holds_changes(&self) -> bool {
        self.open.is_some() && self.outcomes.iter().any(|o| o.in_place() && !o.is_schema())
    }

    /// Runs the rest of the list, from the statement that did not work.
    pub fn go_on(&mut self, from: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.task = None;
        self.more = None;
        for o in self.outcomes.iter_mut().skip(from) {
            *o = Outcome::new(o.job.clone(), o.database.clone());
        }
        self.launch(from, window, cx);
    }

    fn launch(&mut self, first: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = first;
        self.ended = None;
        self.signed_in = false;
        self.ping = None;
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let mut index = first;
            while let Ok(Some(way)) = this.update(cx, |s, _| s.way(index)) {
                let went_well = match way {
                    Way::Read => match this.update(cx, |s, cx| s.begin(index, cx)) {
                        Ok(Some(reader)) => read(&this, index, reader, cx).await,
                        _ => false,
                    },
                    Way::Inside => run_inside(&this, index, cx).await,
                    Way::PlanOfChange => plan_of_change(&this, index, cx).await,
                    Way::Pieces => in_pieces(&this, index, cx).await,
                    Way::Schema => change_schema(&this, index, cx).await,
                };
                if !went_well {
                    break;
                }
                index += 1;
            }
            this.update(cx, |s, cx| s.end_run(cx)).ok();
        }));
        self.watch_clock(cx);
        cx.notify();
    }

    fn way(&self, index: usize) -> Option<Way> {
        let job = &self.outcomes.get(index)?.job;
        Some(match (&job.kind, job.how, job.mode) {
            (Kind::Ddl { .. }, _, _) => Way::Schema,
            (Kind::Query, _, Mode::Plan) => Way::Read,
            (_, _, Mode::Plan) => Way::PlanOfChange,
            (Kind::Dml { .. }, How::Pieces, _) => Way::Pieces,
            (Kind::Query, _, _) if self.open.is_none() => Way::Read,
            _ => Way::Inside,
        })
    }

    /// Marks a statement as running and says what to send, and where to.
    fn start(&mut self, index: usize, cx: &mut Context<Self>) -> Option<(String, Query)> {
        // The user looks at the statement that runs, unless they chose another one.
        if index > 0 && self.shown + 1 == index && index < self.outcomes.len() {
            self.shown = index;
        }
        let o = self.outcomes.get_mut(index)?;
        o.phase = Phase::Running;
        o.started = Instant::now();
        cx.notify();
        let query = Query {
            sql: o.job.sql.clone(),
            params: o.job.params.clone(),
            mode: o.job.mode,
        };
        Some((o.database.clone(), query))
    }

    fn begin(&mut self, index: usize, cx: &mut Context<Self>) -> Option<Reader> {
        let (api, runtime) = (api(cx), AppState::cloud(cx).runtime);
        let (database, query) = self.start(index, cx)?;
        let (out, parts) = mpsc::channel(4);
        let call = runtime.run(async move { api.query(&database, query, out).await });
        Some((parts, call))
    }

    // The transaction

    /// Asks for a transaction, unless one is open.
    fn need_transaction(&mut self, index: usize, cx: &mut Context<Self>) -> Option<Call<Transaction>> {
        let (database, _) = self.start(index, cx)?;
        if self.open.is_some() {
            return None;
        }
        let (api, runtime) = (api(cx), AppState::cloud(cx).runtime);
        Some(runtime.run(async move { api.begin(&database).await }))
    }

    fn opened(
        &mut self,
        index: usize,
        result: Result<Transaction, CloudError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match result {
            Ok(handle) => {
                let database = self.outcomes.get(index).map(|o| o.database.clone()).unwrap_or_default();
                self.open = Some(Open::new(handle, database, cx.background_executor().now()));
                self.checks.clear();
                self.keep_alive(window, cx);
                cx.emit(SessionEvent::Transaction);
                true
            }
            Err(e) => {
                self.finish(index, Err(e), cx);
                false
            }
        }
    }

    fn send_inside(&mut self, index: usize, cx: &mut Context<Self>) -> Option<Call<Answer>> {
        let (api, runtime) = (api(cx), AppState::cloud(cx).runtime);
        let now = cx.background_executor().now();
        let job = self.outcomes.get(index)?.job.clone();
        let open = self.open.as_mut()?;
        let (handle, number) = (open.handle.clone(), open.next(now));
        let query = Query {
            // The changed rows come back, to look at before saving.
            sql: with_returned_rows(&job.sql),
            params: job.params.clone(),
            mode: job.mode,
        };
        open.jobs.push(job);
        Some(runtime.run(async move { api.run_in(&handle, query, number, ROWS_AT_ONCE).await }))
    }

    fn answered(
        &mut self,
        index: usize,
        result: Result<Answer, CloudError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(kind) = self.outcomes.get(index).map(|o| o.job.kind.clone()) else {
            return false;
        };
        match result {
            Ok(mut answer) => {
                let changed = answer.changed();
                self.changed_first(index, &kind, &mut answer, cx);
                self.remember_check(&kind, &answer, cx);
                if let Some(o) = self.outcomes.get_mut(index) {
                    o.changed = changed;
                    o.total = answer.total;
                }
                self.take(
                    index,
                    vec![Part::Fields(answer.fields), Part::Rows(answer.rows)],
                    window,
                    cx,
                );
                if let Some(open) = self.open.as_mut().filter(|_| kind.is_change()) {
                    open.changes.push(Change::new(&kind, changed.unwrap_or(0)));
                    open.kept.extend(self.outcomes.get(index).map(|o| o.job.clone()));
                }
                self.finish(index, Ok(answer.stats), cx);
                true
            }
            Err(e) => {
                if !transaction::survives(&e, kind.is_change()) {
                    self.lose(e.clone(), cx);
                }
                self.finish(index, Err(e), cx);
                false
            }
        }
    }

    /// Puts the key and what an UPDATE sets in front, so that the change is in view.
    fn changed_first(&self, index: usize, kind: &Kind, answer: &mut Answer, cx: &Context<Self>) {
        let (Kind::Dml { table, returns, .. }, Some(o)) = (kind, self.outcomes.get(index)) else {
            return;
        };
        let set = columns_set(&o.job.sql);
        if *returns || set.is_empty() {
            return;
        }
        let schema = self.common.catalog.read(cx).ready_schema(&o.database);
        let table = schema.as_ref().and_then(|s| s.table(table));
        let place = |name: &str| match table.is_some_and(|t| t.is_key(name)) {
            true => 0,
            false if set.iter().any(|s| s.eq_ignore_ascii_case(name)) => 1,
            false => 2,
        };
        let mut order: Vec<usize> = (0..answer.fields.len()).collect();
        order.sort_by_key(|i| place(&answer.fields[*i].0));
        answer.fields = order.iter().map(|i| answer.fields[*i].clone()).collect();
        for row in &mut answer.rows {
            *row = order.iter().map(|i| std::mem::take(&mut row[*i])).collect();
        }
    }

    /// A statement that reads the changed rows again, for when nobody knows whether they were saved.
    fn remember_check(&mut self, kind: &Kind, answer: &Answer, cx: &Context<Self>) {
        let Kind::Dml { table, .. } = kind else { return };
        let database = self.open.as_ref().map(|o| o.database.clone()).unwrap_or_default();
        let schema = self.common.catalog.read(cx).ready_schema(&database);
        let columns: Vec<String> = answer.fields.iter().map(|f| f.0.clone()).collect();
        let rows: Vec<String> = schema
            .as_ref()
            .and_then(|s| s.table(table))
            .map(|t| {
                let rows = answer.rows.iter().take(50);
                rows.filter_map(|r| key_condition(t, &columns, r)).collect()
            })
            .unwrap_or_default();
        self.checks.push(match rows.is_empty() {
            true => format!("SELECT *\nFROM {}\nLIMIT 100", quote_name(table)),
            false => format!("SELECT *\nFROM {}\nWHERE {}", quote_name(table), rows.join("\n   OR ")),
        });
    }

    /// Looks after the open transaction once a second.
    fn keep_alive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keeper = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if !this.update_in(cx, |s, window, cx| s.tend(window, cx)).unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    fn tend(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (now, busy) = (cx.background_executor().now(), self.is_busy());
        let Some(open) = &mut self.open else { return false };
        let age = open.age(now).as_secs();
        if age > 0 && age.is_multiple_of(60) {
            // The title bar of another project counts the minutes.
            cx.refresh_windows();
        }
        match open.need(now, busy) {
            Need::Nothing => {}
            Need::Ping => {
                let (handle, number) = (open.handle.clone(), open.next(now));
                let api = api(cx);
                let call = AppState::cloud(cx)
                    .runtime
                    .run(async move { api.run_in(&handle, Query::new("SELECT 1"), number, 1).await });
                self.ping = Some(cx.spawn(async move |this, cx| {
                    if let Err(e) = call.await
                        && e.kind == ErrorKind::Aborted
                    {
                        this.update(cx, |s, cx| s.lose(e, cx)).ok();
                    }
                }));
            }
            Need::End => {
                self.roll_back(Why::TooLong, cx);
                let project = &self.common.project;
                let name = AppState::settings(cx).name_of(project).unwrap_or(project).to_string();
                let text =
                    format!("The open transaction in {name} was rolled back after 5 minutes. Nothing was changed.");
                notice::important(text, window, cx);
            }
        }
        cx.notify();
        self.open.is_some()
    }

    /// Gives the locks back without a word.
    fn let_go(&mut self, cx: &mut App) -> Option<Open> {
        self.ping = None;
        self.keeper = None;
        let open = self.open.take()?;
        self.mark_undone();
        if !open.committing {
            self.release(open.handle.clone(), cx);
        }
        Some(open)
    }

    /// Rolls back at the server. Goes on without the tab, which may be closing.
    fn release(&mut self, handle: Transaction, cx: &mut App) {
        let (api, owed) = (api(cx), self.owed.clone());
        AppState::cloud(cx).runtime.run_detached(async move {
            // Google ends it by itself when this does not arrive.
            if api.rollback(&handle).await.is_err_and(|e| e.is_login()) {
                owed.lock().unwrap().push(handle);
            }
        });
    }

    /// Somebody signed in again: what could not be released then can be now.
    pub fn release_owed(&mut self, cx: &mut Context<Self>) {
        let owed = std::mem::take(&mut *self.owed.lock().unwrap());
        for handle in owed {
            self.release(handle, cx);
        }
        self.signed_in = true;
        cx.notify();
        for o in &mut self.outcomes {
            o.signed_in_since = true;
        }
    }

    fn mark_undone(&mut self) {
        for o in self.outcomes.iter_mut().filter(|o| o.job.how == How::Normal) {
            // A schema change is never part of a transaction.
            o.undone |= o.in_place() && !o.is_schema();
        }
    }

    pub fn roll_back(&mut self, why: Why, cx: &mut Context<Self>) {
        if self.open.as_ref().is_some_and(|o| !o.committing) {
            self.let_go(cx);
            self.ended = Some(Ended::RolledBack(why));
            cx.emit(SessionEvent::Transaction);
            cx.notify();
        }
    }

    /// It ended by itself, or nobody knows any more what is part of it.
    fn lose(&mut self, error: CloudError, cx: &mut Context<Self>) {
        if let Some(open) = self.let_go(cx) {
            let mut jobs = open.jobs;
            let waiting = self.outcomes.iter().filter(|o| matches!(o.phase, Phase::Waiting));
            jobs.extend(waiting.map(|o| o.job.clone()));
            self.ended = Some(Ended::Lost { error, jobs });
            cx.emit(SessionEvent::Transaction);
            cx.notify();
        }
    }

    pub fn commit(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        let Some(open) = self.open.as_mut().filter(|o| !o.committing) else {
            return;
        };
        open.committing = true;
        self.ping = None;
        let (api, handle) = (api(cx), open.handle.clone());
        let call = AppState::cloud(cx)
            .runtime
            .run(async move { api.commit(&handle).await });
        self.commit = Some(cx.spawn(async move |this, cx| {
            let result = call.await;
            this.update(cx, |s, cx| s.committed(result, cx)).ok();
        }));
        cx.notify();
    }

    fn committed(&mut self, result: Result<Committed, CloudError>, cx: &mut Context<Self>) {
        AppState::report(cx, &result);
        self.keeper = None;
        let Some(open) = self.open.take() else { return };
        self.ended = Some(match result {
            Ok(c) => {
                cx.emit(SessionEvent::Saved(open.database.clone()));
                Ended::Saved {
                    at: c.at,
                    summary: open.summary(),
                }
            }
            Err(error) if transaction::is_unclear(&error) => Ended::Unknown {
                error,
                database: open.database,
                check: self.checks.join(";\n\n"),
            },
            Err(error) => {
                // Refused, so it still holds its locks.
                self.release(open.handle, cx);
                self.mark_undone();
                Ended::Lost { error, jobs: open.jobs }
            }
        });
        cx.emit(SessionEvent::Transaction);
        cx.notify();
    }

    /// After the last statement of a run.
    fn end_run(&mut self, cx: &mut Context<Self>) {
        self.skip_rest(cx);
        let changed_nothing = |c: &Change| c.what.is_some() && c.rows == 0;
        if self
            .open
            .as_ref()
            .is_some_and(|o| o.changes.iter().all(changed_nothing))
        {
            // There is nothing to save, so it need not hold anybody up.
            self.let_go(cx);
            cx.emit(SessionEvent::Transaction);
        }
    }

    // Changes without a transaction

    fn finish_pieces(&mut self, index: usize, result: Result<i64, CloudError>, cx: &mut Context<Self>) -> bool {
        let ok = result.is_ok();
        if let (Some(o), Ok(n)) = (self.outcomes.get_mut(index), &result) {
            o.changed = Some(*n);
            cx.emit(SessionEvent::Saved(o.database.clone()));
        }
        self.finish(index, result.map(|_| Value::Null), cx);
        ok
    }

    fn follow_schema(&mut self, index: usize, work: &Operation, cx: &mut Context<Self>) {
        if let Some(o) = self.outcomes.get_mut(index) {
            o.work = Some(work.clone());
            cx.notify();
        }
    }

    fn finish_schema(&mut self, index: usize, result: Result<Operation, CloudError>, cx: &mut Context<Self>) -> bool {
        let result = result.and_then(|work| match work.error {
            Some(text) => Err(CloudError::new(ErrorKind::Invalid, text)),
            None => Ok(Value::Null),
        });
        let ok = result.is_ok();
        // Also after a failure: the statements before the bad one were carried out.
        if let Some(o) = self.outcomes.get(index) {
            cx.emit(SessionEvent::SchemaChanged(o.database.clone()));
        }
        self.finish(index, result, cx);
        ok
    }

    /// Puts parts of the answer on the screen. False when no more rows may be held.
    fn take(&mut self, index: usize, parts: Vec<Part>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let common = self.common.clone();
        let Some(o) = self.outcomes.get_mut(index) else {
            return false;
        };
        let mut rows = std::mem::take(&mut o.spare);
        for part in parts {
            match part {
                Part::Fields(fields) if fields.is_empty() => {}
                Part::Fields(fields) => {
                    let types = common
                        .catalog
                        .read(cx)
                        .described(&o.database)
                        .and_then(|d| d.get().cloned());
                    let grid = cx.new(|cx| Grid::new(common.clone(), None, true, window, cx));
                    grid.update(cx, |g, cx| {
                        if let Some(d) = types {
                            g.set_types(d.types.clone(), cx);
                        }
                        g.show(fields, vec![], true, cx);
                    });
                    o.grid = Some(grid);
                }
                Part::Rows(more) => rows.extend(more),
            }
        }
        let room = o.limit - o.held;
        if rows.len() > room {
            o.spare = rows.split_off(room);
        }
        o.held += rows.len();
        if let Some(grid) = o.grid.clone().filter(|_| !rows.is_empty()) {
            grid.update(cx, |g, cx| g.add(rows, true, cx));
        }
        cx.notify();
        o.held < o.limit
    }

    /// The rest of the answer waits until it is asked for.
    fn hold(&mut self, index: usize, reader: Reader, cx: &mut Context<Self>) {
        if let Some(o) = self.outcomes.get_mut(index) {
            o.reader = Some(reader);
            o.phase = Phase::Held;
            o.took = o.started.elapsed();
            o.at = OffsetDateTime::now_utc();
        }
        AppState::report(cx, &Ok(()));
        self.remember(index, cx);
        cx.notify();
    }

    fn finish(&mut self, index: usize, result: Result<Value, CloudError>, cx: &mut Context<Self>) {
        AppState::report(cx, &result);
        let Some(o) = self.outcomes.get_mut(index) else {
            return;
        };
        o.took = o.started.elapsed();
        o.at = OffsetDateTime::now_utc();
        match result {
            Ok(stats) => {
                o.phase = Phase::Done;
                if o.job.mode != Mode::Run {
                    o.plan = Some(plan::read(&stats)).filter(|p| !p.steps.is_empty());
                }
                if let Some(grid) = o.grid.clone() {
                    grid.update(cx, |g, cx| g.add(vec![], false, cx));
                }
            }
            Err(e) => {
                o.phase = Phase::Failed(e);
                self.shown = index;
                cx.emit(SessionEvent::Failed(index));
            }
        }
        self.remember(index, cx);
        cx.notify();
    }

    fn skip_rest(&mut self, cx: &mut Context<Self>) {
        for o in &mut self.outcomes {
            if matches!(o.phase, Phase::Waiting) {
                o.phase = Phase::NotRun;
            }
        }
        cx.notify();
    }

    /// Stops here and at the server.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.task = None;
        self.more = None;
        let running = self.outcomes.iter().position(|o| matches!(o.phase, Phase::Running));
        if let Some(index) = running {
            let o = &mut self.outcomes[index];
            o.took = o.started.elapsed();
            o.phase = Phase::Stopped;
            let changes = o.job.kind.is_change();
            self.remember(index, cx);
            if changes {
                // Nobody knows whether the statement is part of it now.
                self.roll_back(Why::Stopped, cx);
            }
        }
        self.skip_rest(cx);
    }

    /// Reads another ten thousand rows of the shown statement.
    pub fn load_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.shown;
        let Some(o) = self.outcomes.get_mut(index) else { return };
        let Some(reader) = o.reader.take() else { return };
        o.limit += ROWS_AT_ONCE;
        o.phase = Phase::Running;
        o.started = Instant::now() - o.took;
        self.more = Some(cx.spawn_in(window, async move |this, cx| {
            read(&this, index, reader, cx).await;
        }));
        self.watch_clock(cx);
        cx.notify();
    }

    /// Redraws the running time.
    fn watch_clock(&mut self, cx: &mut Context<Self>) {
        self.clock = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let busy = this.update(cx, |s, cx| {
                    cx.notify();
                    s.is_busy()
                });
                if !busy.unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    fn remember(&self, index: usize, cx: &mut Context<Self>) {
        let Some(o) = self.outcomes.get(index) else { return };
        let outcome = match &o.phase {
            Phase::Failed(e) if e.kind == ErrorKind::Invalid => explain(&e.detail, &o.job.sql).0,
            Phase::Failed(e) => e.title(),
            _ => o.words(),
        };
        let entry = HistoryEntry {
            sql: o.job.sql.clone(),
            database: o.database.clone(),
            at: o.at.format(&Rfc3339).unwrap_or_default(),
            elapsed_ms: o.elapsed_ms(),
            outcome,
            ok: !matches!(o.phase, Phase::Failed(_)),
        };
        let project = self.common.project.clone();
        AppState::edit_settings(cx, |s| s.remember_query(super::INFO.id, &project, entry));
    }
}

/// Reads until the end or until enough rows are held. True when the next statement may run.
async fn read(this: &WeakEntity<Session>, index: usize, reader: Reader, cx: &mut AsyncWindowContext) -> bool {
    let (mut parts, call) = reader;
    // What arrived above the limit before.
    let mut ready = vec![];
    loop {
        match this.update_in(cx, |s, window, cx| {
            s.take(index, std::mem::take(&mut ready), window, cx)
        }) {
            Ok(true) => {}
            Ok(false) => return this.update(cx, |s, cx| s.hold(index, (parts, call), cx)).is_ok(),
            Err(_) => return false,
        }
        match parts.recv().await {
            Some(part) => {
                ready.push(part);
                while let Ok(part) = parts.try_recv() {
                    ready.push(part);
                }
            }
            None => {
                let result = call.await;
                let ok = result.is_ok();
                return this.update(cx, |s, cx| s.finish(index, result, cx)).is_ok() && ok;
            }
        }
    }
}

/// Runs a statement in the open transaction, or opens one. True when the next statement may run.
async fn run_inside(this: &WeakEntity<Session>, index: usize, cx: &mut AsyncWindowContext) -> bool {
    let Ok(begin) = this.update(cx, |s, cx| s.need_transaction(index, cx)) else {
        return false;
    };
    if let Some(call) = begin {
        let result = call.await;
        if !this
            .update_in(cx, |s, window, cx| s.opened(index, result, window, cx))
            .unwrap_or(false)
        {
            return false;
        }
    }
    let Ok(Some(call)) = this.update(cx, |s, cx| s.send_inside(index, cx)) else {
        return false;
    };
    let result = call.await;
    this.update_in(cx, |s, window, cx| s.answered(index, result, window, cx))
        .unwrap_or(false)
}

/// Spanner plans a change only inside a transaction, which is then given back.
async fn plan_of_change(this: &WeakEntity<Session>, index: usize, cx: &mut AsyncWindowContext) -> bool {
    let call = this.update(cx, |s, cx| {
        let (api, runtime) = (api(cx), AppState::cloud(cx).runtime);
        let (database, query) = s.start(index, cx)?;
        Some(runtime.run(async move {
            let t = api.begin(&database).await?;
            let answer = api.run_in(&t, query, 1, 0).await;
            api.rollback(&t).await.ok();
            answer
        }))
    });
    let Ok(Some(call)) = call else { return false };
    let result = call.await.map(|a| a.stats);
    let ok = result.is_ok();
    this.update(cx, |s, cx| s.finish(index, result, cx)).is_ok() && ok
}

async fn in_pieces(this: &WeakEntity<Session>, index: usize, cx: &mut AsyncWindowContext) -> bool {
    let call = this.update(cx, |s, cx| {
        let (api, runtime) = (api(cx), AppState::cloud(cx).runtime);
        let (database, query) = s.start(index, cx)?;
        Some(runtime.run(async move { api.partitioned(&database, query).await }))
    });
    let Ok(Some(call)) = call else { return false };
    let result = call.await;
    this.update(cx, |s, cx| s.finish_pieces(index, result, cx))
        .unwrap_or(false)
}

async fn change_schema(this: &WeakEntity<Session>, index: usize, cx: &mut AsyncWindowContext) -> bool {
    let Ok((api, runtime)) = this.update(cx, |_, cx| (api(cx), AppState::cloud(cx).runtime)) else {
        return false;
    };
    let Ok(Some((database, query))) = this.update(cx, |s, cx| s.start(index, cx)) else {
        return false;
    };
    let sql = query.sql;
    let list = statements(&sql).into_iter().map(|r| sql[r].to_string()).collect();
    let sender = api.clone();
    let mut result = runtime
        .run(async move { sender.change_schema(&database, list).await })
        .await;
    let mut misses = 0;
    while let Ok(work) = &result
        && !work.done
    {
        let (name, api) = (work.name.clone(), api.clone());
        if this.update(cx, |s, cx| s.follow_schema(index, work, cx)).is_err() {
            return false;
        }
        cx.background_executor().timer(Duration::from_secs(1)).await;
        match runtime.run(async move { api.operation(&name).await }).await {
            // It goes on at the server when one question about it fails.
            Err(_) if misses < 5 => misses += 1,
            other => {
                misses = 0;
                result = other;
            }
        }
    }
    this.update(cx, |s, cx| s.finish_schema(index, result, cx))
        .unwrap_or(false)
}

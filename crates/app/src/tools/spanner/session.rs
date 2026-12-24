//! What a query tab runs and what came back. Draws nothing.

use super::Common;
use super::catalog::api;
use super::grid::Grid;
use crate::state::AppState;
use cloud_core::format::plural;
use cloud_core::settings::HistoryEntry;
use cloud_core::spanner::plan::{self, Plan};
use cloud_core::spanner::sql::Kind;
use cloud_core::spanner::value::Type;
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::Call;
use cloud_gcp::mpsc::{self, Receiver};
use cloud_gcp::spanner::{Mode, Part, Query};
use gpui_kit::prelude::*;
use gpui_kit::{AsyncWindowContext, Context, Entity, EventEmitter, Task, WeakEntity, Window};
use serde_json::Value;
use std::ops::Range;
use std::time::{Duration, Instant};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// So many rows are held at first, and more only when asked.
pub const ROWS_AT_ONCE: usize = 10_000;

/// One statement that is to run.
#[derive(Debug, Clone)]
pub struct Job {
    pub sql: String,
    /// Where it stood in the editor.
    pub range: Range<usize>,
    pub kind: Kind,
    pub params: Vec<(String, Type, Value)>,
    pub mode: Mode,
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
        }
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

    /// In a few words, for the tabs and the history.
    pub fn words(&self) -> String {
        let rows = plural(self.held as i128, "row", "rows");
        match &self.phase {
            Phase::Waiting => "waiting".into(),
            Phase::Running => "running".into(),
            Phase::Held => format!("first {rows}"),
            Phase::Done if self.job.mode == Mode::Plan => "plan".into(),
            Phase::Done => rows,
            Phase::Failed(_) => "failed".into(),
            Phase::Stopped => "stopped".into(),
            Phase::NotRun => "not run".into(),
        }
    }
}

pub enum SessionEvent {
    /// The statement at this place did not work.
    Failed(usize),
}

pub struct Session {
    common: Common,
    pub outcomes: Vec<Outcome>,
    pub shown: usize,
    /// The rows of the run before, until the new ones are there.
    pub old: Option<Entity<Grid>>,
    task: Option<Task<()>>,
    more: Option<Task<()>>,
    clock: Option<Task<()>>,
}

impl EventEmitter<SessionEvent> for Session {}

impl Session {
    pub fn new(common: Common) -> Self {
        Self {
            common,
            outcomes: vec![],
            shown: 0,
            old: None,
            task: None,
            more: None,
            clock: None,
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
        self.outcomes = jobs
            .into_iter()
            .map(|j| Outcome::new(j, database.to_string()))
            .collect();
        self.shown = 0;
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let mut index = 0;
            while let Ok(Some(reader)) = this.update(cx, |s, cx| s.begin(index, cx)) {
                if !read(&this, index, reader, cx).await {
                    break;
                }
                index += 1;
            }
            this.update(cx, |s, cx| s.skip_rest(cx)).ok();
        }));
        self.watch_clock(cx);
        cx.notify();
    }

    fn begin(&mut self, index: usize, cx: &mut Context<Self>) -> Option<Reader> {
        let (api, runtime) = (api(cx), AppState::cloud(cx).runtime);
        // The user looks at the statement that runs, unless they chose another one.
        if index > 0 && self.shown + 1 == index && index < self.outcomes.len() {
            self.shown = index;
        }
        let o = self.outcomes.get_mut(index)?;
        o.phase = Phase::Running;
        o.started = Instant::now();
        let query = Query {
            sql: o.job.sql.clone(),
            params: o.job.params.clone(),
            mode: o.job.mode,
        };
        let database = o.database.clone();
        let (out, parts) = mpsc::channel(4);
        let call = runtime.run(async move { api.query(&database, query, out).await });
        cx.notify();
        Some((parts, call))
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
            self.remember(index, cx);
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
            Phase::Failed(e) if e.kind == ErrorKind::Invalid => e.detail.lines().next().unwrap_or_default().to_string(),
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
        AppState::edit_settings(cx, |s| s.remember_query(&project, entry));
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

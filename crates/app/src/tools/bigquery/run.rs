//! Running the SQL of a query tab: what it would read, the limit, the job and what it found.

use super::data::Rows;
use super::export::Found;
use super::query_doc::QueryDoc;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::Tone;
use crate::ui::grid::{Grid, GridEvent};
use crate::ui::note::Note;
use crate::ui::notice;
use crate::ui::prompt::Confirm;
use crate::ui::rows_file::{self, Exporter};
use crate::ui::selected::selection;
use crate::ui::states;
use crate::ui::tokens::height;
use crate::ui::tokens::space;
use cloud_core::bigquery::{
    DEFAULT_LIMIT, Estimate, Job, JobRef, Outcome, Param, Query, TableKind, TableRef, confirmed_limit, error_position,
    not_a_select,
};
use cloud_core::format::{bytes, duration_ms, plural};
use cloud_core::spanner::sql::{params, statement_at, statements};
use cloud_core::{CloudError, ErrorKind};
use cloud_gcp::bigquery::{JobId, Results};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, Context, Entity, Role, SharedString, Subscription, Task, TestSupportExt as _,
    Window, div,
};
use std::future::Future;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long the text has to rest before it is asked what it would read.
const PAUSE: Duration = Duration::from_millis(600);
/// How long to wait before asking a running job again.
const AGAIN: Duration = Duration::from_millis(500);
const LIMITS: [u64; 4] = [1 << 30, 10 << 30, DEFAULT_LIMIT, 1 << 40];

/// What "Try again" does after a request failed. The job keeps its id, so it is not started twice.
#[derive(Clone)]
enum Retry {
    Check(Query),
    Send(Query, JobId),
    Poll(JobRef),
    Cancel(JobRef),
    Fetch(Job),
}

#[derive(Clone, Default)]
enum Phase {
    #[default]
    Idle,
    Checking,
    /// The limit question is open.
    Asking,
    Starting,
    Queued(JobRef),
    Running(JobRef),
    Fetching,
    Done(Box<Job>),
    Stopped,
    /// Not sent, and why.
    Refused(String),
    /// The job ended with an error.
    Rejected(String),
    Failed(Box<CloudError>, Box<Retry>),
}

/// What the estimate is for: a query to ask about, or the name of a value that is missing.
type Wanted = Option<Result<(Query, Range<usize>), String>>;

pub struct Runs {
    estimate: Load<Result<Estimate, CloudError>>,
    wanted: Wanted,
    pause: Option<Task<()>>,
    phase: Phase,
    step: Load<()>,
    wait: Option<Task<()>>,
    /// Stop was pressed before the job had an answer.
    stopping: bool,
    since: Instant,
    clock: Option<Task<()>>,
    grid: Entity<Grid<Rows>>,
    /// The job that the held rows come from.
    held: Option<JobRef>,
    next: Option<String>,
    total: Option<u64>,
    more: Load<()>,
    more_failed: Option<CloudError>,
    sorted: bool,
    exporter: Entity<Exporter>,
}

impl Runs {
    pub fn new(window: &mut Window, cx: &mut Context<QueryDoc>) -> (Self, Subscription) {
        let rows = Rows {
            table: TableRef {
                project: String::new(),
                dataset: String::new(),
                id: "results".into(),
                kind: TableKind::Table,
            },
            fields: vec![],
        };
        let grid = cx.new(|cx| Grid::with(rows, true, window, cx));
        let watched = cx.subscribe(&grid, |this, grid, event: &GridEvent<()>, cx| match event {
            GridEvent::Sort(sort) => {
                this.runs.sorted = sort.is_some();
                grid.update(cx, |g, cx| g.sort_held(sort.clone(), cx));
                cx.notify();
            }
            GridEvent::More => this.more(cx),
            GridEvent::Asked(()) => {}
        });
        // What is selected and what is being written show above the rows.
        cx.observe(&grid, |_, _, cx| cx.notify()).detach();
        let exporter = cx.new(|_| Exporter::default());
        cx.observe(&exporter, |_, _, cx| cx.notify()).detach();
        let runs = Self {
            exporter,
            estimate: Load::default(),
            wanted: None,
            pause: None,
            phase: Phase::Idle,
            step: Load::default(),
            wait: None,
            stopping: false,
            since: Instant::now(),
            clock: None,
            grid,
            held: None,
            next: None,
            total: None,
            more: Load::default(),
            more_failed: None,
            sorted: false,
        };
        (runs, watched)
    }

    pub fn busy(&self) -> bool {
        use Phase::*;
        matches!(self.phase, Checking | Starting | Queued(_) | Running(_) | Fetching)
    }
}

/// A job that isn't found was never started, but only if it was looked for where it would run.
fn never_started(job: &JobRef, error: &CloudError) -> bool {
    job.location.is_some() && error.kind == ErrorKind::NotFound
}

/// A job that wasn't found without its location says nothing about whether it runs.
fn may_still_run(mut error: CloudError) -> CloudError {
    if error.kind == ErrorKind::NotFound {
        error.kind = ErrorKind::Unexpected;
        error.detail = "The job may still be running and billing. Look for it in the job history.".into();
    }
    error
}

/// The word at a position that the message names, within a statement.
fn word_at(sql: &str, message: &str) -> Option<Range<usize>> {
    let (line, column) = error_position(message)?;
    let before: usize = sql.split_inclusive('\n').take(line.checked_sub(1)?).map(str::len).sum();
    let rest = sql.get(before..)?;
    let start = before + rest.char_indices().nth(column.checked_sub(1)?)?.0;
    let length = sql[start..]
        .find(|c: char| c.is_whitespace() || c == ',' || c == ')')
        .unwrap_or(sql.len() - start);
    Some(start..start + length.max(1))
}

impl QueryDoc {
    fn limit(cx: &Context<Self>) -> u64 {
        AppState::settings(cx).bigquery_limit.unwrap_or(DEFAULT_LIMIT)
    }

    fn query(&self, sql: &str, values: Vec<(String, &'static str, serde_json::Value)>, cx: &Context<Self>) -> Query {
        let params = values.into_iter().map(|(name, kind, value)| Param {
            name,
            kind: kind.to_string(),
            value: value.as_str().map(str::to_string),
        });
        Query {
            sql: sql.to_string(),
            params: params.collect(),
            location: Some(self.location.clone()).filter(|l| !l.is_empty()),
            maximum_bytes: Self::limit(cx),
        }
    }

    fn wanted(&self, cx: &Context<Self>) -> Wanted {
        let chosen = self.script.chosen(statements, statement_at, cx);
        let [range] = chosen.as_slice() else {
            return None;
        };
        let text = self.script.text(cx);
        let sql = &text[range.clone()];
        Some(match self.params.read(cx).peek(&params(sql)) {
            Ok(values) => Ok((self.query(sql, values, cx), range.clone())),
            Err(name) => Err(name),
        })
    }

    /// Asks again what the statement would read, once the text rests.
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        let wanted = self.wanted(cx);
        if wanted == self.runs.wanted {
            return;
        }
        self.runs.wanted = wanted.clone();
        self.runs.estimate = Load::default();
        self.runs.pause = None;
        self.script.clear_mistake(cx);
        cx.notify();
        let Some(Ok((query, range))) = wanted else {
            return;
        };
        self.runs.pause = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            this.update(cx, |this, cx| this.estimate(query, range, cx)).ok();
        }));
    }

    fn estimate(&mut self, query: Query, range: Range<usize>, cx: &mut Context<Self>) {
        let api = AppState::cloud(cx).bigquery.clone();
        let project = self.common.project.clone();
        let sql = query.sql.clone();
        load::start_with(
            self,
            cx,
            load::place(|v: &mut Self| &mut v.runs.estimate),
            async move { Ok(api.dry_run(&project, &query).await) },
            move |this, answer, cx| {
                if let Err(error) = &answer
                    && let Some(word) = word_at(&sql, &error.detail)
                {
                    this.script.mark_mistake(range, &sql, word, error.detail.clone(), cx);
                }
                answer
            },
        );
    }

    /// Run was pressed. Nothing is sent for any other reason.
    pub(super) fn run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.runs.busy() {
            return;
        }
        let chosen = self.script.chosen(statements, statement_at, cx);
        let range = match chosen.as_slice() {
            [range] => range.clone(),
            [] => return notice::warn("There is no statement to run", window, cx),
            _ => return notice::warn("Run one statement at a time. Select the one to run.", window, cx),
        };
        let text = self.script.text(cx);
        let sql = &text[range.clone()];
        let names = params(sql);
        let Some(values) = self.params.update(cx, |p, cx| p.values(&names, window, cx)) else {
            return;
        };
        let query = self.query(sql, values, cx);
        self.script.running(std::iter::once((range, sql)), cx);
        self.runs.stopping = false;
        self.check(query, window.window_handle(), cx);
    }

    /// Runs `then` with the answer, whatever it is. A newer step drops the one before.
    fn step<T: Send + 'static>(
        &mut self,
        work: impl Future<Output = Result<T, CloudError>> + Send + 'static,
        then: impl FnOnce(&mut Self, Result<T, CloudError>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        load::start_with(
            self,
            cx,
            load::place(|v: &mut Self| &mut v.runs.step),
            async move { Ok(work.await) },
            move |this, answer: Result<T, CloudError>, cx| {
                let health = answer.as_ref().map(|_| ()).map_err(Clone::clone);
                cx.defer(move |cx| AppState::report(cx, &health));
                then(this, answer, cx);
            },
        );
    }

    fn phase(&mut self, phase: Phase, cx: &mut Context<Self>) {
        self.runs.phase = phase;
        cx.notify();
    }

    fn check(&mut self, query: Query, window: AnyWindowHandle, cx: &mut Context<Self>) {
        self.runs.since = Instant::now();
        self.tick(cx);
        self.phase(Phase::Checking, cx);
        let api = AppState::cloud(cx).bigquery.clone();
        let project = self.common.project.clone();
        let asked = query.clone();
        self.step(
            async move { api.dry_run(&project, &asked).await },
            move |this, answer, cx| match answer {
                Ok(estimate) => this.checked(query, estimate, window, cx),
                Err(e) => this.phase(Phase::Failed(Box::new(e), Box::new(Retry::Check(query))), cx),
            },
            cx,
        );
    }

    fn checked(&mut self, mut query: Query, estimate: Estimate, window: AnyWindowHandle, cx: &mut Context<Self>) {
        if let Some(why) = not_a_select(&estimate.statement) {
            return self.phase(Phase::Refused(why), cx);
        }
        // With an automatic location the job is later found, and cancelled, only where it ran.
        query.location = query.location.or(estimate.location.clone());
        let Some(reads) = estimate.bytes.filter(|_| estimate.over(query.maximum_bytes)) else {
            return self.send(query, JobId::new(), cx);
        };
        let project = self.common.project.clone();
        let limit = bytes(query.maximum_bytes);
        let production = AppState::settings(cx).is_production(&project);
        query.maximum_bytes = confirmed_limit(reads);
        self.phase(Phase::Asking, cx);
        let view = cx.weak_entity();
        cx.defer(move |cx| {
            window
                .update(cx, |_, window, cx| {
                    let title = format!("This query reads {}. Run it?", bytes(reads));
                    let ask = Confirm::new(title, format!("Run and read {}", bytes(reads)))
                        .text(format!(
                            "The limit for one query is {limit}. This run only may read up to {}.",
                            bytes(query.maximum_bytes)
                        ))
                        .fact("Project", project.clone());
                    let ask = match production {
                        true => ask.warning("This is a production project.").typed(project),
                        false => ask,
                    };
                    ask.ask(
                        move |_, cx| {
                            view.update(cx, |this, cx| {
                                this.runs.since = Instant::now();
                                this.send(query.clone(), JobId::new(), cx);
                            })
                            .ok();
                        },
                        window,
                        cx,
                    );
                })
                .ok();
        });
    }

    fn send(&mut self, query: Query, id: JobId, cx: &mut Context<Self>) {
        self.tick(cx);
        self.phase(Phase::Starting, cx);
        let api = AppState::cloud(cx).bigquery.clone();
        let project = self.common.project.clone();
        let (asked, same) = (query.clone(), id.clone());
        self.step(
            async move { api.run(&project, &asked, &same).await },
            move |this, answer, cx| match answer {
                Ok(job) if this.runs.stopping && job.outcome() != Outcome::Succeeded => this.cancel_job(job.name, cx),
                Ok(job) => this.heard(job, cx),
                // The job may run although its answer never came.
                Err(_) if this.runs.stopping => this.cancel_job(
                    JobRef {
                        project: this.common.project.clone(),
                        id: id.as_str().to_string(),
                        location: query.location,
                    },
                    cx,
                ),
                Err(e) => this.phase(Phase::Failed(Box::new(e), Box::new(Retry::Send(query, id))), cx),
            },
            cx,
        );
    }

    fn heard(&mut self, job: Job, cx: &mut Context<Self>) {
        match job.outcome() {
            Outcome::Queued => self.poll_later(Phase::Queued(job.name.clone()), job.name, cx),
            Outcome::Running => self.poll_later(Phase::Running(job.name.clone()), job.name, cx),
            Outcome::Cancelled => self.phase(Phase::Stopped, cx),
            Outcome::Failed => {
                let why = job.error.map(|e| e.message).unwrap_or_default();
                self.phase(Phase::Rejected(why), cx);
            }
            Outcome::Succeeded => self.fetch(job, cx),
        }
    }

    fn poll_later(&mut self, phase: Phase, job: JobRef, cx: &mut Context<Self>) {
        self.phase(phase, cx);
        self.runs.wait = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AGAIN).await;
            this.update(cx, |this, cx| this.poll(job, cx)).ok();
        }));
    }

    fn poll(&mut self, job: JobRef, cx: &mut Context<Self>) {
        let api = AppState::cloud(cx).bigquery.clone();
        let asked = job.clone();
        self.step(
            async move { api.job(&asked).await },
            move |this, answer, cx| match answer {
                Ok(job) => this.heard(job, cx),
                Err(e) => this.phase(Phase::Failed(Box::new(e), Box::new(Retry::Poll(job))), cx),
            },
            cx,
        );
    }

    fn fetch(&mut self, job: Job, cx: &mut Context<Self>) {
        self.phase(Phase::Fetching, cx);
        let api = AppState::cloud(cx).bigquery.clone();
        let asked = job.name.clone();
        self.step(
            async move { api.results(&asked, None).await },
            move |this, answer, cx| match answer {
                Ok(results) if results.complete => this.show(job, results, cx),
                Ok(_) => this.fetch(job, cx),
                Err(e) => this.phase(Phase::Failed(Box::new(e), Box::new(Retry::Fetch(job))), cx),
            },
            cx,
        );
    }

    fn show(&mut self, job: Job, results: Results, cx: &mut Context<Self>) {
        let runs = &mut self.runs;
        runs.held = Some(job.name.clone());
        runs.next = results.page.next;
        runs.total = results.page.total;
        runs.more = Load::default();
        runs.more_failed = None;
        runs.sorted = false;
        let more = runs.next.is_some();
        runs.grid.update(cx, |g, cx| {
            g.set_sort(None, cx);
            g.show(results.fields, results.page.rows, more, cx);
        });
        self.phase(Phase::Done(Box::new(job)), cx);
    }

    /// The next page of the rows that are shown.
    fn more(&mut self, cx: &mut Context<Self>) {
        let (Some(job), Some(page)) = (self.runs.held.clone(), self.runs.next.clone()) else {
            return;
        };
        if self.runs.more.value.is_busy() || self.runs.more_failed.is_some() {
            return;
        }
        let api = AppState::cloud(cx).bigquery.clone();
        load::start_with(
            self,
            cx,
            load::place(|v: &mut Self| &mut v.runs.more),
            async move { Ok(api.results(&job, Some(&page)).await) },
            |this, answer: Result<Results, CloudError>, cx| match answer {
                Ok(results) => {
                    this.runs.next = results.page.next;
                    let more = this.runs.next.is_some();
                    this.runs.grid.update(cx, |g, cx| g.add(results.page.rows, more, cx));
                }
                Err(e) => this.runs.more_failed = Some(e),
            },
        );
    }

    /// Stops what is running. A job that was started is cancelled in Google Cloud too.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        match self.runs.phase.clone() {
            Phase::Checking | Phase::Fetching => {
                self.runs.step.cancel();
                self.phase(Phase::Stopped, cx);
            }
            // The answer has to come first: before it there may be no job to cancel.
            Phase::Starting => {
                self.runs.stopping = true;
                cx.notify();
            }
            Phase::Queued(job) | Phase::Running(job) => self.cancel_job(job, cx),
            _ => {}
        }
    }

    fn cancel_job(&mut self, job: JobRef, cx: &mut Context<Self>) {
        self.runs.stopping = true;
        self.runs.wait = None;
        self.phase(Phase::Running(job.clone()), cx);
        let api = AppState::cloud(cx).bigquery.clone();
        let asked = job.clone();
        self.step(
            async move { api.cancel(&asked).await },
            move |this, answer, cx| match answer {
                Ok(job) => this.heard(job, cx),
                Err(e) if never_started(&job, &e) => this.phase(Phase::Stopped, cx),
                Err(e) => {
                    let e = may_still_run(e);
                    this.phase(Phase::Failed(Box::new(e), Box::new(Retry::Cancel(job))), cx)
                }
            },
            cx,
        );
    }

    fn try_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Failed(_, retry) = self.runs.phase.clone() else {
            return;
        };
        self.runs.stopping = false;
        match *retry {
            Retry::Check(query) => self.check(query, window.window_handle(), cx),
            Retry::Send(query, id) => self.send(query, id, cx),
            Retry::Poll(job) => self.poll(job, cx),
            Retry::Cancel(job) => self.cancel_job(job, cx),
            Retry::Fetch(job) => self.fetch(job, cx),
        }
    }

    /// Draws the time that has passed, while something runs.
    fn tick(&mut self, cx: &mut Context<Self>) {
        self.runs.clock = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let on = this.update(cx, |this, cx| {
                    cx.notify();
                    this.runs.busy() || matches!(this.runs.phase, Phase::Asking)
                });
                if !on.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    fn estimate_words(&self) -> Option<String> {
        match (&self.runs.wanted, self.runs.estimate.get()) {
            (Some(Err(name)), _) => Some(format!("Give @{name} a value first")),
            (_, Some(Ok(estimate))) => Some(match not_a_select(&estimate.statement) {
                Some(why) => why,
                None => estimate.words(),
            }),
            (_, Some(Err(e))) => Some(format!("No estimate. {}: {}", e.title(), e.detail)),
            _ if self.runs.estimate.value.is_busy() => Some("Estimating…".into()),
            _ => None,
        }
    }

    pub(super) fn render_run(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let words = self.estimate_words().map(SharedString::from);
        h_flex()
            .min_w_0()
            .gap(space::SM)
            .child(
                Button::new("run-query")
                    .fitted()
                    .primary()
                    .icon(IconName::Play)
                    .label("Run")
                    .accessibility_label("Run the query")
                    .tooltip_with_action(
                        "Run the statement at the cursor, or the selection",
                        &super::actions::Run,
                        Some("Query"),
                    )
                    .disabled(self.runs.busy())
                    .on_click(cx.listener(|this, _, window, cx| this.run(window, cx))),
            )
            .children(words.map(|words| {
                div()
                    .id("estimate")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(words.clone())
                    .min_w_0()
                    .truncate()
                    .tooltip(crate::ui::tip(words.clone()))
                    .text_color(cx.theme().muted_foreground)
                    .child(words)
            }))
    }

    pub(super) fn render_limit(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = Self::limit(cx);
        let shown = SharedString::from(format!("Limit: {}", bytes(chosen)));
        let view = cx.weak_entity();
        DropdownButton::new("limit")
            .button(
                Button::new("limit-shown")
                    .fitted()
                    .ghost()
                    .label(shown.clone())
                    .accessibility_label(shown)
                    .tooltip("The most that one query may read without asking"),
            )
            .menu_accessibility_label("Choose the limit for one query")
            .dropdown_menu(move |menu, _, _| {
                LIMITS.iter().fold(menu, |menu, &limit| {
                    let view = view.clone();
                    menu.item(
                        PopupMenuItem::new(bytes(limit))
                            .checked(limit == chosen)
                            .on_click(move |_, _, cx| {
                                AppState::edit_settings(cx, |s| s.bigquery_limit = Some(limit));
                                view.update(cx, |this, cx| {
                                    this.look(cx);
                                    cx.notify();
                                })
                                .ok();
                            }),
                    )
                })
            })
    }

    /// The line above the rows: how it ended, or what runs.
    fn status(&self, text: String, stop: bool, cx: &mut Context<Self>) -> AnyElement {
        let text = SharedString::from(text);
        h_flex()
            .px(space::MD)
            .py(space::XS)
            .gap(space::SM)
            .child(
                div()
                    .id("run-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .flex_1()
                    .min_w_0()
                    .text_color(cx.theme().muted_foreground)
                    .child(text),
            )
            .when(stop, |line| {
                line.child(
                    Button::new("stop-query")
                        .fitted()
                        .icon(IconName::CircleStop)
                        .label("Stop")
                        .accessibility_label("Stop the query")
                        .on_click(cx.listener(|this, _, _, cx| this.stop(cx))),
                )
            })
            .when(!stop && self.runs.held.is_some(), |line| {
                line.child(
                    Button::new("export")
                        .fitted()
                        .ghost()
                        .icon(IconName::Download)
                        .label("Export…")
                        .accessibility_label("Export the results")
                        .disabled(self.runs.exporter.read(cx).is_busy())
                        .on_click(cx.listener(|this, _, window, cx| this.export(None, window, cx))),
                )
            })
            .into_any_element()
    }

    /// Asks how to write the held rows, or only those at these places.
    fn export(&mut self, places: Option<&[usize]>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.runs.held.clone() else { return };
        let cells = self.runs.grid.read(cx).cells(cx);
        let loaded: Vec<_> = match places {
            Some(places) => places.iter().filter_map(|r| cells.rows.get(*r)).cloned().collect(),
            None => cells.rows.clone(),
        };
        let total = match places {
            Some(_) => loaded.len() as u64,
            None => self.runs.total.unwrap_or(loaded.len() as u64),
        };
        let found = Found {
            job,
            fields: cells.data.fields.clone(),
            selected: places.is_some(),
            loaded,
            total,
        };
        rows_file::ask(&self.runs.exporter, found, window, cx);
    }

    fn summary(&self, job: &Job, cx: &mut Context<Self>) -> String {
        let held = self.runs.grid.read(cx).len(cx) as u64;
        let total = self.runs.total.unwrap_or(held);
        let rows = match held < total {
            true => format!("{} of {}", plural(held, "row", "rows"), plural(total, "row", "rows")),
            false => plural(total, "row", "rows"),
        };
        let mut parts = vec![rows];
        parts.extend(job.bytes_billed.map(|n| format!("{} billed", bytes(n))));
        parts.extend(job.duration_ms().map(duration_ms));
        if job.cache_hit {
            parts.push("from cache".into());
        }
        if self.runs.sorted && held < total {
            parts.push("only the rows held here are sorted".into());
        }
        parts.join(" · ")
    }

    pub(super) fn render_results(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let seconds = self.runs.since.elapsed().as_secs();
        let held = self.runs.held.is_some();
        let phase = self.runs.phase.clone();
        let running = |what: &str| match self.runs.stopping {
            true => format!("Stopping… {seconds} s"),
            false => format!("{what} for {seconds} s"),
        };
        let before = match held {
            true => " · the rows below are from the run before",
            false => "",
        };
        let mistake = |text: String, cx: &mut Context<Self>| {
            let note = Note::new("run-error", Tone::Danger, text).role(Role::Alert).strip();
            v_flex()
                .child(note)
                .when(held, |c| {
                    c.child(self.status(before.trim_start_matches(" · ").into(), false, cx))
                })
                .into_any_element()
        };
        let head = match &phase {
            Phase::Idle | Phase::Asking => {
                if !held {
                    return None;
                }
                None
            }
            Phase::Checking => Some(self.status(running("Checking the query") + before, true, cx)),
            Phase::Starting => Some(self.status(running("Starting") + before, true, cx)),
            Phase::Queued(_) => Some(self.status(running("Queued") + before, true, cx)),
            Phase::Running(_) => Some(self.status(running("Running") + before, true, cx)),
            Phase::Fetching => Some(self.status(running("Reading the results") + before, true, cx)),
            Phase::Done(job) => {
                let text = self.summary(job, cx);
                Some(self.status(text, false, cx))
            }
            Phase::Stopped => Some(self.status(format!("The query was stopped{before}"), false, cx)),
            Phase::Refused(why) => Some(mistake(why.clone(), cx)),
            Phase::Rejected(why) => Some(mistake(why.clone(), cx)),
            Phase::Failed(error, _) => {
                let view = cx.weak_entity();
                let retry: crate::ui::Handler = Rc::new(move |window, cx| {
                    view.update(cx, |this, cx| this.try_again(window, cx)).ok();
                });
                match held {
                    false => Some(states::error("query-error", error, retry, cx).into_any_element()),
                    true => {
                        let why = error.detail.trim_end_matches('.');
                        let text = format!("{}. {why}{before}", error.title());
                        let again = Button::new("retry")
                            .fitted()
                            .label("Try again")
                            .on_click(cx.listener(|this, _, window, cx| this.try_again(window, cx)));
                        let note = Note::new("query-error", Tone::Danger, text)
                            .role(Role::Alert)
                            .strip()
                            .button(again);
                        Some(note.into_any_element())
                    }
                }
            }
        };
        let old = !matches!(phase, Phase::Done(_));
        let failed = self.runs.more_failed.as_ref().map(|e| {
            let text = format!("Not all rows came. {}.", e.title());
            let again = Button::new("more-again")
                .fitted()
                .label("Try again")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.runs.more_failed = None;
                    this.more(cx);
                }));
            Note::new("more-error", Tone::Danger, text).strip().button(again)
        });
        let view = cx.weak_entity();
        let export = move |places: &[usize], window: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| this.export(Some(places), window, cx)).ok();
        };
        let selected = selection(&self.runs.grid, self.runs.exporter.read(cx).is_busy(), export, cx);
        let head = match selected {
            Some(s) => {
                let bar = div().min_h(height::toolbar()).children(head);
                Some(s.over(bar, cx).into_any_element())
            }
            None => head,
        };
        let grid = held.then(|| states::dimmed(div().flex_1().min_h_0().child(self.runs.grid.clone()), old));
        Some(
            v_flex()
                .id("results")
                .size_full()
                .min_h_0()
                .child(self.runs.exporter.clone())
                .children(head)
                .children(failed)
                .children(grid)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_job_looked_for_where_it_runs_was_never_started() {
        let mut job = JobRef {
            project: "northwind-prod-4481".into(),
            id: "job".into(),
            location: None,
        };
        let missing = CloudError::new(ErrorKind::NotFound, "Not found: Job");
        assert!(!never_started(&job, &missing));
        assert!(may_still_run(missing.clone()).detail.contains("may still be running"));
        job.location = Some("europe-west3".into());
        assert!(never_started(&job, &missing));
        assert!(!never_started(&job, &CloudError::new(ErrorKind::Offline, "")));
    }
}

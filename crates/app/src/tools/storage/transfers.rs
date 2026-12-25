//! Every upload, download, copy, move and delete of one project, and the strip that shows them.
//! They go on while other folders, tools and projects are looked at.

use super::catalog::api;
use super::jobs::{Numbers, Outcome, Speed, Stage, Verb, keep_both};
use crate::state::AppState;
use crate::ui::{self, notice};
use cloud_core::CloudError;
use cloud_core::format::plural;
use cloud_gcp::storage::jobs::{Meter, Work, run};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, App, Context, EventEmitter, Role, SharedString, Task, TestSupportExt as _, Window, div, rems,
};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub enum TransfersEvent {
    /// Files of these buckets may be other ones now.
    Changed(Vec<String>),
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
    /// Shown in the Finder, or opened, when all of it worked.
    pub folder: Option<PathBuf>,
    /// Allow overwriting names that already exist.
    pub replace: bool,
}

struct Job {
    id: u64,
    verb: Verb,
    what: String,
    buckets: Vec<String>,
    folder: Option<PathBuf>,
    stage: Stage,
    meter: Arc<Meter>,
    counted: Arc<AtomicBool>,
    speed: Speed,
    began: Instant,
    outcome: Outcome,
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
            (true, false) => self.what.clone(),
            _ => format!("{verb} {}", self.what),
        }
    }

    fn numbers(&self) -> Numbers {
        Numbers::of(&self.meter)
    }

    fn text(&self) -> String {
        let n = self.numbers();
        match self.stage {
            Stage::Counting if n.files == 0 => "Looking for the files".into(),
            Stage::Counting => format!("{} found so far", plural(n.files, "file", "files")),
            Stage::Running => n.progress(self.speed.now()),
            Stage::Stopped => self.outcome.summary(self.verb, true),
            Stage::Ended => self.outcome.summary(self.verb, false),
        }
    }
}

pub struct Transfers {
    project: String,
    jobs: Vec<Job>,
    next: u64,
    window: AnyWindowHandle,
    ticking: Option<Task<()>>,
}

impl EventEmitter<TransfersEvent> for Transfers {}

impl Transfers {
    pub fn new(project: String, window: &Window) -> Self {
        Self {
            project,
            jobs: vec![],
            next: 1,
            window: window.window_handle(),
            ticking: None,
        }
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
            folder: order.folder,
            stage: Stage::Counting,
            meter: Arc::default(),
            counted: Arc::default(),
            speed: Speed::default(),
            began: Instant::now(),
            outcome: Outcome::default(),
            open: false,
            activity: None,
            task: None,
        });
        self.go(id, order.prepare, order.replace, cx);
    }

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
            let text = match clean {
                true => job.title(),
                false => format!("{}: {}", job.what, job.text()),
            };
            let window = self.window;
            cx.defer(move |cx| {
                window
                    .update(cx, |_, window, cx| match clean {
                        true => notice::done(text, window, cx),
                        false => notice::important(text, window, cx),
                    })
                    .ok();
            });
        }
        self.tell(id, cx);
        cx.notify();
    }

    fn tell(&self, id: u64, cx: &mut Context<Self>) {
        let job = self.jobs.iter().find(|j| j.id == id && j.verb.changes());
        if let Some(job) = job {
            cx.emit(TransfersEvent::Changed(job.buckets.clone()));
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
        self.tell(id, cx);
        cx.notify();
    }

    pub fn stop_all(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self.going().map(|j| j.id).collect();
        ids.into_iter().for_each(|id| self.stop(id, cx));
    }

    /// Goes on with a part of the files: the ones that failed, or whose names exist.
    fn again(&mut self, id: u64, work: Vec<Work>, replace: bool, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            job.open = false;
        }
        self.go(id, Box::new(move |_| Box::pin(async move { Ok(work) })), replace, cx);
    }

    fn try_failed(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            let work = std::mem::take(&mut job.outcome.failed);
            self.again(id, work.into_iter().map(|(w, _)| w).collect(), false, cx);
        }
    }

    fn existing(&mut self, id: u64, replace: bool, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            let work = std::mem::take(&mut job.outcome.existing);
            let work = if replace { work } else { keep_both(work) };
            self.again(id, work, replace, cx);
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
        run: impl Fn(&mut Self, u64, &mut Context<Self>) + 'static,
    ) -> Button {
        let id = job.id;
        Button::new(ui::id(format!("{name}-{id}")))
            .small()
            .outline()
            .label(label)
            .on_click(cx.listener(move |this, _, _, cx| run(this, id, cx)))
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
        let label = format!("{title}: {text}");
        let line = h_flex()
            .id(ui::id(format!("transfer-{}", job.id)))
            .test_support()
            .role(Role::Status)
            .aria_label(label)
            .min_h_9()
            .px_3()
            .py_1()
            .gap_3()
            .text_sm()
            .child(match icon {
                Some(icon) => Icon::new(icon)
                    .small()
                    .flex_none()
                    .text_color(colour)
                    .into_any_element(),
                None => Spinner::new().small().into_any_element(),
            })
            .child(
                div()
                    .min_w_0()
                    .max_w(rems(24.))
                    .truncate()
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .child(title.clone()),
            )
            .when(job.stage == Stage::Running, |row| {
                let part = job.numbers().part() * 100.;
                row.child(
                    Progress::new(ui::id(format!("transfer-bar-{}", job.id)))
                        .w(rems(8.))
                        .flex_none()
                        .value(part),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_features(ui::tabular())
                    .text_color(muted)
                    .child(text),
            );
        let line = if !over {
            line.child(self.button("stop-transfer", job, "Cancel", cx, Self::stop))
        } else {
            let o = &job.outcome;
            line.when(!o.existing.is_empty(), |row| {
                row.child(self.button("replace", job, "Replace", cx, |t, id, cx| t.existing(id, true, cx)))
                    .when(job.verb == Verb::Download, |row| {
                        row.child(self.button("keep-both", job, "Keep both", cx, |t, id, cx| t.existing(id, false, cx)))
                    })
                    .child(self.button("skip", job, "Skip", cx, Self::skip))
            })
            .when(!o.failed.is_empty(), |row| {
                let label = match o.failed.len() {
                    1 => "Try again",
                    _ => "Try these again",
                };
                row.child(self.button("try-failed", job, label, cx, Self::try_failed))
            })
            .when(!o.failed.is_empty() || !o.existing.is_empty(), |row| {
                let (label, icon) = match job.open {
                    true => ("Hide the files", IconName::ChevronDown),
                    false => ("Show the files", IconName::ChevronUp),
                };
                let id = job.id;
                row.child(
                    Button::new(ui::id(format!("transfer-files-{id}")))
                        .small()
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
                        .small()
                        .outline()
                        .label("Show in Finder")
                        .on_click(move |_, _, cx| cx.reveal_path(&path)),
                )
            })
            .child(
                Button::new(ui::id(format!("clear-{}", job.id)))
                    .small()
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
        let row = |i: usize, name: String, why: String| {
            h_flex()
                .id(ui::id(format!("transfer-file-{i}")))
                .test_support()
                .role(Role::ListItem)
                .aria_label(format!("{name}: {why}"))
                .items_start()
                .gap_3()
                .child(div().min_w_0().flex_shrink_0().max_w(rems(24.)).truncate().child(name))
                .child(div().flex_1().min_w_0().text_color(muted).child(why))
        };
        h_flex()
            .items_start()
            .pl(rems(2.75))
            .pr_3()
            .pb_2()
            .gap_3()
            .text_sm()
            .child(
                v_flex()
                    .id(ui::id(format!("transfer-list-{}", job.id)))
                    .flex_1()
                    .min_w_0()
                    .max_h(rems(8.))
                    .overflow_y_scroll()
                    .gap_1()
                    .children(
                        all.into_iter()
                            .take(MOST)
                            .enumerate()
                            .map(|(i, (n, why))| row(i, n, why)),
                    )
                    .when(more > 0, |col| {
                        let text: SharedString = format!("And {more} more. Copy the list to see all of them.").into();
                        col.child(div().text_color(muted).child(text))
                    }),
            )
            .child(
                Button::new(ui::id(format!("copy-files-{}", job.id)))
                    .small()
                    .ghost()
                    .icon(IconName::Copy)
                    .accessibility_label("Copy this list")
                    .tooltip("Copy this list")
                    .on_click(move |_, _, cx: &mut App| ui::copy(whole.clone(), cx)),
            )
    }
}

impl Render for Transfers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .max_h(rems(15.))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .when(over > 1, |col| {
                col.child(
                    h_flex().px_3().pb_1().justify_end().child(
                        Button::new("clear-finished")
                            .small()
                            .ghost()
                            .label("Clear the finished ones")
                            .on_click(cx.listener(|this, _, _, cx| this.clear_finished(cx))),
                    ),
                )
            })
    }
}

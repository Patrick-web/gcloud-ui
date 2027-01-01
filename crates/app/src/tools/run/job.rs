//! The page of one job: its runs, what came of each task, and its settings.

use super::actions::OpenLogs;
use super::catalog::Catalog;
use super::parts;
use super::settings::Settings;
use super::state::key;
use super::tasks::Tasks;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::actions::Stop;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::{Fitted as _, Tone, views};
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{Item, Listing, Row, heads_led};
use crate::ui::note::Note;
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::format::{count, plural};
use cloud_core::iam::file::table;
use cloud_core::run::{Execution, Job, Logs, RunState, duration};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const HEADS: [&str; 5] = ["Run", "Status", "Tasks", "Took", "Started"];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Runs,
    Settings,
}

pub struct JobPage {
    project: String,
    catalog: Entity<Catalog>,
    /// "location/name".
    key: String,
    part: Part,
    runs: Load<Vec<Execution>>,
    /// The runs were asked for.
    asked: bool,
    /// The run that is open, with its tasks.
    tasks: Option<(Entity<Tasks>, Subscription)>,
    settings: Entity<Settings>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    /// Holds the keyboard where there is no search box.
    keyboard: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<super::state::Place>> for JobPage {}

impl JobPage {
    pub fn new(
        project: String,
        catalog: Entity<Catalog>,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[2].rest = true;
        let (search, listing, wired) = browse::wire("Find a run", "Runs", heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        subscriptions.push(cx.observe(&catalog, |this, _, cx| {
            this.load_once(cx);
            this.fill(cx);
            this.arrange(cx);
        }));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| this.arrange(cx)));
        let mut this = Self {
            project,
            catalog,
            key,
            part: Part::Runs,
            runs: Load::default(),
            asked: false,
            tasks: None,
            settings: cx.new(Settings::new),
            search,
            listing,
            saving: Load::default(),
            keyboard: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.load_once(cx);
        this.fill(cx);
        this
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub(super) fn job<'a>(&self, cx: &'a App) -> Option<&'a Job> {
        let all = self.catalog.read(cx).jobs.get()?;
        all.list.iter().find(|j| key(&j.location, &j.id) == self.key)
    }

    fn fill(&mut self, cx: &mut Context<Self>) {
        let found = self.job(cx).map(|j| j.settings.clone()).unwrap_or_default();
        self.settings.update(cx, |s, cx| s.set(&found, cx));
    }

    fn load_once(&mut self, cx: &mut Context<Self>) {
        if !self.asked {
            self.load(cx);
        }
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        if let Some((tasks, _)) = &self.tasks {
            tasks.update(cx, |t, cx| t.load(cx));
        }
        let Some(name) = self.job(cx).map(|j| j.name.clone()) else {
            return;
        };
        self.asked = true;
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move { cloud.run.executions(&project, &name).await };
        load::start_with(
            self,
            cx,
            load::place(|p: &mut Self| &mut p.runs),
            work,
            |_, mut found: Vec<Execution>, cx| {
                found.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
                // Once the answer is in its place.
                let page = cx.entity();
                cx.defer(move |cx| page.update(cx, |p, cx| p.arrange(cx)));
                found
            },
        );
    }

    pub fn busy(&self, cx: &App) -> bool {
        self.runs.value.is_busy() || self.tasks.as_ref().is_some_and(|(t, _)| t.read(cx).busy())
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some((tasks, _)) = &self.tasks {
            tasks.update(cx, |t, cx| t.cancel(cx));
        }
        self.cancel(cx);
    }

    /// Covers a revealed value, when what showed it is left.
    pub fn cover(&mut self, cx: &mut Context<Self>) {
        self.settings.update(cx, |s, cx| {
            s.hide();
            cx.notify();
        });
    }

    fn show(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.part = part;
        self.settings.update(cx, |s, _| s.hide());
        self.arrange(cx);
        self.focus_handle(cx).focus(window, cx);
    }

    fn open_run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.runs.get().into_iter().flatten();
        let (Some(run), Some(job)) = (all.into_iter().find(|r| r.id == id).cloned(), self.job(cx)) else {
            return;
        };
        let (project, job, location) = (self.project.clone(), job.id.clone(), job.location.clone());
        let tasks = cx.new(|cx| Tasks::new(project, job, location, run, window, cx));
        let told = cx.observe(&tasks, |_, _, cx| cx.notify());
        tasks.focus_handle(cx).focus(window, cx);
        self.tasks = Some((tasks, told));
        cx.notify();
    }

    fn wanted(&self, cx: &App) -> Vec<&Execution> {
        let query = browse::query(self, cx);
        let all = self.runs.get().into_iter().flatten();
        all.filter(|r| r.id.to_lowercase().contains(&query)).collect()
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        let (now, zone) = (OffsetDateTime::now_utc(), ui::local_offset());
        let rows = self.wanted(cx).into_iter().map(|r| Row {
            id: r.id.clone(),
            items: vec![
                Item::text(r.id.clone()).icon(IconName::SquareTerminal).opens(),
                parts::run_state(Some(r.state)),
                Item::text(r.counts()),
                Item::text(duration(&r.started, &r.completed)),
                Item::moment(&r.started, now, zone),
            ],
            acts: vec![],
        });
        rows.collect()
    }

    fn words(&self, cx: &App) -> Option<String> {
        let all = self.runs.get()?.len();
        let shown = self.listing.read(cx).len(cx);
        let words = plural(all as i128, "run", "runs");
        Some(match shown != all {
            true => format!("{} of {words}", count(shown as i128)),
            false if !self.listing.read(cx).is_sorted(cx) => format!("{words}, newest first"),
            false => words,
        })
    }

    /// The logs of the chosen run, or of the whole job.
    pub(super) fn logs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((tasks, _)) = &self.tasks {
            return tasks.update(cx, |t, cx| t.logs(window, cx));
        }
        let run = (self.part == Part::Runs)
            .then(|| self.listing.read(cx).selected(cx))
            .flatten();
        let Some(job) = self.job(cx) else {
            return;
        };
        let of = match &run {
            Some(execution) => Logs::Run {
                job: &job.id,
                execution,
            },
            None => Logs::Job(&job.id),
        };
        let visit = parts::logs_visit(&self.project, of, &job.location);
        window.dispatch_action(visit, cx);
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
            this.load(cx);
        });
        let stop = ui::handler(cx, |this: &mut Self, _, cx| {
            this.cancel(cx);
        });
        let catalog = self.catalog.read(cx);
        match &catalog.jobs.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => return states::loading("Loading the job", stop, window, cx).into_any_element(),
            Remote::Failed(e, None) => return states::error("run-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        if self.job(cx).is_none() {
            let title = "This job is not here";
            return states::empty(
                IconName::FileQuestionMark,
                title,
                "It was deleted, or its region could not be read.",
                cx,
            )
            .into_any_element();
        }
        if self.part == Part::Settings {
            return self.settings.clone().into_any_element();
        }
        match &self.runs.value {
            Remote::Idle => states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => states::loading("Loading runs", stop, window, cx).into_any_element(),
            Remote::Failed(e, None) => states::error("run-runs-error", e, retry, cx).into_any_element(),
            _ if self.runs.get().is_some_and(Vec::is_empty) => {
                let how = "Run it from the web console or with gcloud, and its runs are listed here.";
                states::empty(IconName::Rocket, "This job never ran", how, cx).into_any_element()
            }
            _ if self.listing.read(cx).len(cx) == 0 => {
                states::empty(IconName::SearchX, "No run matches", "Any part of a name finds it.", cx)
                    .into_any_element()
            }
            _ => self.listing.clone().into_any_element(),
        }
    }

    fn strips(&self) -> Vec<AnyElement> {
        let Some(run) = self.runs.get().and_then(|r| r.first()) else {
            return vec![];
        };
        if run.state != RunState::Failed {
            return vec![];
        }
        let note = Note::new("run-reason", Tone::Danger, run.reason.clone())
            .title("The newest run failed")
            .strip();
        vec![note.into_any_element()]
    }
}

impl Browse for JobPage {
    type To = super::state::Place;

    fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    fn listing(&self) -> &Entity<Listing> {
        &self.listing
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        // It needs the window, for the keyboard.
        let (page, row) = (cx.entity(), row.to_string());
        cx.defer(move |cx| {
            let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) else {
                return;
            };
            window
                .update(cx, |_, window, cx| {
                    page.update(cx, |p, cx| p.open_run(&row, window, cx));
                })
                .ok();
        });
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.runs.value.is_busy();
        if loading {
            self.runs.cancel();
            cx.notify();
        }
        loading
    }
}

impl Exports for JobPage {
    const KEYS: &'static str = "CloudRun";

    fn saving(&self) -> &Load<()> {
        &self.saving
    }

    fn saving_mut(&mut self) -> &mut Load<()> {
        &mut self.saving
    }

    fn ready(&self, cx: &App) -> bool {
        self.listing.read(cx).len(cx) > 0
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let rows = self.wanted(cx).into_iter().map(|r| {
            vec![
                r.id.clone(),
                r.state.word().to_string(),
                r.counts(),
                duration(&r.started, &r.completed),
                r.started.clone(),
            ]
        });
        let name = self.job(cx).map_or(self.key.as_str(), |j| j.id.as_str());
        Sheet {
            name: format!("Runs of {name}"),
            count: plural(self.listing.read(cx).len(cx) as i128, "run", "runs"),
            text: table(&HEADS, rows, None),
            whole: true,
        }
    }
}

impl Focusable for JobPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match (&self.tasks, self.part) {
            (Some((tasks, _)), _) => tasks.focus_handle(cx),
            (None, Part::Runs) => browse::focus(self, cx),
            (None, Part::Settings) => self.settings.focus_handle(cx),
        }
    }
}

impl Render for JobPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match &self.tasks {
            Some((tasks, _)) => tasks.clone().into_any_element(),
            None => {
                let runs = self.part == Part::Runs;
                let body = self.body(window, cx);
                let weak = cx.entity().downgrade();
                let tabs = views(
                    "run-parts",
                    [(Part::Runs, "Runs"), (Part::Settings, "Settings")],
                    self.part,
                    move |part, window, cx| {
                        let part = *part;
                        weak.update(cx, |p, cx| p.show(part, window, cx)).ok();
                    },
                );
                let logs = Button::new("run-logs")
                    .fitted()
                    .primary()
                    .icon(IconName::FileText)
                    .label("Open logs")
                    .on_click(cx.listener(|this, _, window, cx| this.logs(window, cx)));
                let retry = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.catalog.update(cx, |c, cx| c.load(cx));
                    this.load(cx);
                });
                let mut strips = self.strips();
                let jobs = self.catalog.read(cx).jobs.get();
                let missed = jobs.zip(self.job(cx));
                let missed = missed.and_then(|(all, j)| parts::kept(&all.missed, &j.location, retry.clone()));
                strips.extend(missed);
                strips.extend(match runs {
                    true => parts::stale(&self.runs, retry, cx),
                    false => parts::stale(&self.catalog.read(cx).jobs, retry, cx),
                });
                let around = Around {
                    id: "run-job",
                    bar: "run-job-bar",
                    search: "search-runs",
                    left_out: ("run-only-reads", "This tool only reads"),
                    title: self.job(cx).map_or_else(|| self.key.clone(), |j| j.id.clone()),
                    count: ("run-count", runs.then(|| self.words(cx)).flatten()),
                    parts: Some(tabs.into_any_element()),
                    layout: None,
                    find: runs.then_some("Find a run"),
                    main: Some(logs.into_any_element()),
                    strips,
                    body,
                    read_at: match runs {
                        true => self.runs.read_at(),
                        false => self.catalog.read(cx).jobs.read_at(),
                    },
                };
                browse::frame(self, around, cx).into_any_element()
            }
        };
        div()
            .size_full()
            .track_focus(&self.keyboard)
            .on_action(cx.listener(|this, _: &OpenLogs, window, cx| this.logs(window, cx)))
            // Escape closes the run before it leaves the job.
            .on_action(cx.listener(|this, _: &Stop, window, cx| match this.tasks.take() {
                Some(_) => {
                    this.focus_handle(cx).focus(window, cx);
                    cx.notify();
                }
                None => cx.propagate(),
            }))
            .child(page)
    }
}

//! The tasks of one run, the failed ones first.

use super::parts;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::Fitted as _;
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{Item, Listing, Row, heads_led};
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::format::{count, plural};
use cloud_core::iam::file::table;
use cloud_core::run::{Execution, Logs, Task, duration};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};

const HEADS: [&str; 6] = ["Task", "Status", "Exit code", "Took", "Tried again", "Reason"];

pub struct Tasks {
    project: String,
    job: String,
    location: String,
    run: Execution,
    tasks: Load<Vec<Task>>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<super::state::Place>> for Tasks {}

fn cells(t: &Task) -> [String; 4] {
    [
        t.exit.map(|e| e.to_string()).unwrap_or_default(),
        duration(&t.started, &t.completed),
        count(i128::from(t.retried)),
        t.reason.clone(),
    ]
}

impl Tasks {
    pub fn new(
        project: String,
        job: String,
        location: String,
        run: Execution,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[5].rest = true;
        let (search, listing, wired) = browse::wire("Find a task", "Tasks", heads, window, cx);
        let mut this = Self {
            project,
            job,
            location,
            run,
            tasks: Load::default(),
            search,
            listing,
            saving: Load::default(),
            _subscriptions: wired.into(),
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let (cloud, project, run) = (AppState::cloud(cx), self.project.clone(), self.run.name.clone());
        let work = async move { cloud.run.tasks(&project, &run).await };
        load::start_with(
            self,
            cx,
            load::place(|p: &mut Self| &mut p.tasks),
            work,
            |_, found: Vec<Task>, cx| {
                // Once the answer is in its place.
                let page = cx.entity();
                cx.defer(move |cx| page.update(cx, |p, cx| p.arrange(cx)));
                found
            },
        );
    }

    pub fn busy(&self) -> bool {
        self.tasks.value.is_busy()
    }

    /// The logs of the chosen task, or of the whole run.
    pub fn logs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = self.listing.read(cx).selected(cx);
        let (job, execution) = (&self.job, &self.run.id);
        let of = match &task {
            Some(task) => Logs::Task { job, execution, task },
            None => Logs::Run { job, execution },
        };
        window.dispatch_action(parts::logs_visit(&self.project, of, &self.location), cx);
    }

    fn wanted(&self, cx: &App) -> Vec<&Task> {
        let query = browse::query(self, cx);
        let all = self.tasks.get().into_iter().flatten();
        all.filter(|t| {
            format!("task {} {} {}", t.index, t.state.word(), t.reason)
                .to_lowercase()
                .contains(&query)
        })
        .collect()
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        let rows = self.wanted(cx).into_iter().map(|t| {
            let [exit, took, retried, reason] = cells(t);
            Row {
                id: t.index.to_string(),
                items: vec![
                    Item::text(format!("Task {}", t.index))
                        .icon(IconName::SquareTerminal)
                        .opens(),
                    parts::run_state(Some(t.state)),
                    Item::number(t.exit.unwrap_or_default() as f64, exit),
                    Item::text(took),
                    Item::number(t.retried as f64, retried),
                    Item::text(reason.clone()).exact(reason),
                ],
                acts: vec![],
            }
        });
        rows.collect()
    }

    fn words(&self, cx: &App) -> Option<String> {
        let all = self.tasks.get()?.len();
        let shown = self.listing.read(cx).len(cx);
        let words = plural(all as i128, "task", "tasks");
        Some(match shown != all {
            true => format!("{} of {words}", count(shown as i128)),
            false if !self.listing.read(cx).is_sorted(cx) => format!("{words}, failed first"),
            false => words,
        })
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        let stop = ui::handler(cx, |this: &mut Self, _, cx| {
            this.cancel(cx);
        });
        match &self.tasks.value {
            Remote::Idle => states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => states::loading("Loading tasks", stop, window, cx).into_any_element(),
            Remote::Failed(e, None) => states::error("run-tasks-error", e, retry, cx).into_any_element(),
            _ if self.listing.read(cx).len(cx) == 0 => states::empty(
                IconName::SearchX,
                "No task matches",
                "A number, a status or a reason finds it.",
                cx,
            )
            .into_any_element(),
            _ => self.listing.clone().into_any_element(),
        }
    }
}

impl Browse for Tasks {
    const OPENS: bool = false;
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

    fn open(&mut self, _: &str, cx: &mut Context<Self>) {
        // A task has no page of its own: its lines are what there is to open.
        let page = cx.entity();
        cx.defer(move |cx| {
            let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) else {
                return;
            };
            window
                .update(cx, |_, window, cx| page.update(cx, |p, cx| p.logs(window, cx)))
                .ok();
        });
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.busy();
        if loading {
            self.tasks.cancel();
            cx.notify();
        }
        loading
    }
}

impl Exports for Tasks {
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
        let rows = self.wanted(cx).into_iter().map(|t| {
            let [exit, took, retried, reason] = cells(t);
            vec![
                t.index.to_string(),
                t.state.word().to_string(),
                exit,
                took,
                retried,
                reason,
            ]
        });
        Sheet {
            name: format!("Tasks of {}", self.run.id),
            count: plural(self.listing.read(cx).len(cx) as i128, "task", "tasks"),
            text: table(&HEADS, rows, None),
            whole: true,
        }
    }
}

impl Focusable for Tasks {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        browse::focus(self, cx)
    }
}

impl Render for Tasks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.body(window, cx);
        let logs = Button::new("run-logs")
            .fitted()
            .primary()
            .icon(IconName::FileText)
            .label("Open logs")
            .on_click(cx.listener(|this, _, window, cx| this.logs(window, cx)));
        let around = Around {
            id: "run-tasks",
            bar: "run-tasks-bar",
            search: "search-tasks",
            left_out: ("run-only-reads", "This tool only reads"),
            title: self.run.id.clone(),
            count: ("task-count", self.words(cx)),
            parts: None,
            layout: None,
            find: Some("Find a task"),
            main: Some(logs.into_any_element()),
            strips: parts::stale(&self.tasks, ui::handler(cx, |this: &mut Self, _, cx| this.load(cx)), cx)
                .into_iter()
                .collect(),
            body,
            read_at: self.tasks.read_at(),
        };
        browse::frame(self, around, cx)
    }
}

//! The page of one queue: what it does, its tasks next first, and one of them beside the list.

use super::act::{self, Action};
use super::catalog::{Catalog, TasksChanged};
use super::parts;
use super::state::{self, Memory};
use super::task::{Asked, TaskPanel};
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, search_field};
use crate::ui::desk::{self, Desk, Width};
use crate::ui::export::Sheet;
use crate::ui::facts::Facts;
use crate::ui::header::Header;
use crate::ui::listing::{self, Item, Listing, Row, heads_led};
use crate::ui::tokens::{height, width};
use crate::ui::{self, export, states};
use cloud_core::Remote;
use cloud_core::format::{count, date_time, parse_time, plural};
use cloud_core::iam::file::table;
use cloud_core::scheduling::{Outcome, Queue, State, Task};
use gpui_kit::assets::IconName;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const FIND: &str = "Find a task";
const HEADS: [&str; 4] = ["Task", "Next try", "Tries", "Answer"];

pub struct QueuePage {
    /// Holds the keyboard while the box of the settings is open.
    held: FocusHandle,
    project: String,
    /// "location/name".
    pub key: String,
    queue: Queue,
    catalog: Entity<Catalog>,
    /// The list of the queues, which stands before the tasks in columns.
    queues: Entity<Listing>,
    tasks: Load<Vec<Task>>,
    open: Option<String>,
    /// A task to open that was asked for before the tasks were read.
    asked: Option<String>,
    desk: Desk<TaskPanel>,
    _subscriptions: Vec<Subscription>,
}

impl QueuePage {
    pub fn new(
        project: String,
        catalog: Entity<Catalog>,
        key: String,
        queue: Queue,
        queues: Entity<Listing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[0].rest = true;
        // Why a task failed is read in full.
        heads[3].share = 3.2;
        heads[2].number = true;
        let panel = cx.new(|cx| TaskPanel::new(project.clone(), catalog.clone(), cx));
        let (read, kept) = (project.clone(), project.clone());
        let width = Width {
            id: "scheduler-tasks-panes",
            read: Box::new(move |cx| Memory::read(&read, cx).panel),
            keep: Box::new(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size))),
        };
        let (desk, mut subscriptions) = Desk::new(panel.clone(), FIND, "Tasks", heads, width, window, cx);
        desk.listing
            .update(cx, |l, cx| l.set_lines(height::TWO_LINE_ROW, false, cx));
        subscriptions.push(cx.subscribe_in(
            &panel,
            window,
            |page: &mut Self, _, asked: &Asked, window, cx| match asked {
                Asked::Step(by) => desk::step(page, *by, cx),
                Asked::Close => desk::close(page, window, cx),
            },
        ));
        // Its numbers and its state may have changed.
        subscriptions.push(cx.observe(&catalog, |this, catalog, cx| {
            if let Some(queue) = catalog.read(cx).queue(&this.key) {
                let was = std::mem::replace(&mut this.queue, queue.clone());
                // A paused queue says other things about its tasks.
                match was.state == this.queue.state {
                    true => cx.notify(),
                    false => desk::Page::arrange(this, cx),
                }
            }
        }));
        subscriptions.push(cx.subscribe(&catalog, |this, _, _: &TasksChanged, cx| this.load(cx)));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| {
            desk::Page::arrange(this, cx)
        }));
        let mut this = Self {
            held: cx.focus_handle(),
            project,
            key,
            queue,
            catalog,
            queues,
            tasks: Load::default(),
            open: None,
            asked: None,
            desk,
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    pub fn has_data(&self) -> bool {
        self.tasks.get().is_some()
    }

    pub fn busy(&self) -> bool {
        self.tasks.value.is_busy()
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let (cloud, project, queue) = (AppState::cloud(cx), self.project.clone(), self.queue.resource.clone());
        let work = async move { cloud.tasks.tasks(&project, &queue).await };
        let keep = |_: &mut Self, found: Vec<Task>, cx: &mut Context<Self>| {
            // When the answer is in its place: the rows are made from it.
            let page = cx.entity();
            cx.defer(move |cx| page.update(cx, desk::Page::arrange));
            found
        };
        load::start_with(self, cx, load::place(|p: &mut Self| &mut p.tasks), work, keep);
    }

    /// The tasks that were read, by name.
    pub fn ids(&self) -> Option<Vec<String>> {
        Some(self.tasks.get()?.iter().map(|t| t.id.clone()).collect())
    }

    /// What can be done with what is open: its open task, and the queue.
    pub fn actions(&self) -> Vec<Action> {
        let task = self
            .open
            .as_ref()
            .and_then(|open| self.tasks.get()?.iter().find(|t| t.id == *open));
        let mut all: Vec<Action> = task.map(act::of_task).into_iter().collect();
        all.push(act::of_queue(&self.queue).1);
        all
    }

    /// Shows a task that was asked for from elsewhere, whatever the search hid.
    pub fn reveal(&mut self, task: &str, window: &mut Window, cx: &mut Context<Self>) {
        desk::search(self, "", window, cx);
        self.asked = Some(task.to_string());
        self.show_asked(cx);
    }

    fn show_asked(&mut self, cx: &mut Context<Self>) {
        if self.tasks.get().is_none() {
            return;
        }
        let Some(task) = self.asked.take() else {
            return;
        };
        let at = self.desk.listing.read(cx).ids(cx).position(|id| id == task);
        self.desk.listing.update(cx, |l, cx| l.select(at, cx));
        desk::Page::open(self, &task, cx);
    }

    fn wanted(&self, cx: &App) -> Vec<&Task> {
        let query = self.desk.query(cx).to_lowercase();
        let all = self.tasks.get().into_iter().flatten();
        all.filter(|t| t.id.to_lowercase().contains(&query) || t.sends.to_lowercase().contains(&query))
            .collect()
    }

    fn row(task: &Task, paused: bool, now: OffsetDateTime) -> Row {
        let answer = match &task.outcome {
            Some(outcome) => parts::outcome(outcome),
            None => Item::text("None").tone(Tone::Quiet),
        };
        Row {
            id: task.id.clone(),
            items: vec![
                Item::text(task.id.clone())
                    .icon(IconName::FileText)
                    .opens()
                    .below(task.sends.clone()),
                Self::next_try(task, paused, now),
                Item::number(task.tries as f64, count(i128::from(task.tries))),
                answer,
            ],
            acts: vec![],
        }
    }

    fn next_try(task: &Task, paused: bool, now: OffsetDateTime) -> Item {
        let zone = ui::local_offset();
        match parse_time(&task.next) {
            _ if paused => Item::text("Not while paused").tone(Tone::Quiet),
            Some(due) if due <= now => Item::number(due.unix_timestamp() as f64, state::overdue(due, now))
                .exact(date_time(&task.next, zone))
                .tone(Tone::Warning),
            _ => Item::moment(&task.next, now, zone),
        }
    }

    fn words(&self, cx: &App) -> Option<String> {
        let read = self.tasks.get()?.len();
        let shown = self.desk.listing.read(cx).len(cx);
        // Every page was read, so this counts them all. The queue's own number may be behind.
        let mut words = match read {
            0 => "No tasks".to_string(),
            _ => plural(read as i128, "task", "tasks"),
        };
        if shown < read {
            words = format!("{} of {words}", count(shown as i128));
        }
        if self.queue.state == State::Paused {
            words += ", paused";
        }
        Some(words)
    }

    /// What the queue is set to, when it is asked for.
    fn details(&self) -> impl IntoElement + use<> {
        let settings = state::settings(&self.queue);
        let held = self.held.clone();
        let trigger = Button::new("queue-details")
            .fitted()
            .ghost()
            .icon(IconName::Info)
            .label("Details");
        Popover::new("queue-settings")
            .track_focus(&self.held)
            .trigger(trigger)
            .content(move |_, _, _| {
                let add = |facts: Facts, (name, value): &(&'static str, String)| facts.fact(*name, value.clone());
                // Tab stays in the box, so that Escape still closes it.
                let facts = settings.iter().fold(Facts::default(), add);
                div()
                    .w(width::PANEL)
                    .child(facts)
                    .focus_trap("queue-settings-trap", &held)
            })
    }
}

/// Under the name of a task in a column: why it failed, or when it is tried next.
fn note(row: &Row) -> Item {
    let answer = row.item(3);
    match answer.is_failure() {
        true => answer.clone(),
        false => row.item(1).clone(),
    }
}

impl desk::Page for QueuePage {
    type Side = TaskPanel;
    const KEYS: &'static str = "Scheduler";

    fn desk(&self) -> &Desk<TaskPanel> {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk<TaskPanel> {
        &mut self.desk
    }

    fn before(&self, cx: &App) -> Vec<Entity<Listing>> {
        let queues = Some(self.queues.clone()).filter(|q| q.read(cx).is_column());
        Vec::from_iter(queues)
    }

    fn nothing_chosen(&self) -> &'static str {
        "No task chosen"
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let now = OffsetDateTime::now_utc();
        let paused = self.queue.state == State::Paused;
        let rows = self.wanted(cx).into_iter().map(|t| Self::row(t, paused, now)).collect();
        self.desk.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        desk::keep_to_list(self, cx);
        self.show_asked(cx);
        if let Some(open) = self.open.clone() {
            self.open(&open, cx);
        }
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        let stale = self.tasks.value.error().cloned().zip(self.tasks.read_at());
        let stale = stale.and_then(|(e, at)| states::stale_bar("scheduler-stale", &e, at, retry, cx));
        stale.into_iter().map(|n| div().child(n).into_any_element()).collect()
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        match &self.tasks.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    desk::Page::cancel(this, cx);
                });
                return states::loading_stoppable("Loading tasks", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => {
                let words = (
                    "You can't list the tasks of this queue",
                    "the tasks of a queue of Cloud Tasks",
                );
                return parts::failed(&self.project, words, e, retry, cx);
            }
            _ => {}
        }
        match self.desk.listing.read(cx).len(cx) {
            0 if self.tasks.get().is_some_and(Vec::is_empty) => states::empty(
                IconName::CalendarClock,
                "No tasks",
                "Nothing waits in this queue now.",
                cx,
            )
            .into_any_element(),
            0 => states::empty(
                IconName::SearchX,
                "No task matches",
                "Any part of a name or a target finds it.",
                cx,
            )
            .into_any_element(),
            _ => self.desk.listing.clone().into_any_element(),
        }
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let Some(task) = self.tasks.get().and_then(|t| t.iter().find(|t| t.id == row)).cloned() else {
            return;
        };
        self.open = Some(row.to_string());
        self.desk.panel.update(cx, |p, cx| p.show(task, cx));
        cx.notify();
    }

    fn is_open(&self) -> bool {
        self.open.is_some()
    }

    fn shut(&mut self) {
        self.open = None;
    }

    fn hides_open(&self, cx: &App) -> bool {
        let wanted = self.wanted(cx);
        self.open
            .as_ref()
            .is_some_and(|open| wanted.iter().all(|t| t.id != *open))
    }

    fn choose(&mut self, _: &str, _: &str, _: &mut Window, _: &mut Context<Self>) {}

    fn sheet(&self, cx: &App) -> Sheet {
        let rows = self.wanted(cx).into_iter().map(|t| {
            vec![
                t.id.clone(),
                t.sends.clone(),
                t.next.clone(),
                t.tries.to_string(),
                match &t.outcome {
                    Some(Outcome::Succeeded) => "Succeeded".to_string(),
                    Some(Outcome::Failed(why)) => format!("Failed: {why}"),
                    None => String::new(),
                },
            ]
        });
        Sheet {
            name: format!("Tasks of {}", self.queue.id),
            count: plural(self.desk.listing.read(cx).len(cx) as i128, "task", "tasks"),
            text: table(&["Task", "Sends", "Next try", "Tries", "Answer"], rows, None),
            whole: true,
        }
    }

    fn counted(&self, cx: &App) -> Option<(&'static str, String)> {
        self.words(cx).map(|words| ("task-count", words))
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        ("scheduler-no-delete", "Tasks can't be deleted here")
    }

    fn read_at(&self, _: &App) -> Option<OffsetDateTime> {
        self.tasks.read_at()
    }

    fn widen(&mut self, _: &mut Context<Self>) -> bool {
        false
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

impl Focusable for QueuePage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.field(cx)
    }
}

impl Render for QueuePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        parts::in_columns(&self.project, &self.desk.listing, note, cx);
        parts::in_columns(&self.project, &self.queues, listing::names, cx);
        let key = self.key.clone();
        self.queues.update(cx, |queues, cx| {
            queues.behind(true);
            queues.select_id(&key, cx);
        });
        let (id, change) = act::of_queue(&self.queue);
        let change = act::button(id, change, &self.catalog, cx);
        let field = search_field(&self.desk.search, FIND, cx).id("search-scheduler");
        let bar = Header::new("scheduler-bar")
            .search(field)
            .right(parts::layout(&self.project, cx))
            .right(self.details())
            .right(export::button(self, cx))
            .right(change);
        desk::frame(self, "tasks", "Tasks", bar, window, cx)
    }
}

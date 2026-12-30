//! The page with every job of the project, failed first, and one of them beside the list.

use super::act::{self, Action};
use super::catalog::{Catalog, key};
use super::job::{Asked, JobPanel};
use super::parts;
use super::state::{Memory, Place, View};
use crate::state::AppState;
use crate::ui::browse::Go;
use crate::ui::controls::{Tone, search_field};
use crate::ui::desk::{self, Desk, Width};
use crate::ui::export::Sheet;
use crate::ui::header::Header;
use crate::ui::listing::{Item, Row, heads_led};
use crate::ui::tokens::height;
use crate::ui::{self, export, states};
use cloud_core::Remote;
use cloud_core::format::{count, plural};
use cloud_core::iam::file::table;
use cloud_core::scheduling::{Job, Outcome, cron_words};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const FIND: &str = "Find a job";
const HEADS: [&str; 5] = ["Job", "Schedule", "Next run", "Last run", "State"];

pub struct Jobs {
    project: String,
    catalog: Entity<Catalog>,
    open: Option<String>,
    desk: Desk<JobPanel>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<Place>> for Jobs {}

impl Jobs {
    pub fn new(project: String, catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[0].rest = true;
        // The schedule and why the last run failed are read in full.
        heads[1].share = 2.2;
        heads[3].share = 2.2;
        let panel = cx.new(|cx| JobPanel::new(project.clone(), catalog.clone(), cx));
        let (read, kept) = (project.clone(), project.clone());
        let width = Width {
            id: "scheduler-jobs-panes",
            read: Box::new(move |cx| Memory::read(&read, cx).panel),
            keep: Box::new(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size))),
        };
        let (desk, mut subscriptions) = Desk::new(panel.clone(), FIND, "Jobs", heads, width, window, cx);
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
        subscriptions.push(cx.observe(&catalog, |this, _, cx| desk::Page::arrange(this, cx)));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| {
            desk::Page::arrange(this, cx)
        }));
        let mut this = Self {
            project,
            catalog,
            open: None,
            desk,
            _subscriptions: subscriptions,
        };
        desk::Page::arrange(&mut this, cx);
        this
    }

    /// What can be done with the open job.
    pub fn actions(&self, cx: &App) -> Vec<Action> {
        let jobs = self.catalog.read(cx).jobs.get().into_iter().flat_map(|j| &j.list);
        let open = jobs.filter(|j| self.open.as_deref() == Some(&key(&j.location, &j.id)));
        open.flat_map(act::of_job).map(|(_, action)| action).collect()
    }

    /// Shows a job that was asked for from elsewhere, whatever the search hid.
    pub fn reveal(&mut self, job: &str, window: &mut Window, cx: &mut Context<Self>) {
        desk::search(self, "", window, cx);
        let at = self.desk.listing.read(cx).ids(cx).position(|id| id == job);
        self.desk.listing.update(cx, |l, cx| l.select(at, cx));
        desk::Page::open(self, job, cx);
    }

    fn wanted<'a>(&self, cx: &'a App) -> Vec<&'a Job> {
        let query = self.desk.query(cx).to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&query);
        let all = self.catalog.read(cx).jobs.get().into_iter().flat_map(|j| &j.list);
        let mut wanted: Vec<_> = all
            .filter(|j| has(&j.id) || has(&j.description) || has(&j.sends))
            .collect();
        wanted.sort_by_key(|j| !matches!(j.outcome, Some(Outcome::Failed(_))));
        wanted
    }

    fn row(job: &Job, now: OffsetDateTime) -> Row {
        let schedule = match cron_words(&job.cron) {
            Some(words) => Item::text(words).below(format!("{}, {}", job.cron, job.zone)),
            None => Item::code(job.cron.clone()).below(job.zone.clone()),
        };
        let next = match job.next.is_empty() {
            true => Item::text("Not while paused").tone(Tone::Quiet),
            false => Item::moment(&job.next, now, ui::local_offset()),
        };
        Row {
            id: key(&job.location, &job.id),
            items: vec![
                Item::text(job.id.clone())
                    .icon(IconName::Clock)
                    .opens()
                    .below(job.description.clone()),
                schedule,
                next,
                parts::last_run(job.outcome.as_ref(), &job.last, now),
                parts::state(job.state),
            ],
            acts: vec![],
        }
    }

    fn words(&self, cx: &App) -> Option<String> {
        let jobs = self.catalog.read(cx).jobs.get()?;
        let all = jobs.list.len();
        let shown = self.desk.listing.read(cx).len(cx);
        if shown != all {
            return Some(format!(
                "{} of {}",
                count(shown as i128),
                plural(all as i128, "job", "jobs")
            ));
        }
        let locations = jobs.list.iter().map(|j| j.location.as_str());
        let mut words = parts::counted(all, ("job", "jobs"), locations, !jobs.missed.is_empty());
        if all > 0 && !self.desk.listing.read(cx).is_sorted(cx) {
            words += ", failed first";
        }
        Some(words)
    }

    fn missed(&self, cx: &App) -> Option<String> {
        parts::missed("jobs", &self.catalog.read(cx).jobs.get()?.missed)
    }

    fn retry(cx: &mut Context<Self>) -> ui::Handler {
        ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_jobs(cx));
        })
    }
}

/// Under the name of a job in a column: that it failed, or when it runs next.
fn note(row: &Row) -> Item {
    let last = row.item(3);
    match last.is_failure() {
        true => last.clone(),
        false => row.item(2).clone(),
    }
}

impl desk::Page for Jobs {
    type Side = JobPanel;
    const KEYS: &'static str = "Scheduler";

    fn counted(&self, cx: &App) -> Option<(&'static str, String)> {
        self.words(cx).map(|words| ("job-count", words))
    }

    fn desk(&self) -> &Desk<JobPanel> {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk<JobPanel> {
        &mut self.desk
    }

    fn nothing_chosen(&self) -> &'static str {
        "No job chosen"
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let now = OffsetDateTime::now_utc();
        let rows = self.wanted(cx).into_iter().map(|j| Self::row(j, now)).collect();
        self.desk.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        desk::keep_to_list(self, cx);
        // What is open may have run again.
        if let Some(open) = self.open.clone() {
            self.open(&open, cx);
        }
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let retry = Self::retry(cx);
        let load = &self.catalog.read(cx).jobs;
        let stale = load.value.error().cloned().zip(load.read_at());
        let failed = load.value.error().is_some();
        let stale = stale.and_then(|(e, at)| states::stale_bar("scheduler-stale", &e, at, retry.clone(), cx));
        // A failed refresh says more than the location that was missing before it.
        let missed = self
            .missed(cx)
            .filter(|_| !failed)
            .map(|text| desk::missing("scheduler-missed", text, ("scheduler-again", &retry), []));
        [stale, missed]
            .into_iter()
            .flatten()
            .map(|n| div().child(n).into_any_element())
            .collect()
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = Self::retry(cx);
        let load = &self.catalog.read(cx).jobs;
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    desk::Page::cancel(this, cx);
                });
                return states::loading_stoppable("Loading jobs", 8, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => {
                let words = ("You can't list scheduled jobs", "the jobs of Cloud Scheduler");
                return parts::failed(&self.project, words, e, retry, cx);
            }
            _ => {}
        }
        if load.get().is_some_and(|j| j.list.is_empty() && j.missed.is_empty()) {
            let command = format!(
                "gcloud scheduler jobs create http NAME --schedule=\"0 * * * *\" --uri=URL --location=europe-west1 --project={}",
                self.project
            );
            let text = "A scheduled job sends a request on a timetable. This project has none yet.";
            return parts::none("No scheduled jobs", text, command, cx);
        }
        match self.desk.listing.read(cx).len(cx) {
            0 => {
                let open = load.get().is_some_and(|j| !j.missed.is_empty());
                let title = desk::no_match("No job matches", open);
                let how = "Any part of a name, a description or a target finds it.";
                states::empty(title, how, cx).into_any_element()
            }
            _ => self.desk.listing.clone().into_any_element(),
        }
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let Some(job) = self.catalog.read(cx).job(row).cloned() else {
            return;
        };
        self.open = Some(row.to_string());
        self.desk.panel.update(cx, |p, cx| p.show(job, cx));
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
            .is_some_and(|open| wanted.iter().all(|j| key(&j.location, &j.id) != *open))
    }

    fn choose(&mut self, _: &str, _: &str, _: &mut Window, _: &mut Context<Self>) {}

    fn sheet(&self, cx: &App) -> Sheet {
        let rows = self.wanted(cx).into_iter().map(|j| {
            vec![
                j.id.clone(),
                j.location.clone(),
                j.description.clone(),
                j.cron.clone(),
                j.zone.clone(),
                j.next.clone(),
                j.last.clone(),
                match &j.outcome {
                    Some(Outcome::Succeeded) => "Succeeded".to_string(),
                    Some(Outcome::Failed(why)) => format!("Failed: {why}"),
                    None => String::new(),
                },
                j.state.word().to_string(),
                j.sends.clone(),
            ]
        });
        let heads = [
            "Job",
            "Location",
            "Description",
            "Schedule",
            "Time zone",
            "Next run",
            "Last run",
            "Result",
            "State",
            "Sends",
        ];
        let missed = self.missed(cx);
        Sheet {
            name: format!("Scheduled jobs of {}", self.project),
            count: plural(self.desk.listing.read(cx).len(cx) as i128, "job", "jobs"),
            text: table(&heads, rows, missed.as_deref()),
            whole: missed.is_none(),
        }
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        (
            "scheduler-last-run",
            "Only the last run of a job. Earlier runs are in Logs",
        )
    }

    fn read_at(&self, cx: &App) -> Option<OffsetDateTime> {
        self.catalog.read(cx).jobs.read_at()
    }

    fn widen(&mut self, _: &mut Context<Self>) -> bool {
        false
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.catalog.read(cx).jobs.value.is_busy();
        if loading {
            self.catalog.update(cx, |c, cx| c.cancel(cx));
        }
        loading
    }
}

impl Focusable for Jobs {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.field(cx)
    }
}

impl Render for Jobs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = search_field(&self.desk.search, FIND, cx).id("search-scheduler");
        let bar = Header::new("scheduler-bar")
            .tabs(parts::switch(View::Jobs, cx))
            .search(field)
            .right(parts::layout(&self.project, cx))
            .right(export::button(self, cx));
        parts::in_columns(&self.project, &self.desk.listing, note, cx);
        desk::frame(self, "jobs", "Jobs", bar, window, cx)
    }
}

//! The query jobs of the project, newest first, with one of them beside the list.

use super::job_panel::{self, Asked, JobPanel};
use crate::load::{self, Load};
use crate::shell::questions;
use crate::state::AppState;
use crate::ui::controls::{Filter, Fitted as _, filters, folder_tabs, search_field};
use crate::ui::desk::{self, Desk, Width};
use crate::ui::export::Sheet;
use crate::ui::header::Header;
use crate::ui::listing::{Item, Row, heads_led};
use crate::ui::prompt::Confirm;
use crate::ui::tokens::{height, space};
use crate::ui::{self, access, notice, states};
use cloud_core::Remote;
use cloud_core::bigquery::{Job, JobRef, Outcome};
use cloud_core::format::{bytes, count, duration_ms, plural};
use cloud_core::iam::file::table;
use cloud_gcp::{JobFilter, JobPage};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use std::collections::BTreeSet;
use time::OffsetDateTime;

const FIND: &str = "Find in the SQL, the user or the job ID";
const HEADS: [&str; 6] = ["Started", "State", "User", "Billed", "Duration", "SQL"];

/// The two views of the tool.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Data,
    History,
}

/// The switch between them, at the left of the header.
pub fn switch(shown: View, show: impl Fn(View, &mut Window, &mut App) + 'static) -> AnyElement {
    let ways = [(View::Data, "Data"), (View::History, "History")];
    folder_tabs("bigquery-view", ways, shown, move |view, window, cx| {
        show(*view, window, cx)
    })
    .into_any_element()
}

pub enum HistoryEvent {
    Data,
    /// The SQL of a job is wanted in a tab.
    Open {
        location: String,
        sql: String,
    },
}

pub struct History {
    project: String,
    jobs: Vec<Job>,
    /// Where the next page starts.
    next: Option<String>,
    everyone: bool,
    /// Ready once a page has arrived.
    load: Load<()>,
    state: Option<Outcome>,
    open: Option<String>,
    cancelling: BTreeSet<String>,
    desk: Desk<JobPanel>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<HistoryEvent> for History {}

impl History {
    pub fn new(project: String, width: Width, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[3].number = true;
        heads[4].number = true;
        heads[5].rest = true;
        heads[5].share = 2.5;
        let panel = cx.new(JobPanel::new);
        let (desk, mut subscriptions) = Desk::new(panel.clone(), FIND, "Query jobs", heads, width, window, cx);
        desk.listing.update(cx, |l, cx| l.set_lines(height::ROW, false, cx));
        subscriptions.push(cx.subscribe_in(
            &panel,
            window,
            |page: &mut Self, _, asked: &Asked, window, cx| match asked {
                Asked::Step(by) => desk::step(page, *by, cx),
                Asked::Close => desk::close(page, window, cx),
                Asked::Open => page.open_in_tab(cx),
                Asked::Cancel => page.ask_cancel(window, cx),
            },
        ));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| {
            desk::Page::arrange(this, cx)
        }));
        let mut this = Self {
            project,
            jobs: vec![],
            next: None,
            everyone: true,
            load: Load::default(),
            state: None,
            open: None,
            cancelling: BTreeSet::new(),
            desk,
            _subscriptions: subscriptions,
        };
        this.read(None, cx);
        this
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.read(None, cx);
    }

    pub fn busy(&self) -> bool {
        self.load.value.is_busy()
    }

    /// Reads the first page, or the one that `page` names and adds it.
    fn read(&mut self, page: Option<String>, cx: &mut Context<Self>) {
        let (api, project) = (AppState::cloud(cx).bigquery.clone(), self.project.clone());
        let filter = JobFilter {
            everyone: true,
            state: None,
        };
        let first = page.is_none();
        load::start_with(
            self,
            cx,
            load::place(|this: &mut Self| &mut this.load),
            async move { api.jobs(&project, filter, page.as_deref()).await },
            move |this, found: JobPage, cx| {
                if first {
                    this.jobs = found.jobs;
                } else {
                    this.jobs.extend(found.jobs);
                }
                this.next = found.next;
                this.everyone = found.everyone;
                desk::Page::arrange(this, cx);
            },
        );
        cx.notify();
    }

    fn more(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.next.clone()
            && !self.busy()
        {
            self.read(Some(page), cx);
        }
    }

    fn found(&self, id: &str) -> Option<&Job> {
        self.jobs.iter().find(|j| j.name.id == id)
    }

    /// The jobs that have what was typed, of any state.
    fn matching<'a>(&'a self, cx: &App) -> impl Iterator<Item = &'a Job> + use<'a> {
        let query = self.desk.query(cx).to_lowercase();
        self.jobs.iter().filter(move |j| {
            let has = |text: &str| text.to_lowercase().contains(&query);
            has(&j.sql) || has(&j.name.id) || j.user.as_deref().is_some_and(has)
        })
    }

    fn wanted(&self, cx: &App) -> Vec<&Job> {
        self.matching(cx)
            .filter(|j| self.state.is_none_or(|state| j.outcome() == state))
            .collect()
    }

    fn row(job: &Job, now: OffsetDateTime) -> Row {
        let started = match job_panel::when(job.started.or(job.created)) {
            Some(at) => Item::at(at, now, ui::local_offset()),
            None => Item::unknown(),
        };
        let number = |n: Option<u64>, say: fn(u64) -> String| match n {
            Some(n) => Item::number(n as f64, say(n)),
            None => Item::unknown(),
        };
        let (icon, tone) = job_panel::look(job.outcome());
        let user = match &job.user {
            Some(user) => Item::text(user.clone()),
            None => Item::unknown(),
        };
        let sql = job.sql.split_whitespace().collect::<Vec<_>>().join(" ");
        Row {
            id: job.name.id.clone(),
            items: vec![
                started.opens(),
                Item::text(job_panel::word(job.outcome())).icon(icon).tone(tone),
                user,
                number(job.bytes_billed, bytes),
                number(job_panel::took(job), duration_ms),
                Item::code(sql),
            ],
            acts: vec![],
        }
    }

    fn words(&self, cx: &App) -> Option<String> {
        self.load.read_at()?;
        let all = self.jobs.len();
        let shown = self.desk.listing.read(cx).len(cx);
        let loaded = match self.next {
            Some(_) => format!("{} loaded", plural(all as i128, "job", "jobs")),
            None => plural(all as i128, "job", "jobs"),
        };
        Some(match shown == all {
            true => loaded,
            false => format!("{} of {loaded}", count(shown as i128)),
        })
    }

    fn retry(cx: &mut Context<Self>) -> ui::Handler {
        ui::handler(cx, |this: &mut Self, _, cx| this.reload(cx))
    }

    fn open_in_tab(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.open.as_deref().and_then(|id| self.found(id)) else {
            return;
        };
        cx.emit(HistoryEvent::Open {
            location: job.name.location.clone().unwrap_or_default(),
            sql: job.sql.clone(),
        });
    }

    fn ask_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.open.as_deref().and_then(|id| self.found(id)).cloned() else {
            return;
        };
        let page = cx.entity();
        let again = {
            let page = page.clone();
            move |window: &mut Window, cx: &mut App| page.update(cx, |p, cx| p.ask_cancel(window, cx))
        };
        if !questions::may_change(&self.project, again, window, cx) {
            return;
        }
        let user = job.user.clone().unwrap_or_else(|| "Not shown to you".into());
        let mut question = Confirm::new("Cancel this query job?", "Cancel job")
            .text("The query stops and gives no result. What it has read can still be billed.")
            .fact("Job ID", job.name.id.clone())
            .fact("Started by", user)
            .code(job.sql.clone())
            .cancel("Let it run")
            .danger();
        if AppState::settings(cx).is_production(&self.project) {
            let project = self.project.clone();
            question = question.warning("This is a production project.").typed(project);
        }
        let send = move |window: &mut Window, cx: &mut App| {
            page.update(cx, |p, cx| p.cancel_job(job.clone(), window, cx));
        };
        question.ask(send, window, cx);
    }

    /// The job whose panel is open.
    pub fn open_job(&self) -> Option<&JobRef> {
        let open = self.open.as_deref()?;
        self.jobs.iter().find(|j| j.name.id == open).map(|j| &j.name)
    }

    fn cancel_job(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) {
        if !self.cancelling.insert(job.name.id.clone()) {
            return;
        }
        desk::Page::arrange(self, cx);
        let (api, name) = (AppState::cloud(cx).bigquery.clone(), job.name.clone());
        let call = AppState::cloud(cx).runtime.run(async move { api.cancel(&name).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = call.await;
            this.update_in(cx, |this, window, cx| {
                this.cancelling.remove(&job.name.id);
                match result {
                    Ok(now) => {
                        let words = match now.outcome() {
                            Outcome::Queued | Outcome::Running => "Asked Google to cancel the job",
                            _ => "The job has ended",
                        };
                        notice::done(words, window, cx);
                        if let Some(kept) = this.jobs.iter_mut().find(|j| j.name.id == now.name.id) {
                            *kept = now;
                        }
                    }
                    Err(e) => notice::failed(format!("The job was not cancelled. {}", e.explanation()), window, cx),
                }
                desk::Page::arrange(this, cx);
            })
            .ok();
        })
        .detach();
    }

    fn render_states(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let outcomes = [
            (Outcome::Running, "state-running"),
            (Outcome::Queued, "state-queued"),
            (Outcome::Succeeded, "state-succeeded"),
            (Outcome::Failed, "state-failed"),
            (Outcome::Cancelled, "state-cancelled"),
        ];
        let all: Vec<Filter<Outcome>> = outcomes
            .into_iter()
            .map(|(value, id)| Filter {
                value,
                id,
                name: job_panel::word(value),
                found: self.matching(cx).filter(|j| j.outcome() == value).count(),
                least: self.next.is_some(),
            })
            .collect();
        let page = cx.entity().downgrade();
        let choose = move |state, _: &mut Window, cx: &mut App| {
            page.update(cx, |this, cx| {
                this.state = state;
                desk::Page::arrange(this, cx);
            })
            .ok();
        };
        filters("job-states", "State", all, self.state, choose, cx)
    }
}

impl desk::Page for History {
    type Side = JobPanel;
    const KEYS: &'static str = "BigQueryHistory";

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
        if let Some(open) = self.open.clone() {
            self.open(&open, cx);
        }
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.load.read_at().is_none() {
            return vec![];
        }
        let retry = Self::retry(cx);
        let stale = self.load.value.error().cloned().zip(self.load.read_at());
        let stale = stale.and_then(|(e, at)| states::stale_bar("history-stale", &e, at, retry, cx));
        stale
            .map(|n| div().child(n).into_any_element())
            .into_iter()
            .chain([self.render_states(cx)])
            .collect()
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = Self::retry(cx);
        match &self.load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading if self.load.read_at().is_none() => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    desk::Page::cancel(this, cx);
                });
                return states::loading_stoppable("Loading jobs", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => {
                let words = ("You can't list query jobs", "the query jobs");
                let ids = ("history-barred", "history-error");
                return access::cant_list(ids, &self.project, words, e, &retry, cx);
            }
            _ => {}
        }
        let list = match self.desk.listing.read(cx).len(cx) {
            0 if self.jobs.is_empty() && self.next.is_none() => states::empty(
                IconName::SearchX,
                "No query jobs",
                "Nothing has run in this project lately.",
                cx,
            )
            .into_any_element(),
            0 => {
                let how = match self.next {
                    Some(_) => "Only the loaded jobs were searched. Load more to look further.",
                    None => "Any part of the SQL, the user or the job ID finds it.",
                };
                states::empty(IconName::SearchX, "No job matches", how, cx).into_any_element()
            }
            _ => self.desk.listing.clone().into_any_element(),
        };
        let more = self.next.is_some().then(|| {
            h_flex().flex_none().justify_center().py(space::XS).child(
                Button::new("more-jobs")
                    .fitted()
                    .ghost()
                    .label("Load more")
                    .accessibility_label("Load more jobs")
                    .loading(self.busy())
                    .on_click(cx.listener(|this, _, _, cx| this.more(cx))),
            )
        });
        v_flex()
            .size_full()
            .child(div().flex_1().min_h_0().child(list))
            .children(more)
            .into_any_element()
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let Some(job) = self.found(row).cloned() else {
            return;
        };
        let cancelling = self.cancelling.contains(row);
        self.open = Some(row.to_string());
        self.desk.panel.update(cx, |p, cx| p.show(job, cancelling, cx));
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
            .is_some_and(|open| wanted.iter().all(|j| j.name.id != *open))
    }

    fn choose(&mut self, _: &str, _: &str, _: &mut Window, _: &mut Context<Self>) {}

    fn sheet(&self, cx: &App) -> Sheet {
        let rows = self.wanted(cx).into_iter().map(|j| {
            vec![
                j.name.id.clone(),
                job_panel::word(j.outcome()).to_string(),
                j.user.clone().unwrap_or_default(),
                j.sql.clone(),
            ]
        });
        Sheet {
            name: format!("Query jobs of {}", self.project),
            count: plural(self.desk.listing.read(cx).len(cx) as i128, "job", "jobs"),
            text: table(&["Job ID", "State", "User", "SQL"], rows, None),
            whole: self.next.is_none(),
        }
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        match self.everyone {
            true => ("history-whose", "Everyone's query jobs in this project"),
            false => (
                "history-whose",
                "Only your own query jobs. Everyone's need bigquery.jobs.listAll",
            ),
        }
    }

    fn read_at(&self, _: &App) -> Option<OffsetDateTime> {
        self.load.read_at()
    }

    fn widen(&mut self, cx: &mut Context<Self>) -> bool {
        let narrowed = self.state.take().is_some();
        if narrowed {
            self.arrange(cx);
        }
        narrowed
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.busy();
        if loading {
            self.load.cancel();
            cx.notify();
        }
        loading
    }
}

impl Focusable for History {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.field(cx)
    }
}

impl Render for History {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = search_field(&self.desk.search, FIND, cx).id("search-jobs");
        let page = cx.entity().downgrade();
        let tabs = switch(View::History, move |view, _, cx| {
            if view == View::Data {
                page.update(cx, |_, cx| cx.emit(HistoryEvent::Data)).ok();
            }
        });
        let bar = Header::new("bigquery-bar").tabs(tabs).search(field);
        desk::frame(self, "history", "Query history", bar, window, cx)
    }
}

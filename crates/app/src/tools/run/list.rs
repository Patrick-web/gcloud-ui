//! The two lists of the tool: every service, and every job.

use super::actions::{CopyAddress, OpenLogs};
use super::catalog::Catalog;
use super::parts;
use super::state::{Place, key};
use crate::load::Load;
use crate::shell::actions::Visit;
use crate::state::AppState;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::{Fitted as _, views};
use crate::ui::desk;
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{Act, Item, Listing, ListingEvent, Row, heads_led};
use crate::ui::{self, access, states};
use cloud_core::denied::{Sort, Unread};
use cloud_core::format::{count, plural};
use cloud_core::iam::file::table;
use cloud_core::run::{Health, Job, Logs, RunState, Service, log_link};
use cloud_core::{CloudError, Remote};
use cloud_gcp::registry::Missed;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use std::collections::BTreeSet;
use time::OffsetDateTime;

const SERVICES: [&str; 5] = ["Service", "Status", "Location", "Traffic", "Last change"];
const JOBS: [&str; 5] = ["Job", "Last run", "Started", "Location", "Runs"];

pub struct List {
    project: String,
    catalog: Entity<Catalog>,
    jobs: bool,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<Place>> for List {}

/// What the menu of a row can do besides opening it.
const LOGS: &str = "logs";
const ADDRESS: &str = "address";

/// What was read of the list, whichever it is.
struct Read<'a> {
    all: usize,
    missed: &'a [Missed],
}

impl List {
    pub fn new(
        project: String,
        catalog: Entity<Catalog>,
        jobs: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(if jobs { &JOBS } else { &SERVICES });
        let (find, name) = match jobs {
            true => ("Find a job", "Jobs"),
            false => ("Find a service", "Services"),
        };
        match jobs {
            true => heads[4].number = true,
            false => heads[3].rest = true,
        }
        let (search, listing, wired) = browse::wire(find, name, heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        subscriptions.push(cx.subscribe_in(&listing, window, Self::on_act));
        subscriptions.push(cx.observe(&catalog, |this, _, cx| this.arrange(cx)));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| this.arrange(cx)));
        let mut this = Self {
            project,
            catalog,
            jobs,
            search,
            listing,
            saving: Load::default(),
            _subscriptions: subscriptions,
        };
        this.arrange(cx);
        this
    }

    /// One and many of what is listed.
    fn noun(&self) -> (&'static str, &'static str) {
        match self.jobs {
            true => ("job", "jobs"),
            false => ("service", "services"),
        }
    }

    /// Whether the search lets this row through.
    fn holds(&self, row: &str, cx: &App) -> bool {
        match self.jobs {
            true => self.jobs_wanted(cx).iter().any(|j| key(&j.location, &j.id) == row),
            false => self.services(cx).iter().any(|s| key(&s.location, &s.id) == row),
        }
    }

    /// Chooses a row, whatever the search hid.
    pub fn reveal(&mut self, row: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The search stays as it was left, unless it hides the row.
        if !self.holds(row, cx) {
            self.search.update(cx, |s, cx| s.set_value("", window, cx));
            self.arrange(cx);
        }
        self.listing.update(cx, |l, cx| l.select_id(row, cx));
    }

    fn services<'a>(&self, cx: &'a App) -> Vec<&'a Service> {
        let query = browse::query(self, cx);
        let all = self.catalog.read(cx).services.get().into_iter().flat_map(|s| &s.list);
        let has = |text: &str| text.to_lowercase().contains(&query);
        let mut wanted: Vec<_> = all.filter(|s| has(&s.id) || has(&s.location) || has(&s.uri)).collect();
        // What needs a look comes first, and the rest go by name.
        let rank = |h: Health| match h {
            Health::Failed => 0,
            Health::Deploying => 1,
            _ => 2,
        };
        wanted.sort_by_key(|s| (rank(s.health), s.id.as_str()));
        wanted
    }

    fn jobs_wanted<'a>(&self, cx: &'a App) -> Vec<&'a Job> {
        let query = browse::query(self, cx);
        let all = self.catalog.read(cx).jobs.get().into_iter().flat_map(|s| &s.list);
        let has = |text: &str| text.to_lowercase().contains(&query);
        let mut wanted: Vec<_> = all.filter(|j| has(&j.id) || has(&j.location)).collect();
        let failed = |j: &Job| j.last.as_ref().is_some_and(|l| l.1 == RunState::Failed);
        wanted.sort_by_key(|j| (!failed(j), j.id.as_str()));
        wanted
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        let (now, zone) = (OffsetDateTime::now_utc(), ui::local_offset());
        let act = |id, label, icon| Act { id, label, icon };
        let logs = act(LOGS, "Open logs", IconName::FileText);
        let address = act(ADDRESS, "Copy address", IconName::Copy);
        let row = |location: &str, id: &str, items, acts| Row {
            id: key(location, id),
            items,
            acts,
        };
        if self.jobs {
            let rows = self.jobs_wanted(cx).into_iter().map(|j| {
                let started = match &j.last {
                    Some((_, _, at)) => Item::moment(at, now, zone),
                    None => Item::text(""),
                };
                let items = vec![
                    Item::text(j.id.clone()).icon(IconName::SquareTerminal).opens(),
                    parts::run_state(j.last.as_ref().map(|l| l.1)),
                    started,
                    Item::text(j.location.clone()),
                    Item::number(j.runs as f64, count(i128::from(j.runs))),
                ];
                row(&j.location, &j.id, items, vec![logs.clone()])
            });
            return rows.collect();
        }
        let rows = self.services(cx).into_iter().map(|s| {
            // The name of the service is in the first column already.
            let split = s.split().replace(&format!("{}-", s.id), "");
            let items = vec![
                Item::text(s.id.clone()).icon(IconName::Server).opens(),
                parts::health(s.health),
                Item::text(s.location.clone()),
                Item::text(split),
                Item::moment(&s.updated, now, zone),
            ];
            row(&s.location, &s.id, items, vec![logs.clone(), address.clone()])
        });
        rows.collect()
    }

    fn read<'a>(&self, cx: &'a App) -> Option<Read<'a>> {
        let catalog = self.catalog.read(cx);
        match self.jobs {
            true => catalog.jobs.get().map(|j| Read {
                all: j.list.len(),
                missed: &j.missed,
            }),
            false => catalog.services.get().map(|s| Read {
                all: s.list.len(),
                missed: &s.missed,
            }),
        }
    }

    /// Whether the list shows something of a location that could not be read this time.
    fn kept(&self, cx: &App) -> bool {
        let catalog = self.catalog.read(cx);
        match self.jobs {
            true => catalog.jobs.get().is_some_and(|j| {
                j.list
                    .iter()
                    .any(|one| j.missed.iter().any(|m| m.location == one.location))
            }),
            false => catalog.services.get().is_some_and(|s| {
                s.list
                    .iter()
                    .any(|one| s.missed.iter().any(|m| m.location == one.location))
            }),
        }
    }

    /// "120 services in 4 regions, failed first".
    fn words(&self, cx: &App) -> Option<String> {
        let read = self.read(cx)?;
        let (one, many) = self.noun();
        let shown = self.listing.read(cx).len(cx);
        if shown != read.all {
            let all = plural(read.all as i128, one, many);
            return Some(format!("{} of {all}", count(shown as i128)));
        }
        let mut words = plural(read.all as i128, one, many);
        if !read.missed.is_empty() {
            words = format!("At least {words}");
        }
        let catalog = self.catalog.read(cx);
        let places: BTreeSet<&str> = match self.jobs {
            true => catalog.jobs.get()?.list.iter().map(|j| j.location.as_str()).collect(),
            false => catalog
                .services
                .get()?
                .list
                .iter()
                .map(|s| s.location.as_str())
                .collect(),
        };
        if !places.is_empty() {
            words += &format!(" in {}", plural(places.len() as i128, "region", "regions"));
        }
        if read.all > 0 && !self.listing.read(cx).is_sorted(cx) {
            words += ", failed first";
        }
        Some(words)
    }

    /// What was chosen in the menu of a row.
    fn on_act(&mut self, _: &Entity<Listing>, event: &ListingEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ListingEvent::Act { row, act } = event else {
            return;
        };
        self.listing.update(cx, |l, cx| l.select_id(row, cx));
        match *act {
            LOGS => self.logs(window, cx),
            _ => self.copy_address(window, cx),
        }
    }

    /// The address of the chosen service.
    fn copy_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.listing.read(cx).selected(cx) else {
            return;
        };
        let found = self.services(cx).into_iter().find(|s| key(&s.location, &s.id) == row);
        if let Some(s) = found.filter(|_| !self.jobs) {
            parts::copy_address(s.uri.clone(), window, cx);
        }
    }

    fn logs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.listing.read(cx).selected(cx) else {
            return;
        };
        let Some((location, id)) = row.split_once('/') else {
            return;
        };
        let of = match self.jobs {
            true => Logs::Job(id),
            false => Logs::Service(id),
        };
        let visit = Visit {
            tool: "logging".into(),
            place: log_link(&self.project, of, location),
        };
        window.dispatch_action(Box::new(visit), cx);
    }

    fn render_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = retry(cx);
        let catalog = self.catalog.read(cx);
        let (_, many) = self.noun();
        let (idle, loading, failed_with) = match self.jobs {
            true => state_of(&catalog.jobs.value),
            false => state_of(&catalog.services.value),
        };
        if idle {
            return states::cancelled(retry, cx).into_any_element();
        }
        if loading {
            let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                this.cancel(cx);
            });
            let label = if self.jobs { "Loading jobs" } else { "Loading services" };
            return states::loading(label, stop, window, cx).into_any_element();
        }
        if let Some(e) = failed_with {
            return failed(&self.project, many, &e, retry, cx);
        }
        let Some(read) = self.read(cx) else {
            return div().into_any_element();
        };
        if read.all == 0 && read.missed.is_empty() {
            return self.render_none(cx);
        }
        let open = !read.missed.is_empty();
        match self.listing.read(cx).len(cx) {
            0 => {
                let title = match self.jobs {
                    true => "No job matches",
                    false => "No service matches",
                };
                let title = desk::no_match(title, open);
                states::empty(IconName::SearchX, title, "Any part of a name or a region finds it.", cx)
                    .into_any_element()
            }
            _ => self.listing.clone().into_any_element(),
        }
    }

    fn render_none(&self, cx: &mut Context<Self>) -> AnyElement {
        let project = &self.project;
        let (title, text, label, command) = match self.jobs {
            true => (
                "No jobs",
                "A Cloud Run job runs a container until it is done. This project has none yet.",
                "Copy the command that creates one",
                format!("gcloud run jobs create NAME --image=IMAGE --region=europe-west1 --project={project}"),
            ),
            false => (
                "No services",
                "Cloud Run serves containers over HTTPS. This project has no service yet.",
                "Copy the command that deploys one",
                format!("gcloud run deploy NAME --image=IMAGE --region=europe-west1 --project={project}"),
            ),
        };
        states::empty(IconName::Rocket, title, text, cx)
            .child(
                Button::new("copy-create")
                    .fitted()
                    .icon(IconName::Copy)
                    .label(label)
                    .on_click(move |_, _, cx| ui::copy("Command", command.clone(), cx)),
            )
            .into_any_element()
    }
}

fn retry(cx: &mut Context<List>) -> ui::Handler {
    ui::handler(cx, |this: &mut List, _, cx| {
        this.catalog.update(cx, |c, cx| c.load(cx));
    })
}

/// Whether nothing was asked, whether the first answer is awaited, and what went wrong instead.
fn state_of<T>(value: &Remote<T>) -> (bool, bool, Option<CloudError>) {
    match value {
        Remote::Idle => (true, false, None),
        Remote::Loading => (false, true, None),
        Remote::Failed(e, None) => (false, false, Some(e.clone())),
        _ => (false, false, None),
    }
}

/// Why the list can't be read.
fn failed(project: &str, many: &str, e: &CloudError, retry: ui::Handler, cx: &App) -> AnyElement {
    let Some(permission) = access::permission(e) else {
        return states::error("run-error", e, retry, cx).into_any_element();
    };
    let report = access::Report {
        what: "the services and jobs of Cloud Run",
        places: vec![Unread {
            sort: Sort::Project,
            name: project.to_string(),
            id: format!("projects/{project}"),
            permission: Some(permission.to_string()),
            why: e.explanation(),
        }],
    };
    let title = match many {
        "jobs" => "You can't list jobs",
        _ => "You can't list services",
    };
    access::barred("run-barred", title, &report, &retry, cx)
}

impl Browse for List {
    type To = Place;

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
        cx.emit(Go(Place {
            jobs: self.jobs,
            open: Some(row.to_string()),
        }));
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.catalog.read(cx).busy();
        if loading {
            self.catalog.update(cx, |c, cx| c.cancel(cx));
        }
        loading
    }
}

impl Exports for List {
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
        let (heads, rows): (&[&str], Vec<Vec<String>>) = match self.jobs {
            true => (
                &["Job", "Location", "Last run", "Started", "Runs"],
                self.jobs_wanted(cx)
                    .into_iter()
                    .map(|j| {
                        let last = j.last.as_ref();
                        vec![
                            j.id.clone(),
                            j.location.clone(),
                            last.map(|l| l.1.word().to_string()).unwrap_or_default(),
                            last.map(|l| l.2.clone()).unwrap_or_default(),
                            j.runs.to_string(),
                        ]
                    })
                    .collect(),
            ),
            false => (
                &["Service", "Location", "Status", "Traffic", "Address", "Last change"],
                self.services(cx)
                    .into_iter()
                    .map(|s| {
                        vec![
                            s.id.clone(),
                            s.location.clone(),
                            s.health.word().to_string(),
                            s.split(),
                            s.uri.clone(),
                            s.updated.clone(),
                        ]
                    })
                    .collect(),
            ),
        };
        let (one, many) = self.noun();
        let missed = self.read(cx).and_then(|r| parts::unread(many, r.missed));
        Sheet {
            name: format!("Cloud Run {many} of {}", self.project),
            count: plural(self.listing.read(cx).len(cx) as i128, one, many),
            text: table(heads, rows, missed.as_deref()),
            whole: missed.is_none(),
        }
    }
}

impl Focusable for List {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        browse::focus(self, cx)
    }
}

impl Render for List {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.render_body(window, cx);
        let retry = retry(cx);
        let catalog = self.catalog.read(cx);
        let (read_at, error) = match self.jobs {
            true => (catalog.jobs.read_at(), catalog.jobs.value.error().cloned()),
            false => (catalog.services.read_at(), catalog.services.value.error().cloned()),
        };
        // A failed refresh says more than the location that was missing before it.
        let missed = match &error {
            Some(_) => None,
            None => self.read(cx).and_then(|r| parts::unread(self.noun().1, r.missed)),
        };
        let missed = missed.map(|text| match self.kept(cx) {
            true => format!("{text} What is shown of it was read earlier."),
            false => text,
        });
        let stale = error.zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("run-stale", &e, at, retry.clone(), cx));
        let missed = missed.map(|text| desk::missing("run-missed", text, ("run-again", &retry), []));
        let strips = [stale, missed]
            .into_iter()
            .flatten()
            .map(|n| div().child(n).into_any_element());
        let entity = cx.entity().downgrade();
        let tabs = views(
            "run-tabs",
            [(false, "Services"), (true, "Jobs")],
            self.jobs,
            move |jobs, _, cx| {
                let place = Place::list(*jobs);
                entity.update(cx, |_, cx| cx.emit(Go(place))).ok();
            },
        );
        let (id, count_id, find) = match self.jobs {
            true => ("run-jobs", "job-count", "Find a job"),
            false => ("run-services", "service-count", "Find a service"),
        };
        let around = Around {
            id,
            bar: "run-bar",
            search: "search-run",
            left_out: ("run-only-reads", "This tool only reads"),
            title: if self.jobs { "Jobs" } else { "Services" }.into(),
            count: (count_id, self.words(cx)),
            parts: Some(tabs.into_any_element()),
            layout: None,
            find: Some(find),
            main: None,
            strips: strips.collect(),
            body,
            read_at,
        };
        div()
            .size_full()
            .on_action(cx.listener(|this, _: &CopyAddress, window, cx| this.copy_address(window, cx)))
            .on_action(cx.listener(|this, _: &OpenLogs, window, cx| this.logs(window, cx)))
            .child(browse::frame(self, around, cx))
    }
}

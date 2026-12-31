//! The page with every queue of the project.

use super::catalog::{Catalog, key};
use super::parts;
use super::state::{self, Place, View};
use crate::load::Load;
use crate::state::AppState;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::Tone;
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{self, Item, Listing, Row, heads_led};
use crate::ui::{self, desk, states};
use cloud_core::Remote;
use cloud_core::format::{count, plural};
use cloud_core::iam::file::table;
use cloud_core::scheduling::Queue;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const FIND: &str = "Find a queue";
const HEADS: [&str; 6] = ["Queue", "Waiting", "Oldest task", "Sends at most", "At once", "State"];

/// Under the name of a queue in a column: that it does not run, or how much waits in it.
pub fn note(row: &Row) -> Item {
    let state = row.item(5);
    let waiting = row.item(1).copied();
    match state.is_failure() || state.copied() != "Running" || waiting.is_empty() {
        true => state.clone(),
        false => Item::text(format!("{waiting} waiting")).tone(Tone::Quiet),
    }
}

pub struct Queues {
    project: String,
    catalog: Entity<Catalog>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<Place>> for Queues {}

impl Queues {
    pub fn listing(&self) -> Entity<Listing> {
        self.listing.clone()
    }

    pub fn new(project: String, catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[0].rest = true;
        heads[1].number = true;
        heads[4].number = true;
        let (search, listing, wired) = browse::wire(FIND, "Queues", heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        subscriptions.push(cx.observe(&catalog, |this, _, cx| this.arrange(cx)));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| this.arrange(cx)));
        let mut this = Self {
            project,
            catalog,
            search,
            listing,
            saving: Load::default(),
            _subscriptions: subscriptions,
        };
        this.arrange(cx);
        this
    }

    fn wanted<'a>(&self, cx: &'a App) -> Vec<&'a Queue> {
        let query = browse::query(self, cx);
        let all = self.catalog.read(cx).queues.get().into_iter().flat_map(|q| &q.list);
        all.filter(|q| q.id.to_lowercase().contains(&query)).collect()
    }

    fn row(queue: &Queue, now: OffsetDateTime) -> Row {
        let numbers = queue.numbers.as_ref();
        let waiting = numbers.map_or_else(
            || Item::text(""),
            |n| Item::number(n.waiting as f64, count(i128::from(n.waiting))),
        );
        let oldest = numbers.map_or_else(|| Item::text(""), |n| Item::moment(&n.oldest, now, ui::local_offset()));
        Row {
            id: key(&queue.location, &queue.id),
            items: vec![
                Item::text(queue.id.clone()).icon(IconName::ListVideo).opens(),
                waiting,
                oldest,
                Item::number(queue.per_second, state::rate(queue.per_second)),
                Item::number(queue.at_once as f64, count(i128::from(queue.at_once))),
                parts::state(queue.state),
            ],
            acts: vec![],
        }
    }

    fn missed(&self, cx: &App) -> Option<String> {
        parts::missed("queues", &self.catalog.read(cx).queues.get()?.missed)
    }

    fn render_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_queues(cx));
        });
        let load = &self.catalog.read(cx).queues;
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                });
                return states::loading_stoppable("Loading queues", 8, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => {
                let words = ("You can't list task queues", "the queues of Cloud Tasks");
                return parts::failed(&self.project, words, e, retry, cx);
            }
            _ => {}
        }
        if load.get().is_some_and(|q| q.list.is_empty() && q.missed.is_empty()) {
            let command = format!(
                "gcloud tasks queues create NAME --location=europe-west1 --project={}",
                self.project
            );
            let text = "A task queue holds requests and sends them at its own pace. This project has none yet.";
            return parts::none("No task queues", text, command, cx);
        }
        match self.listing.read(cx).len(cx) {
            0 => {
                let open = load.get().is_some_and(|q| !q.missed.is_empty());
                let title = desk::no_match("No queue matches", open);
                states::empty(title, "Any part of a name finds it.", cx).into_any_element()
            }
            _ => self.listing.clone().into_any_element(),
        }
    }
}

impl Browse for Queues {
    type To = Place;

    fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    fn listing(&self) -> &Entity<Listing> {
        &self.listing
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let now = OffsetDateTime::now_utc();
        let rows = self.wanted(cx).into_iter().map(|q| Self::row(q, now)).collect();
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        cx.emit(Go(Place::queue(row)));
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.catalog.read(cx).queues.value.is_busy();
        if loading {
            self.catalog.update(cx, |c, cx| c.cancel(cx));
        }
        loading
    }
}

impl Exports for Queues {
    const KEYS: &'static str = "Scheduler";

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
        let rows = self.wanted(cx).into_iter().map(|q| {
            let numbers = q.numbers.as_ref();
            vec![
                q.id.clone(),
                q.location.clone(),
                numbers.map(|n| n.waiting.to_string()).unwrap_or_default(),
                numbers.map(|n| n.oldest.clone()).unwrap_or_default(),
                q.per_second.to_string(),
                q.at_once.to_string(),
                q.state.word().to_string(),
            ]
        });
        let heads = [
            "Queue",
            "Location",
            "Waiting",
            "Oldest task",
            "Sends at most per second",
            "At once",
            "State",
        ];
        let missed = self.missed(cx);
        Sheet {
            name: format!("Task queues of {}", self.project),
            count: plural(self.listing.read(cx).len(cx) as i128, "queue", "queues"),
            text: table(&heads, rows, missed.as_deref()),
            whole: missed.is_none(),
        }
    }
}

impl Focusable for Queues {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        browse::focus(self, cx)
    }
}

impl Render for Queues {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        parts::in_columns(&self.project, &self.listing, note, cx);
        self.listing.update(cx, |l, _| l.behind(false));
        let mut body = self.render_body(window, cx);
        if self.listing.read(cx).is_column() && self.listing.read(cx).len(cx) > 0 {
            let hint = states::empty("No queue chosen", "One click shows its tasks here.", cx);
            body = listing::side_by_side(std::slice::from_ref(&self.listing), hint, cx);
        }
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_queues(cx));
        });
        let load = &self.catalog.read(cx).queues;
        let read_at = load.read_at();
        let all = load.get().map(|q| (q.list.len(), !q.missed.is_empty()));
        let failed = load.value.error().is_some();
        let numbers = load
            .get()
            .and_then(|q| q.numbers_missing.as_ref())
            .map(|e| format!("What waits in the queues could not be read. {}", e.explanation()));
        let stale = load.value.error().cloned().zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("scheduler-stale", &e, at, retry.clone(), cx));
        let missed = self
            .missed(cx)
            .filter(|_| !failed)
            .map(|text| desk::missing("scheduler-missed", text, ("scheduler-again", &retry), []));
        let numbers = numbers
            .filter(|_| !failed)
            .map(|text| desk::missing("scheduler-numbers", text, ("numbers-again", &retry), []));
        let shown = self.listing.read(cx).len(cx);
        let words = all.map(|(all, short)| match shown == all {
            true => {
                let list = load.get().into_iter().flat_map(|q| &q.list);
                parts::counted(all, ("queue", "queues"), list.map(|q| q.location.as_str()), short)
            }
            false => format!("{} of {}", count(shown as i128), plural(all as i128, "queue", "queues")),
        });
        let strips = [stale, missed, numbers]
            .into_iter()
            .flatten()
            .map(|n| div().child(n).into_any_element());
        let around = Around {
            id: "queues",
            bar: "scheduler-bar",
            search: "search-scheduler",
            left_out: ("scheduler-no-delete", "Queues can't be purged here"),
            title: "Task queues".into(),
            count: ("queue-count", words),
            parts: Some(parts::switch(View::Queues, cx)),
            layout: Some(parts::layout(&self.project, cx)),
            find: Some(FIND),
            main: None,
            strips: strips.collect(),
            body,
            read_at,
        };
        browse::frame(self, around, cx)
    }
}

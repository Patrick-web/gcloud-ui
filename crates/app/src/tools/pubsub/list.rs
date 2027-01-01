//! The page with every subscription of the project, and the one with every topic.

use super::catalog::Catalog;
use super::parts;
use super::state::{self, Place, View};
use crate::load::Load;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::Fitted as _;
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{Item, Listing, Row, heads_led};
use crate::ui::{self, desk, states};
use cloud_core::Remote;
use cloud_core::format::{count, plural};
use cloud_core::iam::file::table;
use cloud_core::pubsub::{Backlog, Number, Subscription as Sub, Topic, by_backlog, length};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};

const SUBSCRIPTIONS: [&str; 5] = ["Subscription", "Topic", "Delivery", "Waiting", "Oldest"];
const TOPICS: [&str; 4] = ["Topic", "Subscriptions", "Retention", "Schema"];

pub struct List {
    project: String,
    view: View,
    catalog: Entity<Catalog>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<Place>> for List {}

fn retention(seconds: Option<u64>) -> String {
    seconds.map_or_else(|| "Off".into(), length)
}

impl List {
    pub fn new(
        project: String,
        view: View,
        catalog: Entity<Catalog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (find, name, heads) = match view {
            View::Subscriptions => {
                let mut heads = heads_led(&SUBSCRIPTIONS);
                heads[1].rest = true;
                heads[3].number = true;
                heads[4].number = true;
                ("Find a subscription or a topic", "Subscriptions", heads)
            }
            View::Topics => {
                let mut heads = heads_led(&TOPICS);
                heads[0].rest = true;
                heads[1].number = true;
                ("Find a topic", "Topics", heads)
            }
        };
        let (search, listing, wired) = browse::wire(find, name, heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        subscriptions.push(cx.observe(&catalog, |this, _, cx| this.arrange(cx)));
        let mut this = Self {
            project,
            view,
            catalog,
            search,
            listing,
            saving: Load::default(),
            _subscriptions: subscriptions,
        };
        this.arrange(cx);
        this
    }

    /// The subscriptions that the search asks for, the most behind first.
    fn wanted_subscriptions<'a>(&self, cx: &'a App) -> Vec<(&'a Sub, Option<&'a Backlog>)> {
        let query = browse::query(self, cx);
        let catalog = self.catalog.read(cx);
        let numbers = catalog.backlogs.get();
        let found = catalog
            .subscriptions
            .get()
            .into_iter()
            .flatten()
            .filter(|s| s.id.to_lowercase().contains(&query) || s.topic_id().to_lowercase().contains(&query));
        let mut all: Vec<_> = found.map(|s| (s, numbers.and_then(|n| n.get(&s.id)))).collect();
        let none = Backlog::default();
        all.sort_by(|(_, a), (_, b)| by_backlog(a.unwrap_or(&none), b.unwrap_or(&none), Number::Waiting, true));
        all
    }

    fn wanted_topics<'a>(&self, cx: &'a App) -> Vec<(&'a Topic, Option<usize>)> {
        let query = browse::query(self, cx);
        let catalog = self.catalog.read(cx);
        let here = catalog.subscriptions.get().map(Vec::as_slice);
        let found = catalog.topics.get().into_iter().flatten();
        found
            .filter(|t| t.id.to_lowercase().contains(&query))
            .map(|t| (t, state::listeners(t, here, catalog.elsewhere.get())))
            .collect()
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        match self.view {
            View::Subscriptions => self
                .wanted_subscriptions(cx)
                .into_iter()
                .map(|(s, backlog)| Row {
                    id: s.id.clone(),
                    items: vec![
                        Item::text(s.id.clone()).icon(IconName::Inbox).opens(),
                        Item::text(s.topic_id().to_string()),
                        Item::text(s.delivery.word()),
                        parts::number(backlog, Number::Waiting),
                        parts::number(backlog, Number::Oldest),
                    ],
                    acts: vec![],
                })
                .collect(),
            View::Topics => self
                .wanted_topics(cx)
                .into_iter()
                .map(|(t, listeners)| Row {
                    id: t.id.clone(),
                    items: vec![
                        Item::text(t.id.clone()).icon(IconName::Radio).opens(),
                        match listeners {
                            Some(0) => Item::text("No subscriptions")
                                .icon(IconName::TriangleAlert)
                                .tone(crate::ui::controls::Tone::Warning)
                                .ordered(0.),
                            Some(n) => Item::number(n as f64, count(n as i128)),
                            None => Item::unknown(),
                        },
                        Item::text(retention(t.retention)),
                        Item::text(t.schema.clone().unwrap_or_else(|| "None".into())),
                    ],
                    acts: vec![],
                })
                .collect(),
        }
    }

    /// One and many of what is listed.
    fn words(&self) -> (&'static str, &'static str) {
        match self.view {
            View::Subscriptions => ("subscription", "subscriptions"),
            View::Topics => ("topic", "topics"),
        }
    }

    /// How many there are, whatever the search asks for.
    fn all(&self, cx: &App) -> Option<usize> {
        let catalog = self.catalog.read(cx);
        match self.view {
            View::Subscriptions => catalog.subscriptions.get().map(Vec::len),
            View::Topics => catalog.topics.get().map(Vec::len),
        }
    }

    fn reload(&self, cx: &mut Context<Self>) {
        let view = self.view;
        self.catalog.update(cx, |c, cx| match view {
            View::Subscriptions => {
                c.load_subscriptions(cx);
                c.load_backlogs(cx);
            }
            View::Topics => {
                c.load_topics(cx);
                c.load_subscriptions(cx);
            }
        });
    }

    fn render_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.reload(cx));
        let catalog = self.catalog.read(cx);
        let (loading, words) = match self.view {
            View::Subscriptions => (
                "Loading subscriptions",
                ("You can't list subscriptions", "the subscriptions of Pub/Sub"),
            ),
            View::Topics => ("Loading topics", ("You can't list topics", "the topics of Pub/Sub")),
        };
        let state = match self.view {
            View::Subscriptions => catalog.subscriptions.value.hollow(),
            View::Topics => catalog.topics.value.hollow(),
        };
        match state {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                });
                return states::loading_stoppable(loading, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return parts::failed(&self.project, words, &e, retry, cx),
            _ => {}
        }
        if self.all(cx) == Some(0) {
            return self.nothing_yet(cx);
        }
        if self.listing.read(cx).len(cx) > 0 {
            return self.listing.clone().into_any_element();
        }
        let title = match self.view {
            View::Subscriptions => "No subscription matches",
            View::Topics => "No topic matches",
        };
        let clear = cx.listener(|this, _, window, cx| {
            this.search.update(cx, |s, cx| s.set_value("", window, cx));
            this.arrange(cx);
        });
        states::empty(IconName::SearchX, title, "Any part of a name finds it.", cx)
            .child(
                Button::new("clear-filter")
                    .fitted()
                    .label("Clear filter")
                    .on_click(clear),
            )
            .into_any_element()
    }

    fn nothing_yet(&self, cx: &App) -> AnyElement {
        let project = &self.project;
        let (title, text, command) = match self.view {
            View::Subscriptions => (
                "No subscriptions",
                "Pub/Sub carries messages from the services that publish them to those that listen. A subscription is one listener, and this project has none.",
                format!("gcloud pubsub subscriptions create NAME --topic=TOPIC --project={project}"),
            ),
            View::Topics => (
                "No topics",
                "Pub/Sub carries messages from the services that publish them to those that listen. A topic is where they are published, and this project has none.",
                format!("gcloud pubsub topics create NAME --project={project}"),
            ),
        };
        states::nothing_yet(IconName::Radio, title, text, command, cx)
    }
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
        cx.emit(Go(Place::open(self.view, row)));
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
    const KEYS: &'static str = "PubSub";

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
        let (one, many) = self.words();
        let shown = plural(self.listing.read(cx).len(cx) as i128, one, many);
        let (name, text) = match self.view {
            View::Subscriptions => {
                let rows = self.wanted_subscriptions(cx).into_iter().map(|(s, backlog)| {
                    let number = |which| {
                        let point = backlog.and_then(|b| b.number(which));
                        point.map(|p| p.value.to_string()).unwrap_or_default()
                    };
                    vec![
                        s.id.clone(),
                        s.topic_id().to_string(),
                        s.delivery.word().to_string(),
                        number(Number::Waiting),
                        number(Number::Oldest),
                    ]
                });
                let heads = ["Subscription", "Topic", "Delivery", "Waiting", "Oldest in seconds"];
                ("Subscriptions", table(&heads, rows, None))
            }
            View::Topics => {
                let rows = self.wanted_topics(cx).into_iter().map(|(t, listeners)| {
                    vec![
                        t.id.clone(),
                        listeners.map(|n| n.to_string()).unwrap_or_default(),
                        retention(t.retention),
                        t.schema.clone().unwrap_or_default(),
                    ]
                });
                ("Topics", table(&TOPICS, rows, None))
            }
        };
        Sheet {
            name: format!("{name} of {}", self.project),
            count: shown,
            text,
            whole: true,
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
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.reload(cx));
        let catalog = self.catalog.read(cx);
        let (failure, list_read) = match self.view {
            View::Subscriptions => (catalog.subscriptions.value.error(), catalog.subscriptions.read_at()),
            View::Topics => (catalog.topics.value.error(), catalog.topics.read_at()),
        };
        // What stands beside the list and could not be read.
        let beside = match self.view {
            View::Subscriptions => catalog
                .backlogs
                .value
                .error()
                .map(|e| ("pubsub-numbers", parts::numbers_missing(e))),
            View::Topics => catalog.subscriptions.value.error().map(|e| {
                let text = format!("How many listen to each topic could not be read. {}", e.explanation());
                ("pubsub-listeners", text)
            }),
        };
        let read_at = match self.view {
            View::Subscriptions => catalog.backlogs.read_at().or(list_read),
            View::Topics => list_read,
        };
        let stale = failure.cloned().zip(list_read);
        let stale = stale.and_then(|(e, at)| states::stale_bar("pubsub-stale", &e, at, retry.clone(), cx));
        let beside = beside
            .filter(|_| list_read.is_some())
            .map(|(id, text)| desk::missing(id, text, ("numbers-again", &retry), []));
        let (one, many) = self.words();
        let shown = self.listing.read(cx).len(cx);
        let words = self.all(cx).map(|all| match shown == all {
            true => plural(all as i128, one, many),
            false => format!("{} of {}", count(shown as i128), plural(all as i128, one, many)),
        });
        let strips = [stale, beside]
            .into_iter()
            .flatten()
            .map(|n| div().child(n).into_any_element())
            .collect();
        let around = Around {
            id: match self.view {
                View::Subscriptions => "subscriptions",
                View::Topics => "topics",
            },
            bar: "pubsub-bar",
            search: "pubsub-search",
            left_out: (
                "pubsub-note",
                match self.view {
                    View::Subscriptions => "Numbers come from Cloud Monitoring and can be some minutes old",
                    View::Topics => "Subscriptions of other projects are looked for only where this one has none",
                },
            ),
            title: match self.view {
                View::Subscriptions => "Subscriptions".into(),
                View::Topics => "Topics".into(),
            },
            count: (
                match self.view {
                    View::Subscriptions => "subscription-count",
                    View::Topics => "topic-count",
                },
                words,
            ),
            parts: Some(parts::switch(self.view, cx)),
            layout: None,
            find: (self.all(cx).is_some_and(|n| n > 0)).then_some(match self.view {
                View::Subscriptions => "Find a subscription or a topic",
                View::Topics => "Find a topic",
            }),
            main: None,
            strips,
            body,
            read_at,
        };
        browse::frame(self, around, cx)
    }
}

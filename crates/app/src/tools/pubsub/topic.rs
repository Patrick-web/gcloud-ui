//! The page of one topic: who listens to it, and who can use it.

use super::access::{Resource, TopicWhoCan};
use super::catalog::Catalog;
use super::parts::{self, Part};
use super::publish::Publisher;
use super::state::{Place, View, project_of};
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::Tone;
use crate::ui::export::{Exports, Sheet};
use crate::ui::facts::Facts;
use crate::ui::listing::{Item, Listing, Row, heads_led};
use crate::ui::note::Note;
use crate::ui::tokens::space;
use crate::ui::{self, desk, states};
use cloud_core::Remote;
use cloud_core::format::{count, plural, short_name};
use cloud_core::iam::file::table;
use cloud_core::pubsub::{Backlog, Number, Subscription as Sub, by_backlog, length};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _,
    Window, div,
};

const HEADS: [&str; 4] = ["Subscription", "Delivery", "Waiting", "Oldest"];

/// One listener of the topic. `here` is None for one of another project, which is not read.
struct Listener<'a> {
    resource: &'a str,
    here: Option<&'a Sub>,
    backlog: Option<&'a Backlog>,
}

pub struct TopicPage {
    project: String,
    id: String,
    catalog: Entity<Catalog>,
    part: Part,
    /// The full names of who listens, also from other projects.
    names: Load<Vec<String>>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    access: Option<(Entity<TopicWhoCan>, Subscription)>,
    publish: Entity<Publisher>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<Place>> for TopicPage {}

impl TopicPage {
    pub fn new(
        project: String,
        id: String,
        catalog: Entity<Catalog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[0].rest = true;
        heads[2].number = true;
        heads[3].number = true;
        let (search, listing, wired) = browse::wire("Find a subscription", "Listeners", heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        subscriptions.push(cx.observe(&catalog, |this, _, cx| this.arrange(cx)));
        let publish = {
            let (project, id, catalog) = (project.clone(), id.clone(), catalog.clone());
            cx.new(|cx| Publisher::new(project, id, catalog, window, cx))
        };
        let mut this = Self {
            publish,
            project,
            id,
            catalog,
            part: Part::Overview,
            names: Load::default(),
            search,
            listing,
            saving: Load::default(),
            access: None,
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let topic = format!("projects/{project}/topics/{}", self.id);
        let work = async move { cloud.pubsub.topic_subscriptions(&project, &topic).await };
        let place = load::place(|p: &mut Self| &mut p.names);
        load::start_with(self, cx, place, work, |_, found, cx| {
            // Once the answer is in its place.
            let page = cx.weak_entity();
            cx.defer(move |cx| {
                page.update(cx, |p, cx| p.arrange(cx)).ok();
            });
            found
        });
        if let Some((access, _)) = &self.access {
            access.update(cx, |a, cx| a.load(cx));
        }
    }

    pub fn busy(&self, cx: &App) -> bool {
        let access = self.access.as_ref().is_some_and(|(a, _)| a.read(cx).busy());
        access || self.names.value.is_busy()
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.names.cancel();
        cx.notify();
    }

    fn show(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.part = part;
        if part == Part::Access && self.access.is_none() {
            let of = Resource {
                project: self.project.clone(),
                name: self.id.clone(),
                publish: Some(self.publish.clone()),
            };
            let page = cx.entity().downgrade();
            let switch = move || parts::part_tabs(&page, parts::TOPIC, Part::Access, Self::show);
            let access = cx.new(|cx| TopicWhoCan::new(of, Box::new(switch), window, cx));
            let read = cx.observe(&access, |_, _, cx| cx.notify());
            self.access = Some((access, read));
        }
        // The tab that was clicked goes away with the part it stood in.
        let next = self.focus_handle(cx);
        window.defer(cx, move |window, cx| next.focus(window, cx));
        cx.notify();
    }

    /// Who listens and matches the search, the most behind first.
    fn wanted<'a>(&'a self, cx: &'a App) -> Vec<Listener<'a>> {
        let query = browse::query(self, cx);
        let catalog = self.catalog.read(cx);
        let names = self.names.get().into_iter().flatten();
        let mut all: Vec<Listener> = names
            .filter(|n| short_name(n).to_lowercase().contains(&query))
            .map(|resource| {
                let here = (project_of(resource) == self.project)
                    .then(|| catalog.subscription(short_name(resource)))
                    .flatten();
                let backlog = here.and_then(|s| catalog.backlogs.get()?.get(&s.id));
                Listener {
                    resource,
                    here,
                    backlog,
                }
            })
            .collect();
        let none = Backlog::default();
        all.sort_by(|a, b| {
            let (a, b) = (a.backlog.unwrap_or(&none), b.backlog.unwrap_or(&none));
            by_backlog(a, b, Number::Waiting, true)
        });
        all
    }

    fn row(listener: &Listener) -> Row {
        let name = Item::text(short_name(listener.resource).to_string()).icon(IconName::Inbox);
        let name = match listener.here {
            Some(_) => name.opens(),
            None => name.tail(format!("in {}", project_of(listener.resource))),
        };
        Row {
            id: listener.resource.to_string(),
            items: vec![
                name,
                listener
                    .here
                    .map_or_else(Item::unknown, |s| Item::text(s.delivery.word())),
                parts::number(listener.backlog, Number::Waiting),
                parts::number(listener.backlog, Number::Oldest),
            ],
            acts: vec![],
        }
    }

    fn facts(&self, cx: &App) -> Option<Facts> {
        let topic = self.catalog.read(cx).topic(&self.id)?;
        let kept = topic.retention.map_or_else(|| "Off".into(), length);
        let mut facts = Facts::default()
            .wide()
            .fact("Keeps published messages", kept)
            .fact("Schema", topic.schema.clone().unwrap_or_else(|| "None".into()));
        if let Some(labels) = parts::labels(&topic.labels) {
            facts = facts.fact("Labels", labels);
        }
        Some(facts)
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        match self.names.value.hollow() {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| this.stop(cx));
                return states::loading_stoppable("Loading subscriptions", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => {
                let words = ("You can't list who listens", "the subscriptions of a topic");
                return parts::failed(&self.project, words, &e, retry, cx);
            }
            _ => {}
        }
        if self.listing.read(cx).len(cx) > 0 {
            return self.listing.clone().into_any_element();
        }
        let (icon, title, text) = match self.names.get().is_some_and(Vec::is_empty) {
            true => (IconName::Inbox, "No subscriptions", "Nothing listens to this topic."),
            false => (
                IconName::SearchX,
                "No subscription matches",
                "Any part of a name finds it.",
            ),
        };
        states::empty(icon, title, text, cx).into_any_element()
    }
}

impl Browse for TopicPage {
    type To = Place;

    fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    fn listing(&self) -> &Entity<Listing> {
        &self.listing
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let rows = self.wanted(cx).iter().map(Self::row).collect();
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        // One of another project was not read, so it has no page here.
        if project_of(row) == self.project {
            cx.emit(Go(Place::open(View::Subscriptions, short_name(row))));
        }
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.names.value.is_busy();
        if loading {
            self.stop(cx);
        }
        loading
    }
}

impl Exports for TopicPage {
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
        let rows = self.wanted(cx).into_iter().map(|l| {
            let number = |which| {
                let point = l.backlog.and_then(|b| b.number(which));
                point.map(|p| p.value.to_string()).unwrap_or_default()
            };
            vec![
                l.resource.to_string(),
                l.here.map(|s| s.delivery.word().to_string()).unwrap_or_default(),
                number(Number::Waiting),
                number(Number::Oldest),
            ]
        });
        let heads = ["Subscription", "Delivery", "Waiting", "Oldest in seconds"];
        Sheet {
            name: format!("Subscriptions of {}", self.id),
            count: plural(self.listing.read(cx).len(cx) as i128, "subscription", "subscriptions"),
            text: table(&heads, rows, None),
            whole: true,
        }
    }
}

impl Focusable for TopicPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.access.as_ref().filter(|_| self.part == Part::Access) {
            Some((access, _)) => access.focus_handle(cx),
            None => browse::focus(self, cx),
        }
    }
}

impl Render for TopicPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((access, _)) = self.access.as_ref().filter(|_| self.part == Part::Access) {
            return access.clone().into_any_element();
        }
        let body = self.body(window, cx);
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_backlogs(cx));
            this.load(cx);
        });
        let read_at = self.names.read_at();
        let stale = self.names.value.error().cloned().zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("pubsub-stale", &e, at, retry.clone(), cx));
        let numbers = self.catalog.read(cx).backlogs.value.error().map(parts::numbers_missing);
        let numbers = numbers.map(|text| desk::missing("pubsub-numbers", text, ("numbers-again", &retry), []));
        let lost = self.names.get().is_some_and(Vec::is_empty).then(|| {
            let text = "This topic has no subscriptions. Messages sent to it are lost.";
            Note::new("no-subscriptions", Tone::Warning, text).strip()
        });
        let mut strips: Vec<AnyElement> = [lost, stale, numbers]
            .into_iter()
            .flatten()
            .map(|n| n.into_any_element())
            .collect();
        let facts = self.facts(cx);
        strips.extend(facts.map(|f| div().p(space::MD).child(f).into_any_element()));
        let all = self.names.get().map(Vec::len);
        let shown = self.listing.read(cx).len(cx);
        let words = all.map(|all| match shown == all {
            true => plural(all as i128, "subscription", "subscriptions"),
            false => format!(
                "{} of {}",
                count(shown as i128),
                plural(all as i128, "subscription", "subscriptions")
            ),
        });
        let tabs = parts::part_tabs(&cx.entity().downgrade(), parts::TOPIC, self.part, Self::show);
        let around = Around {
            id: "topic-list",
            bar: "pubsub-bar",
            search: "pubsub-search",
            left_out: (
                "pubsub-note",
                "Numbers come from Cloud Monitoring and can be some minutes old",
            ),
            title: self.id.clone(),
            count: ("listener-count", words),
            parts: Some(tabs),
            layout: None,
            find: Some("Find a subscription"),
            main: Some(self.publish.clone().into_any_element()),
            strips,
            body,
            read_at,
        };
        let page = browse::frame(self, around, cx);
        v_flex()
            .id("topic-page")
            .test_support()
            .role(Role::Region)
            .aria_label(self.id.clone())
            .size_full()
            .child(page)
            .into_any_element()
    }
}

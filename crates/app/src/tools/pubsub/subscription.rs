//! The page of one subscription: how far behind it is, what it is set to, and who can use it.

use super::access::{Resource, SubscriptionWhoCan};
use super::catalog::Catalog;
use super::messages::MessagesPage;
use super::parts::{self, Part};
use crate::clock;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::actions::ScrollList;
use crate::ui::controls::Tone;
use crate::ui::facts::Facts;
use crate::ui::graph::{Graph, Hue};
use crate::ui::header::Header;
use crate::ui::note::Note;
use crate::ui::tokens::space;
use crate::ui::{self, desk, states};
use cloud_core::format::{ago, count, short_name};
use cloud_core::pubsub::{Number, Subscription as Sub, length};
use cloud_core::run::stretches;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Role, ScrollHandle, Subscription, TestSupportExt as _,
    Window, div,
};
use time::OffsetDateTime;

/// The time that the graphs show.
const MINUTES: u32 = 360;
const GRAPHS: [(Number, &str, &str, Hue); 2] = [
    (Number::Waiting, "pubsub-graph-waiting", "Waiting messages", Hue::Blue),
    (Number::Oldest, "pubsub-graph-oldest", "Age of the oldest", Hue::Violet),
];

fn said(which: Number, value: f64) -> String {
    match which {
        Number::Waiting => count(value as i128),
        Number::Oldest => length(value as u64),
    }
}

pub struct SubscriptionPage {
    project: String,
    id: String,
    catalog: Entity<Catalog>,
    part: Part,
    history: [Load<Vec<Option<f64>>>; 2],
    messages: Option<(Entity<MessagesPage>, Subscription)>,
    access: Option<(Entity<SubscriptionWhoCan>, Subscription)>,
    /// Holds the keyboard where there is nothing to type into.
    keyboard: FocusHandle,
    scroll: ScrollHandle,
    _read: Subscription,
}

impl SubscriptionPage {
    pub fn new(project: String, id: String, catalog: Entity<Catalog>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            id,
            _read: cx.observe(&catalog, |_, _, cx| cx.notify()),
            catalog,
            part: Part::Overview,
            history: Default::default(),
            messages: None,
            access: None,
            keyboard: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        for (place, (which, ..)) in GRAPHS.into_iter().enumerate() {
            let (cloud, project, id) = (AppState::cloud(cx), self.project.clone(), self.id.clone());
            let work = async move {
                let points = cloud.pubsub.history(&project, &id, which, MINUTES).await?;
                let now = OffsetDateTime::now_utc().unix_timestamp();
                Ok(stretches(&points, now, MINUTES))
            };
            load::start(self, cx, load::place(move |p: &mut Self| &mut p.history[place]), work);
        }
        if let Some((access, _)) = &self.access {
            access.update(cx, |a, cx| a.load(cx));
        }
    }

    pub fn busy(&self, cx: &App) -> bool {
        let access = self.access.as_ref().is_some_and(|(a, _)| a.read(cx).busy());
        let messages = self.messages.as_ref().is_some_and(|(m, _)| m.read(cx).busy());
        access || messages || self.history.iter().any(|h| h.value.is_busy())
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.history.iter_mut().for_each(Load::cancel);
        if let Some((messages, _)) = &self.messages {
            messages.update(cx, |m, cx| {
                crate::ui::desk::Page::cancel(m, cx);
            });
        }
        cx.notify();
    }

    fn show(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.part = part;
        if part == Part::Access && self.access.is_none() {
            let of = Resource {
                project: self.project.clone(),
                name: self.id.clone(),
                publish: None,
            };
            let page = cx.entity().downgrade();
            let switch = move || parts::part_tabs(&page, parts::SUBSCRIPTION, Part::Access, Self::show);
            let access = cx.new(|cx| SubscriptionWhoCan::new(of, Box::new(switch), window, cx));
            let read = cx.observe(&access, |_, _, cx| cx.notify());
            self.access = Some((access, read));
        }
        if part == Part::Messages && self.messages.is_none() {
            let (project, id, catalog) = (self.project.clone(), self.id.clone(), self.catalog.clone());
            let page = cx.entity().downgrade();
            let switch = move || parts::part_tabs(&page, parts::SUBSCRIPTION, Part::Messages, Self::show);
            let messages = cx.new(|cx| MessagesPage::new(project, id, catalog, Box::new(switch), window, cx));
            let read = cx.observe(&messages, |_, _, cx| cx.notify());
            self.messages = Some((messages, read));
        }
        // The tab that was clicked goes away with the part it stood in.
        let next = self.focus_handle(cx);
        window.defer(cx, move |window, cx| next.focus(window, cx));
        cx.notify();
    }

    fn graph(&self, place: usize) -> Graph {
        let (which, id, title, hue) = GRAPHS[place];
        let load = &self.history[place];
        let Some(values) = load.get() else {
            let why = if load.value.is_busy() { "Reading" } else { "Not read" };
            return Graph::new(id, title, why);
        };
        let latest = values.iter().rev().flatten().next();
        let most = values.iter().flatten().copied().reduce(f64::max);
        let (Some(latest), Some(most)) = (latest, most) else {
            return Graph::new(id, title, "Nothing in this time");
        };
        let words = format!("Latest {}, highest {}", said(which, *latest), said(which, most));
        let graph = Graph::new(id, title, words).bars(values, move |v| said(which, v));
        graph.hue(hue).ends(format!("{} hours ago", MINUTES / 60), "Now")
    }

    /// The two numbers, each with the time it was measured.
    fn numbers(&self, cx: &App) -> Facts {
        let backlogs = &self.catalog.read(cx).backlogs;
        let backlog = backlogs.get().and_then(|all| all.get(&self.id));
        let missing = match backlogs.get() {
            Some(_) => "Not measured",
            None if backlogs.value.is_busy() => "Reading",
            None => "Not read",
        };
        let line = |which| {
            let point = backlog.and_then(|b| b.number(which));
            let words = parts::words(backlog, which);
            let at = point.and_then(|p| OffsetDateTime::from_unix_timestamp(p.at).ok());
            match words.zip(at) {
                Some((words, at)) => format!("{words}, measured {}", ago(at, clock::now())),
                None => missing.to_string(),
            }
        };
        Facts::default()
            .wide()
            .fact("Waiting", line(Number::Waiting))
            .fact("Oldest", line(Number::Oldest))
    }

    fn overview(&self, sub: &Sub, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
            this.load(cx);
        });
        let topic = match sub.topic_deleted() {
            true => "Deleted".to_string(),
            false => short_name(&sub.topic).to_string(),
        };
        let mut facts = Facts::default().wide().fact("Topic", topic);
        for (name, words) in sub.settings() {
            facts = facts.fact(name, words);
        }
        if let Some(labels) = parts::labels(&sub.labels) {
            facts = facts.fact("Labels", labels);
        }
        let deleted = sub.topic_deleted().then(|| {
            let text = "The topic of this subscription was deleted. No new messages arrive here.";
            Note::new("topic-deleted", Tone::Warning, text)
        });
        let broken = (sub.broken || sub.detached).then(|| {
            let text = match sub.detached {
                true => "This subscription is detached from its topic. It receives nothing.",
                false => "Google reports that delivery is failing. Check where it delivers to.",
            };
            Note::new("delivery-broken", Tone::Warning, text)
        });
        let catalog = self.catalog.read(cx);
        let numbers = catalog.backlogs.value.error().map(parts::numbers_missing);
        let history = self.history.iter().find_map(|h| h.value.error());
        let history = history.map(|e| format!("Not every graph was read. {}", e.explanation()));
        let failed = numbers
            .or(history)
            .map(|text| desk::missing("pubsub-numbers", text, ("numbers-again", &retry), []));
        div()
            .id("subscription-overview")
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .p(space::MD)
            .child(
                v_flex()
                    .gap(space::LG)
                    .children(deleted)
                    .children(broken)
                    .children(failed)
                    .child(self.numbers(cx))
                    .child(
                        div()
                            .grid()
                            .grid_cols(2)
                            .gap(space::XL)
                            .children([0, 1].map(|i| self.graph(i))),
                    )
                    .child(facts),
            )
            .into_any_element()
    }

    fn body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_subscriptions(cx));
        });
        let load = &self.catalog.read(cx).subscriptions;
        if let Some(sub) = self.catalog.read(cx).subscription(&self.id).cloned() {
            return self.overview(&sub, cx);
        }
        match load.value.hollow() {
            cloud_core::Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                states::loading_stoppable("Loading the subscription", stop, window, cx).into_any_element()
            }
            cloud_core::Remote::Idle => states::cancelled(retry, cx).into_any_element(),
            cloud_core::Remote::Failed(e, None) => {
                let words = ("You can't list subscriptions", "the subscriptions of Pub/Sub");
                parts::failed(&self.project, words, &e, retry, cx)
            }
            _ => parts::gone("This subscription could not be found", cx),
        }
    }
}

impl Focusable for SubscriptionPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match (self.part, &self.access, &self.messages) {
            (Part::Access, Some((access, _)), _) => access.focus_handle(cx),
            (Part::Messages, _, Some((messages, _))) => messages.focus_handle(cx),
            _ => self.keyboard.clone(),
        }
    }
}

impl Render for SubscriptionPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((access, _)) = self.access.as_ref().filter(|_| self.part == Part::Access) {
            return access.clone().into_any_element();
        }
        if let Some((messages, _)) = self.messages.as_ref().filter(|_| self.part == Part::Messages) {
            return messages.clone().into_any_element();
        }
        let tabs = parts::part_tabs(&cx.entity().downgrade(), parts::SUBSCRIPTION, self.part, Self::show);
        let body = self.body(window, cx);
        v_flex()
            .id("subscription-page")
            .test_support()
            .role(Role::Region)
            .aria_label(self.id.clone())
            .size_full()
            .track_focus(&self.keyboard)
            .key_context("Reading")
            .on_action(cx.listener(|this, step: &ScrollList, window, cx| {
                step.run(&this.scroll, window);
                cx.notify();
            }))
            .child(Header::new("pubsub-bar").tabs(tabs))
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}

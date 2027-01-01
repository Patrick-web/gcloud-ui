//! Pub/Sub: what is waiting for each subscription, and who listens to each topic.

mod access;
pub mod actions;
mod catalog;
mod list;
mod message;
mod messages;
mod offers;
mod parts;
mod publish;
mod replay;
mod state;
mod subscription;
mod topic;

use super::{PathPart, Tool, ToolInfo};
use crate::state::PaletteEntry;
use crate::ui::browse::Go;
use catalog::Catalog;
use cloud_core::console;
use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Window};
use list::List;
use state::{Memory, Place, View};
use std::rc::Rc;
use std::time::Duration;
use subscription::SubscriptionPage;
use topic::TopicPage;

const ID: &str = "pubsub";

/// The page of one thing.
enum Detail {
    Subscription(Entity<SubscriptionPage>),
    Topic(Entity<TopicPage>),
}

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "Pub/Sub",
    icon: IconName::Radio,
    open,
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

fn open(project: &str, window: &mut Window, cx: &mut App) -> Box<dyn Tool> {
    let project = project.to_string();
    let pages = cx.new(|cx| Pages::new(project, window, cx));
    Box::new(PubSub(pages))
}

struct PubSub(Entity<Pages>);

struct Pages {
    project: String,
    catalog: Entity<Catalog>,
    place: Place,
    subscriptions: Entity<List>,
    topics: Entity<List>,
    /// The page that the place names.
    detail: Option<Detail>,
    /// What keeps the tool told about that page.
    _read: Vec<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let list = |view, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| List::new(project.clone(), view, catalog.clone(), window, cx))
        };
        let subscriptions = list(View::Subscriptions, window, cx);
        let topics = list(View::Topics, window, cx);
        let go = |this: &mut Self, _: &Entity<List>, go: &Go<Place>, window: &mut Window, cx: &mut Context<Self>| {
            this.go(go.0.clone(), window, cx);
        };
        let wired = vec![
            cx.subscribe_in(&subscriptions, window, go),
            cx.subscribe_in(&topics, window, go),
            cx.observe(&catalog, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            place: Memory::read(&project, cx).place,
            project,
            catalog,
            subscriptions,
            topics,
            detail: None,
            _read: vec![],
            _subscriptions: wired,
        };
        this.arrive(window, cx);
        this
    }

    /// Makes the page that the place names.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (project, catalog) = (self.project.clone(), self.catalog.clone());
        let view = self.place.view;
        let mut read = vec![];
        self.detail = self.place.open.clone().map(|id| match view {
            View::Subscriptions => {
                let page = cx.new(|cx| SubscriptionPage::new(project, id, catalog, cx));
                read.push(cx.observe(&page, |_, _, cx| cx.notify()));
                Detail::Subscription(page)
            }
            View::Topics => {
                let page = cx.new(|cx| TopicPage::new(project, id, catalog, window, cx));
                read.push(cx.observe(&page, |_, _, cx| cx.notify()));
                let go = cx.subscribe_in(&page, window, |this, _, go: &Go<Place>, window, cx| {
                    this.go(go.0.clone(), window, cx);
                });
                read.push(go);
                Detail::Topic(page)
            }
        });
        self._read = read;
    }

    fn go(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.place = place;
        let place = self.place.clone();
        Memory::edit(&self.project, cx, |m| m.place = place);
        self.arrive(window, cx);
        self.focus_inside(window, cx);
        cx.notify();
    }

    fn list(&self) -> &Entity<List> {
        match self.place.view {
            View::Subscriptions => &self.subscriptions,
            View::Topics => &self.topics,
        }
    }

    fn page_focus(&self, cx: &App) -> FocusHandle {
        match &self.detail {
            Some(Detail::Subscription(page)) => page.focus_handle(cx),
            Some(Detail::Topic(page)) => page.focus_handle(cx),
            None => self.list().focus_handle(cx),
        }
    }

    fn focus_inside(&self, window: &mut Window, cx: &mut App) {
        self.page_focus(cx).focus(window, cx);
    }

    fn render_page(&self) -> AnyElement {
        match &self.detail {
            Some(Detail::Subscription(page)) => page.clone().into_any_element(),
            Some(Detail::Topic(page)) => page.clone().into_any_element(),
            None => self.list().clone().into_any_element(),
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
        match &self.detail {
            Some(Detail::Subscription(page)) => page.update(cx, |p, cx| p.load(cx)),
            Some(Detail::Topic(page)) => page.update(cx, |p, cx| p.load(cx)),
            None => {}
        }
    }

    fn busy(&self, cx: &App) -> bool {
        let detail = match &self.detail {
            Some(Detail::Subscription(page)) => page.read(cx).busy(cx),
            Some(Detail::Topic(page)) => page.read(cx).busy(cx),
            None => false,
        };
        detail || self.catalog.read(cx).busy()
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.cancel(cx));
        match &self.detail {
            Some(Detail::Subscription(page)) => page.update(cx, |p, cx| p.cancel(cx)),
            Some(Detail::Topic(page)) => page.update(cx, |p, cx| p.stop(cx)),
            None => {}
        }
    }
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.render_page();
        v_flex()
            .key_context("PubSub")
            .size_full()
            // What no page had a use for leads one page up.
            .on_action(
                cx.listener(|this, _: &actions::Stop, window, cx| match this.place.up() {
                    Some(up) => this.go(up, window, cx),
                    None => cx.propagate(),
                }),
            )
            .child(page)
    }
}

impl Tool for PubSub {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn path(&self, cx: &App) -> Vec<PathPart> {
        let pages = self.0.read(cx);
        let Some(name) = pages.place.open.clone() else {
            return vec![];
        };
        let view = pages.place.view;
        let (title, kind, icon) = match view {
            View::Subscriptions => ("Subscriptions", "Subscription", IconName::Inbox),
            View::Topics => ("Topics", "Topic", IconName::Radio),
        };
        let (back, to, place) = (self.0.downgrade(), self.0.downgrade(), pages.place.clone());
        let list = PathPart {
            id: "path-list",
            spoken: title.into(),
            name: title.into(),
            icon,
            mark: None,
            open: Rc::new(move |window, cx| {
                back.update(cx, |p, cx| p.go(Place::view(view), window, cx)).ok();
            }),
            switch: None,
        };
        vec![
            list,
            PathPart {
                id: "path-thing",
                spoken: format!("{kind} {name}").into(),
                name: name.into(),
                icon,
                mark: None,
                open: Rc::new(move |window, cx| {
                    let place = place.clone();
                    to.update(cx, |p, cx| p.go(place, window, cx)).ok();
                }),
                switch: None,
            },
        ]
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.go(Place::default(), window, cx));
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.read(cx).page_focus(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.refresh(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).busy(cx)
    }

    fn has_data(&self, cx: &App) -> bool {
        let pages = self.0.read(cx);
        let catalog = pages.catalog.read(cx);
        match pages.place.view {
            View::Subscriptions => catalog.subscriptions.get().is_some(),
            View::Topics => catalog.topics.get().is_some(),
        }
    }

    fn cancel(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.cancel(cx));
    }

    fn unsaved(&self, _: &App) -> Vec<String> {
        vec![]
    }

    fn unsaved_for(&self, _: &App) -> Option<Duration> {
        None
    }

    fn abandon(&self, _: &mut App) {}

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        offers::entries(&self.0, cx)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        let catalog = self.0.read(cx).catalog.clone();
        cx.observe(&catalog, move |_, cx| changed(cx))
    }

    fn palette_gap(&self, cx: &App) -> Option<String> {
        let catalog = self.0.read(cx).catalog.read(cx);
        if let Some(e) = catalog.topics.value.error() {
            return Some(format!("Topics are not listed: {}", e.title()));
        }
        let e = catalog.subscriptions.value.error()?;
        Some(format!("Subscriptions are not listed: {}", e.title()))
    }

    fn console_url(&self, cx: &App) -> String {
        let pages = self.0.read(cx);
        let kind = match pages.place.view {
            View::Subscriptions => "subscription",
            View::Topics => "topic",
        };
        console::pubsub(&pages.project, kind, pages.place.open.as_deref())
    }

    fn place(&self, cx: &App) -> Option<String> {
        serde_json::to_string(&self.0.read(cx).place).ok()
    }

    fn return_to(&self, place: &str, window: &mut Window, cx: &mut App) {
        if let Ok(place) = serde_json::from_str(place) {
            self.0.update(cx, |p, cx| p.go(place, window, cx));
        }
    }
}

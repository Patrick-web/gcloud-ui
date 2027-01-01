//! The page of one service: how it is doing, and its revisions.

use super::actions::{CopyAddress, OpenLogs};
use super::catalog::Catalog;
use super::parts;
use super::state::key;
use crate::load::{self, Load};
use crate::shell::actions::Visit;
use crate::state::AppState;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::{Fitted as _, Tone, views};
use crate::ui::export::{Exports, Sheet};
use crate::ui::facts::{Fact, Facts};
use crate::ui::listing::{Item, Listing, Row, heads_led};
use crate::ui::note::Note;
use crate::ui::tokens::space;
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::format::parse_time;
use cloud_core::format::{ago, count, plural};
use cloud_core::iam::file::table;
use cloud_core::run::{Health, Logs, Revision, Service, log_link};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::h_flex;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const HEADS: [&str; 5] = ["Revision", "Status", "Traffic", "Image", "Created"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Part {
    Overview,
    Revisions,
}

pub struct ServicePage {
    project: String,
    catalog: Entity<Catalog>,
    /// "location/name".
    key: String,
    part: Part,
    revisions: Load<Vec<Revision>>,
    /// The revisions were asked for.
    asked: bool,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    /// Holds the keyboard where there is no search box.
    keyboard: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<super::state::Place>> for ServicePage {}

impl ServicePage {
    pub fn new(
        project: String,
        catalog: Entity<Catalog>,
        key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[3].rest = true;
        let (search, listing, wired) = browse::wire("Find a revision", "Revisions", heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        subscriptions.push(cx.observe(&catalog, |this, _, cx| {
            this.load_once(cx);
            this.arrange(cx);
        }));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| this.arrange(cx)));
        let mut this = Self {
            project,
            catalog,
            key,
            part: Part::Overview,
            revisions: Load::default(),
            asked: false,
            search,
            listing,
            saving: Load::default(),
            keyboard: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.load_once(cx);
        this
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    fn service<'a>(&self, cx: &'a App) -> Option<&'a Service> {
        let all = self.catalog.read(cx).services.get()?;
        all.list.iter().find(|s| key(&s.location, &s.id) == self.key)
    }

    fn load_once(&mut self, cx: &mut Context<Self>) {
        if !self.asked {
            self.load(cx);
        }
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.service(cx).map(|s| s.name.clone()) else {
            return;
        };
        self.asked = true;
        let (cloud, project) = (AppState::cloud(cx), self.project.clone());
        let work = async move { cloud.run.revisions(&project, &name).await };
        load::start_with(
            self,
            cx,
            load::place(|p: &mut Self| &mut p.revisions),
            work,
            |_, mut found: Vec<Revision>, cx| {
                found.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.cmp(&a.id)));
                // Once the answer is in its place.
                let page = cx.entity();
                cx.defer(move |cx| page.update(cx, |p, cx| p.arrange(cx)));
                found
            },
        );
    }

    pub fn busy(&self) -> bool {
        self.revisions.value.is_busy()
    }

    fn show(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.part = part;
        self.arrange(cx);
        self.focus_handle(cx).focus(window, cx);
    }

    fn wanted(&self, cx: &App) -> Vec<&Revision> {
        let query = browse::query(self, cx);
        let all = self.revisions.get().into_iter().flatten();
        all.filter(|r| r.id.to_lowercase().contains(&query) || r.image().to_lowercase().contains(&query))
            .collect()
    }

    /// "70% previous", or nothing for a revision that gets no visitors.
    fn traffic(service: Option<&Service>, revision: &str) -> String {
        let Some(service) = service else {
            return String::new();
        };
        let mut words = vec![];
        let percent = service.percent(revision);
        if percent > 0 {
            words.push(format!("{percent}%"));
        }
        words.extend(service.tags(revision).iter().map(|t| t.to_string()));
        words.join(" · ")
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        let (now, zone) = (OffsetDateTime::now_utc(), ui::local_offset());
        let service = self.service(cx);
        let rows = self.wanted(cx).into_iter().map(|r| Row {
            id: r.id.clone(),
            items: vec![
                Item::text(r.id.clone()).icon(IconName::Server),
                parts::health(r.health),
                Item::text(Self::traffic(service, &r.id)),
                Item::code(r.image().to_string()),
                Item::moment(&r.created, now, zone),
            ],
            acts: vec![],
        });
        rows.collect()
    }

    fn words(&self, cx: &App) -> Option<String> {
        let all = self.revisions.get()?.len();
        let shown = self.listing.read(cx).len(cx);
        let words = plural(all as i128, "revision", "revisions");
        Some(match shown != all {
            true => format!("{} of {words}", count(shown as i128)),
            false if !self.listing.read(cx).is_sorted(cx) => format!("{words}, newest first"),
            false => words,
        })
    }

    fn copy_address(&mut self, cx: &mut Context<Self>) {
        if let Some(uri) = self.service(cx).map(|s| s.uri.clone()) {
            ui::copy("Address", uri, cx);
        }
    }

    /// The logs of the chosen revision, or of the whole service.
    fn logs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let revision = (self.part == Part::Revisions)
            .then(|| self.listing.read(cx).selected(cx))
            .flatten();
        let Some(service) = self.service(cx) else {
            return;
        };
        let of = match &revision {
            Some(revision) => Logs::Revision {
                service: &service.id,
                revision,
            },
            None => Logs::Service(&service.id),
        };
        let visit = Visit {
            tool: "logging".into(),
            place: log_link(&self.project, of, &service.location),
        };
        window.dispatch_action(Box::new(visit), cx);
    }

    fn overview(&self, service: &Service) -> AnyElement {
        let (icon, tone) = parts::health_mark(service.health);
        let status = Fact::Status(icon, tone, service.health.word().into());
        let mut facts = Facts::default()
            .fact("Status", status)
            .fact("Address", service.uri.clone())
            .fact("Region", service.location.clone())
            .fact("Network", service.ingress.clone());
        if !service.description.is_empty() {
            facts = facts.fact("Description", service.description.clone());
        }
        let now = OffsetDateTime::now_utc();
        let when = parse_time(&service.updated).map_or_else(String::new, |t| ago(t, now));
        facts = facts
            .fact("Last changed", format!("{when} by {}", service.modifier))
            .fact("Newest", service.latest_created.clone());
        for t in service.traffic.iter().filter(|t| t.percent > 0) {
            facts = facts.fact(format!("Serves {}%", t.percent), t.revision.clone());
        }
        for t in service.traffic.iter().filter(|t| !t.tag.is_empty()) {
            facts = facts.fact(format!("Tag {}", t.tag), format!("{} · {}", t.revision, t.uri));
        }
        div()
            .id("run-overview")
            .size_full()
            .overflow_y_scroll()
            .p(space::MD)
            .child(facts)
            .into_any_element()
    }

    /// What is wrong or under way, above both parts.
    fn strips(service: &Service) -> Vec<AnyElement> {
        let note = |id: &'static str, tone, title: &str, text: String| {
            Note::new(id, tone, text)
                .title(title.to_string())
                .strip()
                .into_any_element()
        };
        let serving = match service.latest_ready.is_empty() {
            true => "Nothing serves yet.".to_string(),
            false => format!("{} serves meanwhile.", service.latest_ready),
        };
        match service.health {
            Health::Failed => vec![note(
                "run-reason",
                Tone::Danger,
                "The newest revision never became ready",
                format!("{} {serving}", service.reason),
            )],
            Health::Deploying => vec![note(
                "run-deploying",
                Tone::Busy,
                "A new revision is being deployed",
                serving,
            )],
            _ if service.newest_is_not_ready() => vec![note(
                "run-behind",
                Tone::Warning,
                "The newest revision is not ready",
                serving,
            )],
            _ => vec![],
        }
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
            this.load(cx);
        });
        let stop = ui::handler(cx, |this: &mut Self, _, cx| {
            this.cancel(cx);
        });
        let catalog = self.catalog.read(cx);
        match &catalog.services.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                return states::loading("Loading the service", 8, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("run-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let Some(service) = self.service(cx) else {
            let title = "This service is not here";
            return states::empty(title, "It was deleted, or its region could not be read.", cx).into_any_element();
        };
        if self.part == Part::Overview {
            return self.overview(service);
        }
        match &self.revisions.value {
            Remote::Idle => states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => states::loading("Loading revisions", 8, stop, window, cx).into_any_element(),
            Remote::Failed(e, None) => states::error("run-revisions-error", e, retry, cx).into_any_element(),
            _ if self.listing.read(cx).len(cx) == 0 => {
                states::empty("No revision matches", "Any part of a name or an image finds it.", cx).into_any_element()
            }
            _ => self.listing.clone().into_any_element(),
        }
    }
}

impl Browse for ServicePage {
    type To = super::state::Place;
    const OPENS: bool = false;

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

    fn open(&mut self, _: &str, _: &mut Context<Self>) {}

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.busy();
        if loading {
            self.revisions.cancel();
            cx.notify();
        }
        loading
    }
}

impl Exports for ServicePage {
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
        let service = self.service(cx);
        let rows = self.wanted(cx).into_iter().map(|r| {
            vec![
                r.id.clone(),
                r.health.word().to_string(),
                Self::traffic(service, &r.id),
                r.image().to_string(),
                r.created.clone(),
            ]
        });
        let name = service.map_or(self.key.as_str(), |s| s.id.as_str());
        Sheet {
            name: format!("Revisions of {name}"),
            count: plural(self.listing.read(cx).len(cx) as i128, "revision", "revisions"),
            text: table(&HEADS, rows, None),
            whole: true,
        }
    }
}

impl Focusable for ServicePage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.part {
            Part::Overview => self.keyboard.clone(),
            Part::Revisions => browse::focus(self, cx),
        }
    }
}

impl Render for ServicePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.body(window, cx);
        let service = self.service(cx);
        let strips = service.map(Self::strips).unwrap_or_default();
        let title = service.map_or_else(|| self.key.clone(), |s| s.id.clone());
        let revisions = self.part == Part::Revisions;
        let read_at = match revisions {
            true => self.revisions.read_at(),
            false => self.catalog.read(cx).services.read_at(),
        };
        let words = match revisions {
            true => self.words(cx),
            false => None,
        };
        let page = cx.entity().downgrade();
        let tabs = views(
            "run-parts",
            [(Part::Overview, "Overview"), (Part::Revisions, "Revisions")],
            self.part,
            move |part, window, cx| {
                let part = *part;
                page.update(cx, |p, cx| p.show(part, window, cx)).ok();
            },
        );
        let buttons = h_flex()
            .gap(space::SM)
            .child(
                Button::new("run-copy")
                    .fitted()
                    .icon(IconName::Copy)
                    .label("Copy address")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_address(cx))),
            )
            .child(
                Button::new("run-logs")
                    .fitted()
                    .primary()
                    .icon(IconName::FileText)
                    .label("Open logs")
                    .on_click(cx.listener(|this, _, window, cx| this.logs(window, cx))),
            );
        let around = Around {
            id: "run-service",
            bar: "run-service-bar",
            search: "search-revisions",
            left_out: ("run-only-reads", "This tool only reads"),
            title,
            count: ("revision-count", words),
            parts: Some(tabs.into_any_element()),
            layout: None,
            find: revisions.then_some("Find a revision"),
            main: Some(buttons.into_any_element()),
            strips,
            body,
            read_at,
        };
        div()
            .size_full()
            .track_focus(&self.keyboard)
            .on_action(cx.listener(|this, _: &CopyAddress, _, cx| this.copy_address(cx)))
            .on_action(cx.listener(|this, _: &OpenLogs, window, cx| this.logs(window, cx)))
            .child(browse::frame(self, around, cx))
    }
}

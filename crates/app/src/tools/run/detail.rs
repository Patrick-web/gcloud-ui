//! The page of one service: how it is doing, and its revisions.

use super::access::{Access, ServiceAccess};
use super::actions::{CopyAddress, OpenLogs};
use super::catalog::Catalog;
use super::health::Vitals;
use super::parts;
use super::settings::Settings;
use super::state::key;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::actions::{ScrollList, Stop};
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::compare::{Comparison, Line};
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
use cloud_core::run::{Change, Health, Logs, Revision, Service, compare};
use gpui_kit::assets::IconName;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::h_flex;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle, Subscription, WeakEntity,
    Window, div,
};
use time::OffsetDateTime;

const HEADS: [&str; 5] = ["Revision", "Status", "Traffic", "Image", "Created"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Part {
    Overview,
    Revisions,
    Settings,
    Access,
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
    settings: Entity<Settings>,
    health: Option<Entity<Vitals>>,
    access: Option<(Entity<Access>, Subscription)>,
    /// The revision that the next chosen one is compared with.
    base: Option<String>,
    /// The two being compared, the older first.
    comparing: Option<[String; 2]>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    /// Holds the keyboard where there is no search box.
    keyboard: FocusHandle,
    /// How far the overview is scrolled.
    scroll: ScrollHandle,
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
            this.fill(cx);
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
            settings: cx.new(Settings::new),
            access: None,
            health: None,
            base: None,
            comparing: None,
            search,
            listing,
            saving: Load::default(),
            keyboard: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        this.load_once(cx);
        this.fill(cx);
        this
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub(super) fn service<'a>(&self, cx: &'a App) -> Option<&'a Service> {
        let all = self.catalog.read(cx).services.get()?;
        all.list.iter().find(|s| key(&s.location, &s.id) == self.key)
    }

    fn fill(&mut self, cx: &mut Context<Self>) {
        let found = self.service(cx).map(|s| s.settings.clone()).unwrap_or_default();
        self.settings.update(cx, |s, cx| s.set(&found, cx));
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
        if self.part == Part::Overview {
            self.read_health(cx);
        }
        if let Some((access, _)) = &self.access {
            access.update(cx, |a, cx| a.load(cx));
        }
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

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.cancel(cx);
        if let Some((access, _)) = &self.access {
            access.update(cx, |a, cx| a.cancel(cx));
        }
        if let Some(health) = &self.health {
            health.update(cx, |h, _| h.cancel());
        }
    }

    /// Only while the overview is open.
    fn read_health(&mut self, cx: &mut Context<Self>) {
        let health = self.health.clone().or_else(|| {
            let service = self.service(cx)?;
            let (project, location) = (self.project.clone(), service.location.clone());
            let health = Vitals::new(project, location, service.id.clone());
            let health = cx.new(|_| health);
            cx.observe(&health, |_, _, cx| cx.notify()).detach();
            self.health = Some(health.clone());
            Some(health)
        });
        if let Some(health) = health {
            health.update(cx, |h, cx| h.load(cx));
        }
    }

    /// Read when first looked at.
    fn read_access(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(service) = self.service(cx).filter(|_| self.access.is_none()) else {
            return;
        };
        let of = ServiceAccess {
            project: self.project.clone(),
            full: service.name.clone(),
            name: service.id.clone(),
            location: service.location.clone(),
            sign_in_off: service.sign_in_off,
        };
        let page = cx.entity().downgrade();
        let switch = move || tabs(&page, Part::Access);
        let access = cx.new(|cx| Access::new(of, Box::new(switch), window, cx));
        let changed = cx.observe(&access, |_, _, cx| cx.notify());
        self.access = Some((access, changed));
    }

    pub fn busy(&self, cx: &App) -> bool {
        let access = self.access.as_ref().is_some_and(|(a, _)| a.read(cx).busy());
        let health = self.health.as_ref().is_some_and(|h| h.read(cx).busy());
        self.revisions.value.is_busy() || access || health
    }

    /// The tags of the open service, each with its address.
    pub(super) fn tags(&self, cx: &App) -> Vec<(String, String)> {
        let traffic = self.service(cx).into_iter().flat_map(|s| &s.traffic);
        let tagged = traffic.filter(|t| !t.tag.is_empty());
        tagged.map(|t| (t.tag.clone(), t.uri.clone())).collect()
    }

    /// Covers a revealed value, when what showed it is left.
    pub fn cover(&mut self, cx: &mut Context<Self>) {
        self.settings.update(cx, |s, cx| {
            s.hide();
            cx.notify();
        });
    }

    fn show(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        self.part = part;
        self.comparing = None;
        self.settings.update(cx, |s, _| s.hide());
        self.arrange(cx);
        if part == Part::Access {
            self.read_access(window, cx);
        }
        if part == Part::Overview && self.health.is_none() {
            self.read_health(cx);
        }
        // After the click, which would give the keyboard to the tab.
        let next = self.focus_handle(cx);
        window.defer(cx, move |window, cx| next.focus(window, cx));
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
                Item::text(r.id.clone()).icon(IconName::Server).opens(),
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

    /// From the list of revisions, the first half of a comparison.
    pub(super) fn compare_from(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(Part::Revisions, window, cx);
        self.mark(window, cx);
    }

    /// The chosen revision is the one to compare the next with.
    fn mark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // With none chosen, the newest is the one to compare from.
        let newest = || self.revisions.get()?.first().map(|r| r.id.clone());
        self.base = self.listing.read(cx).selected(cx).or_else(newest);
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.arrange(cx);
        self.focus_handle(cx).focus(window, cx);
    }

    pub(super) fn copy_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(uri) = self.service(cx).map(|s| s.uri.clone()) {
            parts::copy_address(uri, window, cx);
        }
    }

    /// The logs of the chosen revision, or of the whole service.
    pub(super) fn logs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let visit = parts::logs_visit(&self.project, of, &service.location);
        window.dispatch_action(visit, cx);
    }

    fn overview(&self, service: &Service) -> AnyElement {
        let (icon, tone) = parts::health_mark(service.health);
        let status = Fact::Status(icon, tone, service.health.word().into());
        let mut facts = Facts::default()
            .fact("Status", status)
            .fact("Address", service.uri.clone())
            .fact("Region", service.location.clone())
            .fact("Network", service.ingress.clone());
        if service.sign_in_off {
            facts = facts.fact("Sign-in", "Not needed: anybody who can reach it can call it");
        }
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
            let address = Fact::Address {
                of: t.revision.clone().into(),
                address: t.uri.clone().into(),
            };
            facts = facts.fact(format!("Tag {}", t.tag), address);
        }
        div()
            .id("run-overview")
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .p(space::MD)
            .child(facts)
            .children(self.health.clone())
            .into_any_element()
    }

    /// What is wrong or under way, above both parts.
    fn strips(service: &Service, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
            Health::Failed => {
                let (id, revision) = (service.id.clone(), service.latest_created.clone());
                let location = service.location.clone();
                let logs = Button::new("run-reason-logs")
                    .fitted()
                    .icon(IconName::FileText)
                    .label("Logs of this revision")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let of = Logs::Revision {
                            service: &id,
                            revision: &revision,
                        };
                        window.dispatch_action(parts::logs_visit(&this.project, of, &location), cx);
                    }));
                let text = format!("{} {serving}", service.reason);
                vec![
                    Note::new("run-reason", Tone::Danger, text)
                        .title("The newest revision never became ready")
                        .strip()
                        .button(logs)
                        .into_any_element(),
                ]
            }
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

    /// The settings that differ between two revisions, the older first.
    fn comparison(&self, [older, newer]: &[String; 2]) -> AnyElement {
        let of = |id: &str| {
            let all = self.revisions.get().into_iter().flatten();
            all.into_iter().find(|r| r.id == id).map(|r| r.settings.as_slice())
        };
        let found = compare(of(older).unwrap_or_default(), of(newer).unwrap_or_default());
        let same = found.iter().filter(|d| d.change == Change::Same).count();
        let lines = found.into_iter().filter(|d| d.change != Change::Same).map(|d| {
            // A value that stays covered on Settings is not uncovered by comparing.
            let words = |v: Option<cloud_core::run::Value>| match v {
                None => String::new(),
                Some(cloud_core::run::Value::Plain(text)) if d.covered && !text.is_empty() => "Covered".to_string(),
                Some(v) => v.words(),
            };
            Line {
                group: super::parts::heading(d.group).into(),
                name: d.name.clone().into(),
                change: d.change,
                before: words(d.before).into(),
                after: words(d.after).into(),
            }
        });
        let lines = lines.collect();
        Comparison::new("run-compare", older.clone(), newer.clone())
            .lines(lines, same)
            .into_any_element()
    }

    /// Opens a revision against the marked one, or else against the one before it.
    fn compare_with(&mut self, revision: &str, window: &mut Window, cx: &mut Context<Self>) {
        let all: Vec<&str> = self
            .revisions
            .get()
            .into_iter()
            .flatten()
            .map(|r| r.id.as_str())
            .collect();
        let Some(at) = all.iter().position(|id| *id == revision) else {
            return;
        };
        let other = match self.base.as_deref().filter(|b| *b != revision) {
            Some(base) => all.iter().position(|id| *id == base),
            // The list is newest first. The oldest is compared with the one after it.
            None if at + 1 < all.len() => Some(at + 1),
            None => at.checked_sub(1),
        };
        let Some(other) = other else {
            return;
        };
        let pair = [all[at.max(other)].to_string(), all[at.min(other)].to_string()];
        self.comparing = Some(pair);
        // No row is chosen while the list is not on screen.
        self.listing.update(cx, |l, cx| l.select(None, cx));
        self.base = None;
        self.keyboard.focus(window, cx);
        cx.notify();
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
                return states::loading("Loading the service", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("run-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let Some(service) = self.service(cx) else {
            let title = "This service is not here";
            return states::empty(
                IconName::FileQuestionMark,
                title,
                "It was deleted, or its region could not be read.",
                cx,
            )
            .into_any_element();
        };
        match self.part {
            Part::Overview => return self.overview(service),
            Part::Settings => return self.settings.clone().into_any_element(),
            Part::Revisions => {}
            // It draws a page of its own.
            Part::Access => return div().into_any_element(),
        }
        if let Some(pair) = &self.comparing {
            return self.comparison(pair);
        }
        match &self.revisions.value {
            Remote::Idle => states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => states::loading("Loading revisions", stop, window, cx).into_any_element(),
            Remote::Failed(e, None) => states::error("run-revisions-error", e, retry, cx).into_any_element(),
            _ if self.listing.read(cx).len(cx) == 0 => states::empty(
                IconName::SearchX,
                "No revision matches",
                "Any part of a name or an image finds it.",
                cx,
            )
            .into_any_element(),
            _ => self.listing.clone().into_any_element(),
        }
    }
}

impl Browse for ServicePage {
    type To = super::state::Place;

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
        // It needs the window, for the keyboard.
        let (page, row) = (cx.entity(), row.to_string());
        cx.defer(move |cx| {
            let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) else {
                return;
            };
            window
                .update(cx, |_, window, cx| {
                    page.update(cx, |p, cx| p.compare_with(&row, window, cx));
                })
                .ok();
        });
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        // A comparison, or the mark for one, is closed first.
        if self.comparing.take().is_some() || self.base.take().is_some() {
            cx.notify();
            return true;
        }
        let loading = self.revisions.value.is_busy();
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
        match (self.part, &self.access) {
            (Part::Revisions, _) if self.comparing.is_none() => browse::focus(self, cx),
            (Part::Access, Some((access, _))) => access.focus_handle(cx),
            (Part::Settings, _) => self.settings.focus_handle(cx),
            _ => self.keyboard.clone(),
        }
    }
}

fn tabs(page: &WeakEntity<ServicePage>, selected: Part) -> AnyElement {
    let page = page.clone();
    views(
        "run-parts",
        [
            (Part::Overview, "Overview"),
            (Part::Revisions, "Revisions"),
            (Part::Settings, "Settings"),
            (Part::Access, "Access"),
        ],
        selected,
        move |part, window, cx| {
            let part = *part;
            page.update(cx, |p, cx| p.show(part, window, cx)).ok();
        },
    )
    .into_any_element()
}

impl Render for ServicePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.body(window, cx);
        // The switch can be turned while the page is open.
        let open = self.service(cx).map(|s| s.sign_in_off);
        if let Some(((access, _), open)) = self.access.as_ref().zip(open) {
            access.update(cx, |a, _| a.subject_mut().sign_in_off = open);
        }
        let service = self.service(cx).cloned();
        let mut strips = service.as_ref().map(|s| Self::strips(s, cx)).unwrap_or_default();
        let title = service.as_ref().map_or_else(|| self.key.clone(), |s| s.id.clone());
        let revisions = self.part == Part::Revisions && self.comparing.is_none();
        if let Some(base) = self.base.as_ref().filter(|_| revisions) {
            let text = format!("Choose a second revision to compare with {base}, then press Enter.");
            let note = Note::new("run-marked", Tone::Quiet, text).strip();
            strips.push(note.into_any_element());
        }
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
            this.load(cx);
        });
        let services = self.catalog.read(cx).services.get();
        let missed = services.zip(self.service(cx));
        let missed = missed.and_then(|(all, s)| parts::kept(&all.missed, &s.location, retry.clone()));
        strips.extend(missed);
        let stale = match revisions {
            true => parts::stale(&self.revisions, retry, cx),
            false => parts::stale(&self.catalog.read(cx).services, retry, cx),
        };
        strips.extend(stale);
        let read_at = match revisions {
            true => self.revisions.read_at(),
            false => self.catalog.read(cx).services.read_at(),
        };
        let words = match revisions {
            true => self.words(cx),
            false => None,
        };
        let tabs = tabs(&cx.entity().downgrade(), self.part);
        let mut buttons = h_flex().gap(space::SM);
        if revisions {
            buttons = buttons.child(
                Button::new("run-mark")
                    .fitted()
                    .icon(IconName::ArrowUpDown)
                    .label("Compare from here")
                    .disabled(self.revisions.get().is_none_or(|r| r.is_empty()))
                    .on_click(cx.listener(|this, _, window, cx| this.mark(window, cx))),
            );
        } else if self.comparing.is_some() {
            buttons = buttons.child(
                Button::new("compare-back")
                    .fitted()
                    .icon(IconName::ArrowLeft)
                    .label("Back to revisions")
                    .on_click(cx.listener(|this, _, window, cx| this.show(Part::Revisions, window, cx))),
            );
        } else {
            buttons = buttons.child(
                Button::new("run-copy")
                    .fitted()
                    .icon(IconName::Copy)
                    .label("Copy address")
                    .on_click(cx.listener(|this, _, window, cx| this.copy_address(window, cx))),
            );
        }
        let buttons = buttons.child(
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
            parts: Some(tabs),
            layout: None,
            find: revisions.then_some("Find a revision"),
            main: Some(buttons.into_any_element()),
            strips,
            body,
            read_at,
        };
        let access = self.access.as_ref().filter(|_| self.part == Part::Access);
        let page = match access {
            Some((access, _)) => access.clone().into_any_element(),
            None => browse::frame(self, around, cx).into_any_element(),
        };
        div()
            .size_full()
            .track_focus(&self.keyboard)
            // The parts that are only read scroll by the arrows and the page keys.
            .when(matches!(self.part, Part::Overview | Part::Settings), |page| {
                page.key_context("Reading")
            })
            .on_action(cx.listener(|this, step: &ScrollList, window, cx| {
                match this.part {
                    Part::Settings => step.run(&this.settings.read(cx).scroll.clone(), window),
                    _ => step.run(&this.scroll, window),
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CopyAddress, window, cx| this.copy_address(window, cx)))
            .on_action(cx.listener(|this, _: &OpenLogs, window, cx| this.logs(window, cx)))
            // The comparison has no search box, so Escape does not pass the list's own answer.
            .on_action(cx.listener(|this, _: &Stop, window, cx| {
                if this.comparing.is_some() && this.cancel(cx) {
                    this.focus_handle(cx).focus(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(page)
    }
}

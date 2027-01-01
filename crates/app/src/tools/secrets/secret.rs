//! The page of one secret: its facts, its versions newest first, and one of them beside the list.

use super::access::{Access, SecretAccess};
use super::act::{self, Change};
use super::actions::{CopyValue, New, Reveal};
use super::columns;
use super::form;
use super::list::{labels, stored};
use super::state::Memory;
use super::version::{Asked, VersionPanel, state_cell};
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::{Fitted as _, Tone, search_field, segments};
use crate::ui::desk::{self, Desk, Width};
use crate::ui::export::Sheet;
use crate::ui::facts::Facts;
use crate::ui::header::Header;
use crate::ui::listing::{self, Item, Listing, Row, heads_led};
use crate::ui::note::Note;
use crate::ui::tokens::space;
use crate::ui::{self, export, states};
use cloud_core::format::{ago, count, plural};
use cloud_core::iam::file::{exact, table};
use cloud_core::secrets::{Secret, Value, Verb, Version, latest, latest_note, newest_enabled};
use cloud_core::{ErrorKind, Remote};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use std::collections::HashSet;
use std::rc::Rc;
use time::OffsetDateTime;

const FIND: &str = "Find a version or alias";

/// The widths, in the size of the text, below which the secrets no longer stand beside.
const BESIDE_VERSIONS: f32 = 60.;
const BESIDE_ACCESS: f32 = 72.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Part {
    Versions,
    Access,
}

/// The choice between the two parts of the page.
fn parts(page: &Entity<SecretPage>, shown: Part) -> AnyElement {
    let page = page.downgrade();
    let values = [(Part::Versions, "Versions"), (Part::Access, "Access")];
    segments("secret-part", values, shown, move |part, window, cx| {
        let part = *part;
        page.update(cx, |p, cx| p.show(part, window, cx)).ok();
    })
    .into_any_element()
}

pub struct SecretPage {
    project: String,
    secret: Secret,
    versions: Load<Vec<Version>>,
    open: Option<u64>,
    /// Versions with a change on its way.
    sending: HashSet<u64>,
    /// A new version is on its way.
    adding: bool,
    desk: Desk<VersionPanel>,
    /// Made when it is first looked at: it takes several requests.
    access: Option<(Entity<Access>, Subscription)>,
    part: Part,
    /// All secrets, which stand before this one in columns.
    secrets: Entity<Listing>,
    /// The window has no room for them.
    narrow: bool,
    /// A version to choose once it is listed: the one just added.
    pick: Option<u64>,
    /// It was just chosen, and the keyboard is to follow it.
    follow: bool,
    _subscriptions: Vec<Subscription>,
}

impl SecretPage {
    pub fn new(
        project: String,
        secret: Secret,
        secrets: Entity<Listing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut heads = heads_led(&["Version", "State", "Aliases", "Created"]);
        heads[1].rest = true;
        let of = (project.clone(), secret.name.clone());
        let panel = cx.new(|cx| VersionPanel::new(of.0, of.1, cx));
        let (read, kept) = (project.clone(), project.clone());
        let width = Width {
            id: "secrets-panes",
            read: Box::new(move |cx| Memory::read(&read, cx).panel),
            keep: Box::new(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size))),
        };
        let (desk, mut subscriptions) = Desk::new(panel.clone(), FIND, "Versions", heads, width, window, cx);
        subscriptions.push(cx.subscribe_in(
            &panel,
            window,
            |page: &mut Self, _, asked: &Asked, window, cx| match asked {
                Asked::Step(by) => desk::step(page, *by, cx),
                Asked::Close => desk::close(page, window, cx),
                Asked::Change(verb) => page.change(*verb, window, cx),
            },
        ));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| {
            desk::Page::arrange(this, cx)
        }));
        let mut this = Self {
            project,
            secret,
            versions: Load::default(),
            open: None,
            sending: HashSet::new(),
            adding: false,
            desk,
            access: None,
            part: Part::Versions,
            secrets,
            narrow: false,
            pick: None,
            follow: false,
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    pub fn name(&self) -> &str {
        &self.secret.name
    }

    /// What the list says of the secret now.
    pub fn facts(&mut self, secret: Secret, cx: &mut Context<Self>) {
        if self.secret != secret {
            self.secret = secret;
            desk::Page::arrange(self, cx);
        }
    }

    /// The Access view, while it is the part on screen.
    fn access(&self) -> Option<&Entity<Access>> {
        let access = self.access.as_ref().filter(|_| self.part == Part::Access);
        access.map(|(a, _)| a)
    }

    pub(super) fn show(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        // A value does not stay behind another view.
        self.unchoose(window, cx);
        let back = self.part == Part::Access;
        self.part = part;
        if part == Part::Access && self.access.is_none() {
            let page = cx.entity();
            let (project, name) = (self.project.clone(), self.secret.name.clone());
            let switch = move || parts(&page, Part::Access);
            let secrets = self.secrets.clone();
            let access = cx.new(|cx| {
                let of = SecretAccess {
                    project,
                    secret: name,
                    secrets,
                };
                Access::new(of, Box::new(switch), window, cx)
            });
            let changed = cx.observe(&access, |_, _, cx| cx.notify());
            self.access = Some((access, changed));
        }
        // After the click, which would give the keyboard to the tab. Coming back it goes to the
        // versions and not to the search, where the next letter would hide them.
        let listed = self.desk.listing.read(cx).len(cx) > 0;
        let next = match part {
            Part::Versions if back && listed => self.desk.listing.focus_handle(cx),
            _ => self.focus_handle(cx),
        };
        window.defer(cx, move |window, cx| next.focus(window, cx));
        cx.notify();
    }

    pub fn has_data(&self, cx: &App) -> bool {
        match self.access() {
            Some(access) => access.read(cx).has_data(),
            None => self.versions.get().is_some(),
        }
    }

    pub fn busy(&self, cx: &App) -> bool {
        let access = self.access.as_ref().is_some_and(|(a, _)| a.read(cx).busy());
        self.versions.value.is_busy() || access
    }

    /// Reads again all that was looked at.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.load(cx);
        if let Some((access, _)) = &self.access {
            access.update(cx, |a, cx| a.load(cx));
        }
    }

    pub fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.access().cloned() {
            Some(access) => access.update(cx, |a, cx| export::save(a, window, cx)),
            None => export::save(self, window, cx),
        }
    }

    /// Drops a value that is shown or on its way.
    pub fn conceal(&mut self, cx: &mut Context<Self>) {
        self.desk.panel.update(cx, |p, cx| {
            p.hide(cx);
        });
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        // A value is never kept for a refresh.
        self.conceal(cx);
        let (cloud, project, name) = (AppState::cloud(cx), self.project.clone(), self.secret.name.clone());
        let work = async move { cloud.secrets.versions(&project, &name).await };
        let keep = |_: &mut Self, found: Vec<Version>, cx: &mut Context<Self>| {
            // When the answer is in its place: the rows are made from it.
            let page = cx.entity();
            cx.defer(move |cx| page.update(cx, desk::Page::arrange));
            found
        };
        load::start_with(self, cx, load::place(|v: &mut Self| &mut v.versions), work, keep);
    }

    pub fn versions(&self) -> &[Version] {
        self.versions.get().map(Vec::as_slice).unwrap_or_default()
    }

    /// Days that a destroyed version waits.
    pub fn delay(&self) -> Option<u64> {
        self.secret.destroy_delay
    }

    pub(super) fn unchoose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.conceal(cx);
        desk::close(self, window, cx);
    }

    /// Where the keyboard goes when someone comes to this page: to the open version, whose keys
    /// then work, and else to the search.
    pub(super) fn here(&self, cx: &App) -> FocusHandle {
        match self.access().is_none() && self.open.is_some() {
            true => self.desk.panel.focus_handle(cx),
            false => self.focus_handle(cx),
        }
    }

    pub(super) fn part(&self) -> Part {
        self.part
    }

    /// The version in the panel, and whether its value is on screen.
    pub(super) fn chosen<'a>(&'a self, cx: &App) -> Option<(&'a Version, bool)> {
        let open = self.versions().iter().find(|v| Some(v.number) == self.open)?;
        Some((open, self.desk.panel.read(cx).shows_value()))
    }

    pub(super) fn reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.desk.panel.update(cx, |p, cx| p.reveal(window, cx));
    }

    pub(super) fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.desk.panel.update(cx, |p, cx| p.copy(window, cx));
    }

    pub(super) fn change(&mut self, verb: Verb, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.versions().iter().find(|v| Some(v.number) == self.open);
        let Some(version) = open.filter(|v| v.allows(verb)).cloned() else {
            return;
        };
        let change = Change {
            project: self.project.clone(),
            secret: self.secret.name.clone(),
            version,
            verb,
        };
        let page = cx.entity();
        // Not while this page is being updated: the question reads it.
        window.defer(cx, move |window, cx| act::ask(change, page, None, window, cx));
    }

    /// Sends a change once, says what came of it, and reads the versions again.
    pub fn send(&mut self, change: Change, window: &mut Window, cx: &mut Context<Self>) {
        let number = change.version.number;
        if !self.sending.insert(number) {
            return;
        }
        change.working(window, cx);
        self.conceal(cx);
        desk::Page::arrange(self, cx);
        let cloud = AppState::cloud(cx);
        let runtime = cloud.runtime.clone();
        let sent = change.clone();
        let call = runtime.run(async move {
            let Change {
                project,
                secret,
                version,
                verb,
            } = sent;
            let secrets = &cloud.secrets;
            let sent = secrets.change(&project, &secret, version.number, verb, &version.etag);
            let result = sent.await;
            // What is there now, to ask about again.
            let fresh = match &result {
                Err(e) if e.kind == ErrorKind::Conflict => {
                    let all = secrets.versions(&project, &secret).await;
                    all.ok().into_iter().flatten().find(|v| v.number == version.number)
                }
                _ => None,
            };
            Ok((result, fresh))
        });
        // In the window, so that it is said also when this page was left.
        let page = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                let (result, fresh) = call.await.unwrap_or_else(|e| (Err(e), None));
                cx.update(|window, cx| {
                    let health = result.as_ref().map(|_| ()).map_err(Clone::clone);
                    AppState::report(cx, &health);
                    let page = page.upgrade();
                    if let Some(page) = &page {
                        page.update(cx, |p, cx| {
                            p.sending.remove(&number);
                            p.load(cx);
                        });
                    }
                    match (result, fresh) {
                        (Ok(now), _) => change.succeeded(&now, window, cx),
                        (Err(e), Some(fresh)) if e.kind == ErrorKind::Conflict => {
                            change.outdated(window, cx);
                            if let Some(page) = page.filter(|_| fresh.allows(change.verb)) {
                                let again = Change {
                                    version: fresh,
                                    ..change.clone()
                                };
                                let note = "It changed in the meantime. This is how it is now.";
                                act::ask(again, page, Some(note), window, cx);
                            }
                        }
                        (Err(e), _) => act::said_failed(&change, &e, window, cx),
                    }
                })
                .ok();
            })
            .detach();
    }

    pub fn ask_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.adding {
            return;
        }
        // A value on screen does not stay behind the form.
        self.conceal(cx);
        let page = cx.weak_entity();
        let send = move |value: Value, window: &mut Window, cx: &mut App| {
            page.update(cx, |p, cx| p.add(value, window, cx)).ok();
        };
        form::add(
            self.project.clone(),
            self.secret.name.clone(),
            Rc::new(send),
            window,
            cx,
        );
    }

    /// Sends a new version once, says what came of it, and reads the versions again.
    fn add(&mut self, value: Value, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.adding, true) {
            return;
        }
        let on = newest_enabled(self.versions());
        let (project, name) = (self.project.clone(), self.secret.name.clone());
        let about = act::new_version(&project, &name, window, cx);
        let cloud = AppState::cloud(cx);
        let runtime = cloud.runtime.clone();
        let call = runtime.run(async move { cloud.secrets.add(&project, &name, &value).await });
        let name = self.secret.name.clone();
        // In the window, so that it is said also when this page was left.
        let page = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                let result = call.await;
                cx.update(|window, cx| {
                    let health = result.as_ref().map(|_| ()).map_err(Clone::clone);
                    AppState::report(cx, &health);
                    page.update(cx, |p, cx| {
                        p.adding = false;
                        p.pick = result.as_ref().ok().map(|v| v.number);
                        p.load(cx);
                    })
                    .ok();
                    act::said_added(about, &name, on, &result, window, cx);
                })
                .ok();
            })
            .detach();
        cx.notify();
    }

    fn add_button(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        let button = Button::new(id).fitted().primary().label("Add version");
        button
            .disabled(self.adding)
            .on_click(cx.listener(|this, _, window, cx| this.ask_value(window, cx)))
    }

    /// The other names of a version.
    pub(super) fn aliases(&self, number: u64) -> String {
        let all = self.secret.aliases.iter().filter(|(_, n)| **n == number);
        all.map(|(a, _)| a.as_str()).collect::<Vec<_>>().join(", ")
    }

    fn wanted(&self, cx: &App) -> Vec<&Version> {
        let query = self.desk.query(cx).to_lowercase();
        let all = self.versions.get().into_iter().flatten();
        all.filter(|v| v.number.to_string().contains(&query) || self.aliases(v.number).to_lowercase().contains(&query))
            .collect()
    }

    fn row(&self, version: &Version, newest: Option<u64>, now: OffsetDateTime) -> Row {
        let number = Item::number(version.number as f64, version.number.to_string()).opens();
        let name = format!("Version {}", version.number);
        let number = match newest == Some(version.number) {
            true => number.tail("latest").named(format!("{name}, latest")),
            false => number.named(name),
        };
        Row {
            id: version.number.to_string(),
            items: vec![
                number,
                state_cell(version, now),
                Item::text(self.aliases(version.number)),
                version
                    .created
                    .map_or_else(|| Item::text(""), |t| Item::at(t, now, ui::local_offset())),
            ],
            acts: vec![],
        }
    }

    fn words(&self, cx: &App) -> Option<String> {
        let all = self.versions.get()?.len();
        let shown = self.desk.listing.read(cx).len(cx);
        let sorted = self.desk.listing.read(cx).is_sorted(cx);
        let whole = plural(all as i128, "version", "versions");
        Some(match shown == all {
            true if !sorted && all > 1 => format!("{whole}, newest first"),
            true => whole,
            false => format!("{} of {whole}", count(shown as i128)),
        })
    }

    /// What is known of the secret itself.
    fn render_facts(&self) -> AnyElement {
        let s = &self.secret;
        let now = OffsetDateTime::now_utc();
        let mut facts = Facts::default().fact("Stored in", stored(s));
        if !s.labels.is_empty() {
            facts = facts.fact("Labels", labels(s));
        }
        if let Some(at) = s.expires {
            facts = facts.fact("Expires", ago(at, now));
        }
        if let Some(at) = s.next_rotation {
            let every = s.rotates_every.map(|d| format!(", every {}", plural(d, "day", "days")));
            facts = facts.fact("Rotates", format!("{}{}", ago(at, now), every.unwrap_or_default()));
        }
        if let Some(days) = s.destroy_delay {
            let wait = format!("A destroyed version waits {}", plural(days, "day", "days"));
            facts = facts.fact("Destroying", wait);
        }
        if let Some(at) = s.created {
            facts = facts.fact("Created", ago(at, now));
        }
        div()
            .flex_none()
            .px(space::MD)
            .py(space::SM)
            .child(facts)
            .into_any_element()
    }
}

impl desk::Page for SecretPage {
    type Side = VersionPanel;
    const KEYS: &'static str = "Secrets";

    fn desk(&self) -> &Desk<VersionPanel> {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk<VersionPanel> {
        &mut self.desk
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let now = OffsetDateTime::now_utc();
        let newest = self.versions.get().and_then(|v| latest(v)).map(|v| v.number);
        let rows = self.wanted(cx).into_iter().map(|v| self.row(v, newest, now)).collect();
        self.desk.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        desk::keep_to_list(self, cx);
        let listed = |n: &u64| self.versions().iter().any(|v| v.number == *n);
        if let Some(number) = self.pick.filter(listed) {
            self.pick = None;
            self.follow = true;
            self.open = Some(number);
            let id = number.to_string();
            self.desk.listing.update(cx, |l, cx| l.select_id(&id, cx));
        }
        // What is open may have changed.
        if let Some(open) = self.open {
            self.open(&open.to_string(), cx);
        }
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        let read_at = self.versions.read_at();
        let stale = self.versions.value.error().cloned().zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("secrets-stale", &e, at, retry, cx));
        let mut head: Vec<_> = stale.into_iter().map(|n| div().child(n).into_any_element()).collect();
        if let Some(note) = self.versions.get().and_then(|v| latest_note(v)) {
            head.push(Note::new("latest-note", Tone::Warning, note).into_any_element());
        }
        // In columns the head stands over the secrets too, so what is about one secret is not in it.
        if !self.desk.listing.read(cx).is_column() {
            head.push(self.render_facts());
        }
        head
    }

    fn before(&self, _: &App) -> Vec<Entity<Listing>> {
        match self.narrow {
            true => vec![],
            false => vec![self.secrets.clone()],
        }
    }

    fn resting(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let hint = states::empty(
            IconName::MousePointerClick,
            "No version chosen",
            "One click shows it here.",
            cx,
        );
        v_flex()
            .size_full()
            .child(self.render_facts())
            .child(div().flex_1().min_h_0().child(hint))
            .into_any_element()
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let first = self.add_button("add-first-version", cx);
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        match &self.versions.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    desk::Page::cancel(this, cx);
                });
                return states::loading("Loading versions", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("secrets-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        match self.desk.listing.read(cx).len(cx) {
            0 if self.versions.get().is_some_and(Vec::is_empty) => states::empty(
                IconName::KeyRound,
                "No versions",
                "This secret holds no value yet, so programs that read it fail.",
                cx,
            )
            .child(first)
            .into_any_element(),
            0 => states::empty(
                IconName::SearchX,
                "No version matches",
                "A number or an alias finds it.",
                cx,
            )
            .into_any_element(),
            _ => self.desk.listing.clone().into_any_element(),
        }
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let number = row.parse().ok();
        let version = self.versions.get().into_iter().flatten();
        let Some(version) = version.into_iter().find(|v| Some(v.number) == number).cloned() else {
            return;
        };
        self.open = Some(version.number);
        let aliases = self.aliases(version.number);
        let busy = self.sending.contains(&version.number);
        self.desk.panel.update(cx, |p, cx| {
            p.show(version, aliases, cx);
            p.set_busy(busy, cx);
        });
        cx.notify();
    }

    fn is_open(&self) -> bool {
        self.open.is_some()
    }

    fn entered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() {
            // After the key press is over, which would give the keyboard back to the list.
            let panel = self.desk.panel.focus_handle(cx);
            window.defer(cx, move |window, cx| panel.focus(window, cx));
        }
    }

    fn shut(&mut self) {
        self.open = None;
    }

    fn hides_open(&self, cx: &App) -> bool {
        let wanted = self.wanted(cx);
        self.open.is_some_and(|open| wanted.iter().all(|v| v.number != open))
    }

    fn choose(&mut self, _: &str, _: &str, _: &mut Window, _: &mut Context<Self>) {}

    fn sheet(&self, cx: &App) -> Sheet {
        let at = |t: Option<OffsetDateTime>| t.map(exact).unwrap_or_default();
        let rows = self.wanted(cx).into_iter().map(|v| {
            vec![
                v.number.to_string(),
                v.state.word().to_string(),
                self.aliases(v.number),
                at(v.created),
                at(v.destroy_at.or(v.destroyed)),
            ]
        });
        let heads = ["Version", "State", "Aliases", "Created", "Destroyed"];
        Sheet {
            name: format!("Versions of {}", self.secret.name),
            count: plural(self.desk.listing.read(cx).len(cx) as i128, "version", "versions"),
            text: table(&heads, rows, None),
            whole: true,
        }
    }

    fn counted(&self, cx: &App) -> Option<(&'static str, String)> {
        self.words(cx).map(|words| ("version-count", words))
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        ("secrets-values", "No value is read until you ask")
    }

    fn read_at(&self, _: &App) -> Option<OffsetDateTime> {
        self.versions.read_at()
    }

    fn widen(&mut self, _: &mut Context<Self>) -> bool {
        false
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.versions.value.is_busy();
        if loading {
            self.versions.cancel();
            cx.notify();
        }
        loading
    }
}

impl Focusable for SecretPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.access() {
            Some(access) => access.focus_handle(cx),
            None => self.desk.field(cx),
        }
    }
}

impl Render for SecretPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        columns::show(&self.project, &self.desk.listing, columns::version, cx);
        columns::show(&self.project, &self.secrets, listing::names, cx);
        // The way that was taken is marked, unless a filter left it out.
        let name = self.secret.name.clone();
        self.secrets.update(cx, |l, cx| {
            l.behind(true);
            l.select_id(&name, cx);
        });
        let width = window.viewport_size().width / window.rem_size();
        self.narrow = width < BESIDE_VERSIONS;
        if std::mem::take(&mut self.follow) {
            desk::Page::entered(self, window, cx);
        }
        // What is bound for a version does nothing here.
        if let Some(access) = self.access() {
            access.update(cx, |a, _| a.alone(width < BESIDE_ACCESS));
            return div().size_full().child(access.clone());
        }
        let field = search_field(&self.desk.search, FIND, cx).id("search-secrets");
        // Where the middle of the page offers to add, or nothing can be, the header does not.
        let none =
            self.versions.get().is_some_and(Vec::is_empty) || matches!(self.versions.value, Remote::Failed(_, None));
        let mut bar = Header::new("secrets-bar")
            .search(field)
            .right(parts(&cx.entity(), Part::Versions))
            .right(columns::layout(&self.project, cx))
            .right(export::button(self, cx));
        if !none {
            bar = bar.right(self.add_button("add-version", cx));
        }
        let page = desk::frame(self, "secret-versions", "Versions", bar, window, cx);
        div()
            .size_full()
            .on_action(cx.listener(|this, _: &New, window, cx| this.ask_value(window, cx)))
            .on_action(cx.listener(|this, _: &Reveal, window, cx| {
                if this.open.is_none() {
                    return cx.propagate();
                }
                this.desk.panel.update(cx, |p, cx| p.reveal(window, cx));
            }))
            .on_action(cx.listener(|this, _: &CopyValue, window, cx| {
                // Without a chosen version, this copies the row.
                if this.open.is_none() {
                    return cx.propagate();
                }
                this.desk.panel.update(cx, |p, cx| p.copy(window, cx));
            }))
            .child(page)
    }
}

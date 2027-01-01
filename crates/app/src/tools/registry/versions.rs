//! The page of one package: its versions, newest first, and one of them beside the list.

use super::Named;
use super::columns;
use super::state::Memory;
use super::version::{Asked, Copied, Shown, VersionPanel};
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::controls::search_field;
use crate::ui::desk::{self, Desk, Width};
use crate::ui::export::Sheet;
use crate::ui::header::Header;
use crate::ui::listing::{self, Act, Item, Listing, Row, heads_led};
use crate::ui::{self, export, states};
use cloud_core::Remote;
use cloud_core::console::decode;
use cloud_core::format::{bytes, count, date_time, plural};
use cloud_core::iam::file::table;
use cloud_core::registry::{Format, Repository, Version, short_id};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

/// What the search box asks for: only an image has a digest.
fn find(repository: &Repository) -> &'static str {
    match repository.format {
        Format::Docker => "Find a tag or digest",
        _ => "Find a version or tag",
    }
}

/// The entries of the menu of a row.
const COMMAND: &str = "command";
const DIGEST: &str = "digest";

pub struct Versions {
    project: String,
    repository: Repository,
    /// The lists of the repositories and of the packages, which stand before this one in columns.
    before: [Entity<Listing>; 2],
    /// As Google writes it in the name of the package.
    package: String,
    versions: Load<Vec<Version>>,
    open: Option<String>,
    /// A version to open that was asked for before the versions were read.
    asked: Option<String>,
    desk: Desk<VersionPanel>,
    _subscriptions: Vec<Subscription>,
}

impl Versions {
    pub fn new(
        project: String,
        repository: Repository,
        package: String,
        before: [Entity<Listing>; 2],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let docker = repository.format == Format::Docker;
        let names: &[&'static str] = match docker {
            true => &["Tags", "Digest", "Size", "Pushed"],
            false => &["Version", "Tags", "Pushed"],
        };
        let mut heads = heads_led(names);
        heads[0].rest = true;
        if docker {
            heads[2].number = true;
        }
        let panel = cx.new(VersionPanel::new);
        let (read, kept) = (project.clone(), project.clone());
        let width = Width {
            id: "registry-panes",
            read: Box::new(move |cx| Memory::read(&read, cx).panel),
            keep: Box::new(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size))),
        };
        let (desk, mut subscriptions) =
            Desk::new(panel.clone(), find(&repository), "Versions", heads, width, window, cx);
        subscriptions.push(cx.subscribe_in(
            &panel,
            window,
            |page: &mut Self, _, asked: &Asked, window, cx| match asked {
                Asked::Step(by) => desk::step(page, *by, cx),
                Asked::Close => desk::close(page, window, cx),
            },
        ));
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| {
            desk::Page::arrange(this, cx)
        }));
        let mut this = Self {
            project,
            repository,
            before,
            package,
            versions: Load::default(),
            open: None,
            asked: None,
            desk,
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    pub fn is_of(&self, repository: &str, package: &str) -> bool {
        self.repository.key() == repository && self.package == package
    }

    pub fn has_data(&self) -> bool {
        self.versions.get().is_some()
    }

    pub fn busy(&self) -> bool {
        self.versions.value.is_busy()
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let (cloud, repository, package) = (AppState::cloud(cx), self.repository.clone(), self.package.clone());
        let work = async move { cloud.registry.versions(&repository, &package).await };
        let keep = |_: &mut Self, found: Vec<Version>, cx: &mut Context<Self>| {
            // When the answer is in its place: the rows are made from it.
            let page = cx.entity();
            cx.defer(move |cx| page.update(cx, desk::Page::arrange));
            found
        };
        load::start_with(self, cx, load::place(|v: &mut Self| &mut v.versions), work, keep);
    }

    pub fn name(&self) -> String {
        decode(&self.package)
    }

    fn shown(&self, version: &str) -> Option<Shown> {
        let version = self.versions.get()?.iter().find(|v| v.id == version)?;
        Some(Shown {
            repository: self.repository.clone(),
            package: self.name(),
            package_id: self.package.clone(),
            version: version.clone(),
            pushed: date_time(&version.created, ui::local_offset()).into(),
        })
    }

    /// The key of its repository, and its package.
    pub fn of(&self) -> (String, String) {
        (self.repository.key(), self.package.clone())
    }

    /// Every tag, and then every digest, once the versions are read.
    pub fn named(&self) -> Option<Vec<Named>> {
        let versions = self.versions.get()?;
        let named = |name: &String, kind, version: &Version| Named {
            name: name.clone(),
            kind,
            version: version.id.clone(),
        };
        let tags = versions
            .iter()
            .flat_map(|v| v.tags.iter().map(move |t| named(t, "Tag", v)));
        let docker = self.repository.format == Format::Docker;
        let digests = versions.iter().filter(|_| docker).map(|v| named(&v.id, "Digest", v));
        Some(tags.chain(digests).collect())
    }

    /// What can be copied of the version in the panel.
    pub fn copies(&self, cx: &App) -> Vec<Copied> {
        // The one in the panel, or else the selected row.
        let at = self.open.clone().or_else(|| self.desk.selected(cx));
        let Some(shown) = at.and_then(|v| self.shown(&v)) else {
            return vec![];
        };
        let by = self.desk.panel.read(cx).by(&shown);
        [Some(shown.command(by)), shown.digest()]
            .into_iter()
            .flatten()
            .collect()
    }

    /// Shows a version that was asked for from elsewhere, whatever the search hid.
    pub fn reveal(&mut self, version: &str, window: &mut Window, cx: &mut Context<Self>) {
        desk::search(self, "", window, cx);
        self.asked = Some(version.to_string());
        self.show_asked(cx);
    }

    /// Opens what was asked for, as soon as the versions are read.
    fn show_asked(&mut self, cx: &mut Context<Self>) {
        if self.versions.get().is_none() {
            return;
        }
        let Some(version) = self.asked.take() else {
            return;
        };
        let at = self.desk.listing.read(cx).ids(cx).position(|id| id == version);
        self.desk.listing.update(cx, |l, cx| l.select(at, cx));
        desk::Page::open(self, &version, cx);
    }

    fn wanted(&self, cx: &App) -> Vec<&Version> {
        let query = self.desk.query(cx).to_lowercase();
        let all = self.versions.get().into_iter().flatten();
        all.filter(|v| v.id.to_lowercase().contains(&query) || v.tags.iter().any(|t| t.to_lowercase().contains(&query)))
            .collect()
    }

    fn row(&self, version: &Version, now: OffsetDateTime) -> Row {
        let tags = version.tags.join(", ");
        let pushed = Item::moment(&version.created, now, ui::local_offset());
        let items = match self.repository.format {
            Format::Docker => vec![
                Item::text(if tags.is_empty() { "untagged".to_string() } else { tags }).opens(),
                Item::code(short_id(&version.id).to_string()),
                version
                    .size
                    .map_or_else(|| Item::text(""), |s| Item::number(s as f64, bytes(s))),
                pushed,
            ],
            _ => vec![Item::text(version.id.clone()).opens(), Item::text(tags), pushed],
        };
        let docker = self.repository.format == Format::Docker;
        let act = |id, label| Act {
            id,
            label,
            icon: IconName::Copy,
        };
        let command = match self.shown(&version.id).map(|s| s.command(s.by()).label) {
            Some(label) => act(COMMAND, label),
            None => act(COMMAND, "Copy version name"),
        };
        let mut acts = vec![command];
        if docker {
            acts.push(act(DIGEST, "Copy digest"));
        }
        Row {
            id: version.id.clone(),
            items,
            acts,
        }
    }

    /// How much the list holds, below the name of the package.
    fn words(&self, cx: &App) -> Option<String> {
        let all = self.versions.get()?.len();
        let shown = self.desk.listing.read(cx).len(cx);
        let sorted = self.desk.listing.read(cx).is_sorted(cx);
        let whole = plural(all as i128, "version", "versions");
        Some(match shown == all {
            true if !sorted => format!("{whole}, newest first"),
            true => whole,
            false => format!("{} of {whole}", count(shown as i128)),
        })
    }
}

impl desk::Page for Versions {
    type Side = VersionPanel;
    const KEYS: &'static str = "Registry";

    fn desk(&self) -> &Desk<VersionPanel> {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk<VersionPanel> {
        &mut self.desk
    }

    fn before(&self, cx: &App) -> Vec<Entity<Listing>> {
        let columns = self.desk.listing.read(cx).is_column();
        self.before.iter().filter(|_| columns).cloned().collect()
    }

    fn nothing_chosen(&self) -> &'static str {
        "No version chosen"
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let now = OffsetDateTime::now_utc();
        let rows = self.wanted(cx).into_iter().map(|v| self.row(v, now)).collect();
        self.desk.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        desk::keep_to_list(self, cx);
        self.show_asked(cx);
        // What is open may have new tags.
        if let Some(open) = self.open.clone() {
            self.open(&open, cx);
        }
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        let read_at = self.versions.read_at();
        let stale = self.versions.value.error().cloned().zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("registry-stale", &e, at, retry, cx));
        stale.into_iter().map(|n| div().child(n).into_any_element()).collect()
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        match &self.versions.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    desk::Page::cancel(this, cx);
                });
                return states::loading("Loading versions", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("registry-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        match self.desk.listing.read(cx).len(cx) {
            0 if self.versions.get().is_some_and(Vec::is_empty) => {
                states::empty(IconName::Package, "No versions", "This package holds nothing now.", cx)
                    .into_any_element()
            }
            0 => {
                let how = match self.repository.format {
                    Format::Docker => "Any part of a tag or digest finds it.",
                    _ => "Any part of a version or tag finds it.",
                };
                states::empty(IconName::SearchX, "No version matches", how, cx).into_any_element()
            }
            _ => self.desk.listing.clone().into_any_element(),
        }
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        let Some(shown) = self.shown(row) else {
            return;
        };
        self.open = Some(row.to_string());
        self.desk.panel.update(cx, |p, cx| p.show(shown, cx));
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
            .is_some_and(|open| wanted.iter().all(|v| v.id != *open))
    }

    fn choose(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.shown(row) else {
            return;
        };
        let copied = match act {
            DIGEST => shown.digest(),
            _ => Some(shown.command(shown.by())),
        };
        if let Some(copied) = copied {
            copied.run(window, cx);
        }
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let docker = self.repository.format == Format::Docker;
        let rows = self.wanted(cx).into_iter().map(|v| {
            let tags = v.tags.join(" ");
            match docker {
                true => vec![
                    tags,
                    v.id.clone(),
                    v.size.map(|s| s.to_string()).unwrap_or_default(),
                    v.created.clone(),
                ],
                false => vec![v.id.clone(), tags, v.created.clone()],
            }
        });
        let heads: &[&str] = match docker {
            true => &["Tags", "Digest", "Size in bytes", "Pushed"],
            false => &["Version", "Tags", "Pushed"],
        };
        Sheet {
            name: format!("Versions of {}", self.name()),
            count: plural(self.desk.listing.read(cx).len(cx) as i128, "version", "versions"),
            text: table(heads, rows, None),
            whole: true,
        }
    }

    fn counted(&self, cx: &App) -> Option<(&'static str, String)> {
        self.words(cx).map(|words| ("version-count", words))
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        ("registry-only-reads", "This tool only reads")
    }

    fn read_at(&self, _: &App) -> Option<OffsetDateTime> {
        self.versions.read_at()
    }

    fn widen(&mut self, _: &mut Context<Self>) -> bool {
        false
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.busy();
        if loading {
            self.versions.cancel();
            cx.notify();
        }
        loading
    }
}

impl Focusable for Versions {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.field(cx)
    }
}

impl Render for Versions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        columns::show(&self.project, &self.desk.listing, columns::version, cx);
        if self.desk.listing.read(cx).is_column() {
            let [repositories, packages] = self.before.clone();
            let key = self.repository.key();
            columns::way(&self.project, &repositories, listing::names, &key, cx);
            columns::way(&self.project, &packages, columns::package, &self.package, cx);
        }
        let field = search_field(&self.desk.search, find(&self.repository), cx).id("search-registry");
        let bar = Header::new("registry-bar")
            .search(field)
            .right(columns::layout(&self.project, cx))
            .right(export::button(self, cx));
        desk::frame(self, "versions", "Versions", bar, window, cx)
    }
}

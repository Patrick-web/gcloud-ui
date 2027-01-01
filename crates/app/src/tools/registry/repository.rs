//! The page of one repository: its packages, and how it is set up.

use super::columns;
use super::state::Place;
use crate::load::{self, Load};
use crate::state::AppState;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::views;
use crate::ui::desk;
use crate::ui::export::{Exports, Sheet};
use crate::ui::facts::Facts;
use crate::ui::listing::{self, Item, Listing, Row, heads_led};
use crate::ui::tokens::space;
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::format::{bytes, count, plural};
use cloud_core::iam::file::table;
use cloud_core::registry::{Format, Images, Package, Repository, Totals, cleanup_words};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Packages,
    Settings,
}

pub struct Packages {
    project: String,
    pub repository: Repository,
    /// The list of the repositories, which stands before this one in columns.
    repositories: Entity<Listing>,
    part: Part,
    packages: Load<Vec<Package>>,
    /// What the images add up to. Only Docker says.
    images: Load<Images>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    /// For the part without a list.
    keyboard: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<Place>> for Packages {}

/// Lists again when the answer is in its place: the rows are made from it.
fn later(cx: &mut Context<Packages>) {
    let page = cx.entity();
    cx.defer(move |cx| page.update(cx, |p, cx| p.arrange(cx)));
}

fn docker(repository: &Repository) -> bool {
    repository.format == Format::Docker
}

impl Packages {
    /// The column before the versions.
    pub fn listing_of(&self) -> Entity<Listing> {
        self.listing.clone()
    }

    pub fn new(
        project: String,
        repository: Repository,
        repositories: Entity<Listing>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let names: &[&'static str] = match docker(&repository) {
            true => &["Image", "Versions", "Size", "Last push"],
            false => &["Package", "Last push"],
        };
        let mut heads = heads_led(names);
        heads[0].rest = true;
        if docker(&repository) {
            heads[1].number = true;
            heads[2].number = true;
        }
        let (search, listing, wired) = browse::wire("Find a package", "Packages", heads, window, cx);
        let mut subscriptions = Vec::from(wired);
        subscriptions.push(AppState::on_clock_change(cx, |this: &mut Self, cx| this.arrange(cx)));
        let mut this = Self {
            project,
            repository,
            repositories,
            part: Part::Packages,
            packages: Load::default(),
            images: Load::default(),
            search,
            listing,
            saving: Load::default(),
            keyboard: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        self.load_packages(cx);
        if docker(&self.repository) {
            self.load_images(cx);
        }
    }

    fn load_packages(&mut self, cx: &mut Context<Self>) {
        let (cloud, repository) = (AppState::cloud(cx), self.repository.clone());
        let work = async move { cloud.registry.packages(&repository).await };
        let keep = |_: &mut Self, found: Vec<Package>, cx: &mut Context<Self>| {
            later(cx);
            found
        };
        load::start_with(self, cx, load::place(|v: &mut Self| &mut v.packages), work, keep);
    }

    fn load_images(&mut self, cx: &mut Context<Self>) {
        let (cloud, repository) = (AppState::cloud(cx), self.repository.clone());
        let work = async move { cloud.registry.images(&repository).await };
        let keep = |_: &mut Self, found: Images, cx: &mut Context<Self>| {
            later(cx);
            found
        };
        load::start_with(self, cx, load::place(|v: &mut Self| &mut v.images), work, keep);
    }

    /// The packages as Google names them, once they are read.
    pub fn ids(&self) -> Option<Vec<String>> {
        Some(self.packages.get()?.iter().map(|p| p.id.clone()).collect())
    }

    /// What one of them is called.
    pub fn kind(&self) -> &'static str {
        if docker(&self.repository) { "Image" } else { "Package" }
    }

    pub fn lists(&self) -> bool {
        matches!(self.part, Part::Packages)
    }

    pub fn has_data(&self) -> bool {
        // The settings are known with the repository.
        !self.lists() || self.packages.get().is_some()
    }

    pub fn busy(&self) -> bool {
        self.packages.value.is_busy() || self.images.value.is_busy()
    }

    fn wanted(&self, cx: &App) -> Vec<&Package> {
        let query = browse::query(self, cx);
        let all = self.packages.get().into_iter().flatten();
        let mut wanted: Vec<_> = all.filter(|p| p.name.to_lowercase().contains(&query)).collect();
        wanted.sort_by(|a, b| a.name.cmp(&b.name));
        wanted
    }

    /// What the images of a package add up to, and whether that is only a lower bound.
    fn totals(&self, name: &str) -> Option<(Totals, bool)> {
        let images = self.images.get()?;
        Some((*images.packages.get(name)?, images.complete))
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        match &self.packages.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                });
                return states::loading("Loading packages", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("registry-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        match (
            self.packages.get().is_some_and(Vec::is_empty),
            self.listing.read(cx).len(cx),
        ) {
            (true, _) => states::empty(
                IconName::Package,
                "Nothing was pushed here yet",
                "Packages appear after the first push.",
                cx,
            )
            .into_any_element(),
            (_, 0) => states::empty(
                IconName::SearchX,
                "No package matches",
                "Any part of a name finds it.",
                cx,
            )
            .into_any_element(),
            _ => self.listing.clone().into_any_element(),
        }
    }

    fn render_settings(&self) -> AnyElement {
        let r = &self.repository;
        let mut facts = Facts::default()
            .fact("Format", r.format.word().to_string())
            .fact("Location", r.location.clone());
        if let Some(size) = r.size {
            facts = facts.fact("Size", bytes(size));
        }
        facts = facts.fact("Address", r.address());
        if !r.description.is_empty() {
            facts = facts.fact("Description", r.description.clone());
        }
        facts = facts.fact("Cleanup", cleanup_words(&r.cleanup, r.dry_run).join(". "));
        div()
            .id("repository-settings")
            .size_full()
            .overflow_y_scroll()
            .p(space::MD)
            .child(facts)
            .into_any_element()
    }
}

impl Browse for Packages {
    type To = Place;

    fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    fn listing(&self) -> &Entity<Listing> {
        &self.listing
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let now = OffsetDateTime::now_utc();
        let images = docker(&self.repository);
        let rows = self.wanted(cx).into_iter().map(|p| {
            let mut items = vec![Item::text(p.name.clone()).icon(IconName::Package).opens()];
            if images {
                match self.totals(&p.name) {
                    Some((t, complete)) => {
                        let least = if complete { "" } else { "At least " };
                        items.push(Item::number(
                            t.versions as f64,
                            format!("{least}{}", count(t.versions as i128)),
                        ));
                        items.push(Item::number(t.size as f64, format!("{least}{}", bytes(t.size))));
                    }
                    None => items.extend([Item::text(""), Item::text("")]),
                }
            }
            items.push(Item::moment(&p.updated, now, ui::local_offset()));
            Row {
                id: p.id.clone(),
                items,
                acts: vec![],
            }
        });
        let rows = rows.collect();
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        cx.emit(Go(Place {
            repository: Some(self.repository.key()),
            package: Some(row.to_string()),
        }));
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.busy();
        if loading {
            self.packages.cancel();
            self.images.cancel();
            cx.notify();
        }
        loading
    }
}

impl Exports for Packages {
    const KEYS: &'static str = "Registry";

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
        let images = docker(&self.repository);
        let rows = self.wanted(cx).into_iter().map(|p| {
            let mut row = vec![p.name.clone()];
            if images {
                let totals = self.totals(&p.name).map(|(t, _)| t);
                row.push(totals.map(|t| t.versions.to_string()).unwrap_or_default());
                row.push(totals.map(|t| t.size.to_string()).unwrap_or_default());
            }
            row.push(p.updated.clone());
            row
        });
        let heads: &[&str] = match images {
            true => &["Image", "Versions", "Size in bytes", "Last push"],
            false => &["Package", "Last push"],
        };
        let missing = match self.images.get() {
            _ if !images => None,
            Some(i) if i.complete => None,
            Some(_) => Some("There are more images than were added up, so the numbers are too small."),
            None => Some("Version counts and sizes could not be read."),
        };
        Sheet {
            name: format!("Packages of {}", self.repository.id),
            count: plural(self.listing.read(cx).len(cx) as i128, "package", "packages"),
            text: table(heads, rows, missing),
            whole: missing.is_none(),
        }
    }
}

impl Focusable for Packages {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.part {
            Part::Packages => browse::focus(self, cx),
            Part::Settings => self.keyboard.clone(),
        }
    }
}

impl Render for Packages {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().downgrade();
        let parts = views(
            "repository-parts",
            [(Part::Packages, "Packages"), (Part::Settings, "Settings")],
            self.part,
            move |part, window, cx| {
                let part = *part;
                entity
                    .update(cx, |this, cx| {
                        this.part = part;
                        this.focus_handle(cx).focus(window, cx);
                        cx.notify();
                    })
                    .ok();
            },
        );
        let listed = self.part == Part::Packages;
        columns::show(&self.project, &self.listing, columns::package, cx);
        self.listing.update(cx, |l, _| l.behind(false));
        let in_columns = self.listing.read(cx).is_column();
        if in_columns {
            let key = self.repository.key();
            columns::way(&self.project, &self.repositories, listing::names, &key, cx);
        }
        let mut body = match self.part {
            Part::Packages => self.render_list(window, cx),
            Part::Settings => div()
                .track_focus(&self.keyboard)
                .size_full()
                .child(self.render_settings())
                .into_any_element(),
        };
        if in_columns && listed {
            let mut lists = vec![self.repositories.clone()];
            let last = match self.listing.read(cx).len(cx) {
                0 => body,
                _ => {
                    lists.push(self.listing.clone());
                    states::empty(
                        IconName::MousePointerClick,
                        "No package chosen",
                        "One click shows its versions.",
                        cx,
                    )
                    .into_any_element()
                }
            };
            body = listing::side_by_side(&lists, last, cx);
        }
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.load(cx));
        let read_at = self.packages.read_at();
        let stale = self.packages.value.error().cloned().zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("registry-stale", &e, at, retry.clone(), cx));
        // When the packages could not be read either, that is already said.
        let alone = self.packages.value.error().is_none();
        let sizes = self.images.value.error().filter(|_| alone).map(|e| {
            let text = format!("Version counts and sizes could not be read. {}", e.explanation());
            desk::missing("sizes-missing", text, ("sizes-again", &retry), [])
        });
        let strips = [stale, sizes]
            .into_iter()
            .flatten()
            .map(|n| div().child(n).into_any_element());
        let all = self.packages.get().map(Vec::len);
        let shown = self.listing.read(cx).len(cx);
        let words = all.filter(|_| listed).map(|all| match shown == all {
            true => plural(all as i128, "package", "packages"),
            false => format!(
                "{} of {}",
                count(shown as i128),
                plural(all as i128, "package", "packages")
            ),
        });
        let around = Around {
            id: "packages",
            bar: "registry-bar",
            search: "search-registry",
            left_out: ("registry-only-reads", "This tool only reads"),
            title: self.repository.id.clone(),
            count: ("package-count", words),
            parts: Some(parts.into_any_element()),
            layout: Some(columns::layout(&self.project, cx)),
            find: listed.then_some("Find a package"),
            main: None,
            strips: strips.collect(),
            body,
            read_at,
        };
        browse::frame(self, around, cx)
    }
}

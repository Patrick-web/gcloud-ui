//! The page with every repository of the project.

use super::catalog::Catalog;
use super::columns;
use super::state::Place;
use crate::load::Load;
use crate::state::AppState;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::Fitted as _;
use crate::ui::desk;
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{self, Item, Listing, Row, heads_led};
use crate::ui::{self, access, states};
use cloud_core::CloudError;
use cloud_core::Remote;
use cloud_core::denied::{Sort, Unread};
use cloud_core::format::{bytes, count, plural};
use cloud_core::iam::file::table;
use cloud_core::registry::Repository;
use gpui_kit::App;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const HEADS: [&str; 6] = ["Repository", "Description", "Format", "Location", "Size", "Updated"];

pub struct Repositories {
    project: String,
    catalog: Entity<Catalog>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<Place>> for Repositories {}

impl Repositories {
    /// The first column of the pages below.
    pub fn listing(&self) -> Entity<Listing> {
        self.listing.clone()
    }

    pub fn new(project: String, catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[1].rest = true;
        heads[4].number = true;
        let (search, listing, wired) = browse::wire("Find a repository", "Repositories", heads, window, cx);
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

    fn wanted<'a>(&self, cx: &'a App) -> Vec<&'a Repository> {
        let query = browse::query(self, cx);
        let all = self
            .catalog
            .read(cx)
            .repositories
            .get()
            .into_iter()
            .flat_map(|r| &r.list);
        let mut wanted: Vec<_> = all.filter(|r| r.id.to_lowercase().contains(&query)).collect();
        wanted.sort_by_key(|r| (r.id.clone(), r.location.clone()));
        wanted
    }

    /// The locations that could not be read, as one line.
    fn missed(&self, cx: &App) -> Option<String> {
        let missed = &self.catalog.read(cx).repositories.get()?.missed;
        let first = missed.first()?;
        let places: Vec<&str> = missed.iter().map(|m| m.location.as_str()).collect();
        Some(format!(
            "The repositories of {} could not be read. {}",
            places.join(", "),
            first.error.explanation()
        ))
    }

    fn render_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
        });
        let load = &self.catalog.read(cx).repositories;
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                });
                return states::loading("Loading repositories", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => {
                return failed(&self.project, e, retry, cx);
            }
            _ => {}
        }
        let none = load.get().is_some_and(|r| r.list.is_empty() && r.missed.is_empty());
        if none {
            return self.render_none(cx);
        }
        match self.listing.read(cx).len(cx) {
            0 => {
                let open = load.get().is_some_and(|r| !r.missed.is_empty());
                let title = desk::no_match("No repository matches", open);
                states::empty(IconName::SearchX, title, "Any part of a name finds it.", cx).into_any_element()
            }
            _ => self.listing.clone().into_any_element(),
        }
    }

    fn render_none(&self, cx: &mut Context<Self>) -> AnyElement {
        let command = format!(
            "gcloud artifacts repositories create NAME --repository-format=docker --location=europe-west1 --project={}",
            self.project
        );
        states::empty(
            IconName::Package,
            "No repositories",
            "Artifact Registry keeps the images and packages you build. This project has none yet.",
            cx,
        )
        .child(
            Button::new("copy-create")
                .fitted()
                .icon(IconName::Copy)
                .label("Copy the command that creates one")
                .on_click(move |_, _, cx| ui::copy("Command", command.clone(), cx)),
        )
        .into_any_element()
    }
}

impl Browse for Repositories {
    type To = Place;

    fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    fn listing(&self) -> &Entity<Listing> {
        &self.listing
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let now = OffsetDateTime::now_utc();
        let rows = self.wanted(cx).into_iter().map(|r| Row {
            id: r.key(),
            items: vec![
                Item::text(r.id.clone()).icon(IconName::Package).opens(),
                Item::text(r.description.clone()),
                Item::text(r.format.word().to_string()),
                Item::text(r.location.clone()),
                r.size
                    .map_or_else(|| Item::text(""), |s| Item::number(s as f64, bytes(s))),
                Item::moment(&r.updated, now, ui::local_offset()),
            ],
            acts: vec![],
        });
        let rows = rows.collect();
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        cx.emit(Go(Place::repository(row)));
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.catalog.read(cx).repositories.value.is_busy();
        if loading {
            self.catalog.update(cx, |c, cx| c.cancel(cx));
        }
        loading
    }
}

impl Exports for Repositories {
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
        let rows = self.wanted(cx).into_iter().map(|r| {
            vec![
                r.id.clone(),
                r.description.clone(),
                r.format.word().to_string(),
                r.location.clone(),
                r.size.map(|s| s.to_string()).unwrap_or_default(),
                r.updated.clone(),
            ]
        });
        let missed = self.missed(cx);
        let mut heads = HEADS;
        heads[4] = "Size in bytes";
        Sheet {
            name: format!("Repositories of {}", self.project),
            count: plural(self.listing.read(cx).len(cx) as i128, "repository", "repositories"),
            text: table(&heads, rows, missed.as_deref()),
            whole: missed.is_none(),
        }
    }
}

impl Focusable for Repositories {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        browse::focus(self, cx)
    }
}

impl Render for Repositories {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        columns::show(&self.project, &self.listing, listing::names, cx);
        self.listing.update(cx, |l, _| l.behind(false));
        let mut body = self.render_body(window, cx);
        if self.listing.read(cx).is_column() && self.listing.read(cx).len(cx) > 0 {
            let nothing = states::empty(
                IconName::MousePointerClick,
                "No repository chosen",
                "One click shows what is in it.",
                cx,
            );
            body = listing::side_by_side(std::slice::from_ref(&self.listing), nothing, cx);
        }
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
        });
        let load = &self.catalog.read(cx).repositories;
        let (read_at, all) = (load.read_at(), load.get().map(|r| (r.list.len(), !r.missed.is_empty())));
        let stale = load.value.error().cloned().zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("registry-stale", &e, at, retry.clone(), cx));
        // A failed refresh says more than the location that was missing before it.
        let failed = self.catalog.read(cx).repositories.value.error().is_some();
        let missed = self
            .missed(cx)
            .filter(|_| !failed)
            .map(|text| desk::missing("registry-missed", text, ("registry-again", &retry), []));
        let shown = self.listing.read(cx).len(cx);
        let words = all.map(|(all, short)| {
            let whole = plural(all as i128, "repository", "repositories");
            match (shown == all, short) {
                (true, false) => whole,
                (true, true) => format!("At least {whole}"),
                (false, _) => format!("{} of {whole}", count(shown as i128)),
            }
        });
        let strips = [stale, missed]
            .into_iter()
            .flatten()
            .map(|n| div().child(n).into_any_element());
        let around = Around {
            id: "repositories",
            bar: "registry-bar",
            search: "search-registry",
            left_out: ("registry-only-reads", "This tool only reads"),
            title: "Repositories".into(),
            count: ("repository-count", words),
            parts: None,
            layout: Some(columns::layout(&self.project, cx)),
            find: Some("Find a repository"),
            main: None,
            strips: strips.collect(),
            body,
            read_at,
        };
        browse::frame(self, around, cx)
    }
}

/// Why the repositories of the project can't be read.
pub(super) fn failed(project: &str, e: &CloudError, retry: ui::Handler, cx: &App) -> AnyElement {
    let Some(permission) = access::permission(e) else {
        return states::error("registry-error", e, retry, cx).into_any_element();
    };
    let report = access::Report {
        what: "the repositories of Artifact Registry",
        places: vec![Unread {
            sort: Sort::Project,
            name: project.to_string(),
            id: format!("projects/{project}"),
            permission: Some(permission.to_string()),
            why: e.explanation(),
        }],
    };
    access::barred("registry-barred", "You can't list repositories", &report, &retry, cx)
}

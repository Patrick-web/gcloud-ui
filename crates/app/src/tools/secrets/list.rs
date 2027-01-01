//! The page with every secret of the project.

use super::catalog::Catalog;
use super::columns;
use super::state::Place;
use crate::load::Load;
use crate::state::AppState;
use crate::ui::browse::{self, Around, Browse, Go};
use crate::ui::controls::Fitted as _;
use crate::ui::export::{Exports, Sheet};
use crate::ui::listing::{self, Item, Listing, Row, heads_led};
use crate::ui::{self, access, states};
use cloud_core::CloudError;
use cloud_core::Remote;
use cloud_core::denied::{Sort, Unread};
use cloud_core::format::{ago, at_time, count, plural};
use cloud_core::iam::file::{exact, table};
use cloud_core::secrets::Secret;
use gpui_kit::App;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const HEADS: [&str; 5] = ["Secret", "Stored in", "Labels", "Expires or rotates", "Created"];

pub struct List {
    project: String,
    catalog: Entity<Catalog>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    saving: Load<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Go<Place>> for List {}

/// A new secret was asked for.
pub struct NewSecret;

impl EventEmitter<NewSecret> for List {}

fn create_button(id: &'static str, cx: &mut Context<List>) -> Button {
    let button = Button::new(id).fitted().primary().label("Create secret");
    button.on_click(cx.listener(|_, _, _, cx| cx.emit(NewSecret)))
}

/// "Automatic" where Google chooses.
pub fn stored(secret: &Secret) -> String {
    match secret.locations.is_empty() {
        true => "Automatic".into(),
        false => secret.locations.join(", "),
    }
}

pub fn labels(secret: &Secret) -> String {
    let all: Vec<String> = secret.labels.iter().map(|(k, v)| format!("{k}={v}")).collect();
    all.join(", ")
}

impl List {
    pub fn new(project: String, catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut heads = heads_led(&HEADS);
        heads[2].rest = true;
        let (search, listing, wired) = browse::wire("Find by name or label", "Secrets", heads, window, cx);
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

    /// The list of secrets, which is also the first column of a secret's page.
    pub fn listing_of(&self) -> Entity<Listing> {
        self.listing.clone()
    }

    /// Those whose name or one of whose labels has the search in it, newest first.
    fn wanted<'a>(&self, cx: &'a App) -> Vec<&'a Secret> {
        let query = browse::query(self, cx);
        let all = self.catalog.read(cx).secrets.get().into_iter().flatten();
        all.filter(|s| s.name.to_lowercase().contains(&query) || labels(s).to_lowercase().contains(&query))
            .collect()
    }

    fn render_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
        });
        let first = create_button("create-first-secret", cx);
        let load = &self.catalog.read(cx).secrets;
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                });
                return states::loading("Loading secrets", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return failed(&self.project, e, retry, cx),
            _ => {}
        }
        if load.get().is_some_and(Vec::is_empty) {
            return states::empty(
                IconName::KeyRound,
                "No secrets",
                "Secret Manager keeps keys, passwords and certificates. This project has none yet.",
                cx,
            )
            .child(first)
            .into_any_element();
        }
        match self.listing.read(cx).len(cx) {
            0 => states::empty(
                IconName::SearchX,
                "No secret matches",
                "Any part of a name or of a label finds it.",
                cx,
            )
            .child(
                Button::new("clear-filter")
                    .fitted()
                    .label("Clear the filter")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.search.update(cx, |s, cx| s.set_value("", window, cx));
                        this.arrange(cx);
                    })),
            )
            .into_any_element(),
            _ => self.listing.clone().into_any_element(),
        }
    }
}

/// Why it runs out, or when its next value is due.
fn due(secret: &Secret, now: OffsetDateTime) -> Item {
    let (words, at) = match (secret.expires, secret.next_rotation) {
        (Some(at), _) if at > now => ("Expires", at),
        (Some(at), _) => ("Expired", at),
        (None, Some(at)) => ("Rotates", at),
        _ => return Item::text(""),
    };
    Item::text(format!("{words} {}", ago(at, now)))
        .ordered(at.unix_timestamp() as f64)
        .exact(at_time(at, ui::local_offset()))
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
        let now = OffsetDateTime::now_utc();
        let rows = self.wanted(cx).into_iter().map(|s| Row {
            id: s.name.clone(),
            items: vec![
                Item::text(s.name.clone()).icon(IconName::KeyRound).opens(),
                Item::text(stored(s)),
                Item::text(labels(s)),
                due(s, now),
                s.created
                    .map_or_else(|| Item::text(""), |t| Item::at(t, now, ui::local_offset())),
            ],
            acts: vec![],
        });
        let rows = rows.collect();
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        cx.emit(Go(Place::secret(row)));
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let loading = self.catalog.read(cx).secrets.value.is_busy();
        if loading {
            self.catalog.update(cx, |c, cx| c.cancel(cx));
        }
        loading
    }
}

impl Exports for List {
    const KEYS: &'static str = "Secrets";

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
        let at = |t: Option<OffsetDateTime>| t.map(exact).unwrap_or_default();
        let rows = self.wanted(cx).into_iter().map(|s| {
            vec![
                s.name.clone(),
                stored(s),
                labels(s),
                at(s.expires),
                at(s.next_rotation),
                at(s.created),
            ]
        });
        let heads = ["Secret", "Stored in", "Labels", "Expires", "Next rotation", "Created"];
        Sheet {
            name: format!("Secrets of {}", self.project),
            count: plural(self.listing.read(cx).len(cx) as i128, "secret", "secrets"),
            text: table(&heads, rows, None),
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
        columns::show(&self.project, &self.listing, listing::names, cx);
        self.listing.update(cx, |l, _| l.behind(false));
        let mut body = self.render_body(window, cx);
        if self.listing.read(cx).is_column() && self.listing.read(cx).len(cx) > 0 {
            let hint = states::empty(
                IconName::MousePointerClick,
                "No secret chosen",
                "One click shows its versions here.",
                cx,
            );
            body = listing::side_by_side(std::slice::from_ref(&self.listing), hint, cx);
        }
        let main = create_button("create-secret", cx).into_any_element();
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load(cx));
        });
        let load = &self.catalog.read(cx).secrets;
        let (read_at, all) = (load.read_at(), load.get().map(Vec::len));
        let stale = load.value.error().cloned().zip(read_at);
        let stale = stale.and_then(|(e, at)| states::stale_bar("secrets-stale", &e, at, retry, cx));
        // Where the middle of the page offers to create, or nothing can be, the header does not.
        let none = load.get().is_some_and(Vec::is_empty) || matches!(load.value, Remote::Failed(_, None));
        let shown = self.listing.read(cx).len(cx);
        let words = all.map(|all| {
            let whole = plural(all as i128, "secret", "secrets");
            match shown == all {
                true => whole,
                false => format!("{} of {whole}", count(shown as i128)),
            }
        });
        let around = Around {
            id: "secrets",
            bar: "secrets-bar",
            search: "search-secrets",
            left_out: ("secrets-regional", "Regional secrets are not shown"),
            title: "Secrets".into(),
            count: ("secret-count", words),
            parts: None,
            layout: Some(columns::layout(&self.project, cx)),
            find: Some("Find by name or label"),
            main: (!none).then_some(main),
            strips: stale.into_iter().map(|n| div().child(n).into_any_element()).collect(),
            body,
            read_at,
        };
        browse::frame(self, around, cx)
    }
}

/// Why the secrets of the project can't be read.
pub(super) fn failed(project: &str, e: &CloudError, retry: ui::Handler, cx: &App) -> AnyElement {
    let Some(permission) = access::permission(e) else {
        return states::error("secrets-error", e, retry, cx).into_any_element();
    };
    let report = access::Report {
        what: "the secrets of Secret Manager",
        places: vec![Unread {
            sort: Sort::Project,
            name: project.to_string(),
            id: format!("projects/{project}"),
            permission: Some(permission.to_string()),
            why: e.explanation(),
        }],
    };
    access::barred("secrets-barred", "You can't list secrets", &report, &retry, cx)
}

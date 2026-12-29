//! The page with every bucket of the project.

use super::actions::*;
use super::catalog::Catalog;
use super::state::{Spot, go_to};
use crate::state::AppState;
use crate::ui::controls::Fitted as _;
use crate::ui::controls::{Tone, search_field};
use crate::ui::listing::{Act, Item, Listing, ListingEvent, Row, heads};
use crate::ui::note::Note;
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::console;
use cloud_core::format::{count, plural};
use cloud_core::storage::words;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _,
    Window, div,
};
use time::OffsetDateTime;

const HEADS: [&str; 5] = ["Bucket", "Location", "Class", "Made", "Access"];
const COPY: &str = "copy-address";
const CONSOLE: &str = "console";

pub struct Buckets {
    project: String,
    catalog: Entity<Catalog>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Spot> for Buckets {}

impl Buckets {
    pub fn new(project: String, catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a bucket"));
        let listing = cx.new(|cx| Listing::new("Buckets", heads(&HEADS), window, cx));
        let mut this = Self {
            _subscriptions: vec![
                cx.observe(&catalog, |this, _, cx| this.arrange(cx)),
                AppState::on_clock_change(cx, |this: &mut Self, cx| this.arrange(cx)),
                cx.subscribe(&listing, Self::on_listing),
                cx.subscribe(&search, |this, _, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.arrange(cx);
                        let searching = !this.query(cx).is_empty();
                        // Enter opens the best match.
                        this.listing.update(cx, |l, cx| l.select(searching.then_some(0), cx));
                    }
                    InputEvent::PressEnter { .. } => this.open_selected(cx),
                    _ => {}
                }),
            ],
            project,
            catalog,
            search,
            listing,
        };
        this.arrange(cx);
        this
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let catalog = self.catalog.read(cx);
        let now = OffsetDateTime::now_utc();
        let rows = catalog.matching(&query).into_iter().map(|b| Row {
            id: b.name.clone(),
            items: vec![
                Item::text(b.name.clone()).icon(IconName::Archive).opens(),
                Item::text(words::location(&b.location)),
                Item::text(words::class(&b.storage_class)),
                Item::moment(&b.time_created, now, ui::local_offset()),
                match catalog.reach(b) {
                    Some(true) => Item::text("Public").icon(IconName::Globe).tone(Tone::Warning),
                    Some(false) => Item::text("Not public").tone(Tone::Quiet),
                    // Not looked up yet, or not allowed to know.
                    None => Item::text(""),
                },
            ],
            acts: vec![
                Act {
                    id: COPY,
                    label: "Copy the gs:// address",
                    icon: IconName::Copy,
                },
                Act {
                    id: CONSOLE,
                    label: "Open in the web console",
                    icon: IconName::ExternalLink,
                },
            ],
        });
        let rows = rows.collect();
        self.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        cx.notify();
    }

    fn on_listing(&mut self, _: Entity<Listing>, event: &ListingEvent, cx: &mut Context<Self>) {
        match event {
            ListingEvent::Open { row } => cx.emit(Spot::bucket(row)),
            ListingEvent::Act { row, act } if *act == COPY => ui::copy("Address", format!("gs://{row}/"), cx),
            ListingEvent::Act { row, .. } => cx.open_url(&console::storage_folder(&self.project, row, "")),
            ListingEvent::Seen { rows } => self.catalog.update(cx, |c, cx| c.check(rows, cx)),
            ListingEvent::Moved { .. } | ListingEvent::Clicked { .. } => {}
        }
    }

    fn open_selected(&mut self, cx: &mut Context<Self>) {
        let bucket = self.listing.read(cx).selected(cx).map(|b| Spot::bucket(&b));
        if let Some(spot) = go_to(&self.query(cx)).or(bucket) {
            cx.emit(spot);
        }
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        self.listing.update(cx, |l, cx| l.step(by, cx));
    }

    /// The search has done its work when a bucket opened.
    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.arrange(cx);
        self.listing.update(cx, |l, cx| l.select(None, cx));
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_buckets(cx));
        });
        let load = &self.catalog.read(cx).buckets;
        match &load.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                return states::loading("Loading buckets", 10, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return self.render_failed(e, retry, cx),
            _ => {}
        }
        let stale = load.value.error().cloned().zip(Some(load.at));
        let stale = stale.and_then(|(e, at)| states::stale_bar("buckets-stale", &e, at, retry, cx));
        let body = match (load.get().is_some_and(Vec::is_empty), self.listing.read(cx).len(cx)) {
            _ if go_to(&self.query(cx)).is_some() => {
                states::empty("Press Enter to go there", "This is an address in Cloud Storage.", cx).into_any_element()
            }
            (true, _) => self.render_none(cx),
            (_, 0) => states::empty("No bucket matches", "Any part of a name finds it.", cx).into_any_element(),
            _ => self.listing.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .children(stale)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    /// One that is known can still be opened.
    fn render_failed(&self, e: &cloud_core::CloudError, retry: ui::Handler, cx: &App) -> AnyElement {
        let text = "One you know can still be opened: type its gs:// address above.";
        if go_to(&self.query(cx)).is_some() {
            return states::empty("Press Enter to go there", "This is an address in Cloud Storage.", cx)
                .into_any_element();
        }
        v_flex()
            .size_full()
            .child(div().p(space::MD).child(Note::new("type-address", Tone::Quiet, text)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(states::error("buckets-error", e, retry, cx)),
            )
            .into_any_element()
    }

    fn render_none(&self, cx: &App) -> AnyElement {
        let url = console::storage_buckets(&self.project);
        states::empty(
            "This project has no buckets",
            "Buckets are created in the web console, where you also choose where the files are kept.",
            cx,
        )
        .child(
            Button::new("console-buckets")
                .fitted()
                .icon(IconName::ExternalLink)
                .label("Open the web console")
                .on_click(move |_, _, cx| cx.open_url(&url)),
        )
        .into_any_element()
    }
}

impl Focusable for Buckets {
    /// One types a name first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Render for Buckets {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.render_list(window, cx);
        let muted = cx.theme().muted_foreground;
        let all = self.catalog.read(cx).buckets.get().map(Vec::len);
        let shown = self.listing.read(cx).len(cx);
        let words = all.map(|all| match shown == all {
            true => plural(all as i128, "bucket", "buckets"),
            false => format!(
                "{} of {}",
                count(shown as i128),
                plural(all as i128, "bucket", "buckets")
            ),
        });
        v_flex()
            .id("buckets")
            .key_context("Buckets")
            .test_support()
            .role(Role::Region)
            .aria_label("All buckets")
            .size_full()
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| {
                // First the search, then what is running.
                if !this.query(cx).is_empty() {
                    this.clear_search(window, cx);
                    this.focus_handle(cx).focus(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(
                h_flex()
                    .flex_none()
                    .px(space::MD)
                    .pt(space::MD)
                    .gap(space::MD)
                    .child(div().text_section().child("Buckets"))
                    .children(words.map(|words| {
                        div()
                            .id("bucket-count")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(words.clone())
                            .text_body()
                            .text_color(muted)
                            .child(words)
                    })),
            )
            .child(
                Toolbar::new("buckets-toolbar").left(div().w(width::TEXT).max_w_full().child(search_field(
                    &self.search,
                    "Find a bucket",
                    cx,
                ))),
            )
            .child(div().flex_1().min_h_0().child(list))
    }
}

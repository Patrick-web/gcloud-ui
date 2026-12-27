//! The page with everybody who has access to the project.

use super::actions::*;
use super::catalog::Catalog;
use super::state::{COPY, Clock, Group, Memory, rows, total};
use crate::ui::controls::{Tone, search_field, segments};
use crate::ui::listing::{Listing, ListingEvent, heads};
use crate::ui::note::Note;
use crate::ui::tokens::{TextStyle as _, space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::iam::access::Grant;
use cloud_core::{Remote, console};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _, Window, div,
};
use time::OffsetDateTime;

/// Said below the list, always: a list that looks whole but is not would mislead.
const LEFT_OUT: &str =
    "Not in this list: the members of groups, deny rules, and access to single things such as one bucket.";

pub struct Access {
    pub project: String,
    pub catalog: Entity<Catalog>,
    search: Entity<InputState>,
    listing: Entity<Listing>,
    group: Group,
    /// Every role that was given, whether it is shown or not.
    grants: Vec<Grant>,
    /// How many roles have shown their title so far.
    titled: usize,
    _subscriptions: Vec<Subscription>,
}

impl Access {
    pub fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let group = Memory::read(&project, cx).group;
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find an account, a role or a level"));
        let listing = cx.new(|cx| Listing::new("Access", heads(group.heads()), window, cx));
        Self {
            _subscriptions: vec![
                cx.observe(&catalog, |this, catalog, cx| {
                    this.grants = catalog.read(cx).grants();
                    this.arrange(cx);
                }),
                cx.subscribe(&listing, Self::on_listing),
                cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        this.arrange(cx);
                    }
                }),
            ],
            project,
            catalog,
            search,
            listing,
            group,
            grants: vec![],
            titled: 0,
        }
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let clock = Clock {
            now: OffsetDateTime::now_utc(),
            zone: ui::local_offset(),
        };
        let none = Default::default();
        let roles = self.catalog.read(cx).roles.get().unwrap_or(&none);
        let rows = rows(&self.grants, roles, self.group, &query, clock);
        let titled = std::mem::replace(&mut self.titled, roles.len()) != roles.len();
        self.listing.update(cx, |l, cx| {
            if titled {
                l.reworded(cx);
            }
            l.set_rows(rows, cx);
        });
        cx.notify();
    }

    fn gather_by(&mut self, group: Group, cx: &mut Context<Self>) {
        self.group = group;
        Memory::edit(&self.project, cx, |m| m.group = group);
        self.listing.update(cx, |l, cx| l.set_heads(heads(group.heads()), cx));
        self.arrange(cx);
    }

    fn on_listing(&mut self, _: Entity<Listing>, event: &ListingEvent, cx: &mut Context<Self>) {
        if let ListingEvent::Act { row, act } = event {
            self.copy(row, *act == COPY, cx);
        }
    }

    /// The address of the account in a row, or the name of its role.
    fn copy(&self, row: &str, address: bool, cx: &mut Context<Self>) {
        let at = self.grants.iter().find(|g| match self.group {
            Group::All => super::state::row_id(g) == row,
            Group::Account => g.member.raw == row,
            Group::Role => g.role == row,
        });
        if let Some(g) = at {
            ui::copy(if address { g.member.address() } else { &g.role }, cx);
        }
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        self.listing.update(cx, |l, cx| l.step(by, cx));
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
    }

    pub fn console_url(&self) -> String {
        console::access(&self.project)
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.refresh(cx));
        let catalog = self.catalog.read(cx);
        match &catalog.own.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.catalog.update(cx, |c, cx| c.cancel(cx));
                });
                return states::loading("Loading who has access", 12, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("access-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let own = &catalog.own;
        let stale = own
            .value
            .error()
            .and_then(|e| states::stale_bar("access-stale", e, own.at, retry));
        let again = ui::handler(cx, |this: &mut Self, _, cx| {
            this.catalog.update(cx, |c, cx| c.load_above(cx));
        });
        let above = &catalog.above;
        let old = above.value.error().filter(|_| above.get().is_some());
        let above_stale = old.and_then(|e| states::stale_bar("above-stale", e, above.at, again.clone()));
        let gap = catalog.gap();
        let missing = gap.clone().map(|gap| {
            Note::new("above-missing", Tone::Warning, gap)
                .role(Role::Status)
                .strip()
                .button(
                    Button::new("above-again")
                        .small()
                        .outline()
                        .icon(IconName::RotateCw)
                        .label("Try again")
                        .on_click(ui::on_click(&again)),
                )
        });
        let reading = matches!(above.value, Remote::Loading).then(|| {
            let text = "Reading the folders and the organisation above this project. More roles may follow.";
            Note::new("above-reading", Tone::Busy, text).role(Role::Status).strip()
        });
        let still = reading.is_some();
        let body = match self.listing.read(cx).len(cx) {
            0 => {
                let (title, hint) = match self.query(cx).is_empty() {
                    true => ("No roles are given here", "Nobody has a role on what was read."),
                    false => ("No role matches", "Any part of an account, a role or a level finds it."),
                };
                let gap = match still {
                    true => Some("The folders and the organisation above are still being read.".to_string()),
                    false => gap,
                };
                let text = [Some(hint.to_string()), gap].into_iter().flatten().collect::<Vec<_>>();
                states::empty(title, &text.join(" "), cx).into_any_element()
            }
            _ => self.listing.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .children(stale)
            .children(above_stale)
            .children(missing)
            .children(reading)
            .child(div().flex_1().min_h_0().child(body))
            .child(self.render_left_out(cx))
            .into_any_element()
    }

    fn render_left_out(&self, cx: &App) -> impl IntoElement + use<> {
        div()
            .id("left-out")
            .test_support()
            .role(Role::Note)
            .aria_label(LEFT_OUT)
            .flex_none()
            .px(space::MD)
            .py(space::SM)
            .border_t_1()
            .border_color(cx.theme().border)
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(LEFT_OUT)
    }

    fn render_count(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let catalog = self.catalog.read(cx);
        catalog.own.get()?;
        let shown = self.listing.read(cx).len(cx);
        let words = total(
            &self.grants,
            shown,
            self.group,
            !self.query(cx).is_empty(),
            catalog.whole(),
        );
        Some(
            div()
                .id("access-count")
                .test_support()
                .role(Role::Status)
                .aria_label(words.clone())
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words),
        )
    }
}

impl Focusable for Access {
    /// One types a name first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Render for Access {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.render_list(window, cx);
        let this = cx.weak_entity();
        let ways = segments("access-group", Group::WAYS, self.group, move |group, _, cx| {
            this.update(cx, |this, cx| this.gather_by(*group, cx)).ok();
        });
        v_flex()
            .id("access")
            .key_context("Iam")
            .test_support()
            .role(Role::Region)
            .aria_label("Who has access")
            .size_full()
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &Find, window, cx| this.focus_handle(cx).focus(window, cx)))
            .on_action(cx.listener(|this, _: &CopyAddress, _, cx| {
                if let Some(row) = this.listing.read(cx).selected(cx) {
                    this.copy(&row, this.group != Group::Role, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Stop, window, cx| {
                // First the search, then what is running.
                if !this.query(cx).is_empty() {
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    this.arrange(cx);
                    this.focus_handle(cx).focus(window, cx);
                } else if !this.catalog.update(cx, |c, cx| c.cancel(cx)) {
                    cx.propagate();
                }
            }))
            .child(
                Toolbar::new("access-bar")
                    .left(div().w(width::TEXT).max_w_full().child(
                        search_field(&self.search, "Find an account, a role or a level", cx).id("search-access"),
                    ))
                    .right(h_flex().gap(space::MD).children(self.render_count(cx)).child(ways)),
            )
            .child(div().flex_1().min_h_0().child(list))
    }
}

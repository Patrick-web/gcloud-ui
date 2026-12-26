//! The list of buckets on the left.

use super::actions::*;
use super::catalog::Catalog;
use super::state::{Spot, go_to};
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::console;
use cloud_core::format::plural;
use cloud_core::fuzzy;
use cloud_core::storage::{Bucket, words};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, Role, ScrollStrategy, Subscription,
    TestSupportExt as _, UniformListScrollHandle, Window, canvas, div, px, rems, uniform_list,
};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

/// How high a bucket is, in rems.
const ROW: f32 = 2.75;

pub enum BucketsEvent {
    /// `enter` moves the keyboard into the files.
    Open { bucket: String, enter: bool },
    /// An address was pasted.
    Go(Spot),
}

pub struct Buckets {
    project: String,
    catalog: Entity<Catalog>,
    search: Entity<InputState>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    /// Names that fit the search.
    rows: Vec<String>,
    cursor: Option<usize>,
    shown: Option<String>,
    /// How high the list and one rem were when it was last drawn.
    drawn: Rc<Cell<(Pixels, Pixels)>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<BucketsEvent> for Buckets {}

impl Buckets {
    pub fn new(project: String, catalog: Entity<Catalog>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a bucket"));
        let mut this = Self {
            project,
            search: search.clone(),
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            rows: vec![],
            cursor: None,
            shown: None,
            drawn: Rc::default(),
            _subscriptions: vec![
                cx.observe(&catalog, |this, _, cx| {
                    this.arrange(cx);
                    cx.notify();
                }),
                cx.subscribe(&search, |this, _, event: &InputEvent, cx| match event {
                    InputEvent::Change => {
                        this.arrange(cx);
                        let searching = !this.query(cx).is_empty();
                        this.cursor = (searching && !this.rows.is_empty()).then_some(0);
                        this.scroll.scroll_to_item(0, ScrollStrategy::Top);
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.open_cursor(cx),
                    _ => {}
                }),
            ],
            catalog,
        };
        this.arrange(cx);
        this
    }

    /// The search has done its work when a bucket opens: the list shows where one is.
    pub fn set_shown(&mut self, bucket: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown != bucket {
            self.shown = bucket;
            self.search.update(cx, |s, cx| s.set_value("", window, cx));
            self.arrange(cx);
            self.cursor = self.rows.iter().position(|b| Some(b) == self.shown.as_ref());
            if let Some(c) = self.cursor {
                self.scroll.scroll_to_item(c, ScrollStrategy::Nearest);
            }
            cx.notify();
        }
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut App) {
        self.search.update(cx, |s, cx| s.focus(window, cx));
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_lowercase()
    }

    fn arrange(&mut self, cx: &App) {
        let at = self.cursor.and_then(|c| self.rows.get(c)).cloned();
        let query = self.query(cx);
        let all = self.catalog.read(cx).list();
        self.rows = if query.is_empty() {
            all.iter().map(|b| b.name.clone()).collect()
        } else {
            // The best match first.
            let mut found: Vec<_> = all
                .iter()
                .filter_map(|b| Some((fuzzy::score(&query, &b.name)?, &b.name)))
                .collect();
            found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
            found.into_iter().map(|(_, n)| n.clone()).collect()
        };
        let was = at.is_some();
        let at = at.or_else(|| self.shown.clone().filter(|_| query.is_empty()));
        self.cursor = at.and_then(|name| self.rows.iter().position(|r| *r == name));
        if let Some(c) = self.cursor.filter(|_| !was) {
            self.scroll.scroll_to_item(c, ScrollStrategy::Center);
        }
    }

    /// The list became lower, or its rows higher: the open bucket stays in it, unless one had scrolled away from it.
    fn keep_in_view(&mut self, (height, rem): (Pixels, Pixels), cx: &mut Context<Self>) {
        let Some(row) = self.rows.iter().position(|b| Some(b) == self.shown.as_ref()) else {
            return;
        };
        let high = rem * ROW;
        let top = high * row as f32 + self.scroll.0.borrow().base_handle.offset().y;
        if top + high > px(0.) && top < height {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.rows.len() as isize - 1;
        if last < 0 {
            return;
        }
        let next = match self.cursor {
            Some(c) => (c as isize + by).clamp(0, last),
            None if by > 0 => 0,
            None => last,
        } as usize;
        self.cursor = Some(next);
        self.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn open_cursor(&mut self, cx: &mut Context<Self>) {
        if let Some(spot) = go_to(&self.search.read(cx).value()) {
            cx.emit(BucketsEvent::Go(spot));
            return;
        }
        if let Some(bucket) = self.cursor.and_then(|c| self.rows.get(c)).cloned() {
            cx.emit(BucketsEvent::Open { bucket, enter: true });
        }
    }

    fn render_row(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let name = self.rows[index].clone();
        let catalog = self.catalog.read(cx);
        let about = catalog.bucket(&name).map(about).unwrap_or_default();
        let public = catalog.is_public(&name);
        let has_keyboard = self.focus.contains_focused(window, cx);
        let at_cursor = self.cursor == Some(index);
        let (open, copied) = (name.clone(), format!("gs://{name}/"));
        let url = console::storage_folder(&self.project, &name, "");
        let label = match public {
            true => format!("{name}, {about}, public"),
            false => format!("{name}, {about}"),
        };
        h_flex()
            .id(ui::id(format!("bucket-{name}")))
            .test_support()
            .role(Role::ListItem)
            .aria_label(label)
            .aria_selected(at_cursor)
            .h(rems(ROW))
            .w_full()
            .px_2()
            .gap_2()
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .rounded(theme.radius)
            .hover(|s| s.bg(theme.list_hover))
            .when(self.shown.as_ref() == Some(&name), |r| r.bg(theme.list_active))
            .when(at_cursor && has_keyboard, |r| r.border_color(theme.ring))
            .child(match public {
                true => Icon::new(IconName::Globe).small().text_color(theme.warning),
                false => Icon::new(IconName::Archive).small().text_color(theme.muted_foreground),
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().w_full().truncate().text_sm().child(name.clone()))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(about),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.cursor = Some(index);
                this.focus.focus(window, cx);
                cx.emit(BucketsEvent::Open {
                    bucket: open.clone(),
                    enter: false,
                });
            }))
            .context_menu(move |menu, _, _| {
                let (copied, url) = (copied.clone(), url.clone());
                menu.item(
                    PopupMenuItem::new("Copy the gs:// address")
                        .icon(IconName::Copy)
                        .on_click(move |_, _, cx| ui::copy(copied.clone(), cx)),
                )
                .item(
                    PopupMenuItem::new("Open in the web console")
                        .icon(IconName::ExternalLink)
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                )
            })
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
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
            Remote::Failed(e, None) => return states::error("buckets-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let stale = load.value.error().cloned().zip(Some(load.at));
        let stale = stale.and_then(|(e, at)| states::stale_bar("buckets-stale", &e, at, retry, cx));
        let none = self.catalog.read(cx).list().is_empty();
        let nothing = match (none, self.rows.is_empty()) {
            (true, _) => Some(states::empty(
                "No buckets yet",
                "Buckets of this project are listed here.",
                cx,
            )),
            (_, true) if go_to(&self.search.read(cx).value()).is_some() => Some(states::empty(
                "Press Enter to go there",
                "This is an address in Cloud Storage.",
                cx,
            )),
            (_, true) => Some(states::empty("No bucket matches", "Any part of a name finds it.", cx)),
            _ => None,
        };
        let list = uniform_list(
            "buckets-list",
            self.rows.len(),
            cx.processor(|this, range: Range<usize>, window, cx| {
                let seen = this.rows[range.clone()].to_vec();
                let catalog = this.catalog.clone();
                cx.defer(move |cx| catalog.update(cx, |c, cx| c.check(&seen, cx)));
                range.map(|i| this.render_row(i, window, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full()
        .px_1();
        let (drawn, view) = (self.drawn.clone(), cx.entity());
        v_flex()
            .size_full()
            .children(stale)
            .child(match nothing {
                Some(n) => div().flex_1().min_h_0().child(n).into_any_element(),
                None => div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        canvas(
                            move |b, window, cx| {
                                let now = (b.size.height, window.rem_size());
                                let before = drawn.replace(now);
                                if now.0 < before.0 || now.1 > before.1 {
                                    cx.defer(move |cx| {
                                        view.update(cx, |this, cx| this.keep_in_view(before, cx));
                                    });
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(list)
                    .child(Scrollbar::vertical(&self.scroll))
                    .into_any_element(),
            })
            .into_any_element()
    }
}

/// "EU, Standard".
fn about(b: &Bucket) -> String {
    format!("{}, {}", words::location(&b.location), words::class(&b.storage_class))
}

impl Focusable for Buckets {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Buckets {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let list = self.render_list(window, cx);
        let n = self.catalog.read(cx).list().len();
        v_flex()
            .id("buckets")
            .key_context("Buckets")
            .track_focus(&self.focus)
            .test_support()
            .role(Role::List)
            .aria_label("Buckets")
            .size_full()
            .bg(cx.theme().sidebar)
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &OpenCursor, _, cx| this.open_cursor(cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| {
                // First the search, then what is running.
                if this.search.read(cx).value().is_empty() {
                    cx.propagate();
                } else {
                    this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    this.arrange(cx);
                    cx.notify();
                }
            }))
            .child(
                h_flex()
                    .h_12()
                    .flex_none()
                    .px_3()
                    .gap_2()
                    .child(div().font_weight(gpui_kit::FontWeight::SEMIBOLD).child("Buckets"))
                    .when(n > 0, |row| {
                        row.child(
                            div()
                                .id("bucket-count")
                                .test_support()
                                .aria_label(plural(n as i128, "bucket", "buckets"))
                                .text_sm()
                                .text_color(muted)
                                .child(n.to_string()),
                        )
                    }),
            )
            .child(
                div().px_3().pb_2().child(
                    Input::new(&self.search)
                        .small()
                        .cleanable(true)
                        .aria_label("Find a bucket")
                        .prefix(Icon::new(IconName::Search).small().text_color(muted)),
                ),
            )
            .child(div().flex_1().min_h_0().child(list))
    }
}

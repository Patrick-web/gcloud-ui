//! A page that is a list with a search above it, such as the repositories or the task queues.

use crate::ui::actions::{CursorDown, CursorUp, Export, Find, OpenCursor, Stop};
use crate::ui::controls::search_field;
use crate::ui::desk;
use crate::ui::export::{self, Exports};
use crate::ui::header::Header;
use crate::ui::listing::{Head, Listing, ListingEvent};
use crate::ui::tokens::{TextStyle as _, space};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable as _, Role, Subscription,
    TestSupportExt as _, Window, div,
};
use time::OffsetDateTime;

/// Another page is wanted.
pub struct Go<P>(pub P);

pub trait Browse: Exports + Render + EventEmitter<Go<Self::To>> {
    /// Where a row leads.
    type To: 'static;
    fn search(&self) -> &Entity<InputState>;
    fn listing(&self) -> &Entity<Listing>;
    /// Lists again what the search asks for.
    fn arrange(&mut self, cx: &mut Context<Self>);
    fn open(&mut self, row: &str, cx: &mut Context<Self>);
    /// Stops what is still loading. False when nothing was.
    fn cancel(&mut self, cx: &mut Context<Self>) -> bool;
}

pub fn query<V: Browse>(page: &V, cx: &App) -> String {
    page.search().read(cx).value().trim().to_lowercase()
}

/// The search, the list, and what keeps them together.
pub fn wire<V: Browse>(
    find: &'static str,
    name: &'static str,
    heads: Vec<Head>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> (Entity<InputState>, Entity<Listing>, [Subscription; 2]) {
    let search = cx.new(|cx| InputState::new(window, cx).placeholder(find));
    let listing = cx.new(|cx| Listing::new(name, heads, window, cx));
    let subscriptions = [
        cx.subscribe(&search, |page: &mut V, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                page.arrange(cx);
                // Enter opens the best match.
                let searching = !query(page, cx).is_empty();
                page.listing()
                    .clone()
                    .update(cx, |l, cx| l.select(searching.then_some(0), cx));
            }
        }),
        cx.subscribe(&listing, |page: &mut V, _, event: &ListingEvent, cx| match event {
            ListingEvent::Open { row } => page.open(row, cx),
            // What is below the list says how to go on.
            ListingEvent::Moved { .. } => cx.notify(),
            _ => {}
        }),
    ];
    (search, listing, subscriptions)
}

/// What a page puts around its list.
pub struct Around {
    pub id: &'static str,
    /// The names of the bar and of the search box.
    pub bar: &'static str,
    pub search: &'static str,
    /// What the tool leaves out, said below the list.
    pub left_out: (&'static str, &'static str),
    pub title: String,
    /// The name of the count, and the count.
    pub count: (&'static str, Option<String>),
    /// Switches between the parts of the page.
    pub parts: Option<AnyElement>,
    /// Said when there is a search box and a list to search.
    /// The choice between columns and lists, where there is one.
    pub layout: Option<AnyElement>,
    pub find: Option<&'static str>,
    pub strips: Vec<AnyElement>,
    pub body: AnyElement,
    /// When what is on screen was read.
    pub read_at: Option<OffsetDateTime>,
}

pub fn frame<V: Browse>(page: &mut V, around: Around, cx: &mut Context<V>) -> impl IntoElement + use<V> {
    let selected = !page.listing().read(cx).is_column() && page.listing().read(cx).selected(cx).is_some();
    // With tabs on the left the count has no name to stand under, and goes below the list.
    let (bar, counted) = match around.parts {
        Some(parts) => {
            let (id, words) = around.count;
            (Header::new(around.bar).tabs(parts), words.map(|words| (id, words)))
        }
        None => (Header::new(around.bar).title(around.title.clone(), around.count), None),
    };
    let below = around.read_at.map(|at| {
        desk::below(
            around.left_out,
            at,
            selected.then_some("Enter or a double click opens it"),
            counted,
            cx,
        )
    });
    let bar = around.layout.into_iter().fold(bar, Header::right);
    let bar = match around.find {
        Some(find) => {
            let field = search_field(page.search(), find, cx).id(around.search);
            bar.search(field).right(export::button(page, cx))
        }
        None => bar,
    };
    v_flex()
        .id(around.id)
        .test_support()
        .role(Role::Region)
        .aria_label(around.title.clone())
        .size_full()
        .on_action(cx.listener(|page, _: &CursorUp, _, cx| step(page, -1, cx)))
        .on_action(cx.listener(|page, _: &CursorDown, _, cx| step(page, 1, cx)))
        .on_action(cx.listener(|page, _: &OpenCursor, _, cx| {
            if let Some(row) = page.listing().read(cx).selected(cx) {
                page.open(&row, cx);
            }
        }))
        .on_action(cx.listener(|page, _: &Find, window, cx| page.search().focus_handle(cx).focus(window, cx)))
        .on_action(cx.listener(|page, _: &Export, window, cx| export::save(page, window, cx)))
        .on_action(cx.listener(|page, _: &Stop, window, cx| {
            // First the search, then what is running, then the page above.
            if !query(page, cx).is_empty() {
                let search = page.search().clone();
                search.update(cx, |s, cx| s.set_value("", window, cx));
                page.arrange(cx);
                search.focus_handle(cx).focus(window, cx);
            } else if !page.cancel(cx) {
                cx.propagate();
            }
        }))
        .child(bar)
        .children(around.strips)
        .child(div().flex_1().min_h_0().child(around.body))
        .children(below)
}

/// The name of a page with how much is on it.
pub fn heading(title: String, (id, words): (&'static str, Option<String>), cx: &App) -> AnyElement {
    h_flex()
        .flex_none()
        .px(space::MD)
        .pt(space::MD)
        .gap(space::MD)
        .child(div().text_section().min_w_0().truncate().child(title))
        .children(words.map(|words| desk::tally(id, words, cx)))
        .into_any_element()
}

fn step<V: Browse>(page: &mut V, by: isize, cx: &mut Context<V>) {
    page.listing().clone().update(cx, |l, cx| l.step(by, cx));
}

pub fn focus<V: Browse>(page: &V, cx: &App) -> FocusHandle {
    page.search().focus_handle(cx)
}

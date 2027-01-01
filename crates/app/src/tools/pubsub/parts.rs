//! What both lists and both pages draw.

use super::state::{Place, View};
use crate::ui::access;
use crate::ui::browse::Go;
use crate::ui::controls::{folder_tabs, views};
use crate::ui::listing::Item;
use crate::ui::{self, states};
use cloud_core::CloudError;
use cloud_core::format::count;
use cloud_core::pubsub::{Backlog, Number, length};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, EventEmitter, WeakEntity, Window};

pub fn switch<V: EventEmitter<Go<Place>>>(shown: View, cx: &mut Context<V>) -> AnyElement {
    let page = cx.entity().downgrade();
    let ways = [(View::Subscriptions, "Subscriptions"), (View::Topics, "Topics")];
    folder_tabs("pubsub-view", ways, shown, move |view, _, cx| {
        let view = *view;
        page.update(cx, |_, cx| cx.emit(Go(Place::view(view)))).ok();
    })
    .into_any_element()
}

/// One number of a subscription in words. None is a number that nobody measured.
pub fn words(backlog: Option<&Backlog>, which: Number) -> Option<String> {
    let value = backlog?.number(which)?.value;
    Some(match which {
        Number::Waiting => count(i128::from(value)),
        Number::Oldest => length(value),
    })
}

/// The cell of one number.
pub fn number(backlog: Option<&Backlog>, which: Number) -> Item {
    match (backlog.and_then(|b| b.number(which)), words(backlog, which)) {
        (Some(point), Some(words)) => Item::number(point.value as f64, words),
        _ => Item::unknown(),
    }
}

/// Why a list of the project can't be read.
pub fn failed(
    project: &str,
    words: (&'static str, &'static str),
    e: &CloudError,
    retry: ui::Handler,
    cx: &App,
) -> AnyElement {
    access::cant_list(("pubsub-barred", "pubsub-error"), project, words, e, &retry, cx)
}

/// Why the numbers could not be read.
pub fn numbers_missing(e: &CloudError) -> String {
    format!("What waits in the subscriptions could not be read. {}", e.explanation())
}

/// A page whose thing is not in what was read.
pub fn gone(title: &'static str, cx: &App) -> AnyElement {
    let text = "It may have been deleted since it was last on screen.";
    states::empty(gpui_kit::assets::IconName::FileQuestionMark, title, text, cx).into_any_element()
}

/// The two parts of the page of a topic or a subscription.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Overview,
    Messages,
    Access,
}

/// The tabs of a page, in their order.
pub type Parts = &'static [(Part, &'static str)];
pub const SUBSCRIPTION: Parts = &[
    (Part::Overview, "Overview"),
    (Part::Messages, "Messages"),
    (Part::Access, "Access"),
];
pub const TOPIC: Parts = &[(Part::Overview, "Overview"), (Part::Access, "Access")];

pub fn part_tabs<V: 'static>(
    page: &WeakEntity<V>,
    parts: Parts,
    shown: Part,
    show: impl Fn(&mut V, Part, &mut Window, &mut Context<V>) + 'static,
) -> AnyElement {
    let page = page.clone();
    views("pubsub-part", parts.iter().copied(), shown, move |part, window, cx| {
        let part = *part;
        page.update(cx, |p, cx| show(p, part, window, cx)).ok();
    })
    .into_any_element()
}

/// Labels as one line.
pub fn labels(labels: &[(String, String)]) -> Option<String> {
    let all = labels.iter().map(|(name, value)| format!("{name}: {value}"));
    (!labels.is_empty()).then(|| all.collect::<Vec<_>>().join(", "))
}

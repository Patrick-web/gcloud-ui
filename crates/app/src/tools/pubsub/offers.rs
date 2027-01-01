//! What Cmd+K offers of this tool: the two lists, and every topic and subscription.

use super::Pages;
use super::state::{Place, View};
use crate::state::{Leads, PaletteEntry};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Entity, SharedString};
use std::rc::Rc;

pub(super) fn entries(pages: &Entity<Pages>, cx: &App) -> Vec<PaletteEntry> {
    let now = pages.read(cx);
    let entry = |label: SharedString, detail: &str, icon: IconName, place: Place| {
        let pages = pages.downgrade();
        PaletteEntry {
            label,
            detail: detail.to_string().into(),
            icon,
            production: false,
            keys: None,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| {
                let place = place.clone();
                pages.update(cx, |p, cx| p.go(place, window, cx)).ok();
            })),
        }
    };
    let (other, icon, view) = match now.place.view {
        View::Subscriptions if now.place.open.is_none() => ("Topics", IconName::Radio, View::Topics),
        _ => ("Subscriptions", IconName::Inbox, View::Subscriptions),
    };
    let mut all = vec![entry(other.into(), "", icon, Place::view(view))];
    let catalog = now.catalog.read(cx);
    for t in catalog.topics.get().into_iter().flatten() {
        let place = Place::open(View::Topics, t.id.clone());
        all.push(entry(t.id.clone().into(), "Topic", IconName::Radio, place));
    }
    for s in catalog.subscriptions.get().into_iter().flatten() {
        let place = Place::open(View::Subscriptions, s.id.clone());
        all.push(entry(s.id.clone().into(), "Subscription", IconName::Inbox, place));
    }
    all
}

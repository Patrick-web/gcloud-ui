//! What Cmd+K offers of this tool: every service and every job.

use super::Pages;
use super::state::{Place, key};
use crate::state::{Leads, PaletteEntry};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Entity};
use std::rc::Rc;

pub(super) fn entries(pages: &Entity<Pages>, cx: &App) -> Vec<PaletteEntry> {
    let catalog = pages.read(cx).catalog.read(cx);
    let services = catalog.services.get().into_iter().flat_map(|s| &s.list);
    let jobs = catalog.jobs.get().into_iter().flat_map(|j| &j.list);
    let services = services.map(|s| (false, &s.id, &s.location));
    let jobs = jobs.map(|j| (true, &j.id, &j.location));
    let all = services.chain(jobs).map(|(jobs, id, location)| {
        let (kind, icon) = match jobs {
            true => ("Job", IconName::SquareTerminal),
            false => ("Service", IconName::Server),
        };
        let place = Place {
            jobs,
            open: Some(key(location, id)),
        };
        let pages = pages.downgrade();
        PaletteEntry {
            label: id.clone().into(),
            detail: format!("{kind} · {location}").into(),
            icon,
            production: false,
            keys: None,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| {
                let place = place.clone();
                pages.update(cx, |p, cx| p.go(place, window, cx)).ok();
            })),
        }
    });
    all.collect()
}

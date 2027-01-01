//! What Cmd+K offers of this tool: every service and every job.

use super::state::{Place, key};
use super::{Detail, Pages};
use crate::state::{Leads, PaletteEntry};
use crate::ui;
use gpui_kit::assets::IconName;
use gpui_kit::{App, Entity};
use std::rc::Rc;

pub(super) fn entries(pages: &Entity<Pages>, cx: &App) -> Vec<PaletteEntry> {
    let catalog = pages.read(cx).catalog.read(cx);
    let services = catalog.services.get().into_iter().flat_map(|s| &s.list);
    let jobs = catalog.jobs.get().into_iter().flat_map(|j| &j.list);
    let services = services.map(|s| (false, &s.id, &s.location));
    let jobs = jobs.map(|j| (true, &j.id, &j.location));
    let mut out = page_entries(pages, cx);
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
    out.extend(all);
    out
}

/// What the service or job that is open can do.
fn page_entries(pages: &Entity<Pages>, cx: &App) -> Vec<PaletteEntry> {
    let mut out = vec![];
    let mut add = |label: String, icon, keys, run: ui::Handler| {
        out.push(PaletteEntry {
            label: label.into(),
            detail: "Cloud Run".into(),
            icon,
            production: false,
            keys,
            page: None,
            leads: Leads::Run(run),
        });
    };
    match pages.read(cx).detail.as_ref().map(|(detail, _)| detail) {
        Some(Detail::Service(page)) => {
            let Some(id) = page.read(cx).service(cx).map(|s| s.id.clone()) else {
                return out;
            };
            let to = page.clone();
            add(
                format!("Open the logs of {id}"),
                IconName::FileText,
                Some("cmd-l"),
                Rc::new(move |window, cx| to.update(cx, |p, cx| p.logs(window, cx))),
            );
            let to = page.clone();
            add(
                format!("Copy address of {id}"),
                IconName::Copy,
                Some("cmd-c"),
                Rc::new(move |window, cx| to.update(cx, |p, cx| p.copy_address(window, cx))),
            );
            for (tag, uri) in page.read(cx).tags(cx) {
                add(
                    format!("Copy address of tag {tag}"),
                    IconName::Copy,
                    None,
                    Rc::new(move |window, cx| super::parts::copy_address(uri.clone(), window, cx)),
                );
            }
            let to = page.clone();
            add(
                format!("Compare revisions of {id}"),
                IconName::ArrowUpDown,
                None,
                Rc::new(move |window, cx| to.update(cx, |p, cx| p.compare_from(window, cx))),
            );
        }
        Some(Detail::Job(page)) => {
            let to = page.clone();
            add(
                "Open the logs of this job".to_string(),
                IconName::FileText,
                Some("cmd-l"),
                Rc::new(move |window, cx| to.update(cx, |p, cx| p.logs(window, cx))),
            );
        }
        None => {}
    }
    out
}

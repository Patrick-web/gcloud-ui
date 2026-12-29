//! What Cmd+K offers of this tool: what can be done with the page on screen, the repositories,
//! and the images, packages and tags that were read.

use super::Pages;
use super::state::Place;
use crate::state::{Leads, PaletteEntry};
use cloud_core::console::decode;
use gpui_kit::assets::IconName;
use gpui_kit::{App, Context, Entity, SharedString, Window};
use std::rc::Rc;

struct Offers<'a> {
    pages: &'a Entity<Pages>,
    list: Vec<PaletteEntry>,
}

impl Offers<'_> {
    fn add(
        &mut self,
        label: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        icon: IconName,
        keys: Option<&'static str>,
        run: impl Fn(&mut Pages, &mut Window, &mut Context<Pages>) + 'static,
    ) {
        let pages = self.pages.downgrade();
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: detail.into(),
            icon,
            production: false,
            keys,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| {
                pages.update(cx, |p, cx| run(p, window, cx)).ok();
            })),
        });
    }
}

pub(super) fn entries(pages: &Entity<Pages>, cx: &App) -> Vec<PaletteEntry> {
    let mut all = Offers { pages, list: vec![] };
    let now = pages.read(cx);
    // What can be done with this page comes first.
    if now.lists(cx) {
        all.add(
            "Export the list",
            "To a CSV file",
            IconName::Download,
            Some("cmd-e"),
            |p, window, cx| p.export(window, cx),
        );
    }
    if let Some((page, _)) = now.versions.as_ref().filter(|_| now.place.package.is_some()) {
        for copy in page.read(cx).copies(cx) {
            let detail = format!("Of {}", copy.of);
            all.add(copy.label, detail, IconName::Copy, None, move |_, window, cx| {
                copy.run(window, cx)
            });
        }
    }
    let repositories = now.catalog.read(cx).repositories.get();
    for r in repositories.into_iter().flat_map(|r| &r.list) {
        let detail = format!("Repository · {} · {}", r.format.word(), r.location);
        let key = r.key();
        all.add(r.id.clone(), detail, IconName::Package, None, move |p, window, cx| {
            p.go(Place::repository(key.clone()), window, cx)
        });
    }
    for (key, seen) in &now.seen {
        let repository = key.rsplit('/').next().unwrap_or(key);
        for package in &seen.packages {
            let detail = format!("{} · {repository}", seen.kind);
            let place = Place::package(key.clone(), package.clone());
            all.add(
                decode(package),
                detail,
                IconName::Package,
                None,
                move |p, window, cx| p.go(place.clone(), window, cx),
            );
        }
    }
    // Tags before digests, over all packages.
    for kind in ["Tag", "Digest"] {
        for ((key, package), named) in &now.named {
            for one in named.iter().filter(|n| n.kind == kind) {
                let detail = format!("{kind} · {}", decode(package));
                let place = Place::package(key.clone(), package.clone());
                let version = one.version.clone();
                all.add(
                    one.name.clone(),
                    detail,
                    IconName::Package,
                    None,
                    move |p, window, cx| {
                        p.go(place.clone(), window, cx);
                        if let Some((page, _)) = &p.versions {
                            page.update(cx, |v, cx| v.reveal(&version, window, cx));
                        }
                    },
                );
            }
        }
    }
    all.list
}

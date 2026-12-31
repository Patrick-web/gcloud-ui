//! What Cmd+K offers of this tool: the export of the list on screen, and every secret by name.

use super::Pages;
use super::state::Place;
use crate::state::{Leads, PaletteEntry};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Context, Entity, SharedString, Window};
use std::rc::Rc;

fn entry(
    pages: &Entity<Pages>,
    (label, detail, icon): (SharedString, &'static str, IconName),
    keys: Option<&'static str>,
    run: impl Fn(&mut Pages, &mut Window, &mut Context<Pages>) + 'static,
) -> PaletteEntry {
    let pages = pages.downgrade();
    PaletteEntry {
        label,
        detail: detail.into(),
        icon,
        production: false,
        keys,
        page: None,
        leads: Leads::Run(Rc::new(move |window, cx| {
            pages.update(cx, |p, cx| run(p, window, cx)).ok();
        })),
    }
}

pub(super) fn entries(pages: &Entity<Pages>, cx: &App) -> Vec<PaletteEntry> {
    let mut all = vec![];
    let now = pages.read(cx);
    let what = match now.place.secret {
        Some(_) => ("Add a version".into(), "To this secret", IconName::Plus),
        None => ("Create a secret".into(), "In this project", IconName::Plus),
    };
    all.push(entry(pages, what, Some("cmd-n"), |p, window, cx| {
        p.new_of_here(window, cx)
    }));
    if now.has_data(cx) {
        let what = ("Export the list".into(), "To a CSV file", IconName::Download);
        all.push(entry(pages, what, Some("cmd-e"), |p, window, cx| p.export(window, cx)));
    }
    let secrets = now.catalog.read(cx).secrets.get();
    for secret in secrets.into_iter().flatten() {
        let name = secret.name.clone();
        let what = (name.clone().into(), "Secret", IconName::KeyRound);
        all.push(entry(pages, what, None, move |p, window, cx| {
            p.go(Place::secret(name.clone()), window, cx)
        }));
    }
    all
}

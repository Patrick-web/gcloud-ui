//! What Cmd+K offers of this tool: the export of the list on screen, and every secret by name.

use super::Pages;
use super::secret::{Part, SecretPage};
use super::state::Place;
use crate::state::{Leads, PaletteEntry};
use cloud_core::secrets::Verb;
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
    if let Some((page, _)) = &now.secret {
        of_secret(pages, page, &mut all, cx);
    }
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

/// What an entry does on the page.
type Run = Box<dyn Fn(&mut SecretPage, &mut Window, &mut Context<SecretPage>)>;

/// What can be done on the page of a secret: to the chosen version, and to get to the other part.
fn of_secret(pages: &Entity<Pages>, page: &Entity<SecretPage>, all: &mut Vec<PaletteEntry>, cx: &App) {
    let shown = page.read(cx);
    let (other, label, icon) = match shown.part() {
        Part::Versions => (Part::Access, "Access to this secret", IconName::Users),
        Part::Access => (Part::Versions, "Versions of this secret", IconName::KeyRound),
    };
    let mut add = |what, keys, run: Run| {
        let page = page.downgrade();
        all.push(entry(pages, what, keys, move |_, window, cx| {
            page.update(cx, |p, cx| run(p, window, cx)).ok();
        }));
    };
    let go = Box::new(move |p: &mut SecretPage, w: &mut Window, cx: &mut Context<SecretPage>| p.show(other, w, cx));
    add((label.into(), "This secret", icon), None, go);
    // What acts on a version is offered only while that version is on screen.
    let seen = !pages.read(cx).unseen;
    let Some((version, revealed)) = shown.chosen(cx).filter(|_| seen && shown.part() == Part::Versions) else {
        return;
    };
    let number = version.number;
    let name = shown.name().to_string();
    let detail = "The chosen version";
    if version.can_reveal() {
        let (label, icon) = match revealed {
            true => (
                format!("Hide the value of version {number} of {name}"),
                IconName::EyeOff,
            ),
            false => (format!("Reveal the value of version {number} of {name}"), IconName::Eye),
        };
        add((label.into(), detail, icon), Some("r"), Box::new(SecretPage::reveal));
        let label = format!("Copy the value of version {number} of {name}");
        add(
            (label.into(), detail, IconName::Copy),
            Some("cmd-c"),
            Box::new(SecretPage::copy),
        );
    }
    let verbs = [
        (Verb::Enable, "Enable", IconName::CircleCheck),
        (Verb::Disable, "Disable", IconName::CircleSlash),
        (Verb::Destroy, "Destroy", IconName::CircleX),
    ];
    for (verb, word, icon) in verbs.into_iter().filter(|(v, ..)| version.allows(*v)) {
        let label = format!("{word} version {number} of {name}");
        add(
            (label.into(), detail, icon),
            None,
            Box::new(move |p, w, cx| p.change(verb, w, cx)),
        );
    }
}

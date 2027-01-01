//! What the palette offers on the Logs screen: everything its buttons and menus do.

use super::page::Logs;
use super::share::Copy;
use super::state::{Floor, Memory};
use crate::state::{Leads, PaletteEntry};
use cloud_core::logging::query::Keep;
use cloud_core::logging::read::{Phase, Span, Time};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Context, Entity, SharedString, Window};
use std::rc::Rc;

/// A choice of the View menu: what it is called, whether it is on, and how it is turned over.
type View = (&'static str, bool, fn(&mut Memory));

struct Offers<'a> {
    page: &'a Entity<Logs>,
    list: Vec<PaletteEntry>,
}

impl Offers<'_> {
    fn add(
        &mut self,
        label: impl Into<SharedString>,
        icon: IconName,
        keys: Option<&'static str>,
        run: impl Fn(&mut Logs, &mut Window, &mut Context<Logs>) + 'static,
    ) {
        let page = self.page.clone();
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: "Logs".into(),
            icon,
            production: false,
            keys,
            page: None,
            leads: Leads::Run(Rc::new(move |window, cx| page.update(cx, |p, cx| run(p, window, cx)))),
        });
    }
}

pub(super) fn offers(view: &Entity<Logs>, cx: &App) -> Vec<PaletteEntry> {
    let page = view.read(cx);
    let memory = Memory::read(&page.project, cx);
    let search = page.desk.query(cx);
    let mut all = Offers {
        page: view,
        list: vec![],
    };

    all.add("Write a search", IconName::Search, Some("cmd-f"), |p, window, cx| {
        p.desk.field(cx).focus(window, cx);
    });
    let live = match page.live.is_some() {
        true => "Stop live lines",
        false => "Live lines",
    };
    all.add(live, IconName::Play, Some("l"), |p, _, cx| p.live(cx));
    let now = Floor::of(&search);
    for floor in Floor::ALL.into_iter().filter(|f| *f != now) {
        let label = match floor {
            Floor::All => "All severities",
            Floor::Info => "Info and worse",
            Floor::Warnings => "Warnings and worse",
            Floor::Errors => "Errors only",
        };
        let keys = (floor == Floor::Errors).then_some("e");
        all.add(label, IconName::ListFilter, keys, move |p, window, cx| {
            let search = floor.write(&p.desk.query(cx));
            p.write(search, window, cx);
        });
    }
    for source in &page.sources {
        let label = format!("Show only {}", source.label());
        let source = source.clone();
        all.add(label, IconName::ListFilter, None, move |p, window, cx| {
            p.keep_source(&source, Keep::Only, window, cx)
        });
    }
    for span in Span::ALL {
        let label = format!("Show the {}", span.words());
        all.add(label, IconName::Clock, None, move |p, _, cx| {
            p.look(Time::Span(span), cx)
        });
    }
    all.add("Choose another time", IconName::Clock, None, |p, window, cx| {
        p.choose_time(window, cx)
    });
    for (name, query) in memory.saved.clone() {
        all.add(
            format!("Saved search: {name}"),
            IconName::Star,
            None,
            move |p, window, cx| {
                p.write(Some(query.clone()), window, cx);
            },
        );
    }
    if let Some(name) = memory.saved_as(&search) {
        let label = format!("Remove the saved search {name}");
        all.add(label, IconName::Star, None, |p, window, cx| p.star(window, cx));
    } else if !search.is_empty() {
        all.add("Save this search", IconName::Star, None, |p, window, cx| {
            p.star(window, cx)
        });
    }
    all.add("Export lines…", IconName::Download, Some("cmd-e"), |p, window, cx| {
        p.export(window, cx);
    });
    for (label, copy) in [
        ("Copy link to this search", Copy::FixedLink),
        ("Copy gcloud command", Copy::Command),
        ("Copy search", Copy::Search),
    ] {
        all.add(label, IconName::Copy, None, move |p, window, cx| {
            p.share(copy, window, cx)
        });
    }
    let views: [View; 3] = [
        ("Wrap long lines", memory.wrap, |m| m.wrap = !m.wrap),
        ("Closer lines", memory.close, |m| m.close = !m.close),
        ("UTC times", memory.utc, |m| m.utc = !m.utc),
    ];
    let filters = !memory.hide_filters && !page.crowded.get();
    let label = match filters {
        true => "Turn off: Filters panel",
        false => "Turn on: Filters panel",
    };
    all.add(label, IconName::Eye, None, |p, window, cx| p.toggle_filters(window, cx));
    for (name, on, change) in views {
        let label = match on {
            true => format!("Turn off: {name}"),
            false => format!("Turn on: {name}"),
        };
        all.add(label, IconName::Eye, None, move |p, _, cx| p.setting(change, cx));
    }
    match page.reading.phase() {
        Phase::Asking => all.add("Stop reading", IconName::CircleX, None, |p, _, cx| {
            p.stop(cx);
        }),
        Phase::More => all.add("Read older lines", IconName::ArrowDown, None, |p, _, cx| p.on(cx)),
        _ => {}
    }
    all.list
}

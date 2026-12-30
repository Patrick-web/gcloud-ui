//! What Cmd+K offers of this tool: what can be done with the page on screen, the jobs, the queues,
//! and the tasks that were read.

use super::catalog::key;
use super::state::{Place, View};
use super::{Pages, act};
use crate::state::{Leads, PaletteEntry};
use cloud_core::scheduling::Verb;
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
    // What can be done with what is open comes first, then with the page.
    let open = match (&now.place.queue, &now.queue, now.place.view) {
        (Some(_), Some((page, _)), _) => page.read(cx).actions(),
        (None, _, View::Jobs) => now.jobs.read(cx).actions(cx),
        _ => vec![],
    };
    for action in open {
        let icon = match action.verb {
            Verb::Pause => IconName::Pause,
            _ => IconName::Play,
        };
        all.add(action.label(), action.name.clone(), icon, None, move |p, window, cx| {
            act::ask(action.clone(), p.catalog.clone(), window, cx)
        });
    }
    let (label, icon, view) = match now.place.view {
        View::Jobs if now.place.queue.is_none() => ("Task queues", IconName::ListVideo, View::Queues),
        _ => ("Scheduled jobs", IconName::Clock, View::Jobs),
    };
    all.add(label, "", icon, None, move |p, window, cx| {
        p.go(Place::view(view), window, cx)
    });
    all.add(
        "Export the list",
        "To a CSV file",
        IconName::Download,
        Some("cmd-e"),
        |p, window, cx| p.export(window, cx),
    );
    let catalog = now.catalog.read(cx);
    for q in catalog.queues.get().into_iter().flat_map(|q| &q.list) {
        let at = key(&q.location, &q.id);
        let detail = format!("Task queue · {}", q.location);
        all.add(q.id.clone(), detail, IconName::ListVideo, None, move |p, window, cx| {
            p.go(Place::queue(at.clone()), window, cx)
        });
    }
    for j in catalog.jobs.get().into_iter().flat_map(|j| &j.list) {
        let at = key(&j.location, &j.id);
        let detail = format!("Scheduled job · {}", j.location);
        all.add(j.id.clone(), detail, IconName::Clock, None, move |p, window, cx| {
            p.go(Place::view(View::Jobs), window, cx);
            p.jobs.update(cx, |jobs, cx| jobs.reveal(&at, window, cx));
        });
    }
    for (queue, tasks) in &now.seen {
        let name = queue.rsplit('/').next().unwrap_or(queue);
        for task in tasks {
            let detail = format!("Task · {name}");
            let (queue, task) = (queue.clone(), task.clone());
            all.add(task.clone(), detail, IconName::FileText, None, move |p, window, cx| {
                p.go(Place::queue(queue.clone()), window, cx);
                if let Some((page, _)) = &p.queue {
                    page.update(cx, |q, cx| q.reveal(&task, window, cx));
                }
            });
        }
    }
    all.list
}

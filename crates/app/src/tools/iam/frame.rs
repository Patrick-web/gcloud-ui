//! What every page of this tool has around its own list: the shared page, with the panel of this
//! tool beside the list, its pages and its own keys.

use super::actions::*;
use super::catalog::Catalog;
use super::panel::{Panel, PanelEvent};
use super::state::{Memory, OPEN, ROLE};
use crate::ui::controls::views;
use crate::ui::desk::{self, Side, Width};
use crate::ui::listing::Head;
use crate::ui::toolbar::Toolbar;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Subscription, Window};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// The name that the keys of this tool are bound to.
pub const KEYS: &str = "Iam";

/// The pages of the tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Place {
    #[default]
    Access,
    Accounts,
    Changes,
    /// One account, opened from another page.
    One,
}

impl Place {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Access, "Access"),
        (Self::Accounts, "Service accounts"),
        (Self::Changes, "Changes"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(p, _)| *p == self)
            .map_or("Account", |(_, name)| name)
    }
}

/// Shows another page, and searches it for this text when there is one.
pub type Go = Rc<dyn Fn(Place, Option<String>, &mut Window, &mut App)>;

pub fn places(shown: Place, go: &Go) -> impl IntoElement + use<> {
    let go = go.clone();
    views("iam-pages", Place::ALL, shown, move |place, window, cx| {
        go(*place, None, window, cx)
    })
}

pub type Desk = desk::Desk<Panel>;

impl Side for Panel {
    fn restart(&mut self, cx: &mut Context<Self>) {
        Panel::restart(self, cx)
    }

    fn back(&mut self, cx: &mut Context<Self>) -> bool {
        Panel::back(self, cx)
    }
}

/// The search, the list and the panel of a page.
pub fn new_desk<P: Page>(
    (project, catalog): (&str, &Entity<Catalog>),
    find: &'static str,
    name: &'static str,
    heads: Vec<Head>,
    window: &mut Window,
    cx: &mut Context<P>,
) -> (Desk, Vec<Subscription>) {
    let panel = cx.new(|cx| Panel::new(project.into(), catalog.clone(), cx));
    let (read, kept) = (project.to_string(), project.to_string());
    let width = Width {
        id: "iam-panes",
        read: Box::new(move |cx| Memory::read(&read, cx).panel),
        keep: Box::new(move |size, cx| Memory::edit(&kept, cx, |m| m.panel = Some(size))),
    };
    let (desk, mut subscriptions) = Desk::new(panel.clone(), find, name, heads, width, window, cx);
    subscriptions.push(cx.subscribe_in(
        &panel,
        window,
        |page: &mut P, _, event: &PanelEvent, window, cx| match event {
            PanelEvent::Step(by) => desk::step(page, *by, cx),
            PanelEvent::Follow(target) => page.follow(target, window, cx),
            PanelEvent::Visit(raw) => visit(page, raw.clone(), window, cx),
            PanelEvent::Close => desk::close(page, window, cx),
        },
    ));
    (desk, subscriptions)
}

/// What a page of this tool has more than a page of any tool.
pub trait Page: desk::Page<Side = Panel> {
    fn go(&self) -> &Go;
    /// The account of this row, as Google writes it, when that has a page of its own.
    fn whose(&self, _: &str, _: &App) -> Option<String> {
        None
    }
    /// The role that this row is about.
    fn role_of(&self, _: &str, _: &App) -> Option<String> {
        None
    }
    /// The account whose address stands in the search and that is in no row.
    fn typed(&self, _: &App) -> Option<String> {
        None
    }

    /// Does what was chosen from the menu of a row.
    fn act(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>);
    /// Goes where a line of the panel leads.
    fn follow(&mut self, _: &str, _: &mut Window, _: &mut Context<Self>) {}
    fn copy_selected(&self, cx: &mut Context<Self>);
}

/// What was chosen from the menu of a row. Two things mean the same on every page.
pub fn choose<P: Page>(page: &mut P, row: &str, act: &str, window: &mut Window, cx: &mut Context<P>) {
    if act == OPEN {
        if let Some(raw) = page.whose(row, cx) {
            visit(page, raw, window, cx);
        }
    } else if act == ROLE {
        if let Some(role) = page.role_of(row, cx) {
            page.open(row, cx);
            page.desk().panel.update(cx, |p, cx| p.show_role(role, cx));
        }
    } else {
        page.act(row, act, window, cx);
    }
}

/// Opens the page of this account.
pub fn visit<P: Page>(page: &mut P, raw: String, window: &mut Window, cx: &mut Context<P>) {
    let go = page.go().clone();
    window.defer(cx, move |window, cx| go(Place::One, Some(raw), window, cx));
}

fn visit_selected<P: Page>(page: &mut P, window: &mut Window, cx: &mut Context<P>) {
    let selected = || page.whose(&page.desk().selected(cx)?, cx);
    match page.typed(cx).or_else(selected) {
        Some(raw) => visit(page, raw, window, cx),
        None => cx.propagate(),
    }
}

/// The whole page, with the keys that work in it.
pub fn frame<P: Page>(
    page: &mut P,
    id: &'static str,
    name: &'static str,
    bar: Toolbar,
    window: &mut Window,
    cx: &mut Context<P>,
) -> impl IntoElement + use<P> {
    desk::frame(page, id, name, bar, window, cx)
        .on_action(cx.listener(|page, _: &CopyAddress, _, cx| page.copy_selected(cx)))
        .on_action(cx.listener(|page, _: &OpenPage, window, cx| visit_selected(page, window, cx)))
}

//! IAM: who has access to a project. It only reads.

mod about;
mod access;
mod accounts;
mod actions;
mod catalog;
mod changes;
mod credentials;
mod dossier;
mod entry;
mod found;
mod frame;
mod keys;
mod known;
mod offers;
mod older;
mod one;
mod panel;
mod permissions;
mod reach;
mod roster;
mod sheets;
mod state;
mod survey;
mod timeline;

use super::{PathPart, Tool, ToolInfo};
use crate::clock;
use crate::load::Load;
use crate::state::PaletteEntry;
use crate::ui::cards;
use access::Access;
use accounts::Accounts;
use catalog::Catalog;
use changes::Changes;
use cloud_core::console;
use cloud_core::iam::Member;
use cloud_core::iam::reach::Who;
use cloud_core::iam::service::ServiceAccount;
use frame::{Go, Place};
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, App, Context, Entity, FocusHandle, Focusable, Subscription, Task, Window};
use one::{One, Part};
use state::Memory;
use std::rc::Rc;
use std::time::Duration;
use survey::Survey;

const ID: &str = "iam";

pub const INFO: ToolInfo = ToolInfo {
    id: ID,
    name: "IAM",
    icon: IconName::ShieldCheck,
    open: |project, window, cx| {
        let project = project.to_string();
        Box::new(Iam(cx.new(|cx| Pages::new(project, window, cx))))
    },
    bind_keys: actions::bind_keys,
    shortcuts: actions::SHORTCUTS,
};

struct Iam(Entity<Pages>);

/// The pages of the tool, one at a time. What was read about access serves all of them.
struct Pages {
    project: String,
    shown: Place,
    go: Go,
    catalog: Entity<Catalog>,
    access: Entity<Access>,
    /// Made, and read, when it is first opened.
    accounts: Option<Entity<Accounts>>,
    /// The service accounts, read for the palette while that page was not opened.
    named: Load<Vec<ServiceAccount>>,
    changes: Option<Entity<Changes>>,
    /// The account whose page is open, and the page that it was opened from.
    one: Option<(Entity<One>, Place)>,
    /// What was read in the other projects serves the page of every account.
    survey: Option<Entity<Survey>>,
    /// Every page says how long ago it was read, and that goes on while nobody touches the app.
    _aging: Task<()>,
}

impl Pages {
    fn new(project: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let catalog = cx.new(|cx| Catalog::new(project.clone(), cx));
        let this = cx.weak_entity();
        let go: Go = Rc::new(move |place, find, window, cx| {
            this.update(cx, |this, cx| this.go(place, find, window, cx)).ok();
        });
        let access = cx.new(|cx| Access::new(project.clone(), catalog.clone(), go.clone(), window, cx));
        let kept = Memory::read(&project, cx);
        let mut pages = Self {
            project,
            shown: Place::default(),
            go,
            catalog,
            access,
            accounts: None,
            named: Load::default(),
            changes: None,
            one: None,
            survey: None,
            _aging: clock::keep_counting(cx),
        };
        pages.come_back(kept, window, cx);
        pages
    }

    /// To where somebody was when the app was closed or the project was left.
    fn come_back(&mut self, kept: Memory, window: &mut Window, cx: &mut Context<Self>) {
        let before = window.focused(cx);
        let who = kept.account.and_then(|raw| Who::new(&Member::read(&raw)));
        match who {
            Some(who) => {
                self.shown = kept.place;
                self.open_one(who, window, cx);
                if let (Some((one, _)), true) = (&self.one, kept.part != Part::default()) {
                    one.update(cx, |one, cx| one.turn(kept.part, window, cx));
                }
            }
            None if kept.place != Place::Access => self.go(kept.place, None, window, cx),
            None => {}
        }
        // The keyboard goes where the shell wants it, such as an open palette.
        match before {
            Some(focus) => focus.focus(window, cx),
            None => window.blur(cx),
        }
    }

    fn remember(&self, cx: &mut App) {
        let one = self.one.as_ref();
        let place = one.map_or(self.shown, |(_, from)| *from);
        let account = one.map(|(one, _)| one.read(cx).who.member.raw.clone());
        Memory::edit(&self.project, cx, |m| {
            if m.account != account {
                m.part = Part::default();
            }
            (m.place, m.account) = (place, account);
        });
    }

    /// The page, and on the page of one account who it is.
    fn place(&self, cx: &App) -> String {
        let who = self.one.as_ref().filter(|_| self.shown == Place::One);
        let who = who.map(|(one, _)| one.read(cx).who.member.raw.clone());
        serde_json::to_string(&(self.shown, who)).unwrap_or_default()
    }

    fn return_to(&mut self, place: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok((place, who)) = serde_json::from_str::<(Place, Option<String>)>(place) {
            self.go(place, who, window, cx);
        }
    }

    fn go(&mut self, place: Place, find: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if place == Place::One {
            let raw = find.unwrap_or_default();
            if let Some(who) = Who::new(&Member::read(&raw)) {
                self.open_one(who, window, cx);
            }
            return;
        }
        self.shown = place;
        self.one = None;
        let (project, catalog, go) = (self.project.clone(), self.catalog.clone(), self.go.clone());
        match place {
            Place::Access | Place::One => {}
            Place::Accounts => {
                let accounts = self
                    .accounts
                    .get_or_insert_with(|| cx.new(|cx| Accounts::new(project, catalog, go, window, cx)))
                    .clone();
                if let Some(find) = find {
                    accounts.update(cx, |a, cx| a.find(&find, window, cx));
                }
            }
            Place::Changes => {
                self.changes
                    .get_or_insert_with(|| cx.new(|cx| Changes::new(project, catalog, (go, None), window, cx)));
            }
        }
        self.remember(cx);
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn open_one(&mut self, who: Who, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.one.as_ref().map_or(self.shown, |(_, from)| *from);
        let project = self.project.clone();
        let survey = self
            .survey
            .get_or_insert_with(|| cx.new(|cx| Survey::new(project.clone(), cx)))
            .clone();
        survey.update(cx, |s, cx| s.lend(&self.catalog, cx));
        // Stopped for an account that was left, not for this one.
        if survey.read(cx).halted() {
            survey.update(cx, |s, cx| s.go_on(cx));
        }
        let go = self.go.clone();
        let back = Rc::new(move |window: &mut Window, cx: &mut App| go(from, None, window, cx));
        let ways: (Go, crate::ui::Handler) = (self.go.clone(), back);
        let read = (self.catalog.clone(), survey);
        let one = cx.new(|cx| One::new((project, who), read, ways, window, cx));
        self.one = Some((one, from));
        self.shown = Place::One;
        self.remember(cx);
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn page(&self) -> AnyView {
        if let Some((one, _)) = &self.one {
            return one.clone().into();
        }
        match (self.shown, &self.accounts, &self.changes) {
            (Place::Accounts, Some(accounts), _) => accounts.clone().into(),
            (Place::Changes, _, Some(changes)) => changes.clone().into(),
            _ => self.access.clone().into(),
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.load(cx));
        // Read again when the palette opens the next time.
        self.named = Load::default();
        if let Some(accounts) = &self.accounts {
            accounts.update(cx, |a, cx| a.refresh(cx));
        }
        if let Some(changes) = &self.changes {
            changes.update(cx, |c, cx| c.refresh(cx));
        }
        match &self.one {
            Some((one, _)) => one.update(cx, |o, cx| o.refresh(cx)),
            // The next page of an account reads anew.
            None => self.survey = None,
        }
    }

    fn busy(&self, cx: &App) -> bool {
        let accounts = self.accounts.as_ref();
        self.catalog.read(cx).busy()
            || self.one.as_ref().is_some_and(|(o, _)| o.read(cx).busy(cx))
            || accounts.is_some_and(|a| a.read(cx).roster.read(cx).busy())
            || self
                .changes
                .as_ref()
                .is_some_and(|c| c.read(cx).timeline.read(cx).busy())
    }

    fn cancel(&self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |c, cx| c.cancel(cx));
        if let Some(accounts) = &self.accounts {
            let roster = accounts.read(cx).roster.clone();
            roster.update(cx, |r, cx| r.cancel(cx));
        }
        if let Some(changes) = &self.changes {
            let timeline = changes.read(cx).timeline.clone();
            timeline.update(cx, |t, cx| t.cancel(cx));
        }
        if let Some((one, _)) = &self.one {
            one.update(cx, |o, cx| o.cancel(cx));
        }
    }

    /// On any of the pages: one that needs a login must not hide the way to the others.
    fn has_data(&self, cx: &App) -> bool {
        let (accounts, changes) = (self.accounts.as_ref(), self.changes.as_ref());
        self.catalog.read(cx).own.get().is_some()
            || accounts.is_some_and(|a| a.read(cx).roster.read(cx).accounts.get().is_some())
            || changes.is_some_and(|c| c.read(cx).timeline.read(cx).begun())
            || self.one.as_ref().is_some_and(|(one, _)| one.read(cx).has_data(cx))
    }

    fn console_url(&self, cx: &App) -> String {
        if let Some((one, _)) = &self.one {
            return one.read(cx).console_url(cx);
        }
        match self.shown {
            Place::Access | Place::One => console::access(&self.project),
            Place::Accounts => console::service_accounts(&self.project),
            Place::Changes => {
                let filter = self.changes.as_ref().map(|c| c.read(cx).timeline.read(cx).filter());
                console::log(&self.project, &filter.unwrap_or_default())
            }
        }
    }
}

impl Focusable for Pages {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if let Some((one, _)) = &self.one {
            return one.focus_handle(cx);
        }
        match (self.shown, &self.accounts, &self.changes) {
            (Place::Accounts, Some(accounts), _) => accounts.focus_handle(cx),
            (Place::Changes, _, Some(changes)) => changes.focus_handle(cx),
            _ => self.access.focus_handle(cx),
        }
    }
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // An account has a note of its own.
        let note = match self.one {
            Some(_) => None,
            None => cards::strip("iam-pages", self.shown.name(), cx),
        };
        gpui_kit::component::v_flex()
            .size_full()
            .children(note)
            .child(gpui_kit::div().flex_1().min_h_0().child(self.page()))
    }
}

impl Tool for Iam {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    /// The page that the account was opened from, then the account.
    fn path(&self, cx: &App) -> Vec<PathPart> {
        let pages = self.0.read(cx);
        let Some((one, from)) = &pages.one else { return vec![] };
        let (go, from) = (pages.go.clone(), *from);
        let who = &one.read(cx).who;
        let (address, sign) = (who.address().to_string(), state::icon(who.member.kind));
        // The whole address stands in the head, right below.
        let short = address.split_once('@').map_or(address.as_str(), |(name, _)| name);
        let back = PathPart {
            id: "path-iam-pages",
            name: from.name().into(),
            spoken: from.name().into(),
            icon: IconName::List,
            mark: None,
            open: Rc::new(move |window, cx| go(from, None, window, cx)),
            switch: None,
        };
        let one = one.downgrade();
        let account = PathPart {
            id: "path-account",
            spoken: format!("Account {address}").into(),
            name: short.to_string().into(),
            icon: sign,
            mark: None,
            open: Rc::new(move |window, cx| {
                one.read_with(cx, |o, cx| o.focus_handle(cx))
                    .map(|focus| focus.focus(window, cx))
                    .ok();
            }),
            switch: None,
        };
        vec![back, account]
    }

    fn home(&self, window: &mut Window, cx: &mut App) {
        let from = self.0.read(cx).one.as_ref().map(|(_, from)| *from);
        if let Some(from) = from {
            self.0.update(cx, |v, cx| v.go(from, None, window, cx));
        }
        self.focus(window, cx);
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        self.0.focus_handle(cx).focus(window, cx);
    }

    fn refresh(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.refresh(cx));
    }

    fn busy(&self, cx: &App) -> bool {
        self.0.read(cx).busy(cx)
    }

    fn has_data(&self, cx: &App) -> bool {
        self.0.read(cx).has_data(cx)
    }

    fn cancel(&self, _: &mut Window, cx: &mut App) {
        self.0.update(cx, |v, cx| v.cancel(cx));
    }

    fn unsaved(&self, _: &App) -> Vec<String> {
        vec![]
    }

    fn unsaved_for(&self, _: &App) -> Option<Duration> {
        None
    }

    fn abandon(&self, cx: &mut App) {
        self.0.update(cx, |v, cx| v.cancel(cx));
    }

    fn palette(&self, cx: &App) -> Vec<PaletteEntry> {
        self.0.read(cx).offers(&self.0, cx)
    }

    fn read_address(&self, text: &str, cx: &App) -> Option<PaletteEntry> {
        self.0.read(cx).read_address(&self.0, text, cx)
    }

    fn feed_palette(&self, changed: Box<dyn Fn(&mut App)>, cx: &mut App) -> Subscription {
        self.0.update(cx, |p, cx| p.feed(cx));
        let changed = Rc::new(changed);
        let also = changed.clone();
        let again = changed.clone();
        let pages = self.0.read(cx);
        let roster = pages.accounts.as_ref().map(|a| a.read(cx).roster.clone());
        let catalog = cx.observe(&pages.catalog.clone(), move |_, cx| also(cx));
        let read = Subscription::join(cx.observe(&self.0, move |_, cx| changed(cx)), catalog);
        match roster {
            Some(roster) => Subscription::join(read, cx.observe(&roster, move |_, cx| again(cx))),
            None => read,
        }
    }

    fn palette_gap(&self, cx: &App) -> Option<String> {
        self.0.read(cx).gap(cx)
    }

    fn console_url(&self, cx: &App) -> String {
        self.0.read(cx).console_url(cx)
    }

    fn place(&self, cx: &App) -> Option<String> {
        Some(self.0.read(cx).place(cx))
    }

    fn return_to(&self, place: &str, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |p, cx| p.return_to(place, window, cx));
    }
}

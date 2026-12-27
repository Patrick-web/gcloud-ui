//! What Cmd+K offers of this tool: its pages, and every account and role that was found.

use super::Pages;
use super::about::About;
use super::frame::Place;
use super::roster::{Held, held};
use super::state::{icon, need};
use crate::load::{self, Load};
use crate::state::{AppState, Leads, PaletteEntry, PalettePage};
use cloud_core::iam::Member;
use cloud_core::iam::access::{Grant, title};
use cloud_core::iam::reach::Who;
use cloud_core::iam::service::ServiceAccount;
use cloud_core::{ErrorKind, Remote};
use gpui_kit::assets::IconName;
use gpui_kit::{App, Context, Entity, Window};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const ACCOUNTS: PalettePage = PalettePage {
    name: "Accounts",
    find: "Find an account",
    no_match: "No account matches",
    none: "No accounts",
};

const ROLES: PalettePage = PalettePage {
    name: "Roles",
    find: "Find a role",
    no_match: "No role matches",
    none: "No roles",
};

struct Offers<'a> {
    pages: &'a Entity<Pages>,
    list: Vec<PaletteEntry>,
}

impl Offers<'_> {
    fn add(
        &mut self,
        (label, detail): (String, String),
        icon: IconName,
        page: Option<&'static PalettePage>,
        run: impl Fn(&mut Pages, &mut Window, &mut Context<Pages>) + 'static,
    ) {
        let pages = self.pages.clone();
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: detail.into(),
            icon,
            production: false,
            keys: None,
            page,
            leads: Leads::Run(Rc::new(move |window, cx| pages.update(cx, |p, cx| run(p, window, cx)))),
        });
    }

    fn page(&mut self, label: &'static str, icon: IconName, to: &'static PalettePage) {
        self.list.push(PaletteEntry {
            label: label.into(),
            detail: "".into(),
            icon,
            production: false,
            keys: None,
            page: None,
            leads: Leads::Page(to),
        });
    }

    fn account(&mut self, member: &Member, detail: String) {
        let raw = member.raw.clone();
        // What stands for many has no page. Beside the list it says what it can do.
        let alone = Who::new(member).is_some();
        // The name that the list has as well.
        let words = (member.name.clone(), detail);
        self.add(
            words,
            icon(member.kind),
            Some(&ACCOUNTS),
            move |p, window, cx| match alone {
                true => p.go(Place::One, Some(raw.clone()), window, cx),
                false => p.show(About::Account(raw.clone()), window, cx),
            },
        );
    }
}

impl Pages {
    /// The service accounts by themselves, for as long as their page was not opened.
    fn service_accounts<'a>(&'a self, cx: &'a App) -> &'a Load<Vec<ServiceAccount>> {
        match &self.accounts {
            Some(accounts) => &accounts.read(cx).roster.read(cx).accounts,
            None => &self.named,
        }
    }

    /// Reads what the palette offers and that no page has read.
    pub fn feed(&mut self, cx: &mut Context<Self>) {
        let read = self.named.get().is_some() && self.named.value.error().is_none();
        if self.accounts.is_some() || read || self.named.value.is_busy() {
            return;
        }
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let work = async move { api.accounts(&project).await };
        load::start(self, cx, load::place(|p: &mut Self| &mut p.named), work);
    }

    pub fn offers(&self, pages: &Entity<Self>, cx: &App) -> Vec<PaletteEntry> {
        let mut out = Offers { pages, list: vec![] };
        out.page("Find an account…", IconName::Users, &ACCOUNTS);
        out.page("Find a role…", IconName::ShieldCheck, &ROLES);
        for (place, label, icon) in [
            (Place::Access, "Who has access", IconName::Users),
            (Place::Accounts, "Service accounts", IconName::Bot),
            (Place::Changes, "Changes to access", IconName::ListClock),
        ] {
            if self.shown != place {
                out.add((label.into(), String::new()), icon, None, move |p, window, cx| {
                    p.go(place, None, window, cx)
                });
            }
        }
        let catalog = self.catalog.read(cx);
        let eye = catalog.eye();
        let members: BTreeMap<&str, &Grant> = catalog.grants.iter().map(|g| (g.member.raw.as_str(), g)).collect();
        // Only when every level was read is it known that somebody has nothing.
        let none = match lacks("", &catalog.own).or_else(|| catalog.open()) {
            None => "no role of its own",
            Some(_) => "",
        };
        let mine = self.service_accounts(cx).get().into_iter().flatten();
        let shown: BTreeMap<&str, &str> = mine.map(|a| (a.email.as_str(), a.display_name.as_str())).collect();
        for grant in members.values() {
            let name = shown.get(grant.member.address()).filter(|name| !name.is_empty());
            let detail = name.map(|name| format!("{}, {name}", grant.member.word()));
            out.account(&grant.member, detail.unwrap_or_else(|| eye.kind_of(grant)));
        }
        for (email, name) in shown {
            let member = Member::read(&format!("serviceAccount:{email}"));
            if !members.contains_key(member.raw.as_str()) {
                let parts = [member.word(), none, name].into_iter().filter(|p| !p.is_empty());
                out.account(&member, parts.collect::<Vec<_>>().join(", "));
            }
        }
        let roles: BTreeSet<&str> = catalog.grants.iter().map(|g| g.role.as_str()).collect();
        for name in roles {
            let words = (title(name, eye.roles), format!("Role, {name}"));
            let name = name.to_string();
            out.add(words, IconName::ShieldCheck, Some(&ROLES), move |p, window, cx| {
                p.show(About::Role(name.clone()), window, cx)
            });
        }
        out.list
    }

    /// Shows this beside the list of who has access.
    fn show(&mut self, about: About, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Place::Access, None, window, cx);
        self.access.update(cx, |a, cx| a.show(about, window, cx));
    }

    /// The whole address of an account, also of one that has no role here.
    pub fn read_address(&self, pages: &Entity<Self>, text: &str, cx: &App) -> Option<PaletteEntry> {
        let who = Who::typed(text)?;
        let typed = text.trim().to_lowercase();
        let mut out = Offers { pages, list: vec![] };
        let known = self.offers(pages, cx);
        // Still being typed, or here already: then the lines of the accounts say more.
        if known.iter().any(|e| e.label.to_lowercase().contains(&typed)) {
            return None;
        }
        let label = format!("Open the page of {}", who.address());
        let raw = who.member.raw.clone();
        let words = (label, "Reads its roles in every project".into());
        out.add(words, icon(who.member.kind), None, move |p, window, cx| {
            p.go(Place::One, Some(raw.clone()), window, cx)
        });
        out.list.pop()
    }

    /// Why accounts or roles can be missing from the offers.
    pub fn gap(&self, cx: &App) -> Option<String> {
        let catalog = self.catalog.read(cx);
        let accounts = self.service_accounts(cx);
        // What stops everything is said once, and not for each thing that it stops.
        let errors = [catalog.own.value.error(), accounts.value.error()];
        if let Some(e) = errors
            .into_iter()
            .flatten()
            .find(|e| e.is_login() || e.kind == ErrorKind::Offline)
        {
            return Some(format!("Accounts and roles can be missing here. {}", need(e)));
        }
        // That its roles come from an earlier time is in what the list of roles says of itself.
        let own = catalog.own.get().is_none();
        let own = own.then(|| lacks("Who has access to this project", &catalog.own));
        let said = [
            own.flatten(),
            catalog.open(),
            lacks("The service accounts of this project", accounts),
        ];
        let said: Vec<String> = said.into_iter().flatten().collect();
        (!said.is_empty()).then(|| said.join(" "))
    }
}

fn lacks<T>(what: &str, load: &Load<T>) -> Option<String> {
    if let Remote::Failed(e, Some(_)) = &load.value {
        return Some(format!(
            "{what} could not be read again, so something new can be missing here. {}",
            need(e)
        ));
    }
    match held(load) {
        Held::Here(_) => None,
        Held::Reading => Some(format!("{what}: still being read, so something can be missing here.")),
        Held::Gone(why) => Some(format!("{what}: not read, so something is missing here. {why}")),
    }
}

//! The page with the service accounts of the project and the keys that people made for them.

use super::catalog::Catalog;
use super::dossier::{alarms, dossier};
use super::frame::{Desk, Go, Page, Place, frame, new_desk, places};
use super::older;
use super::roster::Roster;
use super::state::{Clock, Memory, Narrow};
use crate::ui::access::mark;
use crate::ui::controls::{Filter, Tone, filters, icon_button, search_field};
use crate::ui::desk::{self, Page as _, helps, keep_to_list, no_match, one_bar, search, strip, tally};
use crate::ui::export::{self, Sheet};
use crate::ui::listing::heads_led;
use crate::ui::note::Note;
use crate::ui::tokens::{space, width};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::format::plural;
use cloud_core::iam::Level;
use cloud_core::iam::access::Reading;
use cloud_core::iam::service::KeyLook;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Disableable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, FocusHandle, Focusable, Subscription, Window, div};
use time::OffsetDateTime;

const FIND: &str = "Find an account or the number of a key";

/// Said below the list, always.
pub const LEFT_OUT: &str = "Not in this list: the keys that Google keeps for itself. “No recorded use” is no proof that nobody used it: Google does not record everything, and the newest use can be missing.";

pub struct Accounts {
    project: String,
    catalog: Entity<Catalog>,
    pub roster: Entity<Roster>,
    go: Go,
    desk: Desk,
    look: Option<KeyLook>,
    /// The address of the account that the panel shows, while it is open.
    about: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl Accounts {
    pub fn new(project: String, catalog: Entity<Catalog>, go: Go, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut columns = heads_led(&["Account", "State", "Keys", "Oldest key", "Last used"]);
        columns[2].number = true;
        let (desk, mut subscriptions) = new_desk((&project, &catalog), FIND, "Service accounts", columns, window, cx);
        let kept = Memory::read(&project, cx).accounts;
        desk.write(&kept.find, window, cx);
        let roster = cx.new(|cx| Roster::new(project.clone(), cx));
        subscriptions.push(cx.observe(&roster, |this: &mut Self, roster, cx| {
            // The page with everybody who has access names these keys as well.
            let alarms = alarms(roster.read(cx));
            this.catalog.update(cx, |c, cx| c.warn(alarms, cx));
            // The roles on the account need their names as well.
            if let Some(policy) = roster.read(cx).policy.get() {
                let reading = Reading {
                    level: Level::project(&this.project),
                    policy: Ok(policy.clone()),
                };
                this.catalog.update(cx, |c, cx| c.want(&[reading], cx));
            }
            this.arrange(cx);
        }));
        subscriptions.push(cx.observe(&catalog, |this: &mut Self, _, cx| {
            this.fill(cx);
            cx.notify();
        }));
        Self {
            project,
            catalog,
            roster,
            go,
            desk,
            look: kept.look,
            about: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.roster.update(cx, |r, cx| r.load(cx));
    }

    /// Shows what this text finds, without the filter.
    pub fn find(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.look = None;
        search(self, text, window, cx);
    }

    fn look_at(&mut self, look: Option<KeyLook>, cx: &mut Context<Self>) {
        self.look = look;
        self.arrange(cx);
    }

    /// Writes into the panel what is known now.
    fn fill(&mut self, cx: &mut Context<Self>) {
        let Some(email) = &self.about else { return };
        let told = dossier(&self.project, email, self.roster.read(cx), self.catalog.read(cx));
        self.desk.panel.update(cx, |p, cx| match told {
            Some(told) => p.show(told, cx),
            None => p.nothing(
                "Not in the list any more",
                "The service account was not in what was read last.".into(),
                cx,
            ),
        });
    }

    fn render_body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let retry = ui::handler(cx, |this: &mut Self, _, cx| this.refresh(cx));
        let roster = self.roster.read(cx);
        match &roster.accounts.value {
            Remote::Idle => return states::cancelled(retry, cx).into_any_element(),
            Remote::Loading => {
                let stop = ui::handler(cx, |this: &mut Self, _, cx| {
                    this.cancel(cx);
                });
                return states::loading("Loading the service accounts", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("accounts-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let unsure = self.look.and_then(|look| roster.unsure(look, Clock::here()));
        match self.desk.listing.read(cx).len(cx) {
            0 => {
                let (title, hint) = match (self.desk.query(cx).is_empty(), self.look) {
                    (true, None) => (
                        "This project has no service accounts",
                        "Programs work as a service account. The ones that Google makes for its own services are on the Access page.",
                    ),
                    (true, Some(_)) => ("No key matches", "Press the filter again to see every service account."),
                    (false, None) => (
                        "No service account matches",
                        "Any part of an address, a name or the number of a key finds it.",
                    ),
                    (false, Some(_)) => ("No service account matches", "Only what the filter finds was searched."),
                };
                let keys_gap = roster.keys_gap();
                let still = roster.reading().then(|| "The keys are still being read.".to_string());
                let narrowed = self.look.is_some() || !self.desk.query(cx).is_empty();
                let title = no_match(
                    title,
                    narrowed && (still.is_some() || keys_gap.is_some() || unsure.is_some()),
                );
                let text = [Some(hint.to_string()), still, keys_gap, unsure];
                let text: Vec<String> = text.into_iter().flatten().collect();
                states::empty(IconName::ShieldQuestionMark, title, &text.join(" "), cx).into_any_element()
            }
            _ => self.desk.listing.clone().into_any_element(),
        }
    }

    /// What is missing or from an earlier time, in one bar with one button.
    fn render_gaps(&self, cx: &Context<Self>) -> Option<Note> {
        let roster = self.roster.read(cx);
        let all = ui::handler(cx, |this: &mut Self, _, cx| this.refresh(cx));
        let keys = ui::handler(cx, |this: &mut Self, _, cx| {
            this.roster.update(cx, |r, cx| r.load_keys_again(cx));
        });
        let uses = ui::handler(cx, |this: &mut Self, _, cx| {
            this.roster.update(cx, |r, cx| r.load_uses(cx));
        });
        let gap = roster.keys_gap();
        let (keys_use, accounts_use) = roster.use_gaps();
        let alone = gap.is_none() && keys_use.is_none() && accounts_use.is_none();
        let old = older::news(&roster.earlier(), alone, cx);
        let (id, button, again) = match roster.only_keys_older() {
            true => ("keys-older", "keys-again", &keys),
            false => ("accounts-stale", "accounts-stale-action", &all),
        };
        let gaps = [
            (id, old, button, again),
            ("keys-missing", gap, "keys-again", &keys),
            ("use-missing", keys_use, "use-again", &uses),
            ("account-use-missing", accounts_use, "account-use-again", &uses),
        ];
        let errors = [
            roster.accounts.value.error(),
            roster.keys.value.error(),
            roster.key_uses.value.error(),
            roster.account_uses.value.error(),
        ];
        // A service that is switched off is switched on in the console.
        let report = roster.report();
        let details = (!report.places.is_empty()).then(|| report.details_button("accounts-details"));
        let more = helps("accounts-help", errors, &all).into_iter().chain(details);
        one_bar(gaps, ("accounts-gaps", "accounts-gaps-again", &all), more)
    }

    fn render_looks(&self, cx: &Context<Self>) -> AnyElement {
        let roster = self.roster.read(cx);
        let all = roster.counted(Clock::here()).into_iter().map(|(look, count)| Filter {
            value: look,
            id: look.id(),
            name: look.label(),
            found: count.found,
            least: roster.least(count),
        });
        let this = cx.weak_entity();
        let choose = move |look, _: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.look_at(look, cx)).ok();
        };
        filters("looks", "Worth a look", all, self.look, choose, cx)
    }

    fn render_count(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let roster = self.roster.read(cx);
        roster.accounts.get()?;
        let narrowed = self.look.is_some() || !self.desk.query(cx).is_empty();
        let words = roster.total(self.desk.listing.read(cx).len(cx), narrowed);
        let lock = (!roster.report().places.is_empty()).then(|| mark("accounts-unknown", "Some keys unknown", cx));
        Some(
            h_flex()
                .gap(space::SM)
                .children(lock)
                .child(tally("accounts-count", words, cx)),
        )
    }
}

impl desk::Page for Accounts {
    type Side = super::panel::Panel;
    const KEYS: &'static str = super::frame::KEYS;

    fn desk(&self) -> &Desk {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk {
        &mut self.desk
    }

    fn arrange(&mut self, cx: &mut Context<Self>) {
        let query = self.desk.query(cx);
        let rows = self.roster.read(cx).rows(&query, self.look, Clock::here());
        self.desk.listing.update(cx, |l, cx| l.set_rows(rows, cx));
        let narrow = Narrow {
            find: query,
            look: self.look,
        };
        Memory::edit(&self.project, cx, |m| m.accounts = narrow);
        keep_to_list(self, cx);
        self.fill(cx);
        cx.notify();
    }

    fn render_head(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let roster = self.roster.read(cx);
        if roster.accounts.get().is_none() {
            return vec![];
        }
        let reading = roster.reading().then(|| {
            strip(
                "accounts-reading",
                Tone::Busy,
                "Reading the keys and when they were last used.",
            )
        });
        let unsure = self.look.and_then(|look| roster.unsure(look, Clock::here()));
        let unsure = unsure.map(|text| strip("look-unsure", Tone::Warning, text));
        let mut all: Vec<AnyElement> = vec![];
        let above = self.render_gaps(cx).into_iter().chain(reading);
        all.extend(above.map(IntoElement::into_any_element));
        all.push(self.render_looks(cx));
        all.extend(unsure.map(IntoElement::into_any_element));
        all
    }

    fn render_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.render_body(window, cx)
    }

    fn open(&mut self, row: &str, cx: &mut Context<Self>) {
        self.about = Some(row.into());
        self.roster.update(cx, |r, cx| r.look_into(row, cx));
        self.fill(cx);
        cx.notify();
    }

    fn is_open(&self) -> bool {
        self.about.is_some()
    }

    fn shut(&mut self) {
        self.about = None;
    }

    fn hides_open(&self, cx: &App) -> bool {
        let Some(email) = &self.about else { return false };
        let known = self.roster.read(cx).find(email).is_some();
        known && !self.desk.listing.read(cx).ids(cx).any(|id| id == email)
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let (roster, clock) = (self.roster.read(cx), Clock::here());
        let shown: Vec<&str> = self.desk.listing.read(cx).ids(cx).collect();
        let unsure = self.look.and_then(|look| roster.unsure(look, clock));
        let lacks = export::lacks(roster.open().into_iter().chain([unsure]));
        Sheet {
            name: format!("Service accounts of {}", self.project),
            count: plural(shown.len() as i128, "service account", "service accounts"),
            text: roster.table(&shown, clock.now, lacks.as_deref()),
            whole: lacks.is_none(),
        }
    }

    fn left_out(&self) -> (&'static str, &'static str) {
        ("accounts-left-out", LEFT_OUT)
    }

    fn read_at(&self, cx: &App) -> Option<OffsetDateTime> {
        self.roster.read(cx).read_at()
    }

    fn widen(&mut self, cx: &mut Context<Self>) -> bool {
        let narrowed = self.look.is_some();
        if narrowed {
            self.look_at(None, cx);
        }
        narrowed
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let own = self.roster.update(cx, |r, cx| r.cancel(cx));
        self.catalog.update(cx, |c, cx| c.cancel(cx)) || own
    }

    fn choose(&mut self, row: &str, act: &str, window: &mut Window, cx: &mut Context<Self>) {
        super::frame::choose(self, row, act, window, cx)
    }
}

impl Page for Accounts {
    fn go(&self) -> &Go {
        &self.go
    }

    fn whose(&self, row: &str, _: &App) -> Option<String> {
        Some(format!("serviceAccount:{row}"))
    }

    fn act(&mut self, row: &str, _: &str, _: &mut Window, cx: &mut Context<Self>) {
        ui::copy("Account", row, cx);
    }

    fn copy_selected(&self, cx: &mut Context<Self>) {
        if let Some(row) = self.desk.selected(cx) {
            ui::copy("Account", row, cx);
        }
    }
}

impl Focusable for Accounts {
    /// One types a name first.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.desk.search.focus_handle(cx)
    }
}

impl Render for Accounts {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let copy = "Copy the address of the account";
        let selected = self.desk.selected(cx).is_some();
        let search = search_field(&self.desk.search, FIND, cx).id("search-accounts");
        let bar = Toolbar::new("accounts-bar")
            .left(places(Place::Accounts, &self.go))
            .left(div().w(width::TEXT).max_w_full().child(search))
            .right(h_flex().children(self.render_count(cx)))
            .right(
                icon_button("copy", IconName::Copy, copy)
                    .disabled(!selected)
                    .tooltip_with_action(copy, &super::actions::CopyAddress, Some("Iam"))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_selected(cx))),
            )
            .right(export::button(self, cx));
        frame(self, "accounts", "Service accounts", bar, window, cx)
    }
}

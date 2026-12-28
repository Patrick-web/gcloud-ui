//! The page with the service accounts of the project and the keys that people made for them.

use super::catalog::Catalog;
use super::dossier::dossier;
use super::export::{self, Sheet};
use super::frame::{Desk, Go, Page, Place, frame, keep_to_list, missing, no_match, places, search, strip, tally};
use super::roster::Roster;
use super::state::{Clock, Memory, Narrow};
use crate::ui::controls::{Filter, Tone, filters, icon_button, search_field};
use crate::ui::listing::heads_led;
use crate::ui::tokens::width;
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::format::plural;
use cloud_core::iam::Level;
use cloud_core::iam::access::Reading;
use cloud_core::iam::service::KeyLook;
use cloud_core::{CloudError, Remote};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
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
        let (desk, mut subscriptions) = Desk::new((&project, &catalog), FIND, "Service accounts", columns, window, cx);
        let kept = Memory::read(&project, cx).accounts;
        desk.write(&kept.find, window, cx);
        let roster = cx.new(|cx| Roster::new(project.clone(), cx));
        subscriptions.push(cx.observe(&roster, |this: &mut Self, roster, cx| {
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
                return states::loading("Loading the service accounts", 12, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("accounts-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let stale = |id, error: Option<&CloudError>, at: OffsetDateTime, again: &ui::Handler| {
            error.and_then(|e| states::stale_bar(id, e, at, again.clone(), cx))
        };
        let keys_again = ui::handler(cx, |this: &mut Self, _, cx| {
            this.roster.update(cx, |r, cx| r.load_keys_again(cx));
        });
        let uses_again = ui::handler(cx, |this: &mut Self, _, cx| {
            this.roster.update(cx, |r, cx| r.load_uses(cx));
        });
        let old = [
            stale(
                "accounts-stale",
                roster.accounts.value.error(),
                roster.accounts.at,
                &retry,
            ),
            stale(
                "keys-stale",
                roster.keys.value.error().filter(|_| roster.keys.get().is_some()),
                roster.keys.at,
                &keys_again,
            ),
            stale(
                "use-stale",
                roster
                    .key_uses
                    .value
                    .error()
                    .filter(|_| roster.key_uses.get().is_some()),
                roster.key_uses.at,
                &uses_again,
            ),
            stale(
                "account-use-stale",
                roster
                    .account_uses
                    .value
                    .error()
                    .filter(|_| roster.account_uses.get().is_some()),
                roster.account_uses.at,
                &uses_again,
            ),
        ];
        let keys_gap = roster.keys_gap();
        let unread = keys_gap
            .clone()
            .map(|text| missing("keys-missing", text, ("keys-again", &keys_again), None));
        let again = if keys_gap.is_some() {
            "keys-older-again"
        } else {
            "keys-again"
        };
        let older = roster.older_gap().filter(|_| roster.keys.value.error().is_none());
        let older = older.map(|text| missing("keys-older", text, (again, &keys_again), None));
        let (keys_use, accounts_use) = roster.use_gaps();
        // A service that is switched off is switched on in the console.
        let enable = |id, error: Option<&CloudError>| {
            let off = error.filter(|e| matches!(e.kind, cloud_core::ErrorKind::ApiDisabled { .. }))?;
            states::remedy_button(id, off, &uses_again)
        };
        let keys_use = keys_use.map(|text| {
            let more = enable("use-enable", roster.key_uses.value.error());
            missing("use-missing", text, ("use-again", &uses_again), more)
        });
        let accounts_use = accounts_use.map(|text| {
            let more = enable("account-use-enable", roster.account_uses.value.error());
            missing("account-use-missing", text, ("account-use-again", &uses_again), more)
        });
        let reading = roster.reading().then(|| {
            strip(
                "accounts-reading",
                Tone::Busy,
                "Reading the keys and when they were last used.",
            )
        });
        let clock = Clock::here();
        let unsure = self.look.and_then(|look| roster.unsure(look, clock));
        let open = unsure.clone().map(|text| strip("look-unsure", Tone::Warning, text));
        let body = match self.desk.listing.read(cx).len(cx) {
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
                let still = roster.reading().then(|| "The keys are still being read.".to_string());
                let narrowed = self.look.is_some() || !self.desk.query(cx).is_empty();
                let title = no_match(
                    title,
                    narrowed && (still.is_some() || keys_gap.is_some() || unsure.is_some()),
                );
                let text = [Some(hint.to_string()), still, keys_gap, unsure];
                let text: Vec<String> = text.into_iter().flatten().collect();
                states::empty(title, &text.join(" "), cx).into_any_element()
            }
            _ => self.desk.listing.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .children(old.into_iter().flatten())
            .children(older)
            .children(unread)
            .children(keys_use)
            .children(accounts_use)
            .children(reading)
            .child(self.render_looks(cx))
            .children(open)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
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
        Some(tally("accounts-count", words, cx))
    }
}

impl Page for Accounts {
    fn desk(&self) -> &Desk {
        &self.desk
    }

    fn desk_mut(&mut self) -> &mut Desk {
        &mut self.desk
    }

    fn go(&self) -> &Go {
        &self.go
    }

    fn whose(&self, row: &str, _: &App) -> Option<String> {
        Some(format!("serviceAccount:{row}"))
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

    fn act(&mut self, row: &str, _: &str, _: &mut Window, cx: &mut Context<Self>) {
        ui::copy(row, cx);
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

    fn copy_selected(&self, cx: &mut Context<Self>) {
        if let Some(row) = self.desk.selected(cx) {
            ui::copy(row, cx);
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

//! The keys of one service account and who can act as it, read in the project that it belongs to.

use super::catalog::Catalog;
use super::dossier::credentials;
use super::frame::{missing, strip};
use super::one::Parts;
use super::roster::Roster;
use crate::ui::controls::Tone;
use crate::ui::fact_list::FactList;
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::iam::Level;
use cloud_core::iam::access::Reading;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Role, Subscription, TestSupportExt as _, Window, div,
};

pub struct Credentials {
    /// Where the account belongs.
    pub home: String,
    email: String,
    pub roster: Entity<Roster>,
    catalog: Entity<Catalog>,
    parts: Parts,
    facts: Entity<FactList>,
    known: bool,
    _subscriptions: [Subscription; 2],
}

impl Credentials {
    pub fn new(
        (home, email): (String, String),
        catalog: Entity<Catalog>,
        parts: Parts,
        cx: &mut Context<Self>,
    ) -> Self {
        let roster = cx.new(|cx| Roster::only(home.clone(), email.clone(), cx));
        let subscriptions = [
            cx.observe(&roster, |this: &mut Self, roster, cx| {
                // The roles on the account need their names as well.
                if let Some(policy) = roster.read(cx).policy.get() {
                    let reading = Reading {
                        level: Level::project(&this.home),
                        policy: Ok(policy.clone()),
                    };
                    this.catalog.update(cx, |c, cx| c.want(&[reading], cx));
                }
                this.fill(cx);
            }),
            cx.observe(&catalog, |this: &mut Self, _, cx| this.fill(cx)),
        ];
        Self {
            home,
            email,
            roster,
            catalog,
            parts,
            facts: cx.new(FactList::new),
            known: false,
            _subscriptions: subscriptions,
        }
    }

    fn fill(&mut self, cx: &mut Context<Self>) {
        let told = credentials(&self.home, &self.email, self.roster.read(cx), self.catalog.read(cx));
        self.known = told.is_some();
        if let Some(told) = told {
            let label = "The keys of the account and who can act as it";
            self.facts.update(cx, |f, cx| f.show(told.groups, label, cx));
        }
        cx.notify();
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.roster.update(cx, |r, cx| r.load(cx));
    }

    pub fn busy(&self, cx: &App) -> bool {
        self.roster.read(cx).busy() || self.catalog.read(cx).busy()
    }

    /// Stops and keeps what is there. False when nothing was being read.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let own = self.roster.update(cx, |r, cx| r.cancel(cx));
        self.catalog.update(cx, |c, cx| c.cancel(cx)) || own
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
                return states::loading("Loading the service account", 12, stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("credentials-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let old = roster.accounts.value.error();
        let old = old.and_then(|e| states::stale_bar("credentials-stale", e, roster.accounts.at, retry.clone()));
        if !self.known {
            let text = format!(
                "The project {} has no service account with this address now. It can have been deleted, or never have been there. Its roles can still stand in the list.",
                self.home
            );
            let empty = states::empty("Not in its project", &text, cx);
            return v_flex().size_full().children(old).child(empty).into_any_element();
        }
        let gap = roster.lacks(&self.email).then(|| {
            let text = "Not everything could be read. The lines below say what is not known.";
            missing("credentials-missing", text, ("credentials-again", &retry), None)
        });
        let reading = roster.busy().then(|| {
            let text = "Reading the keys, when they were last used, and who can act as the account.";
            strip("credentials-reading", Tone::Busy, text)
        });
        v_flex()
            .size_full()
            .children(old)
            .children(gap)
            .children(reading)
            .child(div().flex_1().min_h_0().child(self.facts.clone()))
            .into_any_element()
    }
}

impl Focusable for Credentials {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.facts.focus_handle(cx)
    }
}

impl Render for Credentials {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.render_body(window, cx);
        v_flex()
            .id("credentials")
            .test_support()
            .role(Role::Region)
            .aria_label("Keys of the account")
            .size_full()
            .child(Toolbar::new("credentials-bar").left(self.parts.draw()))
            .child(div().flex_1().min_h_0().child(body))
    }
}

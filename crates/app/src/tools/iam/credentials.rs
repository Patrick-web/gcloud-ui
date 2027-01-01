//! The keys of one service account and who can act as it, read in the project that it belongs to.

use super::accounts::LEFT_OUT;
use super::actions::{Export, Stop};
use super::catalog::Catalog;
use super::dossier::credentials;
use super::frame::{Go, Place};
use super::older;
use super::one::Parts;
use super::panel::{Panel, PanelEvent};
use super::roster::{Held, Roster};
use super::state::Clock;
use crate::load::Load;
use crate::ui::controls::Tone;
use crate::ui::desk::{below, helps, one_bar, strip};
use crate::ui::export::{self, Exports, Sheet};
use crate::ui::fact_list::{FactList, Followed};
use crate::ui::toolbar::Toolbar;
use crate::ui::{self, states};
use cloud_core::Remote;
use cloud_core::format::plural;
use cloud_core::iam::Level;
use cloud_core::iam::access::Reading;
use gpui_kit::assets::IconName;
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
    /// Has the keyboard while there are no facts, so that the keys of the page work.
    bare: FocusHandle,
    /// Shows a role, in place of the rest while that is open.
    panel: Entity<Panel>,
    role: bool,
    known: bool,
    saving: Load<()>,
    _subscriptions: [Subscription; 4],
}

impl Credentials {
    pub fn new(
        (home, email): (String, String),
        catalog: Entity<Catalog>,
        (go, parts): (Go, Parts),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let roster = cx.new(|cx| Roster::only(home.clone(), email.clone(), cx));
        let facts = cx.new(FactList::new);
        let panel = cx.new(|cx| Panel::new(home.clone(), catalog.clone(), cx));
        let subscriptions = [
            cx.subscribe_in(&facts, window, |this, _, Followed(role), window, cx| {
                this.panel.update(cx, |p, cx| p.show_role(role.clone(), cx));
                this.role = true;
                this.focus_handle(cx).focus(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(&panel, window, move |this, _, event, window, cx| match event {
                PanelEvent::Close => this.close(window, cx),
                PanelEvent::Visit(raw) => {
                    let (go, raw) = (go.clone(), raw.clone());
                    window.defer(cx, move |window, cx| go(Place::One, Some(raw), window, cx));
                }
                PanelEvent::Step(_) | PanelEvent::Follow(_) => {}
            }),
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
            facts,
            bare: cx.focus_handle(),
            panel,
            role: false,
            known: false,
            saving: Load::default(),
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

    /// Back from the role to the keys.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.role = false;
        self.panel.update(cx, |p, cx| p.restart(cx));
        self.focus_handle(cx).focus(window, cx);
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

    fn has_facts(&self, cx: &App) -> bool {
        self.known && self.roster.read(cx).accounts.get().is_some()
    }

    /// Follows when the facts come or go: keys go nowhere from something that is not on screen.
    fn keep_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.focus_handle(cx);
        let had = [self.facts.focus_handle(cx), self.bare.clone()];
        if had.iter().any(|h| *h != wanted && h.is_focused(window)) {
            window.defer(cx, move |window, cx| wanted.focus(window, cx));
        }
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
                return states::loading("Loading the service account", stop, window, cx).into_any_element();
            }
            Remote::Failed(e, None) => return states::error("credentials-error", e, retry, cx).into_any_element(),
            _ => {}
        }
        let lacks = self.known && roster.lacks(&self.email);
        let mut earlier = roster.earlier_of(&self.email);
        earlier.extend(older::older(&roster.policy).map(|o| ("the roles on the account".into(), o)));
        let old = older::news(&earlier, !lacks, cx);
        let gap = lacks.then(|| "Not everything could be read. The lines below say what is not known.".to_string());
        let gaps = [
            ("credentials-stale", old, "credentials-again", &retry),
            ("credentials-missing", gap, "credentials-again", &retry),
        ];
        let errors = [
            roster.accounts.value.error(),
            roster.keys.value.error(),
            roster.key_uses.value.error(),
            roster.account_uses.value.error(),
            roster.policy.value.error(),
        ];
        let more = helps("credentials-help", errors, &retry);
        let bar = one_bar(gaps, ("credentials-missing", "credentials-again", &retry), more);
        if !self.known {
            let text = format!(
                "The project {} has no service account with this address now. It can have been deleted, or never have been there. Its roles can still stand in the list.",
                self.home
            );
            let empty = states::empty(IconName::ShieldQuestionMark, "Not in its project", &text, cx);
            return v_flex().size_full().children(bar).child(empty).into_any_element();
        }
        let reading = roster.busy().then(|| {
            let text = "Reading the keys, when they were last used, and who can act as the account.";
            strip("credentials-reading", Tone::Busy, text)
        });
        v_flex()
            .size_full()
            .children(bar)
            .children(reading)
            .child(div().flex_1().min_h_0().child(self.facts.clone()))
            .into_any_element()
    }
}

impl Exports for Credentials {
    const KEYS: &'static str = super::frame::KEYS;

    fn saving(&self) -> &Load<()> {
        &self.saving
    }

    fn saving_mut(&mut self) -> &mut Load<()> {
        &mut self.saving
    }

    fn ready(&self, cx: &App) -> bool {
        self.roster.read(cx).find(&self.email).is_some()
    }

    fn sheet(&self, cx: &App) -> Sheet {
        let roster = self.roster.read(cx);
        let lacks = export::lacks(roster.open_about(&self.email));
        Sheet {
            name: format!("Keys of {}", self.email),
            count: match roster.keys_of(&self.email) {
                Held::Here(keys) => plural(keys.len() as i128, "key", "keys"),
                _ => "the account without its keys".into(),
            },
            text: roster.table(&[&self.email], Clock::here().now, lacks.as_deref()),
            whole: lacks.is_none(),
        }
    }
}

impl Focusable for Credentials {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.role {
            true => self.panel.focus_handle(cx),
            false if self.has_facts(cx) => self.facts.focus_handle(cx),
            false => self.bare.clone(),
        }
    }
}

impl Render for Credentials {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.keep_focus(window, cx);
        let read = self.roster.read(cx).read_at();
        let body = match self.role {
            true => self.panel.clone().into_any_element(),
            false => self.render_body(window, cx),
        };
        v_flex()
            .id("credentials")
            .test_support()
            .role(Role::Region)
            .aria_label("Keys of the account")
            .track_focus(&self.bare)
            .size_full()
            .on_action(cx.listener(|this, _: &Export, window, cx| export::save(this, window, cx)))
            .on_action(cx.listener(|this, _: &Stop, window, cx| match this.role {
                true => this.close(window, cx),
                false => cx.propagate(),
            }))
            .child(
                Toolbar::new("credentials-bar")
                    .left(self.parts.draw())
                    .right(export::button(self, cx)),
            )
            .child(div().flex_1().min_h_0().child(body))
            .children(read.map(|at| below(("keys-left-out", LEFT_OUT), at, None, None, cx)))
    }
}

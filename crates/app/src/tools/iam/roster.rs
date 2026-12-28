//! What was read about the service accounts of the project: their keys, when both were last used, and
//! who can act as the one that is open.

use super::older::{Older, keep, older};
use super::state::need;
use crate::load::{self, Load};
use crate::state::AppState;
use cloud_core::Remote;
use cloud_core::iam::Policy;
use cloud_core::iam::service::{Key, Keys, ServiceAccount, Uses};
use gpui_kit::Context;
use std::collections::BTreeMap;
use time::OffsetDateTime;

/// Something that was asked for: here, on its way, or not there and why.
pub enum Held<'a, T: ?Sized> {
    Here(&'a T),
    Reading,
    Gone(String),
}

const NOT_READ: &str = "It was not read.";

pub fn held<T>(load: &Load<T>) -> Held<'_, T> {
    match &load.value {
        Remote::Loading => Held::Reading,
        Remote::Idle => Held::Gone(NOT_READ.into()),
        Remote::Failed(e, None) => Held::Gone(need(e)),
        value => value.value().map_or_else(|| Held::Gone(NOT_READ.into()), Held::Here),
    }
}

#[derive(Default)]
pub struct Roster {
    project: String,
    pub accounts: Load<Vec<ServiceAccount>>,
    pub keys: Load<Keys>,
    /// The accounts whose keys are from an earlier time.
    older: BTreeMap<String, Older>,
    pub key_uses: Load<Uses>,
    pub account_uses: Load<Uses>,
    /// Who was given a role on the account that is open.
    pub policy: Load<Policy>,
    about: Option<String>,
    /// Only the keys of the account that is open are read.
    only: bool,
}

impl Roster {
    pub fn new(project: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            ..Self::default()
        };
        this.load(cx);
        this
    }

    /// About one account, without the keys of the others.
    pub fn only(project: String, email: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project,
            about: Some(email),
            only: true,
            ..Self::default()
        };
        this.load(cx);
        this
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let work = async move { api.accounts(&project).await };
        let place = load::place(|r: &mut Self| &mut r.accounts);
        load::start_with(self, cx, place, work, |r, accounts, cx| {
            r.load_keys(&accounts, cx);
            accounts
        });
        self.load_uses(cx);
        self.load_policy(cx);
    }

    fn load_keys(&mut self, accounts: &[ServiceAccount], cx: &mut Context<Self>) {
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let about = self.about.as_ref().filter(|_| self.only);
        let emails = accounts.iter().map(|a| &a.email);
        let emails: Vec<String> = emails.filter(|e| about.is_none_or(|a| a == *e)).cloned().collect();
        let work = async move { api.keys(&project, &emails).await };
        let place = load::place(|r: &mut Self| &mut r.keys);
        load::start_with(self, cx, place, work, |r, keys, _| r.renewed(keys));
    }

    /// Keeps the keys that were known before of an account whose keys are refused now. A warning
    /// about one of them must not disappear.
    fn renewed(&mut self, new: Keys) -> Keys {
        let was = std::mem::take(&mut self.older);
        let known = self.keys.get();
        let renew = |(email, keys): (String, _)| {
            let before = known.and_then(|k| k.get(&email));
            let (keys, older) = keep(keys, before, was.get(&email), self.keys.at);
            self.older.extend(older.map(|o| (email.clone(), o)));
            (email, keys)
        };
        new.into_iter().map(renew).collect()
    }

    /// Why the keys of this account are from an earlier time, and from when.
    pub fn older_keys(&self, email: &str) -> Option<Older> {
        self.older.get(email).cloned().or_else(|| self.all_keys_older())
    }

    /// Why no key was read again. Without the list of accounts, nobody asks for their keys.
    pub fn all_keys_older(&self) -> Option<Older> {
        let unasked = || {
            self.keys.get()?;
            let at = self.keys.at;
            Some(Older {
                at,
                ..older(&self.accounts)?
            })
        };
        older(&self.keys).or_else(unasked)
    }

    /// The accounts whose keys could not be read again, while those of others were.
    pub fn older_accounts(&self) -> &BTreeMap<String, Older> {
        &self.older
    }

    /// When the oldest was read of what is here.
    pub fn read_at(&self) -> Option<OffsetDateTime> {
        let parts = [
            self.keys.read_at(),
            self.key_uses.read_at(),
            self.account_uses.read_at(),
            self.policy.read_at(),
        ];
        let older = self.older.values().map(|o| o.at);
        let accounts = self.accounts.read_at()?;
        older.chain(parts.into_iter().flatten()).chain([accounts]).min()
    }

    pub fn load_keys_again(&mut self, cx: &mut Context<Self>) {
        let accounts = self.accounts.get().cloned().unwrap_or_default();
        self.load_keys(&accounts, cx);
    }

    pub fn load_uses(&mut self, cx: &mut Context<Self>) {
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let work = async move { api.key_uses(&project).await };
        load::start(self, cx, load::place(|r: &mut Self| &mut r.key_uses), work);
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let work = async move { api.account_uses(&project).await };
        load::start(self, cx, load::place(|r: &mut Self| &mut r.account_uses), work);
    }

    /// Reads who can act as this account, unless it was read already.
    pub fn look_into(&mut self, email: &str, cx: &mut Context<Self>) {
        if self.about.as_deref() != Some(email) {
            self.about = Some(email.into());
            // The answer about another account must never stand here.
            self.policy = Load::default();
            self.load_policy(cx);
        }
    }

    fn load_policy(&mut self, cx: &mut Context<Self>) {
        let Some(email) = self.about.clone() else { return };
        let (api, project) = (AppState::cloud(cx).iam.clone(), self.project.clone());
        let work = async move { api.account_policy(&project, &email).await };
        load::start(self, cx, load::place(|r: &mut Self| &mut r.policy), work);
    }

    pub fn keys_of(&self, email: &str) -> Held<'_, [Key]> {
        match held(&self.keys) {
            Held::Here(all) => match all.get(email) {
                Some(Ok(keys)) => Held::Here(keys),
                Some(Err(e)) => Held::Gone(need(e)),
                // An account that is newer than the keys that were read.
                None if self.keys.value.is_busy() => Held::Reading,
                None => Held::Gone(NOT_READ.into()),
            },
            Held::Reading => Held::Reading,
            Held::Gone(why) => Held::Gone(why),
        }
    }

    /// Something about this account could not be read at all.
    pub fn lacks(&self, email: &str) -> bool {
        matches!(self.keys_of(email), Held::Gone(_))
            || matches!(held(&self.key_uses), Held::Gone(_))
            || matches!(held(&self.account_uses), Held::Gone(_))
            || matches!(held(&self.policy), Held::Gone(_))
    }

    pub fn busy(&self) -> bool {
        self.accounts.value.is_busy()
            || self.keys.value.is_busy()
            || self.key_uses.value.is_busy()
            || self.account_uses.value.is_busy()
            || self.policy.value.is_busy()
    }

    /// Stops everything and keeps what is there. False when nothing was running.
    pub fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        let busy = self.busy();
        if busy {
            self.accounts.cancel();
            self.keys.cancel();
            self.key_uses.cancel();
            self.account_uses.cancel();
            self.policy.cancel();
            cx.notify();
        }
        busy
    }
}

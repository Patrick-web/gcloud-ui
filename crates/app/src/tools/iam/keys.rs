//! What the rows of the service accounts say, and what is missing to say more. Nothing here draws.

use super::older::{self, Older, older};
use super::roster::{Held, Roster, held};
use super::state::{Clock, copy_address, open_account};
use crate::ui::access::Report;
use crate::ui::controls::Tone;
use crate::ui::listing::{Item, Row};
use cloud_core::denied::{Sort, Unread};
use cloud_core::format::{ago, at_time, count, plural};
use cloud_core::iam::access::Count;
use cloud_core::iam::service::{Key, KeyLook, LastUse, ServiceAccount, oldest};
use gpui_kit::assets::IconName;

/// More names than this in one bar are counted.
const NAMES: usize = 3;

pub const NOT_KNOWN: &str = "Not known";
pub const NO_RECORD: &str = "No recorded use";

impl Roster {
    fn all(&self) -> &[ServiceAccount] {
        self.accounts.get().map_or(&[], Vec::as_slice)
    }

    /// The keys that could be read, of every account.
    fn known_keys(&self) -> impl Iterator<Item = &Key> {
        let of = |a: &ServiceAccount| match self.keys_of(&a.email) {
            Held::Here(keys) => keys,
            _ => &[],
        };
        self.all().iter().flat_map(of)
    }

    /// The accounts whose keys are not there, and why.
    fn unread(&self) -> Vec<(&str, String)> {
        let of = |a: &'_ ServiceAccount| match self.keys_of(&a.email) {
            Held::Gone(why) => Some(why),
            _ => None,
        };
        let all = self.all().iter();
        all.filter_map(|a| Some((a.email.as_str(), of(a)?))).collect()
    }

    fn no_keys_known(&self) -> bool {
        let known = |a: &ServiceAccount| matches!(self.keys_of(&a.email), Held::Here(_));
        !self.all().iter().any(known)
    }

    fn all_keys_known(&self) -> bool {
        let known = |a: &ServiceAccount| matches!(self.keys_of(&a.email), Held::Here(_));
        self.all().iter().all(known)
    }

    /// Something that the rows show is on its way for the first time.
    pub fn reading(&self) -> bool {
        let keys = |a: &ServiceAccount| matches!(self.keys_of(&a.email), Held::Reading);
        self.all().iter().any(keys)
            || matches!(held(&self.key_uses), Held::Reading)
            || matches!(held(&self.account_uses), Held::Reading)
    }

    pub fn find(&self, email: &str) -> Option<&ServiceAccount> {
        self.all().iter().find(|a| a.email == email)
    }

    /// Every word of the search is in what is known about the account, also in the number of a key.
    /// The number of the account finds it only as a whole: no list shows it, and all begin alike.
    fn matches(&self, a: &ServiceAccount, query: &str) -> bool {
        let mut text = vec![a.email.as_str(), &a.display_name, &a.description];
        if let Held::Here(keys) = self.keys_of(&a.email) {
            text.extend(keys.iter().map(Key::id));
        }
        let text = text.join("\n").to_lowercase();
        let mut words = query.split_whitespace();
        words.all(|word| word == a.unique_id || text.contains(&word.to_lowercase()))
    }

    fn found(&self, a: &ServiceAccount, look: KeyLook, clock: Clock) -> bool {
        let Held::Here(keys) = self.keys_of(&a.email) else {
            return false;
        };
        let uses = self.key_uses.get();
        keys.iter().any(|k| look.finds(k, uses, clock.now) == Some(true))
    }

    pub fn rows(&self, query: &str, look: Option<KeyLook>, clock: Clock) -> Vec<Row> {
        let wanted = |a: &&ServiceAccount| look.is_none_or(|look| self.found(a, look, clock)) && self.matches(a, query);
        self.all().iter().filter(wanted).map(|a| self.row(a, clock)).collect()
    }

    fn row(&self, a: &ServiceAccount, clock: Clock) -> Row {
        let keys = self.keys_of(&a.email);
        let alarm = match &keys {
            Held::Here(keys) => keys.iter().find_map(Key::alarm),
            _ => None,
        };
        let (word, icon, tone) = match a.disabled {
            true => ("Off", IconName::CircleSlash, Tone::Quiet),
            false => ("On", IconName::CircleCheck, Tone::Good),
        };
        let state = match (alarm, &keys) {
            (Some(alarm), _) => {
                let text = format!("{word}, with {}", alarm.short);
                let why = [alarm.what, &alarm.reason].map(str::trim).join(". ");
                Item::text(text)
                    .icon(IconName::TriangleAlert)
                    .tone(Tone::Danger)
                    .exact(why)
            }
            // Without the keys nobody can say that none of them is exposed.
            (None, Held::Gone(why)) => Item::text(format!("{word}, keys not known"))
                .icon(IconName::TriangleAlert)
                .tone(Tone::Warning)
                .exact(why.clone()),
            _ => Item::text(word).icon(icon).tone(tone),
        };
        let state = match self.older_keys(&a.email) {
            Some(older) => state.also(older::say(&[("the keys".into(), older)]).unwrap_or_default()),
            None => state,
        };
        let (number, age) = match keys {
            Held::Here(keys) => (
                Item::number(keys.len() as f64, count(keys.len() as i128)),
                age(keys, clock),
            ),
            Held::Reading => (Item::text(""), Item::text("")),
            Held::Gone(why) => (not_known(&why), not_known(&why)),
        };
        let used = match held(&self.account_uses) {
            Held::Here(uses) => used(uses.account(a), clock),
            Held::Reading => Item::text(""),
            Held::Gone(why) => not_known(&why),
        };
        Row {
            id: a.email.clone(),
            items: vec![
                Item::text(a.email.clone()).icon(IconName::Bot).opens(),
                state,
                number,
                age,
                used,
            ],
            acts: vec![open_account(), copy_address()],
        }
    }

    pub fn counted(&self, clock: Clock) -> Vec<(KeyLook, Count)> {
        let count = |look: KeyLook| look.count(self.known_keys(), self.key_uses.get(), clock.now);
        KeyLook::ALL.map(|look| (look, count(look))).to_vec()
    }

    /// Whether a filter can find more than it does.
    pub fn least(&self, count: Count) -> bool {
        count.unsure > 0 || !self.all_keys_known()
    }

    /// How many keys the filter can't judge, and why. They are not harmless, they are not known.
    pub fn unsure(&self, look: KeyLook, clock: Clock) -> Option<String> {
        let open = look.count(self.known_keys(), self.key_uses.get(), clock.now).unsure;
        let keys = plural(open as i128, "key", "keys");
        let why = match (look, held(&self.key_uses)) {
            _ if open == 0 => return None,
            (KeyLook::Unused, Held::Reading) => return Some(format!("The use of {keys} is still being read.")),
            (KeyLook::Unused, Held::Gone(why)) => why,
            (KeyLook::Unused, Held::Here(_)) => "Google's answer does not name them.".into(),
            _ => {
                return Some(format!(
                    "The age of {keys} is not known. Google's answer does not say it."
                ));
            }
        };
        Some(format!(
            "The use of {keys} is not known, so this filter leaves them out. {why}"
        ))
    }

    /// The accounts whose keys could not be read, for the panel and the message for an admin.
    pub fn report(&self) -> Report {
        let places = self.all().iter().filter_map(|a| {
            let Held::Gone(why) = self.keys_of(&a.email) else {
                return None;
            };
            Some(Unread {
                sort: Sort::Account,
                name: a.email.clone(),
                id: format!("serviceAccounts/{}", a.email),
                permission: why
                    .strip_prefix("You need ")
                    .map(|p| p.trim_end_matches('.').to_string()),
                why,
            })
        });
        Report {
            what: "the keys of these service accounts",
            places: places.collect(),
        }
    }

    /// Which accounts have keys that could not be read, and why.
    pub fn keys_gap(&self) -> Option<String> {
        let unread = self.unread();
        if unread.is_empty() {
            return None;
        }
        let names = listed(unread.iter().map(|(email, _)| *email));
        let mut why: Vec<&str> = unread.iter().map(|(_, why)| why.as_str()).collect();
        why.sort_unstable();
        why.dedup();
        why.truncate(NAMES);
        let of = plural(unread.len() as i128, "service account", "service accounts");
        Some(format!(
            "The keys of {of} could not be read: {names}. {}",
            why.join(" ")
        ))
    }

    /// Everything that is from an earlier time, each with its name.
    pub fn earlier(&self) -> Vec<(String, Older)> {
        let mut single = self.older_accounts().values().min_by_key(|o| o.at).cloned();
        let keys = match (self.all_keys_older(), single.take()) {
            // Some of them can be from before that.
            (Some(all), one) => {
                let at = one.map_or(all.at, |o| o.at.min(all.at));
                Some(("the keys".to_string(), Older { at, ..all }))
            }
            (None, Some(oldest)) => {
                let all = self.older_accounts();
                let of = plural(all.len() as i128, "service account", "service accounts");
                let names = listed(all.keys().map(String::as_str));
                Some((format!("the keys of {of} ({names})"), oldest))
            }
            (None, None) => None,
        };
        self.earlier_with(keys)
    }

    /// Only the keys of single accounts are from an earlier time.
    pub fn only_keys_older(&self) -> bool {
        !self.older_accounts().is_empty() && self.earlier().len() == 1 && self.all_keys_older().is_none()
    }

    /// The same as `earlier` for one account.
    pub fn earlier_of(&self, email: &str) -> Vec<(String, Older)> {
        self.earlier_with(self.older_keys(email).map(|o| ("the keys".into(), o)))
    }

    fn earlier_with(&self, keys: Option<(String, Older)>) -> Vec<(String, Older)> {
        let named = |name: &str, o: Option<Older>| o.map(|o| (name.to_string(), o));
        let all = [
            named("the service accounts", older(&self.accounts)),
            keys,
            named("the last uses of the keys", older(&self.key_uses)),
            named("the last uses of the accounts", older(&self.account_uses)),
        ];
        all.into_iter().flatten().collect()
    }

    /// Why last use is not known: for the keys, and for the accounts when that is another reason.
    pub fn use_gaps(&self) -> (Option<String>, Option<String>) {
        let why = |held| match held {
            Held::Gone(why) => Some(why),
            _ => None,
        };
        let (keys, accounts) = (why(held(&self.key_uses)), why(held(&self.account_uses)));
        let say = |what: &str, why: String| format!("When {what} last used is not known. {why}");
        match (keys, accounts) {
            (Some(k), Some(a)) if k == a => (Some(say("keys and service accounts were", k)), None),
            (k, a) => (
                k.map(|why| say("keys were", why)),
                a.map(|why| say("service accounts were", why)),
            ),
        }
    }

    /// How much there is. What is not whole never gives a number as if it were.
    pub fn total(&self, shown: usize, narrowed: bool) -> String {
        let all = self.all().len();
        let accounts = plural(all as i128, "service account", "service accounts");
        if narrowed {
            return format!("{} of {accounts}", count(shown as i128));
        }
        let keys = self.known_keys().count();
        match (keys, self.all_keys_known()) {
            (0, true) => format!("{accounts}, no keys"),
            (n, true) => format!("{accounts}, {}", plural(n as i128, "key", "keys")),
            (_, false) if self.keys.value.is_busy() => accounts,
            (0, false) if self.no_keys_known() => format!("{accounts}, keys not known"),
            (0, false) => format!("{accounts}, not all keys known"),
            (n, false) => format!("{accounts}, at least {}", plural(n as i128, "key", "keys")),
        }
    }
}

/// The first few names. The others are counted.
pub fn listed<'a>(all: impl Iterator<Item = &'a str>) -> String {
    let mut names: Vec<&str> = all.collect();
    let more = names.len().saturating_sub(NAMES);
    names.truncate(NAMES);
    match more {
        0 => names.join(", "),
        _ => format!("{} and {} more", names.join(", "), count(more as i128)),
    }
}

fn not_known(why: &str) -> Item {
    Item::text(NOT_KNOWN).tone(Tone::Warning).exact(why.to_string())
}

/// How long the oldest key has been there.
fn age(keys: &[Key], clock: Clock) -> Item {
    let Some(key) = oldest(keys, clock.now) else {
        return Item::text("No keys").tone(Tone::Quiet).ordered(-1.);
    };
    let (Some(days), Some(made)) = (key.days(clock.now), key.made()) else {
        return not_known("Google's answer does not say when it was made.");
    };
    let text = plural(days as i128, "day", "days");
    let text = match (key.works(clock.now), key.disabled) {
        (true, _) => text,
        (_, true) => format!("{text}, off"),
        _ => format!("{text}, ended"),
    };
    Item::number(days as f64, text).exact(format!("Made {}", at_time(made, clock.zone)))
}

fn used(last: LastUse, clock: Clock) -> Item {
    match last {
        LastUse::At(t) => Item::number(t.unix_timestamp() as f64, ago(t, clock.now)).exact(at_time(t, clock.zone)),
        LastUse::NoRecord(_) => Item::text(NO_RECORD).tone(Tone::Quiet).ordered(0.),
        LastUse::NotTold | LastUse::Missing => not_known("Google's answer does not name it."),
    }
}

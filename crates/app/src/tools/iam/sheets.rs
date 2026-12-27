//! The lines of the files with service accounts and with changes. Nothing here draws.

use super::entry::{SILENT, deed, on};
use super::keys::{NO_RECORD, NOT_KNOWN};
use super::older::{self, Older, older};
use super::roster::{Held, Roster, held};
use super::state::Eye;
use cloud_core::iam::file::{exact, table};
use cloud_core::iam::log::{Change, Delta};
use cloud_core::iam::service::{End, Key, LastUse, Period, ServiceAccount};
use cloud_core::iam::{Level, access::title};
use time::OffsetDateTime;

const READING: &str = "Still being read";
const SOME_READING: &str = "Something is still being read.";

const KEYS: [&str; 12] = [
    "Account",
    "Name",
    "State",
    "Key",
    "State of the key",
    "Warning",
    "Made",
    "Ends",
    "Last use of the key",
    "Last use of the account",
    "Description",
    "Number of the account",
];

const CHANGES: [&str; 16] = [
    "When",
    "Who",
    "What was done",
    "Result",
    "Gave or took",
    "Role",
    "Exact name of the role",
    "Account that got or lost it",
    "Condition",
    "On what",
    "Internet address",
    "Program",
    "Service",
    "Method",
    "Key that was used",
    "Number of the entry",
];

fn not_known(why: &str) -> String {
    format!("{NOT_KNOWN}. {why}").trim_end().to_string()
}

impl Roster {
    /// One line for each key, and one for an account without any. Whose keys are not known has a
    /// line that says so.
    pub fn table(&self, emails: &[&str], now: OffsetDateTime, missing: Option<&str>) -> String {
        let mut rows = vec![];
        for account in emails.iter().filter_map(|e| self.find(e)) {
            match self.keys_of(&account.email) {
                Held::Here([]) => rows.push(self.cells(account, "No keys".into(), None, now)),
                Held::Here(keys) => {
                    rows.extend(keys.iter().map(|k| self.cells(account, k.id().into(), Some(k), now)));
                }
                Held::Reading => rows.push(self.cells(account, READING.into(), None, now)),
                Held::Gone(why) => rows.push(self.cells(account, not_known(&why), None, now)),
            }
        }
        table(&KEYS, rows, missing)
    }

    fn cells(&self, account: &ServiceAccount, name: String, key: Option<&Key>, now: OffsetDateTime) -> Vec<String> {
        let of_key = |tell: &dyn Fn(&Key) -> String| key.map_or(String::new(), tell);
        vec![
            account.email.clone(),
            account.display_name.clone(),
            if account.disabled { "Off" } else { "On" }.into(),
            name,
            of_key(&|k| match (k.off(), k.end(now)) {
                (Some(why), _) => format!("Off. {why}"),
                (None, End::Ended(_)) => "Ended".into(),
                (None, _) => "On".into(),
            }),
            of_key(&|k| {
                k.alarm().map_or(String::new(), |a| match a.reason.is_empty() {
                    true => a.what.into(),
                    false => format!("{}: {}", a.what, a.reason),
                })
            }),
            of_key(&|k| k.made().map_or(NOT_KNOWN.into(), exact)),
            of_key(&|k| match k.end(now) {
                End::Never => "Never".into(),
                End::At(t) | End::Ended(t) => exact(t),
                End::Unknown => NOT_KNOWN.into(),
            }),
            of_key(&|k| match held(&self.key_uses) {
                Held::Here(uses) => used(uses.key(k)),
                Held::Reading => READING.into(),
                Held::Gone(why) => not_known(&why),
            }),
            match held(&self.account_uses) {
                Held::Here(uses) => used(uses.account(account)),
                Held::Reading => READING.into(),
                Held::Gone(why) => not_known(&why),
            },
            account.description.clone(),
            account.unique_id.clone(),
        ]
    }

    /// Why the lines of all accounts can lack something or be from an earlier time.
    pub fn open(&self) -> Vec<Option<String>> {
        let old = older(&self.keys).map(|o| ("the keys", o));
        let reading = self.reading().then(|| SOME_READING.to_string());
        let mut all = vec![reading, self.keys_gap(), self.older_gap()];
        all.extend(self.open_uses(old));
        all
    }

    /// The same for the lines of one account.
    pub fn open_about(&self, email: &str) -> Vec<Option<String>> {
        let old = self.older_keys(email).map(|o| ("the keys", o));
        let keys = self.keys_of(email);
        let reading = matches!(keys, Held::Reading)
            || matches!(held(&self.key_uses), Held::Reading)
            || matches!(held(&self.account_uses), Held::Reading);
        let gone = match keys {
            Held::Gone(why) => Some(format!("The keys could not be read. {why}")),
            _ => None,
        };
        let mut all = vec![reading.then(|| SOME_READING.to_string()), gone];
        all.extend(self.open_uses(old));
        all
    }

    fn open_uses(&self, keys: Option<(&'static str, Older)>) -> [Option<String>; 3] {
        let old = [
            older(&self.accounts).map(|o| ("the service accounts", o)),
            keys,
            older(&self.key_uses).map(|o| ("the last uses of the keys", o)),
            older(&self.account_uses).map(|o| ("the last uses of the accounts", o)),
        ];
        let old: Vec<_> = old
            .into_iter()
            .flatten()
            .map(|(name, o)| (name.to_string(), o))
            .collect();
        let (keys, accounts) = self.use_gaps();
        [keys, accounts, older::say(&old)]
    }
}

/// No record is no proof, so the words never say "never".
fn used(last: LastUse) -> String {
    match last {
        LastUse::At(t) => exact(t),
        LastUse::NoRecord(Period { start_time, end_time }) if !start_time.is_empty() && !end_time.is_empty() => {
            format!("{NO_RECORD} from {start_time} to {end_time}")
        }
        LastUse::NoRecord(_) => NO_RECORD.into(),
        LastUse::NotTold => "Google does not tell it".into(),
        LastUse::Missing => NOT_KNOWN.into(),
    }
}

/// The changes behind these lines, each with the place of the role in it.
pub fn changes(shown: &[(&Change, usize)], levels: &[Level], eye: &Eye, missing: Option<&str>) -> String {
    let rows = shown.iter().map(|(c, i)| change(c, c.deltas.get(*i), levels, eye));
    table(&CHANGES, rows, missing)
}

fn change(c: &Change, delta: Option<&Delta>, levels: &[Level], eye: &Eye) -> Vec<String> {
    let of = |tell: &dyn Fn(&Delta) -> String| delta.map_or(String::new(), tell);
    vec![
        c.at.map_or(NOT_KNOWN.into(), exact),
        c.who.clone(),
        match c.silent() && c.failed.is_none() {
            true => format!("{}. {SILENT}", c.deed()),
            false => deed(c),
        },
        c.failed
            .as_ref()
            .map_or("Done".into(), |why| format!("Failed. {why}").trim_end().to_string()),
        of(&|d| {
            match d.given {
                Some(true) => "Gave",
                Some(false) => "Took",
                None => "Changed",
            }
            .into()
        }),
        of(&|d| title(&d.role, eye.roles)),
        of(&|d| d.role.clone()),
        of(&|d| d.member.clone()),
        of(&|d| {
            d.condition
                .as_ref()
                .map_or(String::new(), |c| match c.title.is_empty() {
                    true => c.expression.clone(),
                    false => format!("{}: {}", c.title, c.expression),
                })
        }),
        on(c, levels),
        c.address.clone(),
        c.program.clone(),
        c.service.clone(),
        c.method.clone(),
        c.key.clone().unwrap_or_default(),
        c.id.clone(),
    ]
}

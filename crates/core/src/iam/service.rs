//! Service accounts, the keys that people made for them, and when those were last used.

use super::access::Count;
use crate::CloudError;
use crate::format::parse_time;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use time::OffsetDateTime;

/// A key that is on for longer than this is worth a look.
pub const OLD_DAYS: i64 = 90;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServiceAccount {
    pub email: String,
    pub unique_id: String,
    pub display_name: String,
    pub description: String,
    pub disabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Key {
    /// The whole path, which ends with the number of the key.
    pub name: String,
    pub key_type: String,
    pub key_origin: String,
    #[serde(rename = "validAfterTime")]
    pub made: String,
    #[serde(rename = "validBeforeTime")]
    pub ends: String,
    pub disabled: bool,
    pub disable_reason: String,
    pub extended_status: Vec<Status>,
}

/// Something that Google keeps on record about a key for good.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Status {
    pub key: String,
    pub value: String,
}

/// When a key stops working by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Never,
    At(OffsetDateTime),
    Ended(OffsetDateTime),
    /// Google's answer could not be understood.
    Unknown,
}

/// Why a key is in the wrong hands, as far as Google knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    pub what: &'static str,
    /// The same for a narrow place, after "with".
    pub short: &'static str,
    /// In Google's words. Can be empty.
    pub reason: String,
}

impl Key {
    pub fn id(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or_default()
    }

    pub fn made(&self) -> Option<OffsetDateTime> {
        parse_time(&self.made)
    }

    pub fn end(&self, now: OffsetDateTime) -> End {
        match parse_time(&self.ends) {
            Some(t) if t.year() >= 9999 => End::Never,
            Some(t) if t <= now => End::Ended(t),
            Some(t) => End::At(t),
            None => End::Unknown,
        }
    }

    /// Whole days since it was made. `None` when Google's answer does not say it.
    pub fn days(&self, now: OffsetDateTime) -> Option<i64> {
        Some((now - self.made()?).whole_days().max(0))
    }

    /// Somebody who has it can sign in with it.
    pub fn works(&self, now: OffsetDateTime) -> bool {
        !self.disabled && !matches!(self.end(now), End::Ended(_))
    }

    /// Google found it in public, or saw it misused. That stays true when the key is off.
    pub fn alarm(&self) -> Option<Alarm> {
        const MISUSED: &str = "Misused by an attacker";
        const EXPOSED: &str = "Found in public";
        let what = |text: &str| match text {
            t if t.contains("COMPROMISE") => Some(MISUSED),
            t if t.contains("EXPOSED") => Some(EXPOSED),
            _ => None,
        };
        let told = self
            .extended_status
            .iter()
            .filter_map(|s| Some((what(&s.key)?, s.value.clone())));
        let off = what(&self.disable_reason).map(|w| (w, String::new()));
        let all: Vec<_> = told.chain(off).collect();
        // The worse of the two.
        let worst = all.iter().find(|(w, _)| *w == MISUSED).or(all.first())?;
        let mut reasons: Vec<&str> = all.iter().map(|(_, r)| r.as_str()).filter(|r| !r.is_empty()).collect();
        reasons.dedup();
        Some(Alarm {
            what: worst.0,
            short: match worst.0 {
                MISUSED => "a misused key",
                _ => "an exposed key",
            },
            reason: reasons.join(". "),
        })
    }

    /// Why it is off, in words. `None` while it is on.
    pub fn off(&self) -> Option<&'static str> {
        let reason = self.disable_reason.as_str();
        self.disabled.then_some(match reason {
            r if r.ends_with("USER_INITIATED") => "Somebody switched it off",
            r if r.ends_with("EXPOSED") => "Google switched it off, because it was found in public",
            r if r.ends_with("COMPROMISE_DETECTED") => "Google switched it off, because an attacker used it",
            _ => "Google does not say why",
        })
    }
}

/// The keys of each account, by its address. One that can't be read is there with its error.
pub type Keys = BTreeMap<String, Result<Vec<Key>, CloudError>>;

/// What Google recorded about the use of one key or account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    pub full_resource_name: String,
    pub observation_period: Period,
    pub activity: Use,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Period {
    pub start_time: String,
    pub end_time: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Use {
    pub last_authenticated_time: Option<String>,
}

/// The answers to "when was this last used".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastUse {
    At(OffsetDateTime),
    /// Google looked in this time and has no record. It is not the same as never used.
    NoRecord(Period),
    /// Google leaves out keys that are off.
    NotTold,
    /// Google's answer does not name it, or can't be understood.
    Missing,
}

/// What Google recorded, by the number of the key or the address of the account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uses(HashMap<String, Activity>);

impl Uses {
    pub fn new(all: Vec<Activity>) -> Self {
        let last = |a: &Activity| a.full_resource_name.rsplit('/').next().unwrap_or_default().to_string();
        Self(all.into_iter().map(|a| (last(&a), a)).collect())
    }

    pub fn key(&self, key: &Key) -> LastUse {
        match self.find(key.id()) {
            // A record from before it was switched off would still be the truth.
            LastUse::NoRecord(_) | LastUse::Missing if key.disabled => LastUse::NotTold,
            found => found,
        }
    }

    pub fn account(&self, account: &ServiceAccount) -> LastUse {
        self.find(&account.email)
    }

    fn find(&self, name: &str) -> LastUse {
        let Some(a) = self.0.get(name) else {
            return LastUse::Missing;
        };
        match &a.activity.last_authenticated_time {
            Some(t) => parse_time(t).map_or(LastUse::Missing, LastUse::At),
            None => LastUse::NoRecord(a.observation_period.clone()),
        }
    }
}

/// What makes a key worth a look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum KeyLook {
    Exposed,
    Old,
    Unused,
}

impl KeyLook {
    pub const ALL: [Self; 3] = [Self::Exposed, Self::Old, Self::Unused];

    pub fn id(self) -> &'static str {
        match self {
            Self::Exposed => "look-exposed",
            Self::Old => "look-old",
            Self::Unused => "look-unused",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Exposed => "Exposed keys",
            Self::Old => "Keys older than 90 days",
            Self::Unused => "Keys without recorded use",
        }
    }

    /// `None` when something is missing to say it. `uses` is `None` while last use is not known.
    pub fn finds(self, key: &Key, uses: Option<&Uses>, now: OffsetDateTime) -> Option<bool> {
        match self {
            Self::Exposed => Some(key.alarm().is_some()),
            // A key that no longer works can't be misused, however old it is.
            _ if !key.works(now) => Some(false),
            Self::Old => key.days(now).map(|d| d > OLD_DAYS),
            Self::Unused => match uses?.key(key) {
                LastUse::At(_) => Some(false),
                LastUse::NoRecord(_) => Some(true),
                LastUse::NotTold | LastUse::Missing => None,
            },
        }
    }

    pub fn count<'a>(self, keys: impl Iterator<Item = &'a Key>, uses: Option<&Uses>, now: OffsetDateTime) -> Count {
        let mut count = Count::default();
        for key in keys {
            match self.finds(key, uses, now) {
                Some(true) => count.found += 1,
                Some(false) => {}
                None => count.unsure += 1,
            }
        }
        count
    }
}

/// The key that has been there for the longest. One that works comes before those that don't.
pub fn oldest(keys: &[Key], now: OffsetDateTime) -> Option<&Key> {
    // Without a date it could be the oldest of all.
    keys.iter()
        .min_by_key(|k| (!k.works(now), k.made().map(OffsetDateTime::unix_timestamp)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-12-27 12:00 UTC);

    fn key(id: &str, made: &str) -> Key {
        Key {
            name: format!("projects/p/serviceAccounts/a@p.iam.gserviceaccount.com/keys/{id}"),
            made: made.into(),
            ends: "9999-12-31T23:59:59Z".into(),
            ..Key::default()
        }
    }

    fn uses(all: serde_json::Value) -> Uses {
        Uses::new(serde_json::from_value(all).unwrap())
    }

    fn used(id: &str, activity: serde_json::Value) -> serde_json::Value {
        json!({
            "fullResourceName": format!("//iam.googleapis.com/projects/p/serviceAccounts/a@p.iam.gserviceaccount.com/keys/{id}"),
            "observationPeriod": {"startTime": "2025-11-02T07:00:00Z", "endTime": "2026-12-26T07:00:00Z"},
            "activity": activity,
        })
    }

    #[test]
    fn the_end_of_a_key_is_told_apart() {
        let mut k = key("k", "2026-12-01T00:00:00Z");
        assert_eq!(k.end(NOW), End::Never);
        k.ends = "2027-02-01T00:00:00Z".into();
        assert_eq!(k.end(NOW), End::At(datetime!(2027-02-01 00:00 UTC)));
        k.ends = "2026-12-27T12:00:00Z".into();
        assert_eq!(k.end(NOW), End::Ended(NOW));
        assert!(!k.works(NOW));
        k.ends = String::new();
        assert_eq!(k.end(NOW), End::Unknown);
        assert!(k.works(NOW), "what is not known is not harmless");
    }

    #[test]
    fn what_google_found_out_about_a_key_stays_also_when_it_is_off() {
        let k: Key = serde_json::from_value(json!({
            "disabled": true,
            "disableReason": "SERVICE_ACCOUNT_KEY_DISABLE_REASON_EXPOSED",
            "extendedStatus": [
                {"key": "SERVICE_ACCOUNT_KEY_EXTENDED_STATUS_KEY_EXPOSED", "value": "In a public repository"},
                {"key": "SERVICE_ACCOUNT_KEY_EXTENDED_STATUS_KEY_COMPROMISE_DETECTED", "value": "Mining"},
            ],
        }))
        .unwrap();
        let alarm = k.alarm().unwrap();
        assert_eq!((alarm.what, alarm.short), ("Misused by an attacker", "a misused key"));
        assert_eq!(alarm.reason, "In a public repository. Mining");
        assert_eq!(k.off(), Some("Google switched it off, because it was found in public"));
        assert_eq!(KeyLook::Exposed.finds(&k, None, NOW), Some(true));
        assert_eq!(key("k", "").alarm(), None);
        // The reason alone is enough.
        let k = Key {
            disabled: true,
            disable_reason: "SERVICE_ACCOUNT_KEY_DISABLE_REASON_COMPROMISE_DETECTED".into(),
            ..key("k", "")
        };
        assert_eq!(k.alarm().unwrap().what, "Misused by an attacker");
    }

    #[test]
    fn last_use_has_an_answer_of_its_own_for_each_case() {
        let uses = uses(json!([
            used("used", json!({"lastAuthenticatedTime": "2026-12-20T07:00:00Z"})),
            used("silent", json!({})),
            used("broken", json!({"lastAuthenticatedTime": "soon"})),
        ]));
        let at = |id: &str| uses.key(&key(id, ""));
        assert_eq!(at("used"), LastUse::At(datetime!(2026-12-20 07:00 UTC)));
        assert!(matches!(at("silent"), LastUse::NoRecord(p) if p.start_time.starts_with("2025-11-02")));
        assert_eq!(at("broken"), LastUse::Missing);
        assert_eq!(at("absent"), LastUse::Missing);
        let off = |id: &str| {
            uses.key(&Key {
                disabled: true,
                ..key(id, "")
            })
        };
        assert_eq!(off("absent"), LastUse::NotTold);
        assert_eq!(off("silent"), LastUse::NotTold);
        assert_eq!(off("used"), LastUse::At(datetime!(2026-12-20 07:00 UTC)));
    }

    #[test]
    fn an_old_key_is_on_and_older_than_ninety_days() {
        let old = |k: &Key| KeyLook::Old.finds(k, None, NOW);
        assert_eq!(old(&key("k", "2026-09-27T12:00:00Z")), Some(true), "91 days");
        assert_eq!(old(&key("k", "2026-09-28T12:00:00Z")), Some(false), "90 days");
        assert_eq!(old(&key("k", "")), None);
        let off = Key {
            disabled: true,
            ..key("k", "2020-01-01T00:00:00Z")
        };
        assert_eq!(old(&off), Some(false));
    }

    #[test]
    fn keys_whose_use_is_not_known_are_counted_apart() {
        let uses = uses(json!([used("silent", json!({}))]));
        let keys = [key("silent", ""), key("absent", "")];
        let count = |uses| KeyLook::Unused.count(keys.iter(), uses, NOW);
        assert_eq!(count(Some(&uses)), Count { found: 1, unsure: 1 });
        assert_eq!(count(None), Count { found: 0, unsure: 2 });
    }

    #[test]
    fn the_oldest_key_is_one_that_works_when_there_is_one() {
        let off = Key {
            disabled: true,
            ..key("off", "2020-01-01T00:00:00Z")
        };
        let keys = [
            key("new", "2026-01-01T00:00:00Z"),
            off.clone(),
            key("old", "2025-01-01T00:00:00Z"),
        ];
        assert_eq!(oldest(&keys, NOW).unwrap().id(), "old");
        assert_eq!(oldest(&[off], NOW).unwrap().id(), "off");
        assert!(oldest(&[], NOW).is_none());
    }
}

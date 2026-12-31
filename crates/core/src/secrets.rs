//! Secret Manager: what secrets and their versions are, what may be done with them, and the
//! value of one, which shows itself nowhere by accident.

use std::collections::BTreeMap;
use std::fmt;
use time::OffsetDateTime;

use crate::storage::checksum::Crc32c;

/// A value may not be larger than this.
pub const LARGEST: usize = 64 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Secret {
    /// The short name, the last part of the resource name.
    pub name: String,
    /// The chosen locations. Empty means that Google chooses.
    pub locations: Vec<String>,
    pub labels: BTreeMap<String, String>,
    pub created: Option<OffsetDateTime>,
    pub expires: Option<OffsetDateTime>,
    pub next_rotation: Option<OffsetDateTime>,
    /// Days between rotations, when it rotates.
    pub rotates_every: Option<u64>,
    /// Another name for a version.
    pub aliases: BTreeMap<String, u64>,
    /// Days that a destroyed version waits before it is gone.
    pub destroy_delay: Option<u64>,
    pub topics: Vec<String>,
    pub etag: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Enabled,
    Disabled,
    Destroyed,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            Self::Enabled => "Enabled",
            Self::Disabled => "Disabled",
            Self::Destroyed => "Destroyed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub number: u64,
    pub state: State,
    pub created: Option<OffsetDateTime>,
    pub destroyed: Option<OffsetDateTime>,
    /// When a version that waits to be destroyed will be gone.
    pub destroy_at: Option<OffsetDateTime>,
    pub etag: String,
}

/// What can be done to a version. Nothing else is ever sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Enable,
    Disable,
    Destroy,
}

impl Verb {
    /// As the API names it at the end of an address.
    pub fn word(self) -> &'static str {
        match self {
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::Destroy => "destroy",
        }
    }

    pub fn permission(self) -> &'static str {
        match self {
            Self::Enable => "secretmanager.versions.enable",
            Self::Disable => "secretmanager.versions.disable",
            Self::Destroy => "secretmanager.versions.destroy",
        }
    }
}

impl Version {
    /// Only a version that is on can be read.
    pub fn can_reveal(&self) -> bool {
        self.state == State::Enabled
    }

    pub fn allows(&self, verb: Verb) -> bool {
        match verb {
            Verb::Enable => self.state == State::Disabled,
            Verb::Disable => self.state == State::Enabled,
            // Not again while it already waits.
            Verb::Destroy => self.state != State::Destroyed && self.destroy_at.is_none(),
        }
    }
}

/// The newest created one: what `latest` means, whatever its state.
pub fn latest(versions: &[Version]) -> Option<&Version> {
    versions.iter().max_by_key(|v| v.number)
}

/// The number that is the newest of those that are on.
pub fn newest_enabled(versions: &[Version]) -> Option<u64> {
    versions.iter().filter(|v| v.can_reveal()).map(|v| v.number).max()
}

/// What to warn of when the newest version can't be read.
pub fn latest_note(versions: &[Version]) -> Option<String> {
    let latest = latest(versions).filter(|v| !v.can_reveal())?;
    Some(format!(
        "Version {} is the latest and it is {}. Programs that read \"latest\" fail.",
        latest.number,
        latest.state.word().to_lowercase()
    ))
}

/// The value of a version. It prints as hidden, so that it can't reach a log or an error.
#[derive(Clone, PartialEq, Eq)]
pub struct Value(Vec<u8>);

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Value(hidden)")
    }
}

impl Value {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// The text of it, when it is text that can be shown and copied.
    pub fn text(&self) -> Option<&str> {
        let text = std::str::from_utf8(&self.0).ok()?;
        let odd = |c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t');
        (!text.chars().any(odd)).then_some(text)
    }

    /// As the API writes a checksum.
    pub fn checksum(&self) -> String {
        let mut sum = Crc32c::default();
        sum.add(&self.0);
        sum.number().to_string()
    }

    /// Why it may not be sent.
    pub fn refused(&self) -> Option<&'static str> {
        match self.0.len() {
            0 => Some("The value is empty"),
            n if n > LARGEST => Some("The value is larger than 64 KiB, the most a secret can hold"),
            _ => None,
        }
    }
}

/// Why a name can't be used for a new secret.
pub fn name_refused(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some("Give the secret a name")
    } else if name.len() > 255 {
        Some("A name has at most 255 characters")
    } else if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Some("A name has only letters, numbers, - and _")
    } else {
        None
    }
}

/// What a role lets somebody do with a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum May {
    Read,
    Add,
    Manage,
}

impl May {
    pub fn word(self) -> &'static str {
        match self {
            May::Read => "Read",
            May::Add => "Add",
            May::Manage => "Manage",
        }
    }
}

/// Listing names and facts is not counted: it shows no value and changes nothing.
pub fn may(permissions: &[String]) -> Vec<May> {
    let holds = |permission: &str| permissions.iter().any(|p| p == permission);
    let has = |verb: &str| holds(&format!("secretmanager.{verb}"));
    // Who can change the access above can give themselves any of the three.
    let above = ["projects", "folders", "organizations"];
    let gives = above
        .iter()
        .any(|level| holds(&format!("resourcemanager.{level}.setIamPolicy")));
    let manage = [
        "secrets.setIamPolicy",
        "secrets.update",
        "secrets.delete",
        "versions.enable",
        "versions.disable",
        "versions.destroy",
    ];
    [
        (May::Read, has("versions.access")),
        (May::Add, has("versions.add")),
        (May::Manage, gives || manage.iter().any(|verb| has(verb))),
    ]
    .into_iter()
    .filter_map(|(may, yes)| yes.then_some(may))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_says_what_it_lets_somebody_do() {
        let of = |all: &[&str]| may(&all.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["secretmanager.versions.access"]), [May::Read]);
        assert_eq!(
            of(&["secretmanager.versions.add", "secretmanager.versions.destroy"]),
            [May::Add, May::Manage]
        );
        assert_eq!(of(&["secretmanager.secrets.list", "secretmanager.versions.list"]), []);
        // Who can change the access above can give themselves any of the three.
        for level in ["projects", "folders", "organizations"] {
            let permission = format!("resourcemanager.{level}.setIamPolicy");
            assert_eq!(of(&[&permission]), [May::Manage], "{level}");
        }
        assert_eq!(
            of(&["resourcemanager.projects.get", "storage.buckets.setIamPolicy"]),
            []
        );
    }

    fn version(number: u64, state: State) -> Version {
        Version {
            number,
            state,
            created: None,
            destroyed: None,
            destroy_at: None,
            etag: String::new(),
        }
    }

    #[test]
    fn a_version_allows_what_its_state_allows() {
        let allowed = |v: &Version| [Verb::Enable, Verb::Disable, Verb::Destroy].map(|verb| v.allows(verb));
        assert_eq!(allowed(&version(1, State::Enabled)), [false, true, true]);
        assert_eq!(allowed(&version(1, State::Disabled)), [true, false, true]);
        assert_eq!(allowed(&version(1, State::Destroyed)), [false, false, false]);
        let mut waiting = version(1, State::Disabled);
        waiting.destroy_at = Some(OffsetDateTime::UNIX_EPOCH);
        assert_eq!(allowed(&waiting), [true, false, false]);
        assert!(!waiting.can_reveal());
    }

    #[test]
    fn latest_is_the_newest_created_and_a_note_says_when_it_cannot_be_read() {
        let list = [
            version(2, State::Enabled),
            version(3, State::Disabled),
            version(1, State::Enabled),
        ];
        assert_eq!(latest(&list).map(|v| v.number), Some(3));
        assert_eq!(newest_enabled(&list), Some(2));
        assert_eq!(
            latest_note(&list).as_deref(),
            Some("Version 3 is the latest and it is disabled. Programs that read \"latest\" fail.")
        );
        assert_eq!(latest_note(&list[..1]), None);
        assert_eq!(
            latest_note(&[version(4, State::Destroyed)]).as_deref(),
            Some("Version 4 is the latest and it is destroyed. Programs that read \"latest\" fail.")
        );
        assert_eq!(latest_note(&[]), None);
    }

    #[test]
    fn a_value_prints_as_hidden() {
        let value = Value::new("example-value-not-a-secret");
        assert_eq!(
            format!("{value:?} {:?}", Some(&value)),
            "Value(hidden) Some(Value(hidden))"
        );
    }

    #[test]
    fn text_is_told_from_other_bytes() {
        let text = "{\n\t\"key\": \"ünïcode ✓\"\r\n}";
        assert_eq!(Value::new(text).text(), Some(text));
        assert_eq!(Value::new([0xff, 0xfe]).text(), None);
        assert_eq!(Value::new("a\0b").text(), None);
        assert_eq!(Value::new("\u{1b}[31m").text(), None);
    }

    #[test]
    fn the_checksum_is_the_number_in_decimal() {
        // The check value of CRC-32C is e3069283.
        assert_eq!(Value::new("123456789").checksum(), 0xe306_9283_u32.to_string());
    }

    #[test]
    fn an_empty_or_too_large_value_and_a_bad_name_are_refused() {
        assert!(Value::new("").refused().is_some());
        assert_eq!(Value::new(vec![b'a'; LARGEST]).refused(), None);
        assert!(Value::new(vec![b'a'; LARGEST + 1]).refused().is_some());
        assert_eq!(name_refused("payments-api_key2"), None);
        for bad in ["", "a b", "a/b", "ü", &"a".repeat(256)] {
            assert!(name_refused(bad).is_some(), "{bad}");
        }
    }
}

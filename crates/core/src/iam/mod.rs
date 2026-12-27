//! Who has access: roles, the members that have them, and the levels where they were given.

pub mod access;
pub mod member;

use crate::format::parse_time;
use serde::Deserialize;
use time::OffsetDateTime;

pub use member::{Kind, Member};

/// Who has access: roles with their members.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub bindings: Vec<Binding>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Binding {
    pub role: String,
    pub members: Vec<String>,
    pub condition: Option<Condition>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Condition {
    pub title: String,
    pub description: String,
    pub expression: String,
}

impl Policy {
    /// Anybody on the internet, or anybody with a Google account, has a role.
    pub fn is_public(&self) -> bool {
        self.bindings.iter().flat_map(|b| &b.members).any(|m| everybody(m))
    }
}

pub fn everybody(member: &str) -> bool {
    matches!(member, "allUsers" | "allAuthenticatedUsers")
}

/// What a condition comes down to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Term {
    /// Nothing but an end, which is still to come.
    Until(OffsetDateTime),
    Ended(OffsetDateTime),
    /// Anything else. Its title or its text says it.
    Other,
}

impl Condition {
    /// Only what is certain: an "or" or a "not" anywhere makes it `Other`.
    pub fn term(&self, now: OffsetDateTime) -> Term {
        if self.expression.contains("||") {
            return Term::Other;
        }
        let all: Vec<&str> = self.expression.split("&&").map(str::trim).collect();
        let ends = all.iter().filter_map(|part| end(part)).min();
        match ends {
            Some(end) if end <= now => Term::Ended(end),
            Some(end) if all.len() == 1 => Term::Until(end),
            _ => Term::Other,
        }
    }

    /// The title, or the text of the condition when it has none.
    pub fn name(&self) -> &str {
        if self.title.is_empty() {
            &self.expression
        } else {
            &self.title
        }
    }
}

/// The moment in `request.time < timestamp("...")`, written exactly like that.
fn end(part: &str) -> Option<OffsetDateTime> {
    let rest = part.strip_prefix("request.time")?.trim_start();
    let rest = rest.strip_prefix("<=").or_else(|| rest.strip_prefix('<'))?.trim();
    let text = rest.strip_prefix("timestamp(")?.strip_suffix(')')?.trim();
    let quoted = |q: char| text.strip_prefix(q).and_then(|t| t.strip_suffix(q));
    parse_time(quoted('"').or_else(|| quoted('\''))?)
}

/// A project, a folder or an organisation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Level {
    pub kind: LevelKind,
    /// The number, or the id of a project.
    pub id: String,
    /// Missing when it could not be read.
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LevelKind {
    Project,
    Folder,
    Organization,
}

impl LevelKind {
    /// As it stands in the path of a request.
    pub fn path(self) -> &'static str {
        match self {
            LevelKind::Project => "projects",
            LevelKind::Folder => "folders",
            LevelKind::Organization => "organizations",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            LevelKind::Project => "project",
            LevelKind::Folder => "folder",
            LevelKind::Organization => "organisation",
        }
    }
}

impl Level {
    pub fn project(id: &str) -> Self {
        Self {
            kind: LevelKind::Project,
            id: id.to_string(),
            name: None,
        }
    }

    /// For the column "Given on".
    pub fn label(&self) -> String {
        match (&self.name, self.kind) {
            (_, LevelKind::Project) => "This project".into(),
            (Some(name), _) => name.clone(),
            (None, LevelKind::Folder) => format!("Folder {}", self.id),
            (None, LevelKind::Organization) => format!("Organisation {}", self.id),
        }
    }

    /// In a sentence: "the folder Products".
    pub fn phrase(&self) -> String {
        let name = self.name.as_ref().unwrap_or(&self.id);
        format!("the {} {name}", self.kind.word())
    }
}

/// What a role is, and what it allows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Role {
    pub name: String,
    pub title: String,
    pub description: String,
    pub stage: String,
    pub deleted: bool,
    #[serde(rename = "includedPermissions")]
    pub permissions: Vec<String>,
}

/// Any of these lets somebody work as a service account, or make a key for it.
const ACTING: [&str; 7] = [
    "iam.serviceAccounts.actAs",
    "iam.serviceAccounts.getAccessToken",
    "iam.serviceAccounts.getOpenIdToken",
    "iam.serviceAccounts.implicitDelegation",
    "iam.serviceAccounts.signBlob",
    "iam.serviceAccounts.signJwt",
    "iam.serviceAccountKeys.create",
];

impl Role {
    pub fn acts(&self) -> bool {
        !self.deleted && self.permissions.iter().any(|p| ACTING.contains(&p.as_str()))
    }

    /// Made by the company, not by Google.
    pub fn is_custom(name: &str) -> bool {
        !name.starts_with("roles/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    fn term(expression: &str) -> Term {
        let c = Condition {
            expression: expression.into(),
            ..Condition::default()
        };
        c.term(datetime!(2026-12-27 12:00 UTC))
    }

    #[test]
    fn only_a_certain_end_is_called_an_end() {
        let past = "request.time < timestamp(\"2026-12-15T00:00:00Z\")";
        let next = "request.time<=timestamp('2027-01-16T00:00:00Z')";
        assert_eq!(term(past), Term::Ended(datetime!(2026-12-15 00:00 UTC)));
        assert_eq!(term(next), Term::Until(datetime!(2027-01-16 00:00 UTC)));
        let place = "resource.name.startsWith(\"x\")";
        assert_eq!(
            term(&format!("{place} && {past}")),
            Term::Ended(datetime!(2026-12-15 00:00 UTC))
        );
        for other in [
            format!("{place} || {past}"),
            format!("!({past})"),
            format!("!({place} && {past})"),
            format!("{place} && {next}"),
            past.replace('<', ">"),
            place.to_string(),
            "request.time < timestamp(\"soon\")".into(),
            String::new(),
        ] {
            assert_eq!(term(&other), Term::Other, "{other}");
        }
    }

    #[test]
    fn a_level_without_a_name_shows_its_number() {
        let mut level = Level {
            kind: LevelKind::Folder,
            id: "77".into(),
            name: None,
        };
        assert_eq!(
            (level.label(), level.phrase()),
            ("Folder 77".into(), "the folder 77".into())
        );
        level.name = Some("Products".into());
        assert_eq!(
            (level.label(), level.phrase()),
            ("Products".into(), "the folder Products".into())
        );
    }

    #[test]
    fn public_access_is_noticed() {
        let policy = |member: &str| Policy {
            bindings: vec![Binding {
                role: "roles/storage.objectViewer".into(),
                members: vec!["user:a@example.com".into(), member.into()],
                condition: None,
            }],
        };
        assert!(policy("allUsers").is_public() && policy("allAuthenticatedUsers").is_public());
        assert!(!policy("group:all@example.com").is_public());
    }
}

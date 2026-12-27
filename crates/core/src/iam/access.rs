//! The list of who has access, made from what every level answered.

use super::member::Homes;
use super::{Condition, Kind, Level, LevelKind, Member, Policy, Role, Term};
use crate::CloudError;
use std::collections::{BTreeMap, HashMap};
use time::OffsetDateTime;

/// What one level answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub level: Level,
    pub policy: Result<Policy, CloudError>,
}

/// Roles by their exact name. One that could not be read is there with its error.
pub type Roles = BTreeMap<String, Result<Role, CloudError>>;

/// One role, given to one member, on one level.
#[derive(Debug, Clone, PartialEq)]
pub struct Grant {
    pub member: Member,
    /// The exact name.
    pub role: String,
    pub level: Level,
    pub condition: Option<Condition>,
}

/// Every role on every level that was read. Nothing is left out, also not what is unknown.
pub fn grants(readings: &[Reading]) -> Vec<Grant> {
    let mut all = vec![];
    for r in readings {
        let Ok(policy) = &r.policy else { continue };
        for b in &policy.bindings {
            all.extend(b.members.iter().map(|m| Grant {
                member: Member::read(m),
                role: b.role.clone(),
                level: r.level.clone(),
                condition: b.condition.clone(),
            }));
        }
    }
    all
}

/// The names of the roles that were given, each once.
pub fn named(readings: &[Reading]) -> Vec<String> {
    let bindings = readings
        .iter()
        .filter_map(|r| r.policy.as_ref().ok())
        .flat_map(|p| &p.bindings);
    let mut names: Vec<String> = bindings.map(|b| b.role.clone()).collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// A role for people: its title, or its name without what is the same for all.
pub fn title(role: &str, roles: &Roles) -> String {
    match roles.get(role) {
        Some(Ok(r)) if !r.title.is_empty() => r.title.clone(),
        _ => role.strip_prefix("roles/").unwrap_or(role).to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Look {
    Public,
    Basic,
    Outside,
    Acting,
    Deleted,
}

impl Look {
    pub const ALL: [Look; 5] = [Look::Public, Look::Basic, Look::Outside, Look::Acting, Look::Deleted];

    pub fn id(self) -> &'static str {
        match self {
            Look::Public => "look-public",
            Look::Basic => "look-basic",
            Look::Outside => "look-outside",
            Look::Acting => "look-acting",
            Look::Deleted => "look-deleted",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Look::Public => "Public",
            Look::Basic => "Service accounts with Owner or Editor",
            Look::Outside => "Outside your domains",
            Look::Acting => "Can act as service accounts",
            Look::Deleted => "Deleted accounts",
        }
    }
}

/// What is needed to say whether something is worth a look.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    /// The own domains. `None` while it is not known who is signed in.
    pub domains: Option<Vec<String>>,
    /// The own projects. `None` until the list of projects is read.
    pub projects: Option<Homes>,
    /// Whether a role lets somebody act as service accounts, for the roles that could be read.
    acting: BTreeMap<String, bool>,
}

impl Known {
    /// Looks through the permissions once for each role. There can be ten thousand in one.
    pub fn new(domains: Option<Vec<String>>, projects: Option<Homes>, roles: &Roles) -> Self {
        let read = roles
            .iter()
            .filter_map(|(name, role)| Some((name, role.as_ref().ok()?)));
        let acting = read.map(|(name, role)| (name.clone(), role.acts())).collect();
        Self {
            domains,
            projects,
            acting,
        }
    }

    /// `None` when something is missing to say it.
    pub fn finds(&self, look: Look, g: &Grant) -> Option<bool> {
        match look {
            Look::Public => Some(g.member.kind == Kind::Public),
            // Also those that Google makes: whoever starts a build works as one of them.
            Look::Basic => Some(
                g.member.raw.starts_with("serviceAccount:")
                    && matches!(g.role.as_str(), "roles/owner" | "roles/editor"),
            ),
            Look::Outside => g.member.outside(self.domains.as_deref(), self.projects.as_ref()),
            Look::Acting => self.acting.get(&g.role).copied(),
            Look::Deleted => Some(g.member.kind == Kind::Deleted),
        }
    }

    pub fn count(&self, look: Look, grants: &[Grant]) -> Count {
        let mut count = Count::default();
        for g in grants {
            match self.finds(look, g) {
                Some(true) => count.found += 1,
                Some(false) => {}
                None => count.unsure += 1,
            }
        }
        count
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Count {
    pub found: usize,
    /// How many could not be judged.
    pub unsure: usize,
}

/// Public access, or Owner for somebody outside: to be seen without reading.
pub fn alarming(g: &Grant, known: &Known, now: OffsetDateTime) -> bool {
    let ended = matches!(g.condition.as_ref().map(|c| c.term(now)), Some(Term::Ended(_)));
    let owner = g.role == "roles/owner" && known.finds(Look::Outside, g) == Some(true);
    !ended && (g.member.kind == Kind::Public || owner)
}

/// Grants that belong together, in the order in which the first of each came.
pub fn gather<K: std::hash::Hash + Eq>(grants: &[Grant], key: impl Fn(&Grant) -> K) -> Vec<Vec<&Grant>> {
    let mut at: HashMap<K, usize> = HashMap::new();
    let mut all: Vec<Vec<&Grant>> = vec![];
    for g in grants {
        let i = *at.entry(key(g)).or_insert_with(|| {
            all.push(vec![]);
            all.len() - 1
        });
        all[i].push(g);
    }
    all
}

/// What is missing, in the words of the bar above the table. Empty when every level was read.
pub fn missing(readings: &[Reading]) -> Vec<(&Level, &CloudError)> {
    let failed = readings
        .iter()
        .filter_map(|r| r.policy.as_ref().err().map(|e| (&r.level, e)));
    failed.filter(|(l, _)| l.kind != LevelKind::Project).collect()
}

/// A cell of a CSV that no spreadsheet runs as a formula, also when the text came from a stranger.
pub fn cell(text: &str) -> String {
    let risky = text.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let text = if risky { format!("'{text}") } else { text.to_string() };
    match text.contains([',', '"', '\n', '\r']) {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorKind;
    use serde_json::json;
    use time::macros::datetime;

    fn reading(level: Level, bindings: serde_json::Value) -> Reading {
        Reading {
            level,
            policy: Ok(serde_json::from_value(json!({"bindings": bindings})).unwrap()),
        }
    }

    fn known() -> Known {
        let role = |permissions: &[&str]| {
            Ok(Role {
                permissions: permissions.iter().map(|p| p.to_string()).collect(),
                ..Role::default()
            })
        };
        let denied = CloudError::new(ErrorKind::NotFound, "");
        let roles = Roles::from([
            ("roles/owner".into(), role(&["iam.serviceAccounts.actAs"])),
            ("roles/viewer".into(), role(&["storage.buckets.list"])),
            (
                "projects/p/roles/helper".into(),
                role(&["iam.serviceAccountKeys.create"]),
            ),
            ("projects/p/roles/secret".into(), Err(denied)),
        ]);
        Known::new(
            Some(vec!["example.com".into()]),
            Some(Homes::new("p", &[], &[])),
            &roles,
        )
    }

    fn sample() -> Vec<Grant> {
        let folder = Level {
            kind: LevelKind::Folder,
            id: "7".into(),
            name: None,
        };
        grants(&[
            reading(
                Level::project("p"),
                json!([
                    {"role": "roles/owner", "members": ["user:a@example.com", "user:x@mailbox.example", "serviceAccount:c@p.iam.gserviceaccount.com"]},
                    {"role": "roles/viewer", "members": ["allUsers", "deleted:user:o@example.com?uid=1", "futureKind:robots/7"]},
                    {"role": "projects/p/roles/helper", "members": ["user:a@example.com"]},
                    {"role": "projects/p/roles/secret", "members": ["user:a@example.com"]},
                ]),
            ),
            reading(
                folder,
                json!([{"role": "roles/viewer", "members": ["user:a@example.com"]}]),
            ),
        ])
    }

    #[test]
    fn every_member_of_every_level_is_a_row() {
        let all = sample();
        assert_eq!(all.len(), 9);
        assert_eq!(all[5].member.name, "futureKind:robots/7");
        assert_eq!(all[8].level.label(), "Folder 7");
        let by: Vec<usize> = gather(&all, |g| g.member.raw.clone()).iter().map(Vec::len).collect();
        assert_eq!(by, [4, 1, 1, 1, 1, 1]);
    }

    #[test]
    fn a_role_that_can_not_be_read_is_never_counted_as_harmless() {
        let (all, known) = (sample(), known());
        let count = |look| known.count(look, &all);
        let found = |found| Count { found, unsure: 0 };
        assert_eq!(count(Look::Public), found(1));
        assert_eq!(count(Look::Basic), found(1));
        assert_eq!(count(Look::Outside), Count { found: 1, unsure: 1 });
        assert_eq!(count(Look::Deleted), found(1));
        assert_eq!(count(Look::Acting), Count { found: 4, unsure: 1 });
    }

    #[test]
    fn accounts_that_google_makes_are_service_accounts_too() {
        for (member, found) in [
            ("serviceAccount:17@cloudbuild.gserviceaccount.com", true),
            ("serviceAccount:17@cloudservices.gserviceaccount.com", true),
            ("serviceAccount:p.svc.id.goog[shop/web]", true),
            ("deleted:serviceAccount:c@p.iam.gserviceaccount.com?uid=1", false),
            ("user:a@example.com", false),
        ] {
            let all = grants(&[reading(
                Level::project("p"),
                json!([{"role": "roles/editor", "members": [member]}]),
            )]);
            assert_eq!(known().finds(Look::Basic, &all[0]), Some(found), "{member}");
        }
    }

    #[test]
    fn a_stranger_with_owner_and_public_access_stand_out_until_they_end() {
        let known = known();
        let now = datetime!(2026-12-27 12:00 UTC);
        let mut all = sample();
        let who =
            |all: &[Grant]| -> Vec<usize> { (0..all.len()).filter(|i| alarming(&all[*i], &known, now)).collect() };
        assert_eq!(who(&all), [1, 3]);
        all[1].condition = Some(Condition {
            expression: "request.time < timestamp(\"2026-12-01T00:00:00Z\")".into(),
            ..Condition::default()
        });
        assert_eq!(who(&all), [3]);
    }

    #[test]
    fn a_cell_never_becomes_a_formula() {
        assert_eq!(cell("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(cell("@sum"), "'@sum");
        assert_eq!(cell("a, b"), "\"a, b\"");
        assert_eq!(cell("plain"), "plain");
    }
}
